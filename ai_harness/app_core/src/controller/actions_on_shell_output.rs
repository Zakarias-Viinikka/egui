//! Dismissing or sending the finished shell output.

use super::core::Controller;

impl Controller {
    pub fn dismiss_shell_output(&mut self) {
        self.shell_output = None;
        self.approval_note.clear();
    }

    /// Sends the finished output back to the model. `extra` is whatever is
    /// typed in the chatbox right now; it lands after the output so the user
    /// doesn't have to choose between reporting and commenting.
    pub fn send_shell_output(&mut self, extra: String) {
        if let Some(mut text) = self.shell_output.take() {
            let note = std::mem::take(&mut self.approval_note);
            let mut tail = String::new();
            for part in [note.trim(), extra.trim()] {
                if part.is_empty() {
                    continue;
                }
                if !tail.is_empty() {
                    tail.push_str("\n\n");
                }
                tail.push_str(part);
            }
            if !tail.is_empty() {
                text.push_str("\n\n");
                text.push_str(&tail);
            }
            self.send(text);
        }
    }
}