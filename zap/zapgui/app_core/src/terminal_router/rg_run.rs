//! The rg verb's server side. Builds a chiseled ripgrep invocation from
//! an RgPlan, runs it once, shapes stdout back into path:line:text, and
//! replies with one ReplyOk or ReplyError.
//!
//! Never spawns anything except rg. Every argument that reaches rg's
//! command line was chosen by rg_args::plan; this module just emits them
//! in the right order, with the hidden-set globs last so they can't be
//! overridden by a user -g.

use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use zap_wire::hidden::HiddenSet;
use zap_wire::rg_args::{self, Mode, RgPlan};
use zap_wire::{write_frame, Frame, ReplyKind};

const BODY_CAP: usize = 1000;

pub fn handle(stream: &mut UnixStream, text: &str) {
    let Some((cwd_str, args)) = Frame::decode_rg_run(text) else {
        let _ = write_frame(
            stream,
            &Frame::reply_classified(ReplyKind::Error, "zapgui: bad rg frame"),
        );
        return;
    };
    let cwd = PathBuf::from(&cwd_str);
    if let Some(msg) = HiddenSet::check(&cwd) {
        let _ = write_frame(stream, &Frame::reply_classified(ReplyKind::Error, msg));
        return;
    }
    let hidden = HiddenSet::load();
    let plan = match rg_args::plan(&args, &cwd, &hidden) {
        Ok(p) => p,
        Err(e) => {
            let _ = write_frame(stream, &Frame::reply_classified(ReplyKind::Error, e));
            return;
        }
    };
    let (kind, body) = run_and_shape(&plan, &cwd, &hidden);
    let _ = write_frame(stream, &Frame::reply_classified(kind, body));
}

pub struct PostProcessed {
    pub body: String,
    pub stats: Option<Stats>,
    pub dropped_count: usize,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Stats {
    pub matches: Option<u64>,
    pub matched_lines: Option<u64>,
    pub files_with_matches: Option<u64>,
    pub files_searched: Option<u64>,
}

pub fn run_and_shape(plan: &RgPlan, cwd: &Path, hidden: &HiddenSet) -> (ReplyKind, String) {
    let mut cmd = Command::new("rg");
    cmd.env_remove("RIPGREP_CONFIG_PATH");
    cmd.current_dir(cwd);
    cmd.stdin(Stdio::null());
    cmd.arg("--no-config");
    // Forced flags. --null makes the output stable and format-aware;
    // --stats lets us report searched-file counts; --sort=path keeps
    // output deterministic when a search spans multiple files.
    cmd.args([
        "--line-number",
        "--no-heading",
        "--color=never",
        "--with-filename",
        "--max-columns=500",
        "--max-columns-preview",
        "--null",
        "--stats",
        "--sort=path",
    ]);
    for f in &plan.flags {
        cmd.arg(f.arg());
    }
    // Hidden excludes come AFTER every user -g: rg gives later globs
    // priority, so this is what stops `-g .env` from re-including a
    // hidden file. Do not reorder without thinking about that.
    for g in hidden.rg_excludes(cwd) {
        cmd.arg("--glob").arg(g);
    }
    for pat in &plan.patterns {
        cmd.arg(format!("--regexp={}", pat));
    }
    cmd.arg("--");
    for p in &plan.paths {
        cmd.arg(p);
    }

    let output = match cmd.output() {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return (
                ReplyKind::Error,
                "rg: ripgrep is not installed or not on zapgui's PATH.".to_string(),
            );
        }
        Err(e) => return (ReplyKind::Error, format!("rg: {e}")),
    };

    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let mut stderr = String::from_utf8_lossy(&output.stderr).to_string();

    let mut pp = postprocess(&stdout, plan.mode, hidden, cwd);

    // Stats normally land on stdout; if not, peel the block off the tail
    // of stderr and drop those lines before treating the rest as
    // warnings. This keeps either rg behaviour working.
    if pp.stats.is_none() {
        let (rest_stderr, stats_opt) = peel_stats(&stderr);
        if let Some(s) = stats_opt {
            pp.stats = Some(s);
            stderr = rest_stderr;
        }
    }

    let has_body = !pp.body.trim().is_empty();
    if code == 2 && !has_body {
        return (ReplyKind::Error, format_rg_error(&stderr, &plan.echo));
    }
    if code == 0 || code == 1 || (code == 2 && has_body) {
        return (ReplyKind::Ok, compose_ok(&pp, plan, cwd, &stderr));
    }
    (ReplyKind::Error, format_rg_error(&stderr, &plan.echo))
}

/// Shapes rg's stdout into the body the harness sees. Plain lines mode
/// writes each file's path once, ending in a colon, with that file's
/// matches under it as `line:text` and context lines as `line-text`;
/// `-l` and `-c` keep their own shapes. Hidden paths are dropped per
/// match, so a hidden file's path line never appears either.
pub fn postprocess(stdout: &str, mode: Mode, hidden: &HiddenSet, cwd: &Path) -> PostProcessed {
    let (payload, stats) = peel_stats(stdout);
    let mut dropped_count = 0usize;
    let mut out_lines: Vec<String> = Vec::new();

    match mode {
        Mode::FilesWithMatches => {
            for piece in payload.split('\0') {
                let path = piece.trim_end_matches(['\n', '\r']);
                if path.is_empty() {
                    continue;
                }
                let abs = resolve_rel(path, cwd);
                if hidden.is_hidden(&abs) {
                    dropped_count += 1;
                    continue;
                }
                out_lines.push(path.to_string());
            }
        }
        Mode::Lines => {
            // The path is written once and every match under it follows as
            // `line:text`, so a file with ten matches doesn't repeat its
            // path ten times. A `--` group separator clears the memory so
            // the next group names its file again.
            let mut last_path: Option<String> = None;
            for line in payload.lines() {
                if line == "--" {
                    out_lines.push("--".to_string());
                    last_path = None;
                    continue;
                }
                if line.is_empty() {
                    continue;
                }
                let Some(nul) = line.find('\0') else {
                    out_lines.push(line.to_string());
                    continue;
                };
                let path = &line[..nul];
                let rest = &line[nul + 1..];
                let abs = resolve_rel(path, cwd);
                if hidden.is_hidden(&abs) {
                    dropped_count += 1;
                    continue;
                }
                if last_path.as_deref() != Some(path) {
                    out_lines.push(format!("{}:", path));
                    last_path = Some(path.to_string());
                }
                out_lines.push(rest.to_string());
            }
        }
        Mode::Count => {
            for line in payload.lines() {
                if line == "--" {
                    out_lines.push("--".to_string());
                    continue;
                }
                if line.is_empty() {
                    continue;
                }
                let Some(nul) = line.find('\0') else {
                    out_lines.push(line.to_string());
                    continue;
                };
                let path = &line[..nul];
                let rest = &line[nul + 1..];
                let abs = resolve_rel(path, cwd);
                if hidden.is_hidden(&abs) {
                    dropped_count += 1;
                    continue;
                }
                out_lines.push(format!("{}:{}", path, rest));
            }
        }
    }

    PostProcessed {
        body: out_lines.join("\n"),
        stats,
        dropped_count,
    }
}

fn resolve_rel(path_str: &str, cwd: &Path) -> PathBuf {
    let p = Path::new(path_str);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        cwd.join(p)
    }
}

fn peel_stats(text: &str) -> (String, Option<Stats>) {
    let mut lines: Vec<&str> = text.split('\n').collect();
    while lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    let mut peel_start = lines.len();
    while peel_start > 0 {
        let cand = lines[peel_start - 1];
        if cand.contains('\0') {
            break;
        }
        if !looks_like_stats_line(cand) {
            break;
        }
        peel_start -= 1;
    }
    if peel_start == lines.len() {
        return (text.to_string(), None);
    }
    let mut stats = Stats::default();
    for line in &lines[peel_start..] {
        parse_stats_line(line, &mut stats);
    }
    let payload = lines[..peel_start].join("\n");
    (payload, Some(stats))
}

fn looks_like_stats_line(line: &str) -> bool {
    let line = line.trim();
    if line.is_empty() || line.contains('\0') {
        return false;
    }
    let numeric_end = line
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .count();
    if numeric_end == 0 {
        return false;
    }
    let mut rest = line[numeric_end..].trim_start();
    if rest.is_empty() {
        return false;
    }
    if rest.starts_with('s') || rest.starts_with('S') {
        if rest.len() > 1
            && rest.chars().nth(1).map(|c| c.is_whitespace()).unwrap_or(false)
        {
            rest = rest[1..].trim_start();
        }
    }
    let lower = rest.to_lowercase();
    const KNOWN: &[&str] = &[
        "matches",
        "matched line",
        "files contained matches",
        "file contained matches",
        "files searched",
        "file searched",
        "bytes printed",
        "bytes searched",
        "seconds",
        "spent searching",
    ];
    KNOWN.iter().any(|p| lower.starts_with(p))
}

fn parse_stats_line(line: &str, stats: &mut Stats) {
    let line = line.trim();
    let numeric_end = line
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .count();
    let num_str: String = line[..numeric_end].chars().filter(|c| *c != ',').collect();
    let Ok(n) = num_str.parse::<u64>() else {
        return;
    };
    let mut rest = line[numeric_end..].trim_start();
    if rest.starts_with('s') || rest.starts_with('S') {
        if rest.len() > 1
            && rest.chars().nth(1).map(|c| c.is_whitespace()).unwrap_or(false)
        {
            rest = rest[1..].trim_start();
        }
    }
    let lower = rest.to_lowercase();
    if lower.starts_with("matches") {
        stats.matches = Some(n);
    } else if lower.starts_with("matched line") {
        stats.matched_lines = Some(n);
    } else if lower.starts_with("files contained matches")
        || lower.starts_with("file contained matches")
    {
        stats.files_with_matches = Some(n);
    } else if lower.starts_with("files searched") || lower.starts_with("file searched") {
        stats.files_searched = Some(n);
    }
}

fn compose_ok(pp: &PostProcessed, plan: &RgPlan, cwd: &Path, stderr: &str) -> String {
    let body_lines: Vec<&str> = pp.body.lines().collect();
    let total_lines = body_lines.len();
    let mut out = String::new();
    let kept = total_lines.min(BODY_CAP);
    for line in &body_lines[..kept] {
        out.push_str(line);
        out.push('\n');
    }
    let mut trailer: Vec<String> = Vec::new();
    trailer.push(format!("[rg: {}]", build_summary(pp, plan, cwd)));
    if total_lines > BODY_CAP {
        trailer.push(format!(
            "[rg: showing the first {} of {} lines; narrow with a path, -t, -g, -m or -l]",
            BODY_CAP, total_lines
        ));
    }
    for note in &plan.notes {
        trailer.push(format!("[rg: {}]", note));
    }
    let stderr_lines: Vec<&str> = stderr
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .take(3)
        .collect();
    if !stderr_lines.is_empty() {
        trailer.push(format!(
            "[rg: some paths couldn't be read, e.g. {}]",
            stderr_lines[0]
        ));
    }
    for line in &trailer {
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn build_summary(pp: &PostProcessed, plan: &RgPlan, cwd: &Path) -> String {
    let cwd_abs = cwd.display();
    let parenthetical = if plan.paths.is_empty() {
        String::new()
    } else {
        format!(" ({})", plan.paths.join(", "))
    };
    let hide_counts = pp.dropped_count > 0;

    if let Some(stats) = &pp.stats {
        let matches = stats.matches.unwrap_or(0);
        let files_with = stats.files_with_matches.unwrap_or(0);
        if matches == 0 {
            if hide_counts {
                return format!("no matches under {}", cwd_abs);
            }
            match stats.files_searched {
                Some(0) => return format!(
                    "no matches; searched 0 files under {}. Nothing was eligible: check -t, -g and the path; rg skips dotfiles and .gitignore'd files unless --hidden / --no-ignore",
                    cwd_abs
                ),
                Some(n) => return format!("no matches; searched {} files under {}", n, cwd_abs),
                None => return format!("no matches under {}", cwd_abs),
            }
        }
        if hide_counts {
            return format!("matches under {}", cwd_abs);
        }
        let searched = match stats.files_searched {
            Some(n) => format!("; searched {} files", n),
            None => String::new(),
        };
        let unit = match plan.mode {
            Mode::Lines => format!("{} matches in {} files", matches, files_with),
            Mode::FilesWithMatches | Mode::Count => {
                format!("{} files with matches", files_with)
            }
        };
        return format!("{}{} under {}{}", unit, searched, cwd_abs, parenthetical);
    }

    let (lines_count, files_count) = body_counts(&pp.body, plan.mode);
    if files_count == 0 {
        return format!("no matches under {}", cwd_abs);
    }
    if hide_counts {
        return format!("matches under {}", cwd_abs);
    }
    let unit = match plan.mode {
        Mode::Lines | Mode::Count => {
            format!("{} matching lines in {} files", lines_count, files_count)
        }
        Mode::FilesWithMatches => format!("{} files with matches", files_count),
    };
    format!("{} under {}{}", unit, cwd_abs, parenthetical)
}

fn body_counts(body: &str, mode: Mode) -> (u64, u64) {
    match mode {
        Mode::Lines => {
            // Shape: a header line ending in ':' names the file, then one
            // `line:text` per match and `line-text` per context line.
            let mut matches = 0u64;
            let mut files = 0u64;
            for line in body.lines() {
                if line == "--" || line.is_empty() {
                    continue;
                }
                let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
                if digits == 0 {
                    if line.ends_with(':') {
                        files += 1;
                    }
                    continue;
                }
                if line[digits..].starts_with(':') {
                    matches += 1;
                }
            }
            (matches, files)
        }
        Mode::FilesWithMatches => {
            let files = body
                .lines()
                .filter(|l| !l.trim().is_empty() && *l != "--")
                .count() as u64;
            (files, files)
        }
        Mode::Count => {
            let mut total = 0u64;
            let mut files = 0u64;
            for line in body.lines() {
                let Some(colon) = line.rfind(':') else { continue };
                if let Ok(n) = line[colon + 1..].parse::<u64>() {
                    total += n;
                    if n > 0 {
                        files += 1;
                    }
                }
            }
            (total, files)
        }
    }
}

fn format_rg_error(stderr: &str, echo: &str) -> String {
    let trimmed = stderr.trim_end();
    let mut out = format!("rg: {}", trimmed);
    if !echo.is_empty() {
        out.push_str("\n(");
        out.push_str(echo);
        out.push(')');
    }
    let lower = trimmed.to_lowercase();
    if lower.contains("regex parse error") {
        out.push_str("\nhint: patterns are regexes; use -F for a literal string");
    } else if lower.contains("unrecognized file type") {
        out.push_str(
            "\nhint: rg type names are like rust, py, js, ts, go, c, cpp, md, toml, json, yaml, sh",
        );
    } else if lower.contains("look-around") || lower.contains("backreference") {
        out.push_str("\nhint: rg's default engine has no look-around or backreferences");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::SystemTime::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let mut p = std::env::temp_dir();
        p.push(format!("zap_rgrun_{}_{}", std::process::id(), nanos));
        fs::create_dir_all(&p).expect("mkdir");
        p
    }

    fn empty() -> HiddenSet {
        HiddenSet::empty()
    }

    fn plan_from(args: &[&str], cwd: &Path, hidden: &HiddenSet) -> RgPlan {
        let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        rg_args::plan(&owned, cwd, hidden).expect("plan should succeed")
    }

    fn rg_available() -> bool {
        Command::new("rg")
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn write_file(dir: &Path, rel: &str, body: &str) {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("mkdir");
        }
        fs::write(&path, body).expect("write");
    }

    // -- pure postprocess ------------------------------------------

    #[test]
    fn lines_simple() {
        let cwd = Path::new("/tmp/x");
        let stdout = "a.rs\042:let x = 1;\n";
        let pp = postprocess(stdout, Mode::Lines, &empty(), cwd);
        assert_eq!(pp.body, "a.rs:\n42:let x = 1;");
        assert!(pp.stats.is_none());
        assert_eq!(pp.dropped_count, 0);
    }

    #[test]
    fn context_line_keeps_hyphen() {
        let cwd = Path::new("/tmp/x");
        let stdout = "a.rs\042-let y = 2;\n";
        let pp = postprocess(stdout, Mode::Lines, &empty(), cwd);
        assert_eq!(pp.body, "a.rs:\n42-let y = 2;");
    }

    #[test]
    fn hyphenated_filename_in_context() {
        let cwd = Path::new("/tmp/x");
        let stdout = "src/my-file.rs\042-let y = 2;\n";
        let pp = postprocess(stdout, Mode::Lines, &empty(), cwd);
        assert_eq!(pp.body, "src/my-file.rs:\n42-let y = 2;");
    }

    #[test]
    fn hidden_line_dropped() {
        let cwd = Path::new("/tmp/x");
        let h = HiddenSet::from_lines(&["/tmp/x/secret".to_string()]);
        let stdout = "secret/a.rs\01:foo\npublic/b.rs\02:bar\n";
        let pp = postprocess(stdout, Mode::Lines, &h, cwd);
        assert_eq!(pp.body, "public/b.rs:\n2:bar");
        assert_eq!(pp.dropped_count, 1);
    }

    #[test]
    fn stats_peeled_from_stdout() {
        let cwd = Path::new("/tmp/x");
        let stdout = "a.rs\042:foo\n\n12 matches\n4 matched lines\n1 files contained matches\n143 files searched\n512 bytes printed\n45678 bytes searched\n0.12s spent searching\n";
        let pp = postprocess(stdout, Mode::Lines, &empty(), cwd);
        assert_eq!(pp.body, "a.rs:\n42:foo");
        let s = pp.stats.expect("stats should peel");
        assert_eq!(s.matches, Some(12));
        assert_eq!(s.matched_lines, Some(4));
        assert_eq!(s.files_with_matches, Some(1));
        assert_eq!(s.files_searched, Some(143));
    }

    #[test]
    fn stats_absent_when_no_block() {
        let cwd = Path::new("/tmp/x");
        let stdout = "a.rs\042:foo\n";
        let pp = postprocess(stdout, Mode::Lines, &empty(), cwd);
        assert!(pp.stats.is_none());
    }

    #[test]
    fn files_mode_simple() {
        let cwd = Path::new("/tmp/x");
        let stdout = "a.rs\0b.rs\0\n";
        let pp = postprocess(stdout, Mode::FilesWithMatches, &empty(), cwd);
        assert_eq!(pp.body, "a.rs\nb.rs");
        assert_eq!(pp.dropped_count, 0);
    }

    #[test]
    fn count_mode_simple() {
        let cwd = Path::new("/tmp/x");
        let stdout = "a.rs\03\nb.rs\02\n";
        let pp = postprocess(stdout, Mode::Count, &empty(), cwd);
        assert_eq!(pp.body, "a.rs:3\nb.rs:2");
    }

    // -- compose_ok ------------------------------------------------

    fn plan_with(mode: Mode, paths: Vec<String>, notes: Vec<String>) -> RgPlan {
        RgPlan {
            flags: vec![],
            patterns: vec!["x".to_string()],
            paths,
            mode,
            notes,
            echo: String::new(),
        }
    }

    #[test]
    fn summary_stats_present_lines() {
        let cwd = Path::new("/abs/cwd");
        let pp = PostProcessed {
            body: "a.rs:\n1:x\nb.rs:\n2:y".to_string(),
            stats: Some(Stats {
                matches: Some(2),
                files_with_matches: Some(2),
                files_searched: Some(50),
                ..Default::default()
            }),
            dropped_count: 0,
        };
        let out = compose_ok(&pp, &plan_with(Mode::Lines, vec![], vec![]), cwd, "");
        assert!(
            out.contains("[rg: 2 matches in 2 files; searched 50 files under /abs/cwd]"),
            "out: {out}"
        );
    }

    #[test]
    fn summary_no_stats_lines() {
        let cwd = Path::new("/abs/cwd");
        let pp = PostProcessed {
            body: "a.rs:\n1:x\nb.rs:\n2:y".to_string(),
            stats: None,
            dropped_count: 0,
        };
        let out = compose_ok(&pp, &plan_with(Mode::Lines, vec![], vec![]), cwd, "");
        assert!(
            out.contains("[rg: 2 matching lines in 2 files under /abs/cwd]"),
            "out: {out}"
        );
    }

    #[test]
    fn nothing_eligible_hint_when_searched_zero() {
        let cwd = Path::new("/abs/cwd");
        let pp = PostProcessed {
            body: String::new(),
            stats: Some(Stats {
                matches: Some(0),
                files_searched: Some(0),
                ..Default::default()
            }),
            dropped_count: 0,
        };
        let out = compose_ok(&pp, &plan_with(Mode::Lines, vec![], vec![]), cwd, "");
        assert!(out.contains("Nothing was eligible"), "out: {out}");
    }

    #[test]
    fn plan_notes_appended() {
        let cwd = Path::new("/abs/cwd");
        let pp = PostProcessed {
            body: "a.rs:\n1:x".to_string(),
            stats: None,
            dropped_count: 0,
        };
        let plan = plan_with(
            Mode::Lines,
            vec![],
            vec!["pattern was read as \"fn main\"".to_string()],
        );
        let out = compose_ok(&pp, &plan, cwd, "");
        assert!(
            out.contains("[rg: pattern was read as"),
            "out: {out}"
        );
    }

    // -- real rg ---------------------------------------------------

    #[test]
    fn real_rg_lines_mode() {
        if !rg_available() {
            return;
        }
        let dir = tmp();
        write_file(&dir, "a.rs", "hello\nworld\n");
        let plan = plan_from(&["world", "."], &dir, &empty());
        let (kind, body) = run_and_shape(&plan, &dir, &empty());
        assert_eq!(kind, ReplyKind::Ok);
        assert!(body.contains("a.rs:2:world"), "body: {body}");
        assert!(body.contains("[rg: "), "trailer missing: {body}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_rg_context_round_trip() {
        if !rg_available() {
            return;
        }
        let dir = tmp();
        write_file(&dir, "a.rs", "line1\nline2\nMATCH\nline4\nline5\n");
        let plan = plan_from(&["-C", "1", "MATCH", "."], &dir, &empty());
        let (kind, body) = run_and_shape(&plan, &dir, &empty());
        assert_eq!(kind, ReplyKind::Ok);
        assert!(body.contains("a.rs:\n3:MATCH"), "body: {body}");
        assert!(body.contains("2-line2"), "context missing: {body}");
        assert!(body.contains("4-line4"), "context missing: {body}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_rg_files_mode() {
        if !rg_available() {
            return;
        }
        let dir = tmp();
        write_file(&dir, "a.rs", "MATCH\nx\n");
        write_file(&dir, "b.rs", "MATCH\n");
        write_file(&dir, "c.rs", "no\n");
        let plan = plan_from(&["-l", "MATCH", "."], &dir, &empty());
        let (kind, body) = run_and_shape(&plan, &dir, &empty());
        assert_eq!(kind, ReplyKind::Ok);
        assert!(body.contains("a.rs"), "body: {body}");
        assert!(body.contains("b.rs"), "body: {body}");
        assert!(!body.contains("c.rs"), "c.rs should not match: {body}");
        assert!(!body.contains("files searched"), "stats leaked: {body}");
        assert!(!body.contains("matched lines"), "stats leaked: {body}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_rg_count_mode() {
        if !rg_available() {
            return;
        }
        let dir = tmp();
        write_file(&dir, "a.rs", "MATCH\nMATCH\n");
        write_file(&dir, "b.rs", "MATCH\n");
        let plan = plan_from(&["-c", "MATCH", "."], &dir, &empty());
        let (kind, body) = run_and_shape(&plan, &dir, &empty());
        assert_eq!(kind, ReplyKind::Ok);
        assert!(body.contains("a.rs:2"), "body: {body}");
        assert!(body.contains("b.rs:1"), "body: {body}");
        assert!(!body.contains("files searched"), "stats leaked: {body}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_rg_hidden_excluded_with_star_glob() {
        if !rg_available() {
            return;
        }
        let dir = tmp();
        write_file(&dir, "public/a.rs", "SECRET\n");
        write_file(&dir, "secret/b.rs", "SECRET\n");
        let hidden = HiddenSet::from_lines(&[dir.join("secret").display().to_string()]);
        let plan = plan_from(&["-g", "*", "SECRET", "."], &dir, &hidden);
        let (kind, body) = run_and_shape(&plan, &dir, &hidden);
        assert_eq!(kind, ReplyKind::Ok);
        assert!(body.contains("public/a.rs"), "body: {body}");
        assert!(!body.contains("secret/b.rs"), "hidden leaked: {body}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_rg_hidden_excluded_with_name_glob() {
        if !rg_available() {
            return;
        }
        let dir = tmp();
        write_file(&dir, "a.rs", "SECRET\n");
        write_file(&dir, ".env", "SECRET\n");
        let hidden = HiddenSet::from_lines(&[".env".to_string()]);
        let plan = plan_from(&["-g", ".env", "SECRET", "."], &dir, &hidden);
        let (kind, body) = run_and_shape(&plan, &dir, &hidden);
        assert_eq!(kind, ReplyKind::Ok);
        assert!(!body.contains(".env"), "hidden leaked: {body}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_rg_no_stderr_leaks_into_body() {
        if !rg_available() {
            return;
        }
        let dir = tmp();
        write_file(&dir, "a.rs", "MATCH\n");
        let plan = plan_from(&["MATCH", "."], &dir, &empty());
        let (_, body) = run_and_shape(&plan, &dir, &empty());
        for line in body.lines() {
            if line.starts_with("[rg: ") && line.ends_with(']') {
                continue;
            }
            assert!(!line.starts_with("rg:"), "stderr leaked: {line}");
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
