//! Subagents: chats a model starts and talks to, each one a full chat of
//! its own with no tab and no sidebar row. A subagent reaches its parent
//! only through a deliberate reply block, and reaches anyone at all only
//! through a message its parent sends it. Ctrl+S stops a subagent with its
//! parent.

use super::controller_state::Controller;
use super::session::Session;
use super::types::SubagentView;
use crate::chat::Chat;
use crate::reply;

impl Controller {
    /// Starts subagent `subagent_id` under `parent_id` with `text` as its
    /// first message, or sends it `text` when it already exists.
    pub(crate) fn start_subagent(&mut self, parent_id: &str, subagent_id: &str, text: String) {
        let child_id = match self.find_subagent(parent_id, subagent_id) {
            Some(id) => id,
            None => {
                let mut chat = Chat::new();
                chat.parent = Some(parent_id.to_string());
                chat.subagent_id = Some(subagent_id.to_string());
                chat.name = format!("subagent {subagent_id}");
                let id = chat.id.clone();
                self.subagents.push(Session::new(chat, false));
                id
            }
        };
        self.send_to_subagent(&child_id, text);
    }

    /// Sends subagent `subagent_id` a message, or tells the parent there is
    /// no such subagent to talk to.
    pub(crate) fn talk_to_subagent(&mut self, parent_id: &str, subagent_id: &str, text: String) {
        match self.find_subagent(parent_id, subagent_id) {
            Some(id) => self.send_to_subagent(&id, text),
            None => {
                self.bump_error(crate::error_stats::MISSING_SUBAGENT);
                self.send_internal(
                    parent_id,
                    format!(
                        "no subagent {subagent_id}. start one with a subagent start block first."
                    ),
                    Some("subagent missing".to_string()),
                    Vec::new(),
                );
            }
        }
    }

    /// The open chat id of a parent's subagent with this number, if any.
    pub(crate) fn find_subagent(&self, parent_id: &str, subagent_id: &str) -> Option<String> {
        self.subagents
            .iter()
            .find(|s| {
                s.chat.parent.as_deref() == Some(parent_id)
                    && s.chat.subagent_id.as_deref() == Some(subagent_id)
            })
            .map(|s| s.chat.id.clone())
    }

    fn send_to_subagent(&mut self, child_id: &str, text: String) {
        if self.session(child_id).is_none() {
            crate::log::note(
                "send_to_subagent",
                &format!("dropped: no session {child_id}"),
            );
            return;
        }
        if self.session(child_id).is_some_and(|s| s.is_busy()) {
            crate::log::note(
                "send_to_subagent",
                &format!("dropped: subagent session {child_id} is busy"),
            );
            return;
        }
        self.send_internal(child_id, text, None, Vec::new());
    }

    /// Pulls the deliberate replies out of a finished reply and sends them
    /// to the parent chat, or parks them in the inbox when the parent is
    /// still streaming. A deliberate reply reaches the parent as an app
    /// user message labelled with the subagent's number.
    pub(crate) fn deliver_deliberate_replies(&mut self, chat_id: &str) {
        let (parent, subagent_id, reply_text) = match self.session(chat_id) {
            Some(s) => (
                s.chat.parent.clone(),
                s.chat.subagent_id.clone().unwrap_or_default(),
                s.reply.clone(),
            ),
            None => return,
        };
        let Some(parent) = parent else {
            return;
        };
        let texts = reply::deliberate_replies(&reply_text);
        if texts.is_empty() {
            return;
        }
        let text = texts.join("\n\n");
        let label = format!("subagent {subagent_id}");
        let parent_free = self.session(&parent).is_some_and(|s| !s.streaming);
        if parent_free {
            self.send_internal(&parent, text, Some(label), Vec::new());
        } else {
            self.subagent_inbox.push((parent, subagent_id, text));
        }
    }

    /// Sends the deliberate replies that waited for a busy parent, in the
    /// order they arrived, as soon as the parent's stream is over.
    pub(crate) fn flush_subagent_inbox(&mut self) {
        let mut i = 0;
        while i < self.subagent_inbox.len() {
            let (parent, _, _) = self.subagent_inbox[i].clone();
            let free = self.session(&parent).is_some_and(|s| !s.streaming);
            if !free {
                i += 1;
                continue;
            }
            let (_, subagent_id, text) = self.subagent_inbox.remove(i);
            self.send_internal(
                &parent,
                text,
                Some(format!("subagent {subagent_id}")),
                Vec::new(),
            );
        }
    }

    /// Loads the saved subagents of a chat when its tab opens. Subagents
    /// are always in memory while their parent's tab is open, so a parent
    /// sending a message to one never has to go to disk.
    pub(crate) fn load_subagents_of(&mut self, parent_id: &str) {
        for chat in crate::storage::children_of(parent_id) {
            if self.session(&chat.id).is_some() {
                continue;
            }
            self.subagents.push(Session::new(chat, true));
        }
    }

    /// Lets go of the open copies of a chat's subagents, however deep.
    pub(crate) fn unload_subagents_of(&mut self, parent_id: &str) {
        let kids: Vec<String> = self
            .subagents
            .iter()
            .filter(|s| s.chat.parent.as_deref() == Some(parent_id))
            .map(|s| s.chat.id.clone())
            .collect();
        for id in &kids {
            self.unload_subagents_of(id);
        }
        self.subagents.retain(|s| !kids.contains(&s.chat.id));
    }

    /// Stops every subagent under a chat, however deep.
    pub(crate) fn stop_subagents_of(&mut self, parent_id: &str) {
        let kids: Vec<String> = self
            .subagents
            .iter()
            .filter(|s| s.chat.parent.as_deref() == Some(parent_id))
            .map(|s| s.chat.id.clone())
            .collect();
        for id in kids {
            self.stop_chat(&id);
            self.stop_subagents_of(&id);
        }
    }

    /// True while a chat or any subagent under it is working. Deleting a
    /// chat with a working subagent is refused the same as deleting a
    /// working chat.
    pub(crate) fn chat_tree_busy(&self, id: &str) -> bool {
        if self.chat_busy(id) {
            return true;
        }
        self.subagents
            .iter()
            .filter(|s| s.chat.parent.as_deref() == Some(id))
            .any(|s| s.is_busy() || self.chat_tree_busy(&s.chat.id))
    }

    /// The subagents of the chat in front, for the cards under its reply.
    /// Each reply is drawn without its memory and deliberate sections; the
    /// deliberate sections are listed on their own.
    pub fn subagents_of_active(&self) -> Vec<SubagentView> {
        let Some(parent) = self.active.as_deref() else {
            return Vec::new();
        };
        self.subagents
            .iter()
            .filter(|s| s.chat.parent.as_deref() == Some(parent))
            .map(|s| {
                let last_turn = s.chat.turns.last().map(|t| t.reply.as_str()).unwrap_or("");
                let raw = if !s.reply.is_empty() { s.reply.as_str() } else { last_turn };
                let shown = reply::strip_deliberate(&reply::strip_memory(raw));
                SubagentView {
                    id: s.chat.subagent_id.clone().unwrap_or_default(),
                    busy: s.is_busy(),
                    reply: shown.trim().to_string(),
                    deliberate: reply::deliberate_replies(raw),
                }
            })
            .collect()
    }
}
