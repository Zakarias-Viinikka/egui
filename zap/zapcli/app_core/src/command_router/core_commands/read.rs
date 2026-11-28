//! read <path>... [A:B] — print a numbered line range from one or more
//! files. One streaming pass per file; the range token may appear
//! anywhere among the arguments and applies to every file. Reads are
//! peek-and-copy like head/tail: the scrollback marks them skip_copy,
//! and the same text lands on the clipboard with errors included.

use super::super::{Line, Outcome, Session};
use super::cat::{list_entries, nearest_existing};
use crate::general_util::path_parsing::resolve;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

const MAX_OUTPUT_LINES: usize = 2000;
const MAX_LINE_CHARS: usize = 4000;
const BINARY_PROBE_BYTES: usize = 8 * 1024;
const LIST_CAP: usize = 20;

pub fn run(args: &[&str], session: &Session) -> Outcome {
    let hidden = zap_wire::hidden::HiddenSet::load();
    run_with(args, session, &hidden)
}

pub(crate) fn run_with(
    args: &[&str],
    session: &Session,
    hidden: &zap_wire::hidden::HiddenSet,
) -> Outcome {
    let parsed = match parse_args(args) {
        Ok(p) => p,
        Err(e) => return Outcome::Print(vec![Line::error(e)]),
    };
    let mut out: Vec<Line> = Vec::new();
    let mut cap_hit = false;
    let mut unread: Vec<String> = Vec::new();
    let mut shown_listing_for_missing = false;
    let mut hint_needed = false;

    'outer: for raw in &parsed.paths {
        if cap_hit {
            unread.push(raw.clone());
            continue;
        }
        let path = resolve(raw, &session.cwd);
        if let Some(msg) = hidden.refusal(&path) {
            if !push(&mut out, &mut cap_hit, Line::error(msg)) {
                continue 'outer;
            }
            continue;
        }
        match std::fs::metadata(&path) {
            Ok(m) if m.is_dir() => {
                let line =
                    Line::error(format!("read: {}: is a directory", path.display()));
                if !push(&mut out, &mut cap_hit, line) {
                    continue 'outer;
                }
                continue;
            }
            Ok(_) => {}
            Err(_) => {
                let line =
                    Line::error(format!("read: couldn't read {}", path.display()));
                if !push(&mut out, &mut cap_hit, line) {
                    continue 'outer;
                }
                if !shown_listing_for_missing {
                    if let Some(parent) = nearest_existing(&path) {
                        let line = Line::error(format!(
                            "nearest existing parent: {}",
                            parent.display()
                        ));
                        if !push(&mut out, &mut cap_hit, line) {
                            continue 'outer;
                        }
                        for name in list_entries(&parent, LIST_CAP) {
                            let line = Line::error(format!("  {name}"));
                            if !push(&mut out, &mut cap_hit, line) {
                                continue 'outer;
                            }
                        }
                    } else {
                        if !push(
                            &mut out,
                            &mut cap_hit,
                            Line::error("no existing parent found."),
                        ) {
                            continue 'outer;
                        }
                    }
                    shown_listing_for_missing = true;
                }
                if is_digits_hint_token(raw) {
                    hint_needed = true;
                }
                continue;
            }
        }
        match probe_binary(&path) {
            Ok(true) => {
                let line =
                    Line::error(format!("read: {}: binary file", path.display()));
                if !push(&mut out, &mut cap_hit, line) {
                    continue 'outer;
                }
                continue;
            }
            Ok(false) => {}
            Err(e) => {
                if !push(&mut out, &mut cap_hit, Line::error(e)) {
                    continue 'outer;
                }
                continue;
            }
        }
        let (start, end) = resolve_range(parsed.range);
        let (kept, total) = {
            let file = match std::fs::File::open(&path) {
                Ok(f) => f,
                Err(e) => {
                    let line = Line::error(format!("read: {}: {e}", path.display()));
                    if !push(&mut out, &mut cap_hit, line) {
                        continue 'outer;
                    }
                    continue;
                }
            };
            match read_slice(&mut BufReader::new(file), start, end) {
                Ok(v) => v,
                Err(e) => {
                    let line = Line::error(format!("read: {}: {e}", path.display()));
                    if !push(&mut out, &mut cap_hit, line) {
                        continue 'outer;
                    }
                    continue;
                }
            }
        };
        if total == 0 {
            if !out.is_empty() {
                if !push(&mut out, &mut cap_hit, Line::peek("")) {
                    continue 'outer;
                }
            }
            let line = Line::peek(format!("=== {} (empty file) ===", path.display()));
            if !push(&mut out, &mut cap_hit, line) {
                continue 'outer;
            }
            continue;
        }
        if start > total {
            let line = Line::error(format!(
                "read: {} has only {} lines (asked for {})",
                path.display(),
                total,
                range_text(parsed.range)
            ));
            if !push(&mut out, &mut cap_hit, line) {
                continue 'outer;
            }
            continue;
        }
        let clamped_end = end.min(total);
        if !out.is_empty() {
            if !push(&mut out, &mut cap_hit, Line::peek("")) {
                continue 'outer;
            }
        }
        let header = Line::peek(format!(
            "=== {} (lines {}-{} of {}) ===",
            path.display(),
            start,
            clamped_end,
            total
        ));
        if !push(&mut out, &mut cap_hit, header) {
            continue 'outer;
        }
        let width = clamped_end.to_string().len();
        for (idx, text) in kept.iter().enumerate() {
            let n = start + idx;
            let line = format!("{:>width$}: {}", n, truncate_line(text), width = width);
            if !push(&mut out, &mut cap_hit, Line::peek(line)) {
                continue 'outer;
            }
        }
    }

    if hint_needed {
        out.push(Line::error(
            "read: if these are line numbers, write them as one argument: read <file> 40:75",
        ));
    }
    if cap_hit {
        let note = if unread.is_empty() {
            format!(
                "... output truncated at {} lines; ask for a narrower range",
                MAX_OUTPUT_LINES
            )
        } else {
            format!(
                "... output truncated at {} lines; not read: {}; ask for a narrower range",
                MAX_OUTPUT_LINES,
                unread.join(", ")
            )
        };
        out.push(Line::peek(note));
    }

    let text: String = out
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    Outcome::PeekAndCopy { lines: out, text }
}

fn push(out: &mut Vec<Line>, cap_hit: &mut bool, line: Line) -> bool {
    if *cap_hit {
        return false;
    }
    if out.len() >= MAX_OUTPUT_LINES {
        *cap_hit = true;
        return false;
    }
    out.push(line);
    true
}

fn probe_binary(path: &Path) -> Result<bool, String> {
    let mut file =
        std::fs::File::open(path).map_err(|e| format!("read: {}: {e}", path.display()))?;
    let mut buf = [0u8; 4096];
    let mut probe: Vec<u8> = Vec::with_capacity(BINARY_PROBE_BYTES);
    loop {
        if probe.len() >= BINARY_PROBE_BYTES {
            break;
        }
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("read: {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        probe.extend_from_slice(&buf[..n]);
    }
    Ok(probe.contains(&0u8))
}

fn read_slice<R: BufRead>(
    reader: &mut R,
    start: usize,
    end: usize,
) -> std::io::Result<(Vec<String>, usize)> {
    let mut total = 0usize;
    let mut kept: Vec<String> = Vec::new();
    let mut buf: Vec<u8> = Vec::new();
    loop {
        buf.clear();
        let n = reader.read_until(b'\n', &mut buf)?;
        if n == 0 {
            break;
        }
        total += 1;
        if total >= start && total <= end && kept.len() < MAX_OUTPUT_LINES {
            let mut s = String::from_utf8_lossy(&buf).into_owned();
            if s.ends_with('\n') {
                s.pop();
            }
            if s.ends_with('\r') {
                s.pop();
            }
            kept.push(s);
        }
    }
    Ok((kept, total))
}

fn resolve_range(range: Option<(Option<usize>, Option<usize>)>) -> (usize, usize) {
    match range {
        None => (1, usize::MAX),
        Some((s, e)) => (s.unwrap_or(1), e.unwrap_or(usize::MAX)),
    }
}

fn range_text(range: Option<(Option<usize>, Option<usize>)>) -> String {
    match range {
        None => "(whole file)".to_string(),
        Some((s, e)) => {
            let s = s.map(|n| n.to_string()).unwrap_or_default();
            let e = e.map(|n| n.to_string()).unwrap_or_default();
            format!("{s}:{e}")
        }
    }
}

struct ReadArgs {
    paths: Vec<String>,
    range: Option<(Option<usize>, Option<usize>)>,
}

fn parse_args(args: &[&str]) -> Result<ReadArgs, String> {
    let mut paths: Vec<String> = Vec::new();
    let mut range: Option<(Option<usize>, Option<usize>)> = None;
    for tok in args {
        if tok.is_empty() {
            continue;
        }
        if tok.starts_with('-') {
            return Err(format!(
                "read: unsupported option {tok}. usage: read <path>... [A:B]"
            ));
        }
        if let Some(res) = parse_range_token(tok) {
            if range.is_some() {
                return Err("read: only one range allowed".to_string());
            }
            range = Some(res?);
            continue;
        }
        paths.push(tok.to_string());
    }
    if paths.is_empty() {
        return Err("read: missing file".to_string());
    }
    Ok(ReadArgs { paths, range })
}

fn parse_range_token(tok: &str) -> Option<Result<(Option<usize>, Option<usize>), String>> {
    let colon = tok.find(':')?;
    if tok[colon + 1..].contains(':') {
        return None;
    }
    let a = &tok[..colon];
    let b = &tok[colon + 1..];
    let a_ok = a.is_empty() || a.chars().all(|c| c.is_ascii_digit());
    let b_ok = b.is_empty() || b.chars().all(|c| c.is_ascii_digit());
    if !a_ok || !b_ok {
        return None;
    }
    if a.is_empty() && b.is_empty() {
        return None;
    }
    let start = if a.is_empty() {
        None
    } else {
        match a.parse::<usize>() {
            Ok(0) => return Some(Err("read: lines are 1-based".to_string())),
            Ok(n) => Some(n),
            Err(_) => return Some(Err(format!("read: bad range {tok}"))),
        }
    };
    let end = if b.is_empty() {
        None
    } else {
        match b.parse::<usize>() {
            Ok(n) => Some(n),
            Err(_) => return Some(Err(format!("read: bad range {tok}"))),
        }
    };
    if let (Some(s), Some(e)) = (start, end) {
        if e < s {
            return Some(Err(format!("read: end before start in {tok}")));
        }
    }
    Some(Ok((start, end)))
}

fn is_digits_hint_token(tok: &str) -> bool {
    !tok.is_empty()
        && tok
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ',' | '-' | ':'))
}

fn truncate_line(s: &str) -> String {
    if s.chars().count() <= MAX_LINE_CHARS {
        return s.to_string();
    }
    let mut out: String = s.chars().take(MAX_LINE_CHARS).collect();
    out.push_str("...");
    out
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
        p.push(format!("zap_read_{}_{}", std::process::id(), nanos));
        fs::create_dir_all(&p).expect("mkdir");
        p
    }

    fn sess(cwd: PathBuf) -> Session {
        Session {
            cwd,
            pending_chain_repair: None,
            pending_chain_input: None,
        }
    }

    fn write(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("mkdir");
        }
        fs::write(path, content).expect("write");
    }

    fn extract_text(outcome: &Outcome) -> &str {
        match outcome {
            Outcome::PeekAndCopy { text, .. } => text.as_str(),
            _ => panic!("expected PeekAndCopy"),
        }
    }

    #[test]
    fn parse_range_first() {
        let p = parse_args(&["1:5", "foo.rs"]).unwrap();
        assert_eq!(p.paths, vec!["foo.rs".to_string()]);
        assert_eq!(p.range, Some((Some(1), Some(5))));
    }

    #[test]
    fn parse_range_last() {
        let p = parse_args(&["foo.rs", "10:20"]).unwrap();
        assert_eq!(p.paths, vec!["foo.rs".to_string()]);
        assert_eq!(p.range, Some((Some(10), Some(20))));
    }

    #[test]
    fn parse_range_middle() {
        let p = parse_args(&["a.rs", "40:75", "b.rs"]).unwrap();
        assert_eq!(p.paths, vec!["a.rs".to_string(), "b.rs".to_string()]);
        assert_eq!(p.range, Some((Some(40), Some(75))));
    }

    #[test]
    fn parse_range_open_start() {
        let p = parse_args(&[":20", "x"]).unwrap();
        assert_eq!(p.range, Some((None, Some(20))));
    }

    #[test]
    fn parse_range_open_end() {
        let p = parse_args(&["5:", "x"]).unwrap();
        assert_eq!(p.range, Some((Some(5), None)));
    }

    #[test]
    fn parse_range_single_line() {
        let p = parse_args(&["3:3", "x"]).unwrap();
        assert_eq!(p.range, Some((Some(3), Some(3))));
    }

    #[test]
    fn parse_two_ranges_errors() {
        let e = parse_args(&["1:2", "x", "3:4"]).unwrap_err();
        assert!(e.contains("only one range"), "got: {e}");
    }

    #[test]
    fn parse_dash_errors() {
        let e = parse_args(&["-x", "foo"]).unwrap_err();
        assert!(e.contains("unsupported option"), "got: {e}");
    }

    #[test]
    fn parse_no_paths_errors() {
        let e = parse_args(&[]).unwrap_err();
        assert!(e.contains("missing file"), "got: {e}");
        let e2 = parse_args(&["1:5"]).unwrap_err();
        assert!(e2.contains("missing file"), "got: {e2}");
    }

    #[test]
    fn parse_zero_start_errors() {
        let e = parse_args(&["0:5", "foo"]).unwrap_err();
        assert!(e.contains("1-based"), "got: {e}");
    }

    #[test]
    fn parse_end_before_start_errors() {
        let e = parse_args(&["5:3", "foo"]).unwrap_err();
        assert!(e.contains("end before start"), "got: {e}");
    }

    #[test]
    fn read_slice_basic() {
        let src = "a\nb\nc\nd\n";
        let mut cur = std::io::Cursor::new(src.as_bytes());
        let (kept, total) = read_slice(&mut cur, 2, 3).unwrap();
        assert_eq!(kept, vec!["b".to_string(), "c".to_string()]);
        assert_eq!(total, 4);
    }

    #[test]
    fn read_slice_no_trailing_newline_counts() {
        let src = "one\ntwo\nthree";
        let mut cur = std::io::Cursor::new(src.as_bytes());
        let (kept, total) = read_slice(&mut cur, 1, 100).unwrap();
        assert_eq!(
            kept,
            vec![
                "one".to_string(),
                "two".to_string(),
                "three".to_string()
            ]
        );
        assert_eq!(total, 3);
    }

    #[test]
    fn read_slice_strips_crlf() {
        let src = "a\r\nb\r\n";
        let mut cur = std::io::Cursor::new(src.as_bytes());
        let (kept, _) = read_slice(&mut cur, 1, 10).unwrap();
        assert_eq!(kept, vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn read_slice_clamps_end() {
        let src = "a\nb\n";
        let mut cur = std::io::Cursor::new(src.as_bytes());
        let (kept, total) = read_slice(&mut cur, 1, 100).unwrap();
        assert_eq!(kept.len(), 2);
        assert_eq!(total, 2);
    }

    #[test]
    fn read_slice_start_past_end() {
        let src = "a\nb\n";
        let mut cur = std::io::Cursor::new(src.as_bytes());
        let (kept, total) = read_slice(&mut cur, 10, 20).unwrap();
        assert!(kept.is_empty());
        assert_eq!(total, 2);
    }

    #[test]
    fn run_whole_file() {
        let dir = tmp();
        let f = dir.join("a.rs");
        write(&f, "x\ny\nz\n");
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(&[f.to_str().unwrap()], &sess(dir.clone()), &hidden);
        let text = extract_text(&out);
        assert!(text.contains("lines 1-3 of 3"), "got: {text}");
        assert!(text.contains("1: x"), "got: {text}");
        assert!(text.contains("2: y"), "got: {text}");
        assert!(text.contains("3: z"), "got: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_range_middle() {
        let dir = tmp();
        let f = dir.join("a.rs");
        let content: String = (1..=20).map(|n| format!("line{n}\n")).collect();
        write(&f, &content);
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(
            &[f.to_str().unwrap(), "10:12"],
            &sess(dir.clone()),
            &hidden,
        );
        let text = extract_text(&out);
        assert!(text.contains("lines 10-12 of 20"), "got: {text}");
        assert!(text.contains("10: line10"), "got: {text}");
        assert!(text.contains("12: line12"), "got: {text}");
        assert!(!text.contains("line13"), "should not have line 13: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_start_past_end() {
        let dir = tmp();
        let f = dir.join("a.rs");
        write(&f, "a\nb\nc\n");
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(
            &[f.to_str().unwrap(), "10:20"],
            &sess(dir.clone()),
            &hidden,
        );
        let text = extract_text(&out);
        assert!(text.contains("has only 3 lines"), "got: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_empty_file() {
        let dir = tmp();
        let f = dir.join("a.rs");
        write(&f, "");
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(&[f.to_str().unwrap()], &sess(dir.clone()), &hidden);
        let text = extract_text(&out);
        assert!(text.contains("(empty file)"), "got: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_no_trailing_newline_counts() {
        let dir = tmp();
        let f = dir.join("a.rs");
        write(&f, "one\ntwo");
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(&[f.to_str().unwrap()], &sess(dir.clone()), &hidden);
        let text = extract_text(&out);
        assert!(text.contains("lines 1-2 of 2"), "got: {text}");
        assert!(text.contains("1: one"), "got: {text}");
        assert!(text.contains("2: two"), "got: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_crlf_strips_cr() {
        let dir = tmp();
        let f = dir.join("a.rs");
        write(&f, "x\r\ny\r\n");
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(&[f.to_str().unwrap()], &sess(dir.clone()), &hidden);
        let text = extract_text(&out);
        assert!(!text.contains('\r'), "CR should be stripped: {text:?}");
        assert!(text.contains("1: x"), "got: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_multifile_blank_between() {
        let dir = tmp();
        let a = dir.join("a.rs");
        let b = dir.join("b.rs");
        write(&a, "A1\nA2\n");
        write(&b, "B1\nB2\n");
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(
            &[a.to_str().unwrap(), b.to_str().unwrap()],
            &sess(dir.clone()),
            &hidden,
        );
        let text = extract_text(&out);
        let header_count = text.lines().filter(|l| l.starts_with("=== ")).count();
        assert_eq!(header_count, 2, "got: {text}");
        let lines: Vec<&str> = text.lines().collect();
        let b_idx = lines
            .iter()
            .position(|l| l.starts_with("=== ") && l.contains("b.rs"));
        assert!(b_idx.is_some(), "got: {text}");
        assert_eq!(lines[b_idx.unwrap() - 1], "", "got: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_missing_file_with_digits_hint() {
        let dir = tmp();
        let f = dir.join("a.rs");
        write(&f, "x\n");
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(
            &[f.to_str().unwrap(), "40", "75"],
            &sess(dir.clone()),
            &hidden,
        );
        let text = extract_text(&out);
        assert!(text.contains("couldn't read"), "got: {text}");
        assert!(text.contains("write them as one argument"), "got: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_missing_file_without_hint() {
        let dir = tmp();
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(&["/nonexistent/path/xyz"], &sess(dir.clone()), &hidden);
        let text = extract_text(&out);
        assert!(text.contains("couldn't read"), "got: {text}");
        assert!(!text.contains("write them as one argument"), "got: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_directory_errors() {
        let dir = tmp();
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(&[dir.to_str().unwrap()], &sess(dir.clone()), &hidden);
        let text = extract_text(&out);
        assert!(text.contains("is a directory"), "got: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_binary_refused() {
        let dir = tmp();
        let f = dir.join("bin");
        fs::write(&f, [0x00u8, 0x01, 0x02, 0xFF]).expect("write");
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(&[f.to_str().unwrap()], &sess(dir.clone()), &hidden);
        let text = extract_text(&out);
        assert!(text.contains("binary file"), "got: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_hidden_refused() {
        let dir = tmp();
        let secret = dir.join("secret");
        fs::create_dir_all(&secret).expect("mkdir");
        let inner = secret.join("x.txt");
        write(&inner, "x\n");
        let hidden =
            zap_wire::hidden::HiddenSet::from_lines(&[secret.display().to_string()]);
        let out = run_with(&[inner.to_str().unwrap()], &sess(dir.clone()), &hidden);
        let text = extract_text(&out);
        assert!(
            text.contains("deliberately hidden by the user:"),
            "got: {text}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_gutter_width_from_shown_end() {
        let dir = tmp();
        let f = dir.join("a.rs");
        let content: String = (1..=143).map(|n| format!("line{n}\n")).collect();
        write(&f, &content);
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(
            &[f.to_str().unwrap(), "40:75"],
            &sess(dir.clone()),
            &hidden,
        );
        let text = extract_text(&out);
        assert!(text.contains("\n40: line40"), "got: {text}");
        assert!(text.contains("\n75: line75"), "got: {text}");
        assert!(!text.contains("\n 40:"), "gutter too wide: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_gutter_width_whole_file() {
        let dir = tmp();
        let f = dir.join("a.rs");
        let content: String = (1..=143).map(|n| format!("line{n}\n")).collect();
        write(&f, &content);
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(&[f.to_str().unwrap()], &sess(dir.clone()), &hidden);
        let text = extract_text(&out);
        assert!(text.contains("  1: line1"), "got: {text}");
        assert!(text.contains("143: line143"), "got: {text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_cap_hits_and_names_unread_files() {
        let dir = tmp();
        let content: String = (1..=1500).map(|n| format!("L{n}\n")).collect();
        let f1 = dir.join("a.rs");
        let f2 = dir.join("b.rs");
        let f3 = dir.join("c.rs");
        write(&f1, &content);
        write(&f2, &content);
        write(&f3, &content);
        let hidden = zap_wire::hidden::HiddenSet::empty();
        let out = run_with(
            &[
                f1.to_str().unwrap(),
                f2.to_str().unwrap(),
                f3.to_str().unwrap(),
            ],
            &sess(dir.clone()),
            &hidden,
        );
        let text = extract_text(&out);
        let line_count = text.lines().count();
        assert!(
            line_count <= MAX_OUTPUT_LINES + 1,
            "got {line_count} lines, cap {} + 1 note",
            MAX_OUTPUT_LINES
        );
        assert!(text.contains("output truncated"), "got: {text}");
        assert!(text.contains("not read:"), "got: {text}");
        assert!(text.contains("c.rs"), "should name c.rs as unread: {text}");
        let _ = fs::remove_dir_all(&dir);
    }
}
