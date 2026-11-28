//! Approve or deny the pending action: zap chain, shell block, or
//! propose-pre-approval block.

use super::core::Controller;
use crate::reply::Reply;

impl Controller {
    pub fn approve_pending(&mut self) {
        if let Some(Reply::ProposePreApprove(command)) = &self.pending {
            let cmd = command.trim();
            if !cmd.is_empty()
                && self
                    .current
                    .as_ref()
                    .is_some_and(|c| c.pre_approved.iter().any(|c| c.as_str() == cmd))
            {
                self.pending = None;
                self.send_internal(
                    "already approved".to_string(),
                    Some("already approved".to_string()),
                    Vec::new(),
                );
                return;
            }
        }
        let Some(pending) = self.pending.take() else {
            return;
        };
        self.pending_header = None;
        match pending {
            Reply::Zap(block) => self.start_zap(block),
            Reply::Shell(block) => {
                if self.shell_running {
                    return;
                }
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
                self.send("pre-approved".to_string());
            }
            _ => {}
        }
    }

    pub fn deny_pending_with_reason(&mut self, reason: &str) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        self.pending_header = None;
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
