//! Throwaway folders for the tests in this module. Each call makes a new
//! folder under the system temp folder, so tests run in parallel and none
//! of them touch the scratch folder zap actually uses.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

pub fn scratch(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "ai_harness_read_test_{}_{}_{}",
        std::process::id(),
        name,
        n
    ));
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        panic!("testutil: could not make {}: {e}", dir.display());
    }
    dir
}
