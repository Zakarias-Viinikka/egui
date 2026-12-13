//! Dismissing or sending the finished shell output.

use super::controller_state::Controller;

impl Controller {
    pub fn dismiss_shell_output(&mut self) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        self.with_session(&chat_id, |session| session.shell_output = None);
    }

    /// Sends the finished output back to the model. `extra` is whatever is
    /// typed in the chatbox right now; it lands after the output so the user
    /// doesn't have to choose between reporting and commenting. A held note
    /// is appended by `send_internal`, last of all, since it is whatever the
    /// user meant to say after this.
    pub fn send_shell_output(&mut self, extra: String) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        let Some(mut text) = self
            .with_session(&chat_id, |session| session.shell_output.take())
            .flatten()
        else {
            return;
        };
        let extra = extra.trim();
        if !extra.is_empty() {
            text.push_str("\n\n");
            text.push_str(extra);
        }
        self.reset_chain_counters(&chat_id);
        self.send_internal(&chat_id, text, None, Vec::new());
    }
}