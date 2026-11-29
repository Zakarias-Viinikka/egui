//! Creating, selecting, renaming and deleting chats; the sidebar; saving
//! the current chat to disk.

use super::core::{Controller, SidebarEntry, Status};
use crate::chat::{Chat, ChatSummary};
use crate::settings;
use crate::storage;

impl Controller {
    pub fn sidebar(&self) -> Vec<SidebarEntry> {
        let mut entries: Vec<SidebarEntry> = Vec::new();
        if let Some(current) = &self.current {
            if !self.current_saved {
                entries.push(SidebarEntry {
                    id: current.id.clone(),
                    name: current.name.clone(),
                    is_current: true,
                });
            }
        }
        for chat in &self.chats {
            entries.push(SidebarEntry {
                id: chat.id.clone(),
                name: chat.name.clone(),
                is_current: self.current_saved
                    && self.current.as_ref().is_some_and(|c| c.id == chat.id),
            });
        }
        entries
    }

    pub fn new_chat(&mut self) {
        if self.is_busy() {
            return;
        }
        self.current = Some(Chat::new());
        self.current_saved = false;
        self.status = Status::Idle;
        self.storage_error = None;
        self.last_user_message.clear();
        self.reply.clear();
        self.shell_output = None;
        self.held_zap_report = None;
        self.reset_chain_counters();
        // A new chat has no file yet, so there is nothing to reopen. Clearing
        // the remembered id keeps the next start off whatever was open before.
        if let Err(error) = settings::clear_last_chat() {
            self.storage_error = Some(error);
        }
    }

    pub fn select_chat(&mut self, id: &str) {
        if self.is_busy() {
            return;
        }
        if self.current.as_ref().is_some_and(|c| c.id == id) {
            return;
        }
        match storage::load(id) {
            Ok(chat) => {
                self.current = Some(chat);
                self.current_saved = true;
                self.storage_error = None;
                self.status = Status::Idle;
                self.held_zap_report = None;
                self.reset_chain_counters();
                self.show_latest_turn();
                if let Err(error) = settings::save_last_chat(id) {
                    self.storage_error = Some(error);
                }
            }
            Err(error) => self.storage_error = Some(error),
        }
    }

    pub fn rename_chat(&mut self, id: &str, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if self.current.as_ref().is_some_and(|c| c.id == id) {
            if let Some(current) = &mut self.current {
                current.name = name.to_string();
            }
            if self.current_saved {
                self.save_current();
            }
            return;
        }
        match storage::rename(id, name) {
            Ok(()) => {
                if let Some(summary) = self.chats.iter_mut().find(|c| c.id == id) {
                    summary.name = name.to_string();
                }
                self.storage_error = None;
            }
            Err(error) => self.storage_error = Some(error),
        }
    }

    pub fn delete_chat(&mut self, id: &str) {
        let is_current = self.current.as_ref().is_some_and(|c| c.id == id);
        if is_current && self.is_busy() {
            return;
        }
        if is_current && !self.current_saved {
            self.clear_current();
            return;
        }
        match storage::delete(id) {
            Ok(()) => {
                self.chats.retain(|c| c.id != id);
                self.storage_error = None;
                if is_current {
                    self.clear_current();
                }
            }
            Err(error) => self.storage_error = Some(error),
        }
    }

    pub(crate) fn clear_current(&mut self) {
        self.current = None;
        self.current_saved = false;
        self.status = Status::Idle;
        self.storage_error = None;
        self.last_user_message.clear();
        self.reply.clear();
        self.held_zap_report = None;
        self.reset_chain_counters();
        // The chat is gone, so it must not be remembered for the next start.
        if let Err(error) = settings::clear_last_chat() {
            self.storage_error = Some(error);
        }
    }

    /// Drops every turn after `index`, so `index` becomes the chat's last
    /// turn. Used to re-anchor a conversation at a point before the model
    /// went wrong: the full history is sent on every request, so the
    /// dropped turns are gone from its context as well.
    pub fn reset_chat_to_turn(&mut self, index: usize) {
        if self.is_busy() {
            return;
        }
        let Some(current) = self.current.as_mut() else {
            return;
        };
        if index + 1 >= current.turns.len() {
            return;
        }
        current.turns.truncate(index + 1);
        // The pending block and the held note belonged to what was just
        // dropped, so they go too rather than outliving their turns.
        self.clear_pending();
        self.clear_approval_note();
        self.status = Status::Idle;
        self.show_latest_turn();
        self.save_current();
        self.reset_chain_counters();
    }

    pub(crate) fn show_latest_turn(&mut self) {
        let latest = self.current.as_ref().and_then(|chat| chat.turns.last());
        self.last_user_message = latest.map(|turn| turn.user.clone()).unwrap_or_default();
        self.reply = latest.map(|turn| turn.reply.clone()).unwrap_or_default();
    }

    pub(crate) fn save_current(&mut self) {
        let Some(current) = &self.current else {
            return;
        };
        match storage::save(current) {
            Ok(()) => {
                self.current_saved = true;
                self.storage_error = None;
                // A chat that just reached disk is the one to reopen next time.
                // This also covers a new chat's first save.
                if let Err(error) = settings::save_last_chat(&current.id) {
                    self.storage_error = Some(error);
                }
                let summary = ChatSummary {
                    id: current.id.clone(),
                    name: current.name.clone(),
                    created_ms: current.created_ms,
                };
                match self.chats.iter_mut().find(|c| c.id == summary.id) {
                    Some(existing) => *existing = summary,
                    None => self.chats.insert(0, summary),
                }
            }
            Err(error) => self.storage_error = Some(error),
        }
    }
}
