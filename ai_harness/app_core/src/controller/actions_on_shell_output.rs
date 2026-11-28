//! Dismissing or sending the finished shell output.

use super::core::Controller;

impl Controller {
    pub fn dismiss_shell_output(&mut self) {
        self.shell_output = None;
    }

    pub fn send_shell_output(&mut self) {
        if let Some(text) = self.shell_output.take() {
            self.send(text);
        }
    }
}
