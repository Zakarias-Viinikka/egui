//! Subagents: chats a model starts and talks to, each one a full chat of
//! its own with no tab and no sidebar row. A subagent reaches its parent
//! only through a deliberate reply block, and reaches anyone at all only
//! through a message its parent sends it. Ctrl+S stops a subagent with its
//! parent.

use super::controller_state::Controller;
use super::session::Session;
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
        // The block was the parent's whole reply, so without a message back
        // the parent's turn ends on it and the user has to prompt it again.
        // This app message starts the next turn straight away, so the parent
        // carries on with whatever else it had in flight.
        self.send_internal(
            parent_id,
            format!(
                "subagent {subagent_id} received your message and is working on it. Carry on with what you were doing; its deliberate reply will reach you as a message."
            ),
            Some(format!("subagent {subagent_id} started")),
            Vec::new(),
        );
    }

    /// Sends subagent `subagent_id` a message, or tells the parent there is
    /// no such subagent to talk to.
    pub(crate) fn talk_to_subagent(&mut self, parent_id: &str, subagent_id: &str, text: String) {
        match self.find_subagent(parent_id, subagent_id) {
            Some(id) => {
                self.mark_awaiting(parent_id, &id);
                self.send_to_subagent(&id, text);
                // Same as a start block: the parent's turn would otherwise
                // end on this block, so it is told the message went out and
                // gets another turn to carry on in.
                self.send_internal(
                    parent_id,
                    format!(
                        "subagent {subagent_id} received your message and is working on it. Carry on with what you were doing; its deliberate reply will reach you as a message."
                    ),
                    Some(format!("subagent {subagent_id} sent")),
                    Vec::new(),
                );
            }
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
        self.sessions
            .iter()
            .chain(self.subagents.iter())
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
            // The subagent is mid-turn. Hold the message until its turn
            // ends instead of dropping it, the same way a deliberate reply
            // waits for a busy parent.
            crate::log::note(
                "send_to_subagent",
                &format!("queued: subagent session {child_id} is busy"),
            );
            self.subagent_queue.push((child_id.to_string(), text));
            return;
        }
        self.send_internal(child_id, text, None, Vec::new());
    }

    /// Sends the messages that waited for a busy subagent, in the order
    /// they arrived, as soon as its stream is over.
    pub(crate) fn flush_subagent_queue(&mut self) {
        let mut i = 0;
        while i < self.subagent_queue.len() {
            let (child_id, _) = self.subagent_queue[i].clone();
            let free = self.session(&child_id).is_some_and(|s| !s.streaming);
            if !free {
                i += 1;
                continue;
            }
            let (child_id, text) = self.subagent_queue.remove(i);
            self.send_internal(&child_id, text, None, Vec::new());
        }
    }

    /// Records that `parent` is waiting on a deliberate reply from `child`.
    fn mark_awaiting(&mut self, parent: &str, child: &str) {
        self.subagent_awaiting
            .retain(|(p, c, _)| !(p == parent && c == child));
        self.subagent_awaiting
            .push((parent.to_string(), child.to_string(), false));
    }

    /// A subagent's turn ended with a plain text reply. If its parent is
    /// still waiting on it and no deliberate reply went back, the subagent
    /// is told once that the orchestrator is still waiting; if it ends
    /// without a deliberate reply again, the parent is told the subagent is
    /// idle, so neither side is left hanging.
    pub(crate) fn after_subagent_turn_end(&mut self, child_id: &str) {
        let Some(pos) = self
            .subagent_awaiting
            .iter()
            .position(|(_, c, _)| c == child_id)
        else {
            return;
        };
        let (parent, _, nudged) = self.subagent_awaiting[pos].clone();
        let subagent_id = self
            .session(child_id)
            .and_then(|s| s.chat.subagent_id.clone())
            .unwrap_or_default();
        if !nudged {
            self.subagent_awaiting[pos].2 = true;
            self.send_internal(
                child_id,
                "the orchestrator (the chat that started you) is still waiting for your reply. When you have something for it, answer inside a deliberate reply block: the tag alone on a line, the text, the tag again.".to_string(),
                Some("orchestrator waiting".to_string()),
                Vec::new(),
            );
        } else {
            self.subagent_awaiting.remove(pos);
            // Nudge the parent automatically with what the subagent replied
            // in place of a deliberate reply, so the parent decides what to
            // do next instead of the subagent waiting on the user.
            let child_reply = self
                .session(child_id)
                .map(|s| s.reply.clone())
                .unwrap_or_default();
            let text = if child_reply.trim().is_empty() {
                format!("subagent {subagent_id} gave an empty response and no deliberate reply to you.")
            } else {
                format!("subagent {subagent_id} replied with no deliberate reply to you. Its response:\n\n{child_reply}")
            };
            if self.session(&parent).is_some_and(|s| !s.streaming) {
                self.send_internal(
                    &parent,
                    text,
                    Some(format!("subagent {subagent_id} idle")),
                    Vec::new(),
                );
            } else {
                self.subagent_inbox.push((parent, subagent_id, text));
            }
        }
    }

    /// A subagent stopped at a cap with a red status that says it is waiting
    /// on the user. Its parent handles it instead: the parent is sent the
    /// reason as an app message and decides what to do next, so the
    /// subagent never sits waiting on the user.
    pub(crate) fn handle_subagent_stuck(&mut self, chat_id: &str, reason: &str) {
        let Some((parent, subagent_id)) = self.session(chat_id).and_then(|s| {
            s.chat
                .parent
                .clone()
                .map(|p| (p, s.chat.subagent_id.clone().unwrap_or_default()))
        }) else {
            return;
        };
        self.subagent_awaiting.retain(|(_, child, _)| child != chat_id);
        let text = format!(
            "subagent {subagent_id} stopped and needs your decision, not the user's: {reason} Send it another message with a subagent talk block to tell it what to do, or carry on without it."
        );
        if self.session(&parent).is_some_and(|s| !s.streaming) {
            self.send_internal(
                &parent,
                text,
                Some(format!("subagent {subagent_id} stuck")),
                Vec::new(),
            );
        } else {
            self.subagent_inbox.push((parent, subagent_id, text));
        }
    }

    /// "waiting for subagent N" while the chat in front is waiting on one.
    pub fn awaiting_subagent_label(&self) -> Option<String> {
        let parent = self.active.as_deref()?;
        let id = self
            .subagent_awaiting
            .iter()
            .find(|(p, _, _)| p == parent)?
            .1
            .clone();
        let num = self
            .session(&id)
            .and_then(|s| s.chat.subagent_id.clone())?;
        Some(format!("waiting for subagent {num}"))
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
        self.subagent_awaiting.retain(|(_, child, _)| child != chat_id);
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
            .sessions
            .iter()
            .chain(self.subagents.iter())
            .filter(|s| s.chat.parent.as_deref() == Some(parent_id))
            .map(|s| s.chat.id.clone())
            .collect();
        for id in kids {
            self.stop_chat(&id);
            self.stop_subagents_of(&id);
        }
    }

    /// Moves every subagent of `old_parent` under `new_parent`, in memory
    /// and on disk, so a new chat can take over a chat's subagents. Anything
    /// still in flight for the old parent (a deliberate reply waiting in the
    /// inbox, or the parent waiting on a subagent) is re-addressed to the
    /// new one. A message already queued for a subagent names only the
    /// subagent, so it needs nothing.
    pub(crate) fn adopt_subagents(&mut self, old_parent: &str, new_parent: &str) {
        let kids: Vec<String> = self
            .sessions
            .iter()
            .chain(self.subagents.iter())
            .filter(|s| s.chat.parent.as_deref() == Some(old_parent))
            .map(|s| s.chat.id.clone())
            .collect();
        for kid in kids {
            let saved = match self.session_mut(&kid) {
                Some(s) => {
                    s.chat.parent = Some(new_parent.to_string());
                    s.saved
                }
                None => continue,
            };
            if saved {
                self.save_session(&kid);
            } else if let Some(summary) = self.chats.iter_mut().find(|c| c.id == kid) {
                summary.parent = Some(new_parent.to_string());
            }
        }
        // A subagent that is saved but not open is moved on disk only.
        for mut chat in crate::storage::children_of(old_parent) {
            if self.session(&chat.id).is_some() {
                continue;
            }
            chat.parent = Some(new_parent.to_string());
            match crate::storage::save(&chat) {
                Ok(()) => {
                    if let Some(summary) = self.chats.iter_mut().find(|c| c.id == chat.id) {
                        summary.parent = Some(new_parent.to_string());
                    }
                    self.storage_error = None;
                }
                Err(error) => self.storage_error = Some(error),
            }
        }
        for (parent, _, _) in self.subagent_inbox.iter_mut() {
            if parent == old_parent {
                *parent = new_parent.to_string();
            }
        }
        for (parent, _, _) in self.subagent_awaiting.iter_mut() {
            if parent == old_parent {
                *parent = new_parent.to_string();
            }
        }
    }

    /// True while a chat or any subagent under it is working. Deleting a
    /// chat with a working subagent is refused the same as deleting a
    /// working chat.
    pub(crate) fn chat_tree_busy(&self, id: &str) -> bool {
        if self.chat_busy(id) {
            return true;
        }
        self.sessions
            .iter()
            .chain(self.subagents.iter())
            .filter(|s| s.chat.parent.as_deref() == Some(id))
            .any(|s| s.is_busy() || self.chat_tree_busy(&s.chat.id))
    }

    /// `id` plus every chat under it, however deep: from the saved
    /// summaries and the open sessions alike.
    pub(crate) fn descendants_of(&self, id: &str) -> Vec<String> {
        let mut out = vec![id.to_string()];
        let mut i = 0;
        while i < out.len() {
            let cur = out[i].clone();
            for chat in &self.chats {
                if chat.parent.as_deref() == Some(cur.as_str()) && !out.contains(&chat.id) {
                    out.push(chat.id.clone());
                }
            }
            for session in self.sessions.iter().chain(self.subagents.iter()) {
                if session.chat.parent.as_deref() == Some(cur.as_str())
                    && !out.contains(&session.chat.id)
                {
                    out.push(session.chat.id.clone());
                }
            }
            i += 1;
        }
        out
    }

}
