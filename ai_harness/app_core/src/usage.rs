//! How many Gemini requests have been sent today, counted locally because
//! Google has no endpoint that reports it for an API key.
//!
//! One file, one line: the local date it belongs to and the count, space
//! separated. The date is the computer's own, so the file resets when the
//! local day changes rather than at Google's midnight Pacific. It is a
//! display, not a limiter: nothing stops a send when it reaches the cap.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::settings;

/// The free tier's requests per day for one model.
pub const DAILY_LIMIT: u32 = 500;

const USAGE_FILE: &str = "gemini_usage";

/// Which day COUNT belongs to. Guarded because both the UI thread and the
/// request task touch it, and the lock is only ever held for the length of a
/// comparison or a clone.
static LOADED_DAY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// The number the UI draws. Separate from the day so reading it never locks.
static COUNT: AtomicU32 = AtomicU32::new(0);

fn usage_path() -> Option<PathBuf> {
    settings::config_dir().map(|dir| dir.join(USAGE_FILE))
}

/// Today's date as the file stores it: year-month-day, local time.
fn today() -> String {
    // No date crate in the tree, so read the local calendar date from libc
    // through localtime_r. The struct is zeroed first, so a failed call
    // leaves all-zero fields rather than garbage.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return String::new();
        }
        format!(
            "{:04}-{:02}-{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday
        )
    }
}

/// Reads the file and hands back its count when the stored date is today.
/// A missing file, an unreadable one and a line that isn't two fields all
/// count as zero for today: the number is a display, so a broken file is
/// better replaced than reported.
fn read_count_for(day: &str) -> u32 {
    let Some(path) = usage_path() else {
        return 0;
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return 0;
    };
    let mut fields = text.split_whitespace();
    let Some(stored_day) = fields.next() else {
        return 0;
    };
    if stored_day != day {
        return 0;
    }
    fields.next().and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// Loads the count for today, resetting it when the file belongs to another
/// day. Called at startup and once per frame by the UI, so it returns early
/// when the day hasn't changed: only a rollover touches the disk.
pub fn refresh() {
    let day = today();
    {
        let Ok(loaded) = LOADED_DAY.lock() else {
            return;
        };
        if loaded.as_deref() == Some(day.as_str()) {
            return;
        }
    }
    let count = read_count_for(&day);
    if let Ok(mut loaded) = LOADED_DAY.lock() {
        *loaded = Some(day);
    }
    COUNT.store(count, Ordering::Relaxed);
}

/// Adds one to the count and writes the file. Writes on every request so a
/// crash mid-day doesn't lose the number. When the day has changed since the
/// last look, the count starts again from one instead of continuing.
pub fn record_one() {
    let day = today();
    let previous = LOADED_DAY.lock().ok().and_then(|loaded| loaded.clone());
    let count = if previous.as_deref() == Some(day.as_str()) {
        COUNT.load(Ordering::Relaxed) + 1
    } else {
        1
    };
    COUNT.store(count, Ordering::Relaxed);
    if let Ok(mut loaded) = LOADED_DAY.lock() {
        *loaded = Some(day.clone());
    }
    let Some(path) = usage_path() else {
        crate::log::note("usage::record_one", "no config folder, count is memory only");
        return;
    };
    if let Some(dir) = path.parent() {
        if let Err(e) = fs::create_dir_all(dir) {
            crate::log::note(
                "usage::record_one",
                &format!("could not create {}: {e}", dir.display()),
            );
            return;
        }
    }
    if let Err(e) = fs::write(&path, format!("{day} {count}")) {
        crate::log::note(
            "usage::record_one",
            &format!("could not write {}: {e}", path.display()),
        );
    }
}

/// Requests sent today.
pub fn used_today() -> u32 {
    COUNT.load(Ordering::Relaxed)
}
