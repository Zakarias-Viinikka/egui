//! Opening, switching, closing, renaming and deleting tabs; the sidebar;
//! saving a tab's chat to disk.

use super::controller_state::Controller;
use super::session::Session;
use super::types::SidebarEntry;
use crate::chat::{Chat, ChatSummary};
use crate::settings;
use crate::storage;

impl Controller {
    pub fn sidebar(&self) -> Vec<SidebarEntry> {
        let mut entries: Vec<SidebarEntry> = Vec::new();
        // A chat with no file yet still needs a row, or a brand new tab
        // would be reachable only from the tab row.
        for session in &self.sessions {
            if !session.saved {
                entries.push(SidebarEntry {
                    id: session.chat.id.clone(),
                    name: session.chat.name.clone(),
                    is_current: self.active.as_deref() == Some(session.chat.id.as_str()),
                });
            }
        }
        for chat in &self.chats {
            entries.push(SidebarEntry {
                id: chat.id.clone(),
                name: chat.name.clone(),
                is_current: self.active.as_deref() == Some(chat.id.as_str()),
            });
        }
        entries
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
    /// otherwise loads it into a new tab.
    pub fn select_chat(&mut self, id: &str) {
        if self.active.as_deref() == Some(id) {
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

    /// Closes a tab. The chat stays on disk; only the open copy goes.
    pub fn close_tab(&mut self, id: &str) {
        let Some(index) = self.sessions.iter().position(|s| s.id() == id) else {
            return;
        };
        // Closing a tab that is still working would orphan its stream, its
        // shell process or a chain in zapgui's review window.
        if self.sessions[index].is_busy() {
            return;
        }
        self.remove_tab_at(index);
        // Subagents that aren't working stay on disk; closing the tab only
        // lets go of the open copies.
        self.unload_subagents_of(id);
    }

    fn remove_tab_at(&mut self, index: usize) {
        if index >= self.sessions.len() {
            return;
        }
        let id = self.sessions[index].chat.id.clone();
        self.sessions.remove(index);
        if self.active.as_deref() != Some(id.as_str()) {
            return;
        }
        // The tab in front went away, so the one that took its place comes
        // forward; closing the last one leaves nothing open.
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
        if let Some(index) = self.sessions.iter().position(|s| s.id() == id) {
            self.remove_tab_at(index);
        }
        self.unload_subagents_of(id);
        if unsaved {
            return;
        }
        match storage::delete_tree(id) {
            Ok(()) => {
                self.chats.retain(|c| c.id != id);
                self.storage_error = None;
            }
            Err(error) => self.storage_error = Some(error),
        }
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
        let is_subagent = session.chat.parent.is_some();
        let summary = ChatSummary {
            id: session.chat.id.clone(),
            name: session.chat.name.clone(),
            created_ms: session.chat.created_ms,
            parent: session.chat.parent.clone(),
        };
        match result {
            Ok(()) => {
                self.with_session(id, |session| session.saved = true);
                self.storage_error = None;
                // A subagent is saved like any chat but has no sidebar row
                // and never decides what reopens next time.
                if is_subagent {
                    return;
                }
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