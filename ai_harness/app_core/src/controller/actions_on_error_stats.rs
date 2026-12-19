//! The counters of the model's slips: bumping one and reading them for the
//! stats window in settings.

use super::controller_state::Controller;

impl Controller {
    /// Counts one slip of the given kind and saves the counters.
    pub(crate) fn bump_error(&mut self, kind: &str) {
        self.error_stats.bump(kind);
    }

    /// The user spotted a slip the app did not catch: counts it by hand.
    pub fn record_mistake(&mut self) {
        self.error_stats.bump(crate::error_stats::RECORDED_BY_HAND);
    }

    /// Every counter, highest first, for the stats window.
    pub fn error_stats(&self) -> Vec<(String, u32)> {
        self.error_stats.listed()
    }

    pub fn error_stats_location(&self) -> String {
        crate::error_stats::stats_path()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(unknown)".to_string())
    }
}
