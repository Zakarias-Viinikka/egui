//! Shows the waiting popup by spawning the fading_popup bin installed next
//! to the app. It has to be a separate process: an in-window egui popup
//! can't appear over a window that has the focus, which is the whole point.

use std::path::PathBuf;

/// The bin local_cargo.sh's b branch installs, ~/.local/bin/ai_harness_popup.
fn popup_path() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .ok_or_else(|| "HOME is not set, so the popup bin can't be found".to_string())?;
    Ok(PathBuf::from(home)
        .join(".local")
        .join("bin")
        .join("ai_harness_popup"))
}

/// Spawns the popup with `text`. Detached: the bin exits on its own, and a
/// failure here must not take a turn down with it, so everything is logged
/// rather than returned.
pub fn notify(text: &str) {
    const METHOD: &str = "popup::notify";
    let path = match popup_path() {
        Ok(p) => p,
        Err(e) => {
            crate::log::note(METHOD, &format!("{e} [file: app_core/src/popup.rs]"));
            return;
        }
    };
    if let Err(e) = std::process::Command::new(&path).arg(text).spawn() {
        crate::log::note(
            METHOD,
            &format!(
                "could not spawn {}: {e} [file: app_core/src/popup.rs]",
                path.display()
            ),
        );
    }
}
