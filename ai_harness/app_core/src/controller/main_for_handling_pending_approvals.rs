//! Approve or deny the pending action: zap chain, shell block, or
//! propose-pre-approval block.
//!
//! The pending block lives on the chat, so approving or denying one here
//! also decides what is on disk: `clear_pending` takes it off the chat and
//! saves, `put_pending` puts one back and saves. A block restored from disk
//! goes through exactly this path, which is why a restored zap chain is sent
//! to zapgui fresh.

use super::controller_state::Controller;
use crate::reply::Reply;

impl Controller {
    /// Approves the pending action. `note` is whatever the user had typed in
    /// the chatbox: it rides along with the result this approval sets off
    /// instead of becoming a message of its own.
    pub fn approve_pending(&mut self, note: String) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        // Pulled out as an owned string so `self` is free again for the
        // calls below. Only a propose block can be "already approved".
        let proposed = match self.pending() {
            Some(Reply::ProposePreApprove(command)) => command.trim().to_string(),
            _ => String::new(),
        };
        if !proposed.is_empty()
            && self
                .active_session()
                .is_some_and(|s| s.chat.pre_approved.iter().any(|c| proposed == c.as_str()))
        {
            self.clear_pending(&chat_id);
            self.hold_approval_note(&chat_id, note);
            self.send_internal(
                &chat_id,
                "already approved".to_string(),
                Some("already approved".to_string()),
                Vec::new(),
            );
            return;
        }
        let Some(pending) = self.pending().cloned() else {
            return;
        };
        self.clear_pending(&chat_id);
        match pending {
            Reply::Zap(block) => {
                self.hold_approval_note(&chat_id, note);
                self.start_zap(&chat_id, block);
            }
            Reply::Shell(block) => {
                if self.shell_running() {
                    return;
                }
                self.hold_approval_note(&chat_id, note);
                let repaint = self.repaint.clone();
                match crate::shell::spawn_block(&block, repaint) {
                    Ok(run) => {
                        self.with_session(&chat_id, |session| {
                            session.shell_running = true;
                            session.shell_output = Some(String::new());
                            session.shell_auto_send = false;
                            session.shell_run = Some(run);
                        });
                    }
                    Err(e) => {
                        self.bump_error(crate::error_stats::SHELL_ERROR);
                        self.with_session(&chat_id, |session| {
                            session.shell_output = Some(format!("shell error: {e}"));
                        });
                    }
                }
            }
            Reply::WebSearch(prompt) => {
                self.hold_approval_note(&chat_id, note);
                self.start_web_search(&chat_id, prompt);
            }
            Reply::ProposePreApprove(command) => {
                let command = command.trim().to_string();
                if command.is_empty() {
                    self.send("pre-approval denied".to_string());
                    return;
                }
                self.with_session(&chat_id, |session| {
                    if !session.chat.pre_approved.contains(&command) {
                        session.chat.pre_approved.push(command);
                    }
                });
                self.save_session(&chat_id);
                self.hold_approval_note(&chat_id, note);
                self.send("pre-approved".to_string());
            }
            _ => {}
        }
    }

    /// Approves and turns on auto-send for a shell: the output goes to the
    /// model as soon as the process finishes. Same as `approve_pending` for
    /// any other kind of block, none of which produce output to send.
    pub fn approve_pending_with_auto_send(&mut self, note: String) {
        self.approve_pending(note);
        if !self.shell_running() {
            return;
        }
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        self.with_session(&chat_id, |session| session.shell_auto_send = true);
    }

    pub fn deny_pending_with_reason(&mut self, reason: &str) {
        let Some(pending) = self.pending().cloned() else {
            return;
        };
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        self.clear_pending(&chat_id);
        let reason = reason.trim();
        let text = match pending {
            Reply::ProposePreApprove(_) => {
                if reason.is_empty() {
                    "pre-approval denied".to_string()
                } else {
                    format!("pre-approval denied. reason: {reason}")
                }
            }
            _ => {
                if reason.is_empty() {
                    "denied, not run".to_string()
                } else {
                    format!("denied, not run. reason: {reason}")
                }
            }
        };
        self.send(text);
    }
}