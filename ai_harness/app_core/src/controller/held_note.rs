//! The text and chips held to ride along with the next result, instead of
//! becoming a message of their own.

use super::controller_state::Controller;

impl Controller {
    /// Holds text so it rides along with the next result: what was typed
    /// while the app was busy, or what was typed in the chatbox when a block
    /// was approved. Added to whatever is already held, because Enter twice
    /// without a result in between must not throw the first text away. Saved,
    /// since a note held across a restart is still a note the user meant to
    /// send.
    pub fn hold_approval_note(&mut self, chat_id: &str, text: String) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let held = self.with_session(chat_id, |session| {
            if session.chat.approval_note.trim().is_empty() {
                session.chat.approval_note = text.to_string();
            } else {
                session.chat.approval_note.push_str("\n\n");
                session.chat.approval_note.push_str(text);
            }
        });
        if held.is_none() {
            return;
        }
        self.save_session(chat_id);
    }

    /// Holds big pastes so they ride along with the next result too. A paste
    /// made while the app was busy belongs with the note typed beside it, not
    /// with whatever gets typed after the result arrives. Added to whatever
    /// is already held.
    pub fn hold_approval_chips(&mut self, chat_id: &str, chips: Vec<String>) {
        if chips.is_empty() {
            return;
        }
        let held = self.with_session(chat_id, |session| {
            session.chat.approval_chips.extend(chips);
        });
        if held.is_none() {
            return;
        }
        self.save_session(chat_id);
    }

    /// Chips held to ride along with a result, in the order they were pasted.
    /// Empty when none.
    pub fn approval_chips(&self) -> &[String] {
        self.active_session()
            .map(|s| s.chat.approval_chips.as_slice())
            .unwrap_or(&[])
    }

    /// Drops the held note and its chips. Saved, so they don't come back on
    /// the next load.
    pub(crate) fn clear_approval_note(&mut self, chat_id: &str) {
        let changed = self
            .with_session(chat_id, |session| {
                if session.chat.approval_note.is_empty()
                    && session.chat.approval_chips.is_empty()
                {
                    return false;
                }
                session.chat.approval_note.clear();
                session.chat.approval_chips.clear();
                true
            })
            .unwrap_or(false);
        if changed {
            self.save_session(chat_id);
        }
    }

    /// Text the user typed that is being held to ride along with the next
    /// result. None when nothing is held.
    pub fn approval_note(&self) -> Option<&str> {
        let t = self
            .active_session()
            .map(|s| s.chat.approval_note.trim())
            .unwrap_or("");
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    }

    /// Hands the held text and chips back, so the UI can put them in the
    /// composer again instead of losing them.
    pub fn take_approval_note(&mut self) -> (String, Vec<String>) {
        let Some(chat_id) = self.active.clone() else {
            return (String::new(), Vec::new());
        };
        let taken = self
            .with_session(&chat_id, |session| {
                let text = std::mem::take(&mut session.chat.approval_note);
                let chips = std::mem::take(&mut session.chat.approval_chips);
                (text, chips)
            })
            .unwrap_or_default();
        self.save_session(&chat_id);
        taken
    }

    /// Puts the user's approval note after `text`, the same way chips go
    /// ahead of the message. Consumed, so it can't leak into a later send.
    pub(crate) fn append_approval_note(
        &mut self,
        chat_id: &str,
        text: String,
    ) -> (String, Vec<String>) {
        let (note, chips) = self
            .with_session(chat_id, |session| {
                let note = std::mem::take(&mut session.chat.approval_note);
                let chips = std::mem::take(&mut session.chat.approval_chips);
                (note, chips)
            })
            .unwrap_or_default();
        self.save_session(chat_id);
        if note.trim().is_empty() {
            return (text, chips);
        }
        (format!("{text}\n\n{}", note.trim()), chips)
    }
}
