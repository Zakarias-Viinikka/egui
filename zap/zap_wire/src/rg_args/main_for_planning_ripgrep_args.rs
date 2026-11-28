//! Entry point for rg_args: take the raw tokens zapcli received, decide
//! what is a pattern and what is a path, run every path through the
//! checks, and hand back a fully resolved RgPlan.
//!
//! Everything below the fn itself is a helper. The pure grammar lives in
//! parse_tokens; the pattern/path decision in decide_patterns_and_paths;
//! the path checks in path_checks.

use std::path::Path;

use crate::hidden::HiddenSet;

use super::decide_patterns_and_paths::decide;
use super::flag_table::ROWS;
use super::parse_tokens::parse_tokens;
use super::path_checks::check_path;
use super::types::{RgFlag, RgPlan};

pub fn plan(args: &[String], cwd: &Path, hidden: &HiddenSet) -> Result<RgPlan, String> {
    let parsed = parse_tokens(args)?;
    let (patterns, path_words, pattern_note) = decide(&parsed, cwd, hidden);

    // A bare `rg`, `rg -i`, `rg -t rust` all land here with no pattern.
    if !parsed.had_e && parsed.positionals.is_empty() {
        let flags_desc = if parsed.flags.is_empty() {
            String::new()
        } else {
            format!(
                " I read flags {} but no pattern.",
                describe_flags(&parsed.flags)
            )
        };
        return Err(format!(
            "rg: no pattern given. usage: rg [flags] <pattern> <path> [<path>...].{}",
            flags_desc
        ));
    }
    if patterns.iter().any(|p| p.is_empty()) {
        return Err("rg: empty pattern; that would match every line.".to_string());
    }
    if path_words.is_empty() {
        let pat_desc = if patterns.len() == 1 {
            format!("{:?}", patterns[0])
        } else {
            patterns
                .iter()
                .map(|p| format!("{:?}", p))
                .collect::<Vec<_>>()
                .join(", ")
        };
        return Err(format!(
            "rg: no path given. rg needs at least one folder to search. usage: rg [flags] <pattern> <path> [<path>...]. read the pattern as {}.",
            pat_desc
        ));
    }

    let mut resolved: Vec<String> = Vec::new();
    for raw in &path_words {
        let rel = check_path(raw, cwd, hidden)?;
        if rel.as_os_str().is_empty() {
            continue; // path equal to cwd; drop so rg searches cwd directly
        }
        resolved.push(rel.to_string_lossy().to_string());
    }

    let mut notes: Vec<String> = Vec::new();
    if let Some(n) = pattern_note {
        notes.push(n);
    }

    let echo = build_echo(&patterns, &parsed.flags, &resolved);

    Ok(RgPlan {
        flags: parsed.flags,
        patterns,
        paths: resolved,
        mode: parsed.mode,
        notes,
        echo,
    })
}

fn describe_flags(flags: &[RgFlag]) -> String {
    if flags.is_empty() {
        return "(none)".to_string();
    }
    flags.iter().map(short_display).collect::<Vec<_>>().join(" ")
}

fn short_display(f: &RgFlag) -> String {
    if let Some(row) = ROWS.iter().find(|r| r.long == f.long) {
        if let Some(c) = row.short {
            return match &f.value {
                Some(v) => format!("-{} {}", c, v),
                None => format!("-{}", c),
            };
        }
    }
    match &f.value {
        Some(v) => format!("--{}={}", f.long, v),
        None => format!("--{}", f.long),
    }
}

fn build_echo(patterns: &[String], flags: &[RgFlag], paths: &[String]) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !patterns.is_empty() {
        let quoted: Vec<String> = patterns.iter().map(|p| format!("{:?}", p)).collect();
        parts.push(format!("pattern {}", quoted.join(", ")));
    }
    if !flags.is_empty() {
        parts.push(format!("flags {}", describe_flags(flags)));
    }
    if !paths.is_empty() {
        parts.push(format!("paths {}", paths.join(" ")));
    }
    parts.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn tmp() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::SystemTime::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let mut p = std::env::temp_dir();
        p.push(format!("zap_rgplan_{}_{}", std::process::id(), nanos));
        fs::create_dir_all(&p).expect("mkdir");
        p
    }

    fn empty() -> HiddenSet {
        HiddenSet::empty()
    }

    #[test]
    fn no_pattern_errors() {
        let dir = tmp();
        let e = plan(&[], &dir, &empty()).unwrap_err();
        assert!(e.contains("no pattern given"), "got: {e}");
        let a: Vec<String> = ["-i"].iter().map(|s| s.to_string()).collect();
        let e2 = plan(&a, &dir, &empty()).unwrap_err();
        assert!(e2.contains("no pattern given"), "got: {e2}");
        assert!(e2.contains("-i"), "got: {e2}");
        let a2: Vec<String> = ["-t", "rust"].iter().map(|s| s.to_string()).collect();
        let e3 = plan(&a2, &dir, &empty()).unwrap_err();
        assert!(e3.contains("no pattern given"), "got: {e3}");
        assert!(e3.contains("-t rust"), "got: {e3}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_pattern_errors() {
        let dir = tmp();
        let a: Vec<String> = vec!["".to_string()];
        let e = plan(&a, &dir, &empty()).unwrap_err();
        assert!(e.contains("empty pattern"), "got: {e}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn e_makes_all_positionals_paths() {
        let dir = tmp();
        let sub = dir.join("src");
        fs::create_dir_all(&sub).unwrap();
        let a: Vec<String> = ["-e", "foo", "src"].iter().map(|s| s.to_string()).collect();
        let p = plan(&a, &dir, &empty()).unwrap();
        assert_eq!(p.patterns, vec!["foo".to_string()]);
        assert_eq!(p.paths, vec!["src".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn e_with_no_path_is_refused() {
        let dir = tmp();
        let a: Vec<String> = ["-e", "foo"].iter().map(|s| s.to_string()).collect();
        let e = plan(&a, &dir, &empty()).unwrap_err();
        assert!(e.contains("no path given"), "got: {e}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_path_is_refused() {
        let dir = tmp();
        let a: Vec<String> = ["foo"].iter().map(|s| s.to_string()).collect();
        let e = plan(&a, &dir, &empty()).unwrap_err();
        assert!(e.contains("no path given"), "got: {e}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dot_path_is_accepted() {
        let dir = tmp();
        let a: Vec<String> = ["foo", "."].iter().map(|s| s.to_string()).collect();
        let p = plan(&a, &dir, &empty()).unwrap();
        assert_eq!(p.patterns, vec!["foo".to_string()]);
        assert!(p.paths.is_empty(), "dot should be dropped: {:?}", p.paths);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn suffix_join_notes_multi_word_pattern() {
        let dir = tmp();
        let sub = dir.join("src");
        fs::create_dir_all(&sub).unwrap();
        let a: Vec<String> = ["fn", "main", "src"].iter().map(|s| s.to_string()).collect();
        let p = plan(&a, &dir, &empty()).unwrap();
        assert_eq!(p.patterns, vec!["fn main".to_string()]);
        assert_eq!(p.paths, vec!["src".to_string()]);
        assert!(!p.notes.is_empty(), "expected pattern note");
        assert!(p.notes[0].contains("not a path"), "got: {:?}", p.notes);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn todo_src_tests_reads_as_pattern_plus_two_paths() {
        let dir = tmp();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("tests")).unwrap();
        let a: Vec<String> = ["TODO", "src", "tests"].iter().map(|s| s.to_string()).collect();
        let p = plan(&a, &dir, &empty()).unwrap();
        assert_eq!(p.patterns, vec!["TODO".to_string()]);
        assert_eq!(p.paths, vec!["src".to_string(), "tests".to_string()]);
        assert!(p.notes.is_empty(), "got notes: {:?}", p.notes);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn foo_bar_baz_src_joins_foo_bar_baz() {
        let dir = tmp();
        fs::create_dir_all(dir.join("src")).unwrap();
        let a: Vec<String> = ["foo", "bar", "baz", "src"].iter().map(|s| s.to_string()).collect();
        let p = plan(&a, &dir, &empty()).unwrap();
        assert_eq!(p.patterns, vec!["foo bar baz".to_string()]);
        assert_eq!(p.paths, vec!["src".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn slash_token_must_exist() {
        let dir = tmp();
        let a: Vec<String> = ["foo", "nonexistent/sub"].iter().map(|s| s.to_string()).collect();
        let e = plan(&a, &dir, &empty()).unwrap_err();
        assert!(e.contains("path not found"), "got: {e}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn outside_cwd_refused() {
        let dir = tmp();
        let outside = std::env::temp_dir().join("zap_rgplan_outside_marker");
        fs::create_dir_all(&outside).unwrap();
        let args: Vec<String> = vec!["foo".to_string(), outside.display().to_string()];
        let e = plan(&args, &dir, &empty()).unwrap_err();
        assert!(e.contains("outside the current folder"), "got: {e}");

        // Dot-dot escapes cwd even though the raw argument starts with a
        // prefix from cwd. This defeats an impl that checks the raw
        // string instead of the normalized path.
        let sub = dir.join("sub");
        fs::create_dir_all(&sub).unwrap();
        let escape: String =
            format!("{}/../../zap_rgplan_outside_marker", sub.display());
        let args2: Vec<String> = vec!["foo".to_string(), escape];
        let e2 = plan(&args2, &dir, &empty()).unwrap_err();
        assert!(e2.contains("outside the current folder"), "got: {e2}");

        let _ = fs::remove_dir_all(&outside);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hidden_refused_before_existence() {
        let dir = tmp();
        let secret = dir.join("secret");
        fs::create_dir_all(&secret).unwrap();
        let existing = secret.join("file.txt");
        fs::write(&existing, "x").unwrap();
        let h = HiddenSet::from_lines(&[secret.display().to_string()]);

        let a: Vec<String> = vec!["foo".to_string(), existing.display().to_string()];
        let e = plan(&a, &dir, &h).unwrap_err();
        assert!(e.starts_with("deliberately hidden by the user:"), "got: {e}");

        let nonexistent = secret.join("nope.txt");
        let a2: Vec<String> = vec!["foo".to_string(), nonexistent.display().to_string()];
        let e2 = plan(&a2, &dir, &h).unwrap_err();
        assert!(e2.starts_with("deliberately hidden by the user:"), "got: {e2}");

        // Leaf hidden by bare name; parent docs/ is not hidden. This
        // defeats an impl that checks the parent path instead of the
        // path itself.
        let docs = dir.join("docs");
        fs::create_dir_all(&docs).unwrap();
        let leaf = docs.join(".env");
        fs::write(&leaf, "x").unwrap();
        let h2 = HiddenSet::from_lines(&[".env".to_string()]);
        let a3: Vec<String> = vec!["foo".to_string(), leaf.display().to_string()];
        let e3 = plan(&a3, &dir, &h2).unwrap_err();
        assert!(
            e3.starts_with("deliberately hidden by the user:"),
            "got: {e3}"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_refused() {
        let dir = tmp();
        let real = dir.join("realdir");
        fs::create_dir_all(&real).unwrap();
        fs::write(real.join("f.txt"), "x").unwrap();
        let link = dir.join("linkdir");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let args: Vec<String> = vec!["foo".to_string(), link.display().to_string()];
        let e = plan(&args, &dir, &empty()).unwrap_err();
        assert!(e.contains("symlink"), "got: {e}");

        // Mid-path symlink: the terminal component (f.txt) is not a
        // symlink, but its parent (linkdir) is. Defeats an impl that
        // only checks symlink_metadata on the terminal path.
        let through = link.join("f.txt");
        let args2: Vec<String> =
            vec!["foo".to_string(), through.display().to_string()];
        let e2 = plan(&args2, &dir, &empty()).unwrap_err();
        assert!(e2.contains("symlink"), "got: {e2}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn absolute_inside_cwd_becomes_relative() {
        let dir = tmp();
        let sub = dir.join("src");
        fs::create_dir_all(&sub).unwrap();
        let args: Vec<String> = vec!["foo".to_string(), sub.display().to_string()];
        let p = plan(&args, &dir, &empty()).unwrap();
        assert_eq!(p.paths, vec!["src".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cwd_itself_is_dropped_from_paths() {
        let dir = tmp();
        let args: Vec<String> = vec!["foo".to_string(), dir.display().to_string()];
        let p = plan(&args, &dir, &empty()).unwrap();
        assert!(p.paths.is_empty(), "got: {:?}", p.paths);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_path_token_stops_the_path_run() {
        let dir = tmp();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("tests")).unwrap();
        let a: Vec<String> = ["foo", "src", "missing", "tests"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let p = plan(&a, &dir, &empty()).unwrap();
        // Backward scan: tests is a path, missing is not, stop. So the
        // pattern picks up src and missing; only tests is a path. A
        // partition-based impl would take src and tests as paths and
        // build an entirely different pattern ("foo missing"); this
        // test pins the backward-scan rule.
        assert_eq!(p.patterns, vec!["foo src missing".to_string()]);
        assert_eq!(p.paths, vec!["tests".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }
}
