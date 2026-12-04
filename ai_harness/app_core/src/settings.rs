//! Settings kept outside the project, in the user's config folder.
//! The API key lives in `<config>/ai_harness/api_key` (mode 0600 on unix).
//! `<config>` is `$XDG_CONFIG_HOME`, or `$HOME/.config` if that is unset.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

const APP_DIR: &str = "ai_harness";
const KEY_FILE: &str = "api_key";
const GEMINI_KEY_FILE: &str = "gemini_api_key";
const PROMPT_FILE: &str = "system_prompt.md";
const FONT_SIZE_FILE: &str = "font_size";
const LAST_CHAT_FILE: &str = "last_chat";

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

pub fn gemini_api_key_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(GEMINI_KEY_FILE))
}

/// The saved Gemini key if there is one, otherwise `GEMINI_API_KEY`.
pub fn load_gemini_api_key() -> Option<String> {
    if let Some(path) = gemini_api_key_path() {
        if let Ok(text) = fs::read_to_string(&path) {
            let key = text.trim();
            if !key.is_empty() {
                return Some(key.to_string());
            }
        }
    }
    std::env::var("GEMINI_API_KEY")
        .ok()
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
}

pub fn save_gemini_api_key(key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("the key is empty".to_string());
    }
    let path =
        gemini_api_key_path().ok_or("could not find the config folder (HOME is not set)")?;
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

pub fn last_chat_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(LAST_CHAT_FILE))
}

/// The id of the chat that was open when the app last closed, if there was one.
pub fn load_last_chat() -> Option<String> {
    let path = last_chat_path()?;
    let text = fs::read_to_string(&path).ok()?;
    let id = text.trim().to_string();
    if id.is_empty() {
        None
    } else {
        Some(id)
    }
}

pub fn save_last_chat(id: &str) -> Result<(), String> {
    let path =
        last_chat_path().ok_or("could not find the config folder (HOME is not set)")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    fs::write(&path, id).map_err(|e| format!("could not write {}: {e}", path.display()))
}

pub fn clear_last_chat() -> Result<(), String> {
    let Some(path) = last_chat_path() else {
        return Ok(());
    };
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("could not delete {}: {e}", path.display())),
    }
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
