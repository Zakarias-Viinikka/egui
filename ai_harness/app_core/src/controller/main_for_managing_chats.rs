//! Opening, switching, closing, renaming and deleting tabs; the sidebar;
//! saving a tab's chat to disk.

use super::controller_state::Controller;
use super::session::Session;
use super::types::SidebarEntry;
use crate::chat::{sort_key, Chat, ChatSummary};
use crate::settings;
use crate::storage;

impl Controller {
    pub fn sidebar(&self) -> Vec<SidebarEntry> {
        let mut rows: Vec<(f64, SidebarEntry)> = Vec::new();
        // A chat with no file yet still needs a row, or a brand new tab
        // would be reachable only from the tab row.
        for session in &self.sessions {
            if !session.saved && session.chat.parent.is_none() {
                let chat = &session.chat;
                rows.push((
                    sort_key(chat.sort_order, chat.parent.as_deref(), chat.created_ms),
                    SidebarEntry {
                        id: chat.id.clone(),
                        name: chat.name.clone(),
                        is_current: self.active.as_deref() == Some(chat.id.as_str()),
                        depth: 0,
                        parent: None,
                    },
                ));
            }
        }
        for chat in &self.chats {
            if chat.parent.is_none() {
                rows.push((
                    sort_key(chat.sort_order, chat.parent.as_deref(), chat.created_ms),
                    SidebarEntry {
                        id: chat.id.clone(),
                        name: chat.name.clone(),
                        is_current: self.active.as_deref() == Some(chat.id.as_str()),
                        depth: 0,
                        parent: None,
                    },
                ));
            }
        }
        // The sort runs here and not only in storage because an unsaved tab
        // has no file to have sorted its row: its position lives in memory
        // until the chat's first message writes it out. A stable sort keeps
        // rows with the same key in the order they were pushed.
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Every chat's subagents sit directly under it, indented, in
        // sidebar order.
        let mut entries: Vec<SidebarEntry> = Vec::new();
        for (_, row) in rows {
            let id = row.id.clone();
            entries.push(row);
            entries.extend(self.child_entries(&id, 1));
        }
        entries
    }

    /// The subagent chats of `parent_id`, `depth` rows in, each followed by
    /// its own subagents. Open copies come first so a renamed or brand new
    /// subagent shows its current name; saved ones fill in the rest.
    fn child_entries(&self, parent_id: &str, depth: usize) -> Vec<SidebarEntry> {
        let mut found: Vec<(f64, SidebarEntry)> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for session in self.sessions.iter().chain(self.subagents.iter()) {
            let chat = &session.chat;
            if chat.parent.as_deref() == Some(parent_id) {
                seen.push(chat.id.clone());
                found.push((
                    sort_key(chat.sort_order, chat.parent.as_deref(), chat.created_ms),
                    SidebarEntry {
                        id: chat.id.clone(),
                        name: chat.name.clone(),
                        is_current: self.active.as_deref() == Some(chat.id.as_str()),
                        depth,
                        parent: Some(parent_id.to_string()),
                    },
                ));
            }
        }
        for chat in &self.chats {
            if chat.parent.as_deref() == Some(parent_id) && !seen.contains(&chat.id) {
                found.push((
                    sort_key(chat.sort_order, chat.parent.as_deref(), chat.created_ms),
                    SidebarEntry {
                        id: chat.id.clone(),
                        name: chat.name.clone(),
                        is_current: self.active.as_deref() == Some(chat.id.as_str()),
                        depth,
                        parent: Some(parent_id.to_string()),
                    },
                ));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out = Vec::new();
        for (_, entry) in found {
            let id = entry.id.clone();
            out.push(entry);
            out.extend(self.child_entries(&id, depth + 1));
        }
        out
    }

    /// Opens a new chat in a new tab and puts it in front. Running work on
    /// another tab is no reason to refuse: that is what the tabs are for.
    pub fn new_chat(&mut self) {
        let chat = Chat::new();
        let id = chat.id.clone();
        self.sessions.push(Session::new(chat, false));
        self.active = Some(id);
        self.storage_error = None;
        // A new chat has no file yet, so there is nothing to reopen. Clearing
        // the remembered id keeps the next start off whatever was open before.
        if let Err(error) = settings::clear_last_chat() {
            self.storage_error = Some(error);
        }
    }

    /// Puts a chat in front: switches to its tab when it already has one,
    /// otherwise loads it into a new tab. A subagent that is only a
    /// background child of its parent becomes a tab of its own when picked
    /// from the sidebar, the same as any chat.
    pub fn select_chat(&mut self, id: &str) {
        if self.active.as_deref() == Some(id) {
            return;
        }
        if let Some(index) = self.subagents.iter().position(|s| s.id() == id) {
            let session = self.subagents.remove(index);
            self.sessions.push(session);
            self.load_subagents_of(id);
            self.active = Some(id.to_string());
            self.storage_error = None;
            if let Err(error) = settings::save_last_chat(id) {
                self.storage_error = Some(error);
            }
            return;
        }
        if self.session(id).is_some() {
            self.active = Some(id.to_string());
            if let Err(error) = settings::save_last_chat(id) {
                self.storage_error = Some(error);
            }
            return;
        }
        match storage::load(id) {
            Ok(chat) => {
                self.sessions.push(Session::new(chat, true));
                self.load_subagents_of(id);
                self.active = Some(id.to_string());
                self.storage_error = None;
                if let Err(error) = settings::save_last_chat(id) {
                    self.storage_error = Some(error);
                }
            }
            Err(error) => self.storage_error = Some(error),
        }
    }

    /// Closes a tab. The chat stays on disk; only the open copy goes. A
    /// subagent's tab goes back to the background it was opened from, so
    /// its parent's card and talk block still find it.
    pub fn close_tab(&mut self, id: &str) {
        let Some(index) = self.sessions.iter().position(|s| s.id() == id) else {
            return;
        };
        // Closing a tab that is still working would orphan its stream, its
        // shell process or a chain in zapgui's review window. A working
        // subagent under it counts too.
        if self.chat_tree_busy(id) {
            return;
        }
        let Some(session) = self.remove_tab_at(index) else {
            return;
        };
        if session.chat.parent.is_some() {
            self.subagents.push(session);
        } else {
            // Subagents that aren't working stay on disk; closing the tab
            // only lets go of the open copies.
            self.unload_subagents_of(id);
        }
    }

    fn remove_tab_at(&mut self, index: usize) -> Option<Session> {
        if index >= self.sessions.len() {
            return None;
        }
        let id = self.sessions[index].chat.id.clone();
        let session = self.sessions.remove(index);
        if self.active.as_deref() == Some(id.as_str()) {
            // The tab in front went away, so the one that took its place
            // comes forward; closing the last one leaves nothing open.
            let next = if index < self.sessions.len() {
                Some(index)
            } else {
                index.checked_sub(1)
            };
            self.active = next
                .and_then(|i| self.sessions.get(i))
                .map(|s| s.chat.id.clone());
            let result = match &self.active {
                Some(new_id) => settings::save_last_chat(new_id),
                None => settings::clear_last_chat(),
            };
            if let Err(error) = result {
                self.storage_error = Some(error);
            }
        }
        Some(session)
    }

    pub fn rename_chat(&mut self, id: &str, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let open_saved = self.session_mut(id).map(|session| {
            session.chat.name = name.to_string();
            session.saved
        });
        match open_saved {
            Some(saved) => {
                if let Some(summary) = self.chats.iter_mut().find(|c| c.id == id) {
                    summary.name = name.to_string();
                }
                if saved {
                    self.save_session(id);
                }
            }
            None => match storage::rename(id, name) {
                Ok(()) => {
                    if let Some(summary) = self.chats.iter_mut().find(|c| c.id == id) {
                        summary.name = name.to_string();
                    }
                    self.storage_error = None;
                }
                Err(error) => self.storage_error = Some(error),
            },
        }
    }

    pub fn delete_chat(&mut self, id: &str) {
        if self.chat_tree_busy(id) {
            return;
        }
        // A chat that never reached disk has nothing to delete; closing its
        // tab is the whole job.
        let unsaved = self.session(id).is_some_and(|s| !s.saved);
        let tree = self.descendants_of(id);
        for chat_id in &tree {
            if let Some(index) = self.sessions.iter().position(|s| s.id() == chat_id) {
                let _ = self.remove_tab_at(index);
            }
        }
        self.subagents.retain(|s| !tree.contains(&s.chat.id));
        if unsaved {
            self.chats.retain(|c| !tree.contains(&c.id));
            return;
        }
        match storage::delete_tree(id) {
            Ok(()) => {
                self.chats.retain(|c| !tree.contains(&c.id));
                self.storage_error = None;
            }
            Err(error) => self.storage_error = Some(error),
        }
    }

    /// Puts one sibling group of the sidebar in the order given: each id
    /// takes its index as its position, so the order survives a save and a
    /// restart. Nothing about a chat's parent changes, so a subagent stays
    /// under its parent wherever it is dropped.
    pub fn reorder_chats(&mut self, ids: &[String]) {
        for (index, id) in ids.iter().enumerate() {
            let order = index as f64;
            let open_saved = self.session_mut(id).map(|session| {
                session.chat.sort_order = Some(order);
                session.saved
            });
            match open_saved {
                // An open chat is saved with its tab: a saved one goes to
                // disk at once, and an unsaved one carries the order in
                // memory until its first message writes the chat out.
                Some(saved) => {
                    if saved {
                        self.save_session(id);
                    }
                }
                None => match storage::set_sort_order(id, order) {
                    Ok(()) => {
                        // The sidebar reads a closed chat from its summary,
                        // so the summary moves with the file.
                        if let Some(summary) = self.chats.iter_mut().find(|c| c.id == *id) {
                            summary.sort_order = Some(order);
                        }
                        self.storage_error = None;
                    }
                    Err(error) => self.storage_error = Some(error),
                },
            }
        }
    }

    /// Puts the open tabs in the order given. A tab not named keeps its
    /// place at the end, in the order it had.
    pub fn reorder_tabs(&mut self, ids: &[String]) {
        let mut ordered: Vec<Session> = Vec::with_capacity(self.sessions.len());
        for id in ids {
            if let Some(index) = self.sessions.iter().position(|s| s.id() == id) {
                ordered.push(self.sessions.remove(index));
            }
        }
        ordered.append(&mut self.sessions);
        self.sessions = ordered;
    }

    /// Drops every turn after `index`, so `index` becomes the chat's last
    /// turn. Used to re-anchor a conversation at a point before the model
    /// went wrong: the full history is sent on every request, so the
    /// dropped turns are gone from its context as well.
    pub fn reset_chat_to_turn(&mut self, index: usize) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        if self.chat_busy(&chat_id) {
            return;
        }
        let truncated = self
            .with_session(&chat_id, |session| {
                if index + 1 >= session.chat.turns.len() {
                    return false;
                }
                session.chat.turns.truncate(index + 1);
                session.status = super::types::Status::Idle;
                session.reset_chain_counters();
                session.show_latest_turn();
                true
            })
            .unwrap_or(false);
        if !truncated {
            return;
        }
        // The pending block and the held note belonged to what was just
        // dropped, so they go too rather than outliving their turns.
        self.clear_pending(&chat_id);
        self.clear_approval_note(&chat_id);
        self.save_session(&chat_id);
    }

    /// Writes one tab's chat to disk and keeps the sidebar and the last-chat
    /// marker in step with it.
    pub(crate) fn save_session(&mut self, id: &str) {
        let Some(session) = self.session(id) else {
            return;
        };
        let result = storage::save(&session.chat);
        let summary = ChatSummary {
            id: session.chat.id.clone(),
            name: session.chat.name.clone(),
            created_ms: session.chat.created_ms,
            parent: session.chat.parent.clone(),
            sort_order: session.chat.sort_order,
        };
        match result {
            Ok(()) => {
                self.with_session(id, |session| session.saved = true);
                self.storage_error = None;
                // Only the tab in front decides what reopens next time. A
                // background tab saving is not a reason to switch to it.
                if self.active.as_deref() == Some(id) {
                    if let Err(error) = settings::save_last_chat(id) {
                        self.storage_error = Some(error);
                    }
                }
                match self.chats.iter_mut().find(|c| c.id == summary.id) {
                    Some(existing) => *existing = summary,
                    None => self.chats.insert(0, summary),
                }
            }
            Err(error) => self.storage_error = Some(error),
        }
    }
}