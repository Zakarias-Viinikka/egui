//! Which zap chains zapgui will apply without a review window.
//!
//! zapgui auto-applies a chain when every step is a pure write inside a
//! whitelisted folder, not protected, and not a sensitive extension. The
//! harness used to open its own approval block for those too, so the user
//! clicked twice for work zapgui already trusted.
//!
//! This asks zapgui's question ahead of time using the same inputs:
//! whitelist.txt and protected.txt from zap_wire's config folder. Path
//! matching is copied from zapgui's chain/whitelist.rs and
//! chain/protected.rs; if those change, change this.
//!
//! Deliberately narrower than zapgui in one place: zapgui also applies a
//! .sh or .toml write inside a whitelisted folder when that exact text is
//! already file-trusted, and the harness can't see those hashes. Those
//! keep the click, so a chain that auto-runs here is one zapgui will
//! never hold open for review.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use zap_wire::chain::{ParseConfig, Step};

/// Extensions zapgui treats as sensitive: a write needs file trust first.
const SENSITIVE_EXTS: &[&str] = &["sh", "toml"];

fn whitelist_path() -> PathBuf {
    zap_wire::config::config_dir().join("whitelist.txt")
}

fn protected_path() -> PathBuf {
    zap_wire::config::config_dir().join("protected.txt")
}

/// The whitelisted folders and files. Empty when the file is missing.
pub fn load_whitelist() -> Vec<PathBuf> {
    match zap_wire::config::read_lines(&whitelist_path()) {
        Ok(lines) => lines.into_iter().map(PathBuf::from).collect(),
        Err(_) => Vec::new(),
    }
}

/// What the harness should do with a chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChainVerdict {
    /// zapgui would apply it with no review, so the harness needn't ask.
    AutoRun,
    /// Put it in front of the user.
    Ask,
    /// The harness couldn't read the block at all. Not the same as "needs
    /// review": this parser is deliberately narrower than zapgui's, so a
    /// block it can't read may still be a valid chain. Reported back to
    /// the model instead of asking the user to approve something that may
    /// not be a chain at all.
    Unparseable(String),
}

/// Should this chain run without the harness asking, be shown, or be
/// reported back as unreadable?
pub fn chain_verdict(block: &str) -> ChainVerdict {
    let steps = match zap_wire::chain::parse_with(block, &ParseConfig::load()) {
        Ok(s) => s,
        Err(e) => return ChainVerdict::Unparseable(e.to_string()),
    };
    if steps.is_empty() {
        return ChainVerdict::Ask;
    }
    // The memory folder is whitelisted in code: the model writes its notes
    // there from inside a chat, and that should never need a click. zapgui
    // has the same hardcoded entry, so it applies these writes the same way.
    let mut folders = load_whitelist();
    if let Some(memory) = crate::storage::memory_dir() {
        folders.push(memory);
    }
    if folders.is_empty() {
        return ChainVerdict::Ask;
    }
    let protected = ProtectedSet::load();
    for step in &steps {
        if step.verb.always_reviewed() {
            return ChainVerdict::Ask;
        }
        for path in touched(step) {
            if is_sensitive(&path) {
                return ChainVerdict::Ask;
            }
            if protected.is_protected(&path) {
                return ChainVerdict::Ask;
            }
            if !is_whitelisted(&path, &folders) {
                return ChainVerdict::Ask;
            }
        }
    }
    ChainVerdict::AutoRun
}

/// The paths a step names. Only writes reach here, so this is the target
/// plus any destination.
fn touched(step: &Step) -> Vec<PathBuf> {
    let mut out = vec![PathBuf::from(&step.path)];
    if let Some(d) = &step.dest {
        out.push(PathBuf::from(d));
    }
    out
}

/// Copied from zapgui's terminal_router/file_trust.rs.
fn is_sensitive(path: &Path) -> bool {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => SENSITIVE_EXTS.iter().any(|s| s.eq_ignore_ascii_case(ext)),
        None => false,
    }
}

// ---- copied from zapgui's chain/whitelist.rs ----

/// True if `file` matches any whitelist entry. A file entry matches only
/// that file; a folder entry matches everything below it, by whole path
/// components.
pub fn is_whitelisted(file: &Path, entries: &[PathBuf]) -> bool {
    let resolved_file = resolve_existing_parent(file);
    for entry in entries {
        let resolved_entry = resolve_existing_parent(entry);
        if resolved_entry.is_file() {
            if resolved_file == resolved_entry {
                return true;
            }
        } else if starts_with_components(&resolved_file, &resolved_entry) {
            return true;
        }
    }
    false
}

/// Canonicalize the nearest existing ancestor and append the rest. Keeps
/// a not-yet-created file comparable to a folder entry.
fn resolve_existing_parent(path: &Path) -> PathBuf {
    if let Ok(canon) = path.canonicalize() {
        return canon;
    }
    let mut tail: Vec<OsString> = Vec::new();
    let mut current = path.to_path_buf();
    loop {
        let Some(name) = current.file_name() else {
            return path.to_path_buf();
        };
        tail.push(name.to_os_string());
        let Some(parent) = current.parent() else {
            return path.to_path_buf();
        };
        if let Ok(canon) = parent.canonicalize() {
            let mut out = canon;
            for name in tail.iter().rev() {
                out.push(name);
            }
            return out;
        }
        current = parent.to_path_buf();
    }
}

fn starts_with_components(path: &Path, prefix: &Path) -> bool {
    let mut p = path.components();
    for c in prefix.components() {
        match p.next() {
            Some(pc) if pc == c => {}
            _ => return false,
        }
    }
    true
}

// ---- copied from zapgui's chain/protected.rs ----

/// Files the user marks as always needing eyes. A protected file is never
/// auto-run, whitelist or not.
#[derive(Clone, Debug, Default)]
pub struct ProtectedSet {
    paths: Vec<PathBuf>,
    /// Lowercased bare names. `HUMAN_DECISIONS` covers HUMAN_DECISIONS.md.
    names: Vec<String>,
}

impl ProtectedSet {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_lines(lines: &[String]) -> Self {
        let home = std::env::var("HOME").ok().map(PathBuf::from);
        let mut set = Self::default();
        for line in lines {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            if t.starts_with('/') {
                set.paths.push(PathBuf::from(t));
            } else if let Some(rest) = t.strip_prefix("~/") {
                if let Some(h) = &home {
                    set.paths.push(h.join(rest));
                }
            } else if !t.contains('/') {
                set.names.push(t.to_lowercase());
            }
        }
        set
    }

    pub fn load() -> Self {
        match zap_wire::config::read_lines(&protected_path()) {
            Ok(lines) => Self::from_lines(&lines),
            Err(_) => Self::empty(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty() && self.names.is_empty()
    }

    pub fn is_protected(&self, path: &Path) -> bool {
        if self.is_empty() {
            return false;
        }
        if !self.paths.is_empty() && is_whitelisted(path, &self.paths) {
            return true;
        }
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().to_lowercase()) else {
            return false;
        };
        self.names
            .iter()
            .any(|e| name == *e || name.starts_with(&format!("{e}.")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_entry_matches_below_it() {
        let dir = std::env::temp_dir().join(format!("ai_h_whitelist_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let entries = vec![dir.clone()];
        assert!(is_whitelisted(&dir.join("a.rs"), &entries));
        assert!(is_whitelisted(&dir.join("sub").join("b.rs"), &entries));
        assert!(!is_whitelisted(Path::new("/etc/hosts"), &entries));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_entry_matches_only_itself() {
        let dir = std::env::temp_dir().join(format!("ai_h_whitelist_file_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let f = dir.join("a.rs");
        std::fs::write(&f, "x").expect("write");
        let entries = vec![f.clone()];
        assert!(is_whitelisted(&f, &entries));
        assert!(!is_whitelisted(&dir.join("b.rs"), &entries));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bare_protected_name_covers_its_extensions() {
        let set = ProtectedSet::from_lines(&["HUMAN_DECISIONS".to_string()]);
        assert!(set.is_protected(Path::new("/a/HUMAN_DECISIONS.md")));
        assert!(set.is_protected(Path::new("/a/b/human_decisions.txt")));
        assert!(!set.is_protected(Path::new("/a/OTHER.md")));
    }

    #[test]
    fn sh_and_toml_are_sensitive_and_rs_is_not() {
        assert!(is_sensitive(Path::new("/a/x.sh")));
        assert!(is_sensitive(Path::new("/a/Cargo.TOML")));
        assert!(!is_sensitive(Path::new("/a/x.rs")));
        assert!(!is_sensitive(Path::new("/a/Makefile")));
    }

    #[test]
    fn a_chain_that_will_not_parse_is_unparseable() {
        assert!(matches!(
            chain_verdict("create relative/path\n@new\nx\n@end\n"),
            ChainVerdict::Unparseable(_)
        ));
    }

    #[test]
    fn a_run_step_is_never_auto_run() {
        assert_eq!(chain_verdict("cd /tmp\ncargo check\n"), ChainVerdict::Ask);
    }
}
