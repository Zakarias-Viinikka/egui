//! Append-only log at `<config>/ai_harness/ai_harness.log`, one timestamped
//! line per event. It exists so a problem that only shows up in the running
//! app can be read back afterwards without rebuilding with prints.

use std::fs::OpenOptions;
use std::io::Write;

use crate::settings;

/// Append one line. `spot` is the method or place, so a read of the log
/// end to end reads like a call trace.
pub fn note(spot: &str, msg: &str) {
    let fallback = |why: String| eprintln!("log: {why}; [{spot}] {msg}");
    let Some(dir) = settings::config_dir() else {
        fallback("no config folder (HOME is not set)".to_string());
        return;
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        fallback(format!("could not create {}: {e}", dir.display()));
        return;
    }
    let path = dir.join("ai_harness.log");
    let mut file = match OpenOptions::new().create(true).append(true).open(&path) {
        Ok(f) => f,
        Err(e) => {
            fallback(format!("could not open {}: {e}", path.display()));
            return;
        }
    };
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    if let Err(e) = writeln!(file, "{ms} [{spot}] {msg}") {
        fallback(format!("could not write {}: {e}", path.display()));
    }
}
