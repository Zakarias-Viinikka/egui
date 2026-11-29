//! Append-only log at `<config>/ai_harness/ai_harness.log`, one timestamped
//! line per event. It exists so a problem that only shows up in the running
//! app can be read back afterwards without rebuilding with prints.
//!
//! Rotation happens once at startup: a log past MAX_BYTES is moved to
//! ai_harness.log.1, replacing any older one. Nothing truncates mid-run, so a
//! write can never race the rotation.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

use crate::settings;

const MAX_BYTES: u64 = 512 * 1024;

/// Where the log lives. None when there is no config folder, which means
/// HOME is unset and there is nowhere to write.
fn log_path() -> Option<PathBuf> {
    settings::config_dir().map(|d| d.join("ai_harness.log"))
}

/// Move an oversized log aside. Called once at startup, before anything can
/// append, so the rename can't race a write. Failure here is not fatal: the
/// log is a diagnostic, and the next `note` still appends to whatever is
/// there.
pub fn rotate_at_startup() {
    let Some(path) = log_path() else {
        return;
    };
    let size = match std::fs::metadata(&path) {
        Ok(m) => m.len(),
        Err(_) => return,
    };
    if size <= MAX_BYTES {
        return;
    }
    let old = path.with_file_name("ai_harness.log.1");
    if let Err(e) = std::fs::rename(&path, &old) {
        eprintln!("log: could not rotate {}: {e}", path.display());
    }
}

/// Append one line. `spot` is the method or place, so a read of the log
/// end to end reads like a call trace.
pub fn note(spot: &str, msg: &str) {
    let fallback = |why: String| eprintln!("log: {why}; [{spot}] {msg}");
    let Some(path) = log_path() else {
        fallback("no config folder (HOME is not set)".to_string());
        return;
    };
    let Some(dir) = path.parent() else {
        fallback(format!("{} has no parent folder", path.display()));
        return;
    };
    if let Err(e) = std::fs::create_dir_all(dir) {
        fallback(format!("could not create {}: {e}", dir.display()));
        return;
    }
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
