//! Reading and choosing the backend a chat talks to.

use super::core::Controller;
use crate::chat::Provider;

impl Controller {
    /// The provider of the tab in front. DeepSeek when there is no tab.
    pub fn provider(&self) -> Provider {
        self.active_session()
            .map(|session| session.chat.provider)
            .unwrap_or_default()
    }

    /// Whether the tab in front can still change provider. A chat that has
    /// sent its first message has thrown its history at one backend, and the
    /// other one can't be handed that history without changing the
    /// conversation, so the choice is made once.
    pub fn provider_is_choosable(&self) -> bool {
        self.active_session()
            .is_some_and(|session| session.chat.turns.is_empty() && !session.is_busy())
    }

    /// Switches the tab in front to the other provider. Does nothing once
    /// the chat has a turn or work in flight.
    pub fn set_provider(&mut self, provider: Provider) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        let changed = self
            .with_session(&chat_id, |session| {
                if !session.chat.turns.is_empty() || session.is_busy() {
                    return false;
                }
                if session.chat.provider == provider {
                    return false;
                }
                session.chat.provider = provider;
                true
            })
            .unwrap_or(false);
        if changed {
            // Saved so the choice survives a restart, the same as every
            // other field the user sets on a chat.
            self.save_session(&chat_id);
        }
    }
}
