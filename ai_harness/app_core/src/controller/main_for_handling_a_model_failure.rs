//! The one entry point every model-output failure goes through: always
//! append it to the failure log, and re-stream the reply instead of
//! correcting it when the reply came back fast and this turn has not been
//! regenerated yet.

use std::time::Duration;

use super::controller_state::Controller;
use crate::failure_log::{self, FailureKind, FailureRecord};

pub(crate) const AUTO_REGEN_UNDER: Duration = Duration::from_secs(10);

/// Fast enough, and this turn hasn't been auto-regenerated yet. An unknown
/// elapsed time counts as not fast.
pub(crate) fn may_auto_regenerate(
    elapsed: Option<Duration>,
    regenerated_turn: Option<usize>,
    turn_index: usize,
) -> bool {
    elapsed.is_some_and(|d| d < AUTO_REGEN_UNDER) && regenerated_turn != Some(turn_index)
}

impl Controller {
    /// Every model-output failure goes through here: always logged, and
    /// re-asked instead of corrected when allowed. True means a regenerate
    /// started and the caller returns without sending a correction or
    /// bumping its cap counter.
    pub(crate) fn on_model_failure(
        &mut self,
        chat_id: &str,
        kind: FailureKind,
        raw_reply: &str,
        error_message: &str,
        allow_regen: bool,
    ) -> bool {
        let Some((turn_index, elapsed, done_turn)) = self.session(chat_id).map(|s| {
            (
                s.chat.turns.len().saturating_sub(1),
                s.last_reply_elapsed,
                s.auto_regen_turn,
            )
        }) else {
            return false;
        };
        let regenerated = allow_regen
            && may_auto_regenerate(elapsed, done_turn, turn_index)
            && self.auto_regenerate_last_reply(chat_id);
        if regenerated {
            self.with_session(chat_id, |s| s.auto_regen_turn = Some(turn_index));
        }
        failure_log::append(&FailureRecord::new(
            chat_id,
            turn_index,
            kind,
            raw_reply,
            error_message,
            elapsed,
            regenerated,
        ));
        regenerated
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FAST: Option<Duration> = Some(Duration::from_secs(5));

    #[test]
    fn decision_matrix() {
        assert!(may_auto_regenerate(FAST, None, 3));
        assert!(!may_auto_regenerate(FAST, Some(3), 3));
        assert!(may_auto_regenerate(FAST, Some(3), 4));
        assert!(!may_auto_regenerate(Some(AUTO_REGEN_UNDER), None, 3));
        assert!(!may_auto_regenerate(Some(Duration::from_secs(45)), None, 3));
        assert!(!may_auto_regenerate(None, None, 3));
    }
}
