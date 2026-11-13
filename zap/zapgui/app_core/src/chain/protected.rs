//! Files the user marks as protected. A protected file always needs eyes,
//! whitelist or not, and a chain that touches one may only touch protected
//! files, so it can never ride along with other edits.
//!
//! The list lives in protected.txt in the config folder. An entry is an
//! absolute path, a ~/path, or a bare name. A path protects itself and
//! everything below it. A bare name protects every file whose name is that
//! name, or that name followed by a dot and an extension, at any depth and
//! ignoring case: `HUMAN_DECISIONS` covers HUMAN_DECISIONS.md.

use std::path::{Path, PathBuf};

use super::play::{AppliedStep, Chain};

pub fn config_path() -> PathBuf {
    zap_wire::config::config_dir().join("protected.txt")
}

pub fn load_lines() -> Vec<String> {
    zap_wire::config::read_lines(&config_path()).unwrap_or_default()
}

pub fn save(lines: &[String]) -> Result<(), String> {
    zap_wire::config::write_lines(&config_path(), lines).map_err(|e| e.to_string())
}

/// Refuse entries that would defeat the point. Accepts an absolute path,
/// a ~/path or a bare name.
pub fn validate_entry(raw: &str) -> Result<String, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err("empty entry".to_string());
    }
    if t == "/" || t == "~" || t == "~/" {
        return Err("too broad to protect".to_string());
    }
    if t.starts_with('/') {
        let p = Path::new(t);
        if p.components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err("path contains ..".to_string());
        }
        if let Ok(home) = std::env::var("HOME") {
            if p == Path::new(&home) {
                return Err("can't protect the home folder".to_string());
            }
        }
        return Ok(t.to_string());
    }
    if let Some(rest) = t.strip_prefix("~/") {
        if rest.is_empty() {
            return Err("can't protect the home folder".to_string());
        }
        if rest.split('/').any(|c| c == "..") {
            return Err("path contains ..".to_string());
        }
        return Ok(t.to_string());
    }
    if t.contains('/') {
        return Err("use an absolute path, ~/path, or a bare name".to_string());
    }
    Ok(t.to_string())
}

#[derive(Clone, Debug, Default)]
pub struct ProtectedSet {
    paths: Vec<PathBuf>,
    /// Lowercased bare names.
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

    /// Read protected.txt. Tests use `empty` or `from_lines` so they never
    /// read the user's config.
    pub fn load() -> Self {
        Self::from_lines(&load_lines())
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty() && self.names.is_empty()
    }

    pub fn is_protected(&self, path: &Path) -> bool {
        if self.is_empty() {
            return false;
        }
        if !self.paths.is_empty() && super::whitelist::is_whitelisted(path, &self.paths) {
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

/// Every path a step touches: its own path, its destination, or for an
/// astgrep the files it rewrites.
fn touched(step: &AppliedStep) -> Vec<&Path> {
    let mut v: Vec<&Path> = if step.files.is_empty() {
        vec![step.path.as_path()]
    } else {
        step.files.iter().map(|f| f.path.as_path()).collect()
    };
    if let Some(d) = &step.dest {
        v.push(d.as_path());
    }
    v
}

/// One sentence per step that shares a chain with a protected file while
/// touching something that isn't protected. Empty when the chain has no
/// protected file, or only protected files.
pub fn isolation_failures(chain: &Chain, set: &ProtectedSet) -> Vec<String> {
    if set.is_empty() {
        return Vec::new();
    }
    let first_protected: Option<PathBuf> = chain
        .steps
        .iter()
        .flat_map(|s| touched(s))
        .find(|p| set.is_protected(p))
        .map(|p| p.to_path_buf());
    let Some(prot) = first_protected else {
        return Vec::new();
    };
    let total = chain.steps.len();
    let mut out = Vec::new();
    for (i, s) in chain.steps.iter().enumerate() {
        if let Some(p) = touched(s).into_iter().find(|p| !set.is_protected(p)) {
            out.push(format!(
                "step {} of {} ({} {}) touches {}, but this chain also edits the protected file {}; send protected files in a paste of their own",
                i + 1,
                total,
                s.step.verb.name(),
                s.path.display(),
                p.display(),
                prot.display()
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(entries: &[&str]) -> ProtectedSet {
        ProtectedSet::from_lines(&entries.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn bare_name_matches_any_extension_and_folder() {
        let s = set(&["HUMAN_DECISIONS"]);
        assert!(s.is_protected(Path::new("/a/HUMAN_DECISIONS.md")));
        assert!(s.is_protected(Path::new("/a/b/human_decisions.txt")));
        assert!(s.is_protected(Path::new("/a/HUMAN_DECISIONS")));
        assert!(!s.is_protected(Path::new("/a/HUMAN_DECISIONS_2.md")));
        assert!(!s.is_protected(Path::new("/a/OTHER.md")));
    }

    #[test]
    fn path_entry_protects_that_path_only() {
        let s = set(&["/srv/notes/keep.md"]);
        assert!(s.is_protected(Path::new("/srv/notes/keep.md")));
        assert!(!s.is_protected(Path::new("/srv/notes/other.md")));
    }

    #[test]
    fn empty_set_protects_nothing() {
        let s = ProtectedSet::empty();
        assert!(!s.is_protected(Path::new("/a/HUMAN_DECISIONS.md")));
    }

    #[test]
    fn validate_entry_rules() {
        assert!(validate_entry("").is_err());
        assert!(validate_entry("/").is_err());
        assert!(validate_entry("~/").is_err());
        assert!(validate_entry("/a/../b").is_err());
        assert!(validate_entry("a/b").is_err());
        assert_eq!(validate_entry(" HUMAN_DECISIONS ").unwrap(), "HUMAN_DECISIONS");
        assert_eq!(validate_entry("~/notes/keep.md").unwrap(), "~/notes/keep.md");
    }

    #[test]
    fn protected_file_cannot_share_a_chain() {
        use crate::chain::play::play_forward;
        use crate::chain::step::{Step, Verb};
        let dir = std::env::temp_dir()
            .join(format!("zap_protected_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let a = dir.join("HUMAN_DECISIONS.md");
        let b = dir.join("b.md");
        std::fs::write(&a, "x\n").expect("write");
        std::fs::write(&b, "y\n").expect("write");
        let step = |p: &Path, old: &str, new: &str| Step {
            verb: Verb::Replace,
            path: p.display().to_string(),
            dest: None,
            old_text: old.to_string(),
            new_text: new.to_string(),
            count: None,
            no_newline: false,
            args: Vec::new(),
            cwd: None,
        };
        let s = set(&["HUMAN_DECISIONS"]);
        let alone = play_forward(vec![step(&a, "x", "X")], &dir).expect("play");
        assert!(isolation_failures(&alone, &s).is_empty());
        let mixed = play_forward(
            vec![step(&a, "x", "X"), step(&b, "y", "Y")],
            &dir,
        )
        .expect("play");
        let f = isolation_failures(&mixed, &s);
        assert_eq!(f.len(), 1);
        assert!(f[0].contains("step 2 of 2"), "got: {}", f[0]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
