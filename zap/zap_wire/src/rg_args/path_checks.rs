//! Every filesystem check rg_args runs on a path, in one place.
//!
//! Order matters: hidden first (so existence is never an oracle for
//! hidden paths), then at-or-below cwd, then exists, then no symlink in
//! the way. Surviving paths are returned cwd-relative so rg's output
//! paths stay clean and hidden.rg_excludes' cwd-relative globs line up.

use std::path::{Component, Path, PathBuf};

use crate::hidden::HiddenSet;

pub(crate) fn check_path(raw: &str, cwd: &Path, hidden: &HiddenSet) -> Result<PathBuf, String> {
    let expanded = expand_path(raw, cwd);
    let normalized = lexical_normalize(&expanded);
    let cwd_norm = lexical_normalize(cwd);
    if let Some(msg) = hidden.refusal(&normalized) {
        return Err(msg);
    }
    if !is_under_or_equal(&normalized, &cwd_norm) {
        return Err(format!(
            "rg: {} is outside the current folder ({}). cd to the folder you want to search first.",
            raw,
            cwd_norm.display()
        ));
    }
    if !normalized.exists() {
        return Err(format!(
            "rg: path not found: {} (relative to {}). If it was meant as part of the pattern, quote the whole pattern.",
            raw,
            cwd_norm.display()
        ));
    }
    let canon_cwd = cwd.canonicalize().unwrap_or_else(|_| cwd_norm.clone());
    let rel = normalized
        .strip_prefix(&cwd_norm)
        .map(|p| p.to_path_buf())
        .map_err(|_| format!("rg: internal: {} not under cwd", raw))?;
    let expected = canon_cwd.join(&rel);
    let actual = normalized
        .canonicalize()
        .map_err(|e| format!("rg: {}: {}", raw, e))?;
    if actual != expected {
        return Err(format!(
            "rg: {} goes through a symlink; pass the real path.",
            raw
        ));
    }
    Ok(rel)
}

pub(crate) fn home_dir() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/"))
}

/// Parity with zapcli::general_util::path_parsing::resolve. Kept separate
/// because zapgui does not depend on zapcli.
pub(crate) fn expand_path(raw: &str, cwd: &Path) -> PathBuf {
    if raw == "~" || raw == "$HOME" || raw == "&HOME" {
        return home_dir();
    }
    for prefix in ["~/", "$HOME/", "&HOME/"] {
        if let Some(rest) = raw.strip_prefix(prefix) {
            return home_dir().join(rest);
        }
    }
    let p = PathBuf::from(raw);
    if p.is_absolute() {
        p
    } else {
        cwd.join(p)
    }
}

fn lexical_normalize(p: &Path) -> PathBuf {
    let mut out: Vec<Component> = Vec::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.last(), Some(Component::Normal(_))) {
                    out.pop();
                } else {
                    out.push(c);
                }
            }
            other => out.push(other),
        }
    }
    let mut buf = PathBuf::new();
    for c in out {
        buf.push(c.as_os_str());
    }
    buf
}

fn is_under_or_equal(path: &Path, prefix: &Path) -> bool {
    let mut p = path.components();
    for c in prefix.components() {
        match p.next() {
            Some(pc) if pc == c => {}
            _ => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexical_normalize_collapses_dotdot() {
        assert_eq!(
            lexical_normalize(Path::new("/a/b/../c")),
            PathBuf::from("/a/c")
        );
        assert_eq!(
            lexical_normalize(Path::new("/a/./b")),
            PathBuf::from("/a/b")
        );
        assert_eq!(
            lexical_normalize(Path::new("/a/b/../../..")),
            PathBuf::from("/..")
        );
    }
}
