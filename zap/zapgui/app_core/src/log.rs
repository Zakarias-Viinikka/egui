//! Append-only log, written to the zap config folder. A failure inside a
//! socket handler otherwise leaves nothing behind: the caller sees a
//! hanging stream and there is no way to tell which step stalled.
//!
//! Rotates once at startup: if zapgui.log is past MAX_BYTES it is moved to
//! zapgui.log.1 (replacing any older one). Nothing truncates mid-run.

use std::io::Write;
use std::path::PathBuf;

const MAX_BYTES: u64 = 512 * 1024;

fn path() -> PathBuf {
    zap_wire::config::config_dir().join("zapgui.log")
}

/// Move an oversized log aside. Called once at startup, before any handler
/// can write. A failure here is not fatal: the log is a diagnostic, and
/// eprintln is the fallback.
pub fn rotate_at_startup() {
    let p = path();
    let size = match std::fs::metadata(&p) {
        Ok(m) => m.len(),
        Err(_) => return,
    };
    if size <= MAX_BYTES {
        return;
    }
    let old = p.with_file_name("zapgui.log.1");
    if let Err(e) = std::fs::rename(&p, &old) {
        eprintln!("log: rotate {} failed: {e}", p.display());
    }
}

/// Write one timestamped line. Never panics; a failure to write goes to
/// stderr so it is still visible when zapgui was started from a terminal.
pub fn note(spot: &str, msg: &str) {
    let p = path();
    let fallback = |why: String| eprintln!("log: {why}; [{spot}] {msg}");
    if let Some(dir) = p.parent() {
        if let Err(e) = std::fs::create_dir_all(dir) {
            fallback(format!("mkdir {} failed: {e}", dir.display()));
            return;
        }
    }
    let mut file = match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&p)
    {
        Ok(f) => f,
        Err(e) => {
            fallback(format!("open {} failed: {e}", p.display()));
            return;
        }
    };
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    if let Err(e) = writeln!(file, "{ms} [{spot}] {msg}") {
        fallback(format!("write failed: {e}"));
    }
}
