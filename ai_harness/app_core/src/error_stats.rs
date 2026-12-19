//! Counters of the model's slips, one per kind of mistake, kept in the
//! config folder so the numbers survive a restart. Bumped wherever the app
//! catches the model going wrong; listed in the stats window in settings.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

const STATS_FILE: &str = "error_stats.json";

/// The counter names. Adding one is adding a constant and a bump call.
pub const FORMAT_ERROR: &str = "format error";
pub const ZAP_ERROR: &str = "zap error";
pub const UNREADABLE_BLOCK: &str = "unreadable block";
pub const RETRY_GATE_REFUSED: &str = "retry gate refused";
pub const EMPTY_REPLY: &str = "empty reply";
pub const FAILED_OUTPUT: &str = "failed output";
pub const READ_CHAIN_CAP: &str = "read chain cap";
pub const SHELL_ERROR: &str = "shell error";
pub const WEB_SEARCH_FAILED: &str = "web search failed";
pub const MISSING_SUBAGENT: &str = "missing subagent";
/// A mistake the user spotted and counted themselves, from the main pane.
pub const RECORDED_BY_HAND: &str = "recorded by hand";

pub fn stats_path() -> Option<PathBuf> {
    crate::settings::config_dir().map(|dir| dir.join(STATS_FILE))
}

#[derive(Debug, Default, Clone)]
pub struct ErrorStats {
    counts: BTreeMap<String, u32>,
}

impl ErrorStats {
    /// The saved counters. A missing or unreadable file starts from zero.
    pub fn load() -> Self {
        let Some(path) = stats_path() else {
            return Self::default();
        };
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        match serde_json::from_str::<BTreeMap<String, u32>>(&text) {
            Ok(counts) => Self { counts },
            Err(e) => {
                crate::log::note(
                    "error_stats::load",
                    &format!("unreadable {}: {e}", path.display()),
                );
                Self::default()
            }
        }
    }

    /// Counts one slip and saves right away, so a crash loses nothing.
    pub fn bump(&mut self, kind: &str) {
        *self.counts.entry(kind.to_string()).or_insert(0) += 1;
        self.save();
    }

    fn save(&self) {
        let Some(path) = stats_path() else {
            return;
        };
        if let Some(dir) = path.parent() {
            if let Err(e) = fs::create_dir_all(dir) {
                crate::log::note(
                    "error_stats::save",
                    &format!("could not create {}: {e}", dir.display()),
                );
                return;
            }
        }
        match serde_json::to_string_pretty(&self.counts) {
            Ok(json) => {
                if let Err(e) = fs::write(&path, json) {
                    crate::log::note(
                        "error_stats::save",
                        &format!("could not write {}: {e}", path.display()),
                    );
                }
            }
            Err(e) => crate::log::note(
                "error_stats::save",
                &format!("could not encode {}: {e}", path.display()),
            ),
        }
    }

    /// Every counter, highest first, ties by name.
    pub fn listed(&self) -> Vec<(String, u32)> {
        let mut out: Vec<(String, u32)> = self
            .counts
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        out
    }
}
