//! Reading and removing the current chat's pre-approved commands.

use super::core::Controller;

impl Controller {
    pub fn pre_approved(&self) -> &[String] {
        self.current
            .as_ref()
            .map(|c| c.pre_approved.as_slice())
            .unwrap_or(&[])
    }

    pub fn remove_pre_approved(&mut self, cmd: &str) {
        let removed = match &mut self.current {
            Some(current) => {
                let before = current.pre_approved.len();
                current.pre_approved.retain(|c| c != cmd);
                before != current.pre_approved.len()
            }
            None => false,
        };
        if removed {
            self.save_current();
        }
    }
}
