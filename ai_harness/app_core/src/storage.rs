//! Chats on disk: one JSON file per chat in `<data>/ai_harness/chats/`.
//! `<data>` is `$XDG_DATA_HOME`, or `$HOME/.local/share` if that is unset.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use crate::chat::{sort_key, Chat, ChatSummary};

const APP_DIR: &str = "ai_harness";
const CHATS_DIR: &str = "chats";

pub fn chats_dir() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join(APP_DIR).join(CHATS_DIR));
        }
    }
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join(APP_DIR)
            .join(CHATS_DIR),
    )
}

fn chat_path(id: &str) -> Result<PathBuf, String> {
    let valid = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valid {
        return Err(format!("bad chat id: {id}"));
    }
    let dir = chats_dir().ok_or("could not find the data folder (HOME is not set)")?;
    Ok(dir.join(format!("{id}.json")))
}

pub fn save(chat: &Chat) -> Result<(), String> {
    let path = chat_path(&chat.id)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    let json = serde_json::to_string_pretty(chat)
        .map_err(|e| format!("could not encode chat: {e}"))?;
    // Write a temp file, then rename it over the real one, so a crash can't
    // leave a half-written chat.
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("could not write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, &path).map_err(|e| format!("could not write {}: {e}", path.display()))
}

pub fn load(id: &str) -> Result<Chat, String> {
    let path = chat_path(id)?;
    let text = fs::read_to_string(&path)
        .map_err(|e| format!("could not read {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("could not parse {}: {e}", path.display()))
}

/// All saved chats, in sidebar order. Unreadable files are skipped.
pub fn list() -> Vec<ChatSummary> {
    let Some(dir) = chats_dir() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut chats: Vec<ChatSummary> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|x| x.to_str()) == Some("json"))
        .filter_map(|path| fs::read_to_string(path).ok())
        .filter_map(|text| serde_json::from_str::<ChatSummary>(&text).ok())
        .collect();
    // A dragged chat keeps the position it was given; everything else stays
    // newest first, as it was before dragging existed.
    chats.sort_by(|a, b| {
        sort_key(a.sort_order, a.parent.as_deref(), a.created_ms)
            .total_cmp(&sort_key(b.sort_order, b.parent.as_deref(), b.created_ms))
    });
    chats
}

/// Every saved subagent chat whose parent is `parent_id`, in sidebar order.
pub fn children_of(parent_id: &str) -> Vec<Chat> {
    let Some(dir) = chats_dir() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut chats: Vec<Chat> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|x| x.to_str()) == Some("json"))
        .filter_map(|path| fs::read_to_string(path).ok())
        .filter_map(|text| serde_json::from_str::<Chat>(&text).ok())
        .filter(|chat| chat.parent.as_deref() == Some(parent_id))
        .collect();
    chats.sort_by(|a, b| {
        sort_key(a.sort_order, a.parent.as_deref(), a.created_ms)
            .total_cmp(&sort_key(b.sort_order, b.parent.as_deref(), b.created_ms))
    });
    chats
}

/// Records a chat's sidebar position, leaving the rest of the file alone.
pub fn set_sort_order(id: &str, order: f64) -> Result<(), String> {
    let mut chat = load(id)?;
    chat.sort_order = Some(order);
    save(&chat)
}

pub fn rename(id: &str, name: &str) -> Result<(), String> {
    let mut chat = load(id)?;
    chat.name = name.to_string();
    save(&chat)
}

/// Deletes a chat and every subagent chat under it, deepest first.
pub fn delete_tree(id: &str) -> Result<(), String> {
    for child in children_of(id) {
        delete_tree(&child.id)?;
    }
    delete(id)
}

pub fn delete(id: &str) -> Result<(), String> {
    let path = chat_path(id)?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("could not delete {}: {e}", path.display())),
    }
}
