//! Pure token parse. No filesystem access; nothing here knows about
//! flags being applied to a real ripgrep process.

use super::flag_table::{
    extended_err, find_long_row, mutual_exclusive, recursive_err, supported_list, FlagKind,
    FlagRow, TakeValue,
};
use super::types::{Mode, RgFlag};

#[derive(Debug)]
pub(crate) struct ParsedTokens {
    pub(crate) flags: Vec<RgFlag>,
    pub(crate) patterns_from_e: Vec<String>,
    pub(crate) positionals: Vec<String>,
    pub(crate) mode: Mode,
    pub(crate) had_e: bool,
}

pub(crate) fn parse_tokens(args: &[String]) -> Result<ParsedTokens, String> {
    let mut out = ParsedTokens {
        flags: Vec::new(),
        patterns_from_e: Vec::new(),
        positionals: Vec::new(),
        mode: Mode::Lines,
        had_e: false,
    };
    let mut saw_l = false;
    let mut saw_c = false;
    let mut end_of_flags = false;
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        if end_of_flags {
            out.positionals.push(arg.clone());
            i += 1;
            continue;
        }
        if arg == "--" {
            end_of_flags = true;
            i += 1;
            continue;
        }
        if arg == "-" {
            out.positionals.push(arg.clone());
            i += 1;
            continue;
        }
        if let Some(rest) = arg.strip_prefix("--") {
            i = parse_long(rest, args, i, &mut out, &mut saw_l, &mut saw_c)?;
            continue;
        }
        if arg.len() > 1 && arg.starts_with('-') {
            i = parse_short(&arg[1..], args, i, &mut out, &mut saw_l, &mut saw_c)?;
            continue;
        }
        out.positionals.push(arg.clone());
        i += 1;
    }
    if saw_l && saw_c {
        return Err(mutual_exclusive());
    }
    Ok(out)
}

fn parse_long(
    rest: &str,
    args: &[String],
    start_i: usize,
    out: &mut ParsedTokens,
    saw_l: &mut bool,
    saw_c: &mut bool,
) -> Result<usize, String> {
    let (name, attached) = match rest.find('=') {
        Some(eq) => (&rest[..eq], Some(rest[eq + 1..].to_string())),
        None => (rest, None),
    };
    let row = find_long_row(name)
        .ok_or_else(|| format!("rg: unsupported flag --{name}. supported: {}", supported_list()))?;
    let i = start_i;
    match row.takes_value {
        TakeValue::None => {
            if attached.is_some() {
                return Err(format!("rg: --{name} doesn't take a value"));
            }
            match row.kind {
                FlagKind::RejectRecursive => return Err(recursive_err()),
                FlagKind::Boolean => out.flags.push(RgFlag { long: row.long, value: None }),
                FlagKind::OutputFilesWithMatches => {
                    *saw_l = true;
                    out.mode = Mode::FilesWithMatches;
                    out.flags.push(RgFlag { long: row.long, value: None });
                }
                FlagKind::OutputCount => {
                    *saw_c = true;
                    out.mode = Mode::Count;
                    out.flags.push(RgFlag { long: row.long, value: None });
                }
                FlagKind::Ignored => {}
            }
            Ok(i + 1)
        }
        TakeValue::Text => {
            let (val, next_i) = take_long_value(attached, args, i, name)?;
            out.had_e = true;
            out.patterns_from_e.push(val);
            Ok(next_i)
        }
        TakeValue::Number => {
            let (val, next_i) = take_long_value(attached, args, i, name)?;
            let label = short_label(row);
            validate_number(&label, &val)?;
            out.flags.push(RgFlag { long: row.long, value: Some(val) });
            Ok(next_i)
        }
        TakeValue::Word => {
            let (val, next_i) = take_long_value(attached, args, i, name)?;
            out.flags.push(RgFlag { long: row.long, value: Some(val) });
            Ok(next_i)
        }
    }
}

fn take_long_value(
    attached: Option<String>,
    args: &[String],
    i: usize,
    name: &str,
) -> Result<(String, usize), String> {
    if let Some(v) = attached {
        return Ok((v, i + 1));
    }
    let v = args
        .get(i + 1)
        .cloned()
        .ok_or_else(|| format!("rg: --{name} needs a value"))?;
    Ok((v, i + 2))
}

fn parse_short(
    cluster: &str,
    args: &[String],
    start_i: usize,
    out: &mut ParsedTokens,
    saw_l: &mut bool,
    saw_c: &mut bool,
) -> Result<usize, String> {
    let chars: Vec<char> = cluster.chars().collect();
    let i = start_i;
    let mut pos = 0usize;
    while pos < chars.len() {
        let c = chars[pos];
        match c {
            'i' => { out.flags.push(RgFlag { long: "ignore-case", value: None }); pos += 1; }
            's' => { out.flags.push(RgFlag { long: "case-sensitive", value: None }); pos += 1; }
            'S' => { out.flags.push(RgFlag { long: "smart-case", value: None }); pos += 1; }
            'w' => { out.flags.push(RgFlag { long: "word-regexp", value: None }); pos += 1; }
            'x' => { out.flags.push(RgFlag { long: "line-regexp", value: None }); pos += 1; }
            'F' => { out.flags.push(RgFlag { long: "fixed-strings", value: None }); pos += 1; }
            'v' => { out.flags.push(RgFlag { long: "invert-match", value: None }); pos += 1; }
            'U' => { out.flags.push(RgFlag { long: "multiline", value: None }); pos += 1; }
            'n' | 'H' => { pos += 1; }
            'l' => {
                *saw_l = true;
                out.mode = Mode::FilesWithMatches;
                out.flags.push(RgFlag { long: "files-with-matches", value: None });
                pos += 1;
            }
            'c' => {
                *saw_c = true;
                out.mode = Mode::Count;
                out.flags.push(RgFlag { long: "count", value: None });
                pos += 1;
            }
            'r' | 'R' => return Err(recursive_err()),
            'E' => return Err(extended_err()),
            'e' | 'A' | 'B' | 'C' | 'm' | 't' | 'T' | 'g' => {
                let attached: String = chars[pos + 1..].iter().collect();
                let (val, next_i) = if !attached.is_empty() {
                    (attached, i + 1)
                } else {
                    let v = args
                        .get(i + 1)
                        .cloned()
                        .ok_or_else(|| format!("rg: -{c} needs a value"))?;
                    (v, i + 2)
                };
                apply_value_flag(c, val, out)?;
                return Ok(next_i);
            }
            _ => {
                return Err(format!(
                    "rg: unsupported flag -{c}. supported: {}",
                    supported_list()
                ));
            }
        }
    }
    Ok(i + 1)
}

fn apply_value_flag(c: char, val: String, out: &mut ParsedTokens) -> Result<(), String> {
    match c {
        'e' => {
            out.had_e = true;
            out.patterns_from_e.push(val);
        }
        'A' => { validate_number("A", &val)?; out.flags.push(RgFlag { long: "after-context", value: Some(val) }); }
        'B' => { validate_number("B", &val)?; out.flags.push(RgFlag { long: "before-context", value: Some(val) }); }
        'C' => { validate_number("C", &val)?; out.flags.push(RgFlag { long: "context", value: Some(val) }); }
        'm' => { validate_number("m", &val)?; out.flags.push(RgFlag { long: "max-count", value: Some(val) }); }
        't' => { out.flags.push(RgFlag { long: "type", value: Some(val) }); }
        'T' => { out.flags.push(RgFlag { long: "type-not", value: Some(val) }); }
        'g' => { out.flags.push(RgFlag { long: "glob", value: Some(val) }); }
        _ => unreachable!(),
    }
    Ok(())
}

fn validate_number(flag: &str, val: &str) -> Result<(), String> {
    if val.is_empty() || !val.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("rg: -{flag} needs a number, got {val}"));
    }
    Ok(())
}

fn short_label(row: &FlagRow) -> String {
    match row.short {
        Some(c) => c.to_string(),
        None => row.long.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_booleans_and_cluster() {
        let a: Vec<String> = ["-i", "-iwx"].iter().map(|s| s.to_string()).collect();
        let p = parse_tokens(&a).unwrap();
        assert_eq!(
            p.flags,
            vec![
                RgFlag { long: "ignore-case", value: None },
                RgFlag { long: "ignore-case", value: None },
                RgFlag { long: "word-regexp", value: None },
                RgFlag { long: "line-regexp", value: None },
            ]
        );
    }

    #[test]
    fn short_attached_and_separate_values() {
        let a: Vec<String> = ["-C3", "-B", "2"].iter().map(|s| s.to_string()).collect();
        let p = parse_tokens(&a).unwrap();
        assert_eq!(
            p.flags,
            vec![
                RgFlag { long: "context", value: Some("3".into()) },
                RgFlag { long: "before-context", value: Some("2".into()) },
            ]
        );
    }

    #[test]
    fn long_eq_and_space_values() {
        let a: Vec<String> = ["--context=3", "--type", "rust"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let p = parse_tokens(&a).unwrap();
        assert_eq!(
            p.flags,
            vec![
                RgFlag { long: "context", value: Some("3".into()) },
                RgFlag { long: "type", value: Some("rust".into()) },
            ]
        );
    }

    #[test]
    fn lone_dash_and_double_dash() {
        let a: Vec<String> = ["--", "-i", "-"].iter().map(|s| s.to_string()).collect();
        let p = parse_tokens(&a).unwrap();
        assert_eq!(p.flags.len(), 0);
        assert_eq!(p.positionals, vec!["-i", "-"]);
    }

    #[test]
    fn glob_order_preserved() {
        let a: Vec<String> = ["-e", "x", "-g", "a", "--glob=b", "--glob", "c"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let p = parse_tokens(&a).unwrap();
        let globs: Vec<String> = p
            .flags
            .iter()
            .filter(|f| f.long == "glob")
            .map(|f| f.value.clone().unwrap())
            .collect();
        assert_eq!(globs, vec!["a", "b", "c"]);
    }

    #[test]
    fn unknown_flag_lists_supported() {
        let a: Vec<String> = ["--follow", "x"].iter().map(|s| s.to_string()).collect();
        let e = parse_tokens(&a).unwrap_err();
        assert!(e.contains("unsupported flag --follow"), "got: {e}");
        assert!(e.contains("supported:"), "got: {e}");
        let a2: Vec<String> = ["-z", "x"].iter().map(|s| s.to_string()).collect();
        let e2 = parse_tokens(&a2).unwrap_err();
        assert!(e2.contains("unsupported flag -z"), "got: {e2}");
    }

    #[test]
    fn recursive_and_extended_hints() {
        let a: Vec<String> = ["-r", "x"].iter().map(|s| s.to_string()).collect();
        let e = parse_tokens(&a).unwrap_err();
        assert!(e.contains("recursive"), "got: {e}");
        assert!(e.contains("replace/overwrite"), "got: {e}");
        let a2: Vec<String> = ["-E", "x"].iter().map(|s| s.to_string()).collect();
        let e2 = parse_tokens(&a2).unwrap_err();
        assert!(e2.contains("extended"), "got: {e2}");
    }

    #[test]
    fn bad_number_reports_the_flag() {
        let a: Vec<String> = ["-C", "abc"].iter().map(|s| s.to_string()).collect();
        let e = parse_tokens(&a).unwrap_err();
        assert!(e.contains("-C needs a number, got abc"), "got: {e}");
    }

    #[test]
    fn l_and_c_mutually_exclusive() {
        let a: Vec<String> = ["-l", "-c", "x"].iter().map(|s| s.to_string()).collect();
        let e = parse_tokens(&a).unwrap_err();
        assert!(e.contains("-l and -c"), "got: {e}");
    }
}
