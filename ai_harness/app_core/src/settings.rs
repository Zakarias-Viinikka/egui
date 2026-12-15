//! Settings kept outside the project, in the user's config folder.
//! The API key lives in `<config>/ai_harness/api_key` (mode 0600 on unix).
//! `<config>` is `$XDG_CONFIG_HOME`, or `$HOME/.config` if that is unset.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

const APP_DIR: &str = "ai_harness";
const KEY_FILE: &str = "api_key";
const TAVILY_KEY_FILE: &str = "tavily_api_key";
const PROMPT_FILE: &str = "system_prompt.md";
const FONT_SIZE_FILE: &str = "font_size";
const OPEN_TABS_FILE: &str = "open_tabs";

/// Smallest and largest UI font size the settings window will accept.
pub const FONT_SIZE_MIN: f32 = 8.0;
pub const FONT_SIZE_MAX: f32 = 32.0;
/// What the app uses when nothing is saved.
pub const FONT_SIZE_DEFAULT: f32 = 14.0;

pub fn config_dir() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join(APP_DIR));
        }
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".config").join(APP_DIR))
}

pub fn api_key_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(KEY_FILE))
}

/// The saved key if there is one, otherwise `DEEPSEEK_API_KEY`.
pub fn load_api_key() -> Option<String> {
    if let Some(path) = api_key_path() {
        if let Ok(text) = fs::read_to_string(&path) {
            let key = text.trim();
            if !key.is_empty() {
                return Some(key.to_string());
            }
        }
    }
    std::env::var("DEEPSEEK_API_KEY")
        .ok()
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
}

pub fn save_api_key(key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("the key is empty".to_string());
    }
    let path = api_key_path().ok_or("could not find the config folder (HOME is not set)")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    write_private(&path, key).map_err(|e| format!("could not write {}: {e}", path.display()))
}

pub fn tavily_api_key_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(TAVILY_KEY_FILE))
}

/// The saved Tavily key if there is one, otherwise `TAVILY_API_KEY`.
pub fn load_tavily_api_key() -> Option<String> {
    if let Some(path) = tavily_api_key_path() {
        if let Ok(text) = fs::read_to_string(&path) {
            let key = text.trim();
            if !key.is_empty() {
                return Some(key.to_string());
            }
        }
    }
    std::env::var("TAVILY_API_KEY")
        .ok()
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
}

pub fn save_tavily_api_key(key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("the key is empty".to_string());
    }
    let path =
        tavily_api_key_path().ok_or("could not find the config folder (HOME is not set)")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    write_private(&path, key).map_err(|e| format!("could not write {}: {e}", path.display()))
}

pub fn system_prompt_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(PROMPT_FILE))
}

/// The saved system prompt, or an empty string when there is none.
pub fn load_system_prompt() -> String {
    system_prompt_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .unwrap_or_default()
}

pub fn save_system_prompt(text: &str) -> Result<(), String> {
    let path =
        system_prompt_path().ok_or("could not find the config folder (HOME is not set)")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    fs::write(&path, text).map_err(|e| format!("could not write {}: {e}", path.display()))
}

pub fn font_size_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(FONT_SIZE_FILE))
}

/// The saved UI font size, or FONT_SIZE_DEFAULT. A file that isn't a
/// number in range counts as unset.
pub fn load_font_size() -> f32 {
    let Some(path) = font_size_path() else {
        return FONT_SIZE_DEFAULT;
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return FONT_SIZE_DEFAULT;
    };
    match text.trim().parse::<f32>() {
        Ok(v) if (FONT_SIZE_MIN..=FONT_SIZE_MAX).contains(&v) => v,
        _ => FONT_SIZE_DEFAULT,
    }
}

pub fn save_font_size(size: f32) -> Result<(), String> {
    if !(FONT_SIZE_MIN..=FONT_SIZE_MAX).contains(&size) {
        return Err(format!(
            "font size must be between {FONT_SIZE_MIN} and {FONT_SIZE_MAX}"
        ));
    }
    let path =
        font_size_path().ok_or("could not find the config folder (HOME is not set)")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    fs::write(&path, format!("{size}"))
        .map_err(|e| format!("could not write {}: {e}", path.display()))
}

pub fn open_tabs_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(OPEN_TABS_FILE))
}

/// The tabs that were open when the app last closed: the id of the one in
/// front (empty when none was) and, after it, every open chat id in tab
/// order. The active id is also in the list when there is one. An empty
/// result means nothing was open.
pub fn load_open_tabs() -> (Option<String>, Vec<String>) {
    let Some(path) = open_tabs_path() else {
        return (None, Vec::new());
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return (None, Vec::new());
    };
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let active = lines
        .next()
        .map(str::to_string)
        .filter(|l| !l.is_empty());
    let ids: Vec<String> = lines.map(str::to_string).collect();
    let active = active.filter(|id| ids.contains(id));
    (active, ids)
}

/// Writes the open tabs. An empty list removes the file.
pub fn save_open_tabs(active: Option<&str>, ids: &[String]) -> Result<(), String> {
    let path =
        open_tabs_path().ok_or("could not find the config folder (HOME is not set)")?;
    if ids.is_empty() {
        return match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("could not delete {}: {e}", path.display())),
        };
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    let mut text = active.unwrap_or("").to_string();
    for id in ids {
        text.push('\n');
        text.push_str(id);
    }
    fs::write(&path, text).map_err(|e| format!("could not write {}: {e}", path.display()))
}

#[cfg(unix)]
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    // `mode` only applies to newly created files, so fix an existing one too.
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    file.write_all(text.as_bytes())
}

#[cfg(not(unix))]
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(text.as_bytes())
}
