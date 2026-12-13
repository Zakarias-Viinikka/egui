//! Reading and removing the current chat's pre-approved commands.

use super::controller_state::Controller;

impl Controller {
    pub fn pre_approved(&self) -> &[String] {
        self.active_session()
            .map(|s| s.chat.pre_approved.as_slice())
            .unwrap_or(&[])
    }

    pub fn remove_pre_approved(&mut self, cmd: &str) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        let removed = self
            .with_session(&chat_id, |session| {
                let before = session.chat.pre_approved.len();
                session.chat.pre_approved.retain(|c| c != cmd);
                before != session.chat.pre_approved.len()
            })
            .unwrap_or(false);
        if removed {
            self.save_session(&chat_id);
        }
    }
}