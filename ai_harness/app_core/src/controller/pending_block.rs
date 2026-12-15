//! The block in front of the user: putting one up, taking it down, and the
//! held zap report that waits for a reason first.

use crate::reply::Reply;

use super::controller_state::Controller;

impl Controller {
    /// Puts a block in front of the user, with the note it came with, and
    /// saves right away: from the moment it arrives the decision is on disk
    /// and survives a restart.
    pub(crate) fn put_pending(
        &mut self,
        chat_id: &str,
        block: Reply,
        header: Option<String>,
        footer: Option<String>,
    ) {
        let what = match &block {
            Reply::Zap(_) => "a zap block needs your approval",
            Reply::Shell(_) => "a shell command needs your approval",
            Reply::ProposePreApprove(_) => "a pre-approval needs your approval",
            Reply::WebSearch(_) => "a web search needs your approval",
            _ => "waiting for your approval",
        };
        let placed = self.with_session(chat_id, |session| {
            session.chat.pending = Some(block);
            session.chat.pending_header = header;
            session.chat.pending_footer = footer;
        });
        if placed.is_none() {
            return;
        }
        self.save_session(chat_id);
        // A subagent has no tab to pop up for; its parent's card shows it.
        if !self.is_subagent_chat(chat_id) {
            self.notify_if_not_visible(chat_id, what);
        }
    }

    /// Drops the pending block and the notes around it. Saved, so a block
    /// that was answered or replaced doesn't come back on the next load.
    pub(crate) fn clear_pending(&mut self, chat_id: &str) {
        let changed = self
            .with_session(chat_id, |session| {
                let chat = &mut session.chat;
                if chat.pending.is_none()
                    && chat.pending_header.is_none()
                    && chat.pending_footer.is_none()
                {
                    return false;
                }
                chat.pending = None;
                chat.pending_header = None;
                chat.pending_footer = None;
                true
            })
            .unwrap_or(false);
        if changed {
            self.save_session(chat_id);
        }
    }

    /// Sends the held zap report, with the user's note after it when there is
    /// one. Nothing is sent when no report is held.
    pub fn send_held_zap_report(&mut self, note: String) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        let Some((label, text)) = self
            .with_session(&chat_id, |session| session.held_zap_report.take())
            .flatten()
        else {
            return;
        };
        let note = note.trim();
        let text = if note.is_empty() {
            text
        } else {
            format!("{text}\n\n{note}")
        };
        crate::log::note(
            "send_held_zap_report",
            &format!("label={label} len={}", text.len()),
        );
        self.send_internal(&chat_id, text, Some(label), Vec::new());
    }
}
