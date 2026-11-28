//! Checks whether the running shell has finished. When it has, either stops
//! or, if it was auto-approved, sends the output back.

use std::sync::atomic::Ordering;
use super::super::core::Controller;

impl Controller {
    pub(crate) fn handle_finished_shell_run_if_any(&mut self) {
        if let Some(run) = self.shell_run.take() {
            let finished = run.done.load(Ordering::SeqCst);
            if let Ok(buf) = run.output.lock() {
                self.shell_output = Some(buf.clone());
            }
            if finished {
                self.shell_running = false;
                if self.shell_auto_send {
                    self.shell_auto_send = false;
                    if let Some(text) = self.shell_output.take() {
                        self.send_internal(
                            text,
                            Some("shell output".to_string()),
                            Vec::new(),
                        );
                    }
                }
            } else {
                self.shell_run = Some(run);
            }
        }
    }
}
