//! The context handover button: asks the model for a handover prompt, then
//! opens a new chat named after the old one and sends the handover there as
//! its first message.

use super::controller_state::Controller;
use super::session::Session;
use crate::chat::Chat;

const HANDOVER_LABEL: &str = "context handover request";
/// The label on the new chat's first turn, the handover itself.
pub(crate) const HANDOVER_SENT_LABEL: &str = "context handover";

const HANDOVER_ASK: &str = "Write a handover for a fresh chat, to be pasted into it there: what work is left, what is hard to learn by itself, and which files the fresh chat should read first. Answer with plain text only, no block, and keep it short.";

impl Controller {
    /// Sends the handover ask on the tab in front. Refused while the chat is
    /// busy or has no turns, the same as Regenerate.
    pub fn request_context_handover(&mut self) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        if self.chat_busy(&chat_id) {
            return;
        }
        let has_turns = self
            .session(&chat_id)
            .is_some_and(|s| !s.chat.turns.is_empty());
        if !has_turns {
            return;
        }
        self.with_session(&chat_id, |session| {
            session.handover_pending = true;
        });
        self.reset_chain_counters(&chat_id);
        self.send_internal(
            &chat_id,
            HANDOVER_ASK.to_string(),
            Some(HANDOVER_LABEL.to_string()),
            Vec::new(),
        );
    }

    /// Opens a new chat named after the one the handover came from and sends
    /// the handover as its first message. The old chat's subagents move
    /// under the new chat, so the fresh chat keeps them. Called from the
    /// Done handler when a plain-text reply answers the handover ask.
    pub(crate) fn start_handover_chat(&mut self, parent_id: &str, handover: String) {
        let parent_name = self
            .session(parent_id)
            .map(|s| s.chat.name.clone())
            .unwrap_or_default();
        let mut chat = Chat::new();
        chat.name = format!("{parent_name} - new");
        let id = chat.id.clone();
        self.sessions.push(Session::new(chat, false));
        self.adopt_subagents(parent_id, &id);
        self.active = Some(id.clone());
        self.storage_error = None;
        self.save_open_tabs();
        self.reset_chain_counters(&id);
        self.send_internal(
            &id,
            handover,
            Some(HANDOVER_SENT_LABEL.to_string()),
            Vec::new(),
        );
    }
}