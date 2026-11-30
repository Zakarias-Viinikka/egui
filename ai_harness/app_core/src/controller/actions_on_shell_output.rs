//! Dismissing or sending the finished shell output.

use super::core::Controller;

impl Controller {
    pub fn dismiss_shell_output(&mut self) {
        self.shell_output = None;
    }

    /// Sends the finished output back to the model. `extra` is whatever is
    /// typed in the chatbox right now; it lands after the output so the user
    /// doesn't have to choose between reporting and commenting. A held note
    /// is appended by `send_internal`, last of all, since it is whatever the
    /// user meant to say after this.
    pub fn send_shell_output(&mut self, extra: String) {
        if let Some(mut text) = self.shell_output.take() {
            let extra = extra.trim();
            if !extra.is_empty() {
                text.push_str("\n\n");
                text.push_str(extra);
            }
            self.send(text);
        }
    }
}