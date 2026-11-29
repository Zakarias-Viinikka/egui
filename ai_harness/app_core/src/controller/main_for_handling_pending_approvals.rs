//! Approve or deny the pending action: zap chain, shell block, or
//! propose-pre-approval block.

use super::core::Controller;
use crate::reply::Reply;

impl Controller {
    /// Approves the pending action. `note` is whatever the user had typed in
    /// the chatbox: it rides along with the result this approval sets off
    /// instead of becoming a message of its own.
    pub fn approve_pending(&mut self, note: String) {
        if let Some(Reply::ProposePreApprove(command)) = &self.pending {
            let cmd = command.trim();
            if !cmd.is_empty()
                && self
                    .current
                    .as_ref()
                    .is_some_and(|c| c.pre_approved.iter().any(|c| c.as_str() == cmd))
            {
                self.pending = None;
                self.approval_note = note;
                let text = self.append_approval_note("already approved".to_string());
                self.send_internal(text, Some("already approved".to_string()), Vec::new());
                return;
            }
        }
        let Some(pending) = self.pending.take() else {
            return;
        };
        self.pending_header = None;
        self.pending_footer = None;
        match pending {
            Reply::Zap(block) => {
                self.approval_note = note;
                self.start_zap(block)
            }
            Reply::Shell(block) => {
                if self.shell_running {
                    return;
                }
                self.approval_note = note;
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
                self.approval_note = note;
                let text = self.append_approval_note("pre-approved".to_string());
                self.send(text);
            }
            _ => {}
        }
    }

    pub fn deny_pending_with_reason(&mut self, reason: &str) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        self.pending_header = None;
        self.pending_footer = None;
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