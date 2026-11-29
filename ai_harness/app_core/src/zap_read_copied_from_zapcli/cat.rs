//! Copied from zapcli's command_router/core_commands/cat.rs. Keeps the
//! nearest-parent listing on a miss. Drops the clipboard.

use super::path::resolve;
use std::path::{Path, PathBuf};

const MAX_ENTRIES: usize = 20;

pub fn run(args: &[String], cwd: &Path) -> Result<String, String> {
    let paths: Vec<&str> = args
        .iter()
        .flat_map(|a| a.split(','))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    if paths.is_empty() {
        return Err("cat: missing file".to_string());
    }

    let mut out = String::new();
    for (i, raw) in paths.iter().enumerate() {
        let resolved = resolve(raw, cwd);
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&format!("=== {} ===\n", resolved.display()));

        if let Some(msg) = zap_wire::hidden::HiddenSet::check(&resolved) {
            out.push_str(&msg);
            out.push('\n');
            continue;
        }

        match std::fs::read_to_string(&resolved) {
            Ok(content) => {
                out.push_str(&content);
                if !content.ends_with('\n') {
                    out.push('\n');
                }
            }
            Err(_) => {
                out.push_str("failed copy.\n");
                if let Some(parent) = nearest_existing(&resolved) {
                    out.push_str(&format!("nearest existing parent: {}\n", parent.display()));
                    for name in list_entries(&parent, MAX_ENTRIES) {
                        out.push_str(&format!("  {name}\n"));
                    }
                } else {
                    out.push_str("no existing parent found.\n");
                }
            }
        }
    }
    Ok(out)
}

fn nearest_existing(path: &Path) -> Option<PathBuf> {
    let mut probe = path.parent().map(|p| p.to_path_buf());
    while let Some(dir) = probe {
        if dir.exists() {
            return Some(dir);
        }
        probe = dir.parent().map(|p| p.to_path_buf());
    }
    None
}

fn list_entries(dir: &Path, max: usize) -> Vec<String> {
    let Ok(iter) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = iter
        .flatten()
        .take(max)
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                format!("{name}/")
            } else {
                name
            }
        })
        .collect();
    names.sort();
    names
}
