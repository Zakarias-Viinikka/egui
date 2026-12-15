//! Checks whether any tab's running shell has finished. When one has, it
//! either stops there or, if it was auto-approved, sends the output back.

use std::sync::atomic::Ordering;

use super::super::controller_state::Controller;

impl Controller {
    pub(crate) fn handle_finished_shell_runs(&mut self) {
        let ids: Vec<String> = self
            .sessions
            .iter()
            .chain(self.subagents.iter())
            .filter(|s| s.shell_run.is_some())
            .map(|s| s.chat.id.clone())
            .collect();
        for chat_id in ids {
            self.handle_finished_shell_run(&chat_id);
        }
    }

    fn handle_finished_shell_run(&mut self, chat_id: &str) {
        let queued_output = self
            .with_session(chat_id, |session| {
                let run = session.shell_run.take()?;
                let finished = run.done.load(Ordering::SeqCst);
                if let Ok(buf) = run.output.lock() {
                    session.shell_output = Some(buf.clone());
                }
                if !finished {
                    session.shell_run = Some(run);
                    return None;
                }
                session.shell_running = false;
                if !session.shell_auto_send {
                    return None;
                }
                session.shell_auto_send = false;
                session.shell_output.take()
            })
            .flatten();
        if let Some(mut text) = queued_output {
            // A silent success still has to tell the model something, so the
            // turn it answers isn't empty.
            if text.trim().is_empty() {
                text = "(no output, exit 0)".to_string();
            }
            self.send_internal(chat_id, text, Some("shell output".to_string()), Vec::new());
        }
    }
}