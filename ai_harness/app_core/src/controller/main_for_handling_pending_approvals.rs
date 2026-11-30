//! Approve or deny the pending action: zap chain, shell block, or
//! propose-pre-approval block.
//!
//! The pending block lives on the chat, so approving or denying one here
//! also decides what is on disk: `clear_pending` takes it off the chat and
//! saves, `put_pending` puts one back and saves. A block restored from disk
//! goes through exactly this path, which is why a restored zap chain is sent
//! to zapgui fresh.

use super::core::Controller;
use crate::reply::Reply;

impl Controller {
    /// Approves the pending action. `note` is whatever the user had typed in
    /// the chatbox: it rides along with the result this approval sets off
    /// instead of becoming a message of its own.
    pub fn approve_pending(&mut self, note: String) {
        // Pulled out as an owned string so `self` is free again for the
        // calls below. Only a propose block can be "already approved".
        let proposed = match self.pending() {
            Some(Reply::ProposePreApprove(command)) => command.trim().to_string(),
            _ => String::new(),
        };
        if !proposed.is_empty()
            && self
                .current
                .as_ref()
                .is_some_and(|c| c.pre_approved.iter().any(|c| proposed == c.as_str()))
        {
            self.clear_pending();
            self.set_approval_note(note);
            let text = self.append_approval_note("already approved".to_string());
            self.send_internal(text, Some("already approved".to_string()), Vec::new());
            return;
        }
        let Some(pending) = self.pending().cloned() else {
            return;
        };
        self.clear_pending();
        match pending {
            Reply::Zap(block) => {
                self.set_approval_note(note);
                self.start_zap(block)
            }
            Reply::Shell(block) => {
                if self.shell_running {
                    return;
                }
                self.set_approval_note(note);
                self.shell_output = Some(String::new());
                self.shell_auto_send = false;
                match crate::shell::spawn_block(&block, self.repaint.clone()) {
                    Ok(run) => {
                        self.shell_running = true;
                        self.shell_run = Some(run);
                    }
                    Err(e) => {
                        self.shell_output = Some(format!("shell error: {e}"));
                    }
                }
            }
            Reply::ProposePreApprove(command) => {
                let command = command.trim().to_string();
                if command.is_empty() {
                    self.send("pre-approval denied".to_string());
                    return;
                }
                if let Some(current) = &mut self.current {
                    if !current.pre_approved.contains(&command) {
                        current.pre_approved.push(command);
                    }
                }
                self.save_current();
                self.set_approval_note(note);
                let text = self.append_approval_note("pre-approved".to_string());
                self.send(text);
            }
            _ => {}
        }
    }

    /// Approves and turns on auto-send for a shell: the output goes to the
    /// model as soon as the process finishes. Same as `approve_pending` for
    /// any other kind of block, none of which produce output to send.
    pub fn approve_pending_with_auto_send(&mut self, note: String) {
        self.approve_pending(note);
        if self.shell_running {
            self.shell_auto_send = true;
        }
    }

    pub fn deny_pending_with_reason(&mut self, reason: &str) {
        let Some(pending) = self.pending().cloned() else {
            return;
        };
        self.clear_pending();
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