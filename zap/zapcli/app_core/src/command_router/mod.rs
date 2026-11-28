pub mod core_commands;

use crate::general_util::path_parsing::home_dir;
use std::path::PathBuf;

pub struct Session {
    pub cwd: PathBuf,
    /// When the last chain failed to parse and a repair was proposed,
    /// this holds the corrected text. Typing `y` on its own sends it;
    /// any other non-empty input clears it.
    pub pending_chain_repair: Option<String>,
    /// The input text of the last chain sent to zapgui. Used by the
    /// fix-offer path: when zapgui sends back "overwrite step N hit a
    /// missing file, offer to resend as create", zapcli needs the
    /// user's original paste to build the corrected chain.
    pub pending_chain_input: Option<String>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            cwd: default_folder(),
            pending_chain_repair: None,
            pending_chain_input: None,
        }
    }
}

#[derive(Clone, Copy)]
pub enum LineStyle {
    Normal,
    Error,
    /// A classified reply that isn't an error and isn't a clean success:
    /// denied, cancelled, timed out. Shown in amber.
    Warning,
    Folder,
    /// A "~/dir > command" line, so past commands stand out from their output.
    Prompt,
    /// A reply that came back from zapgui.
    Zap,
    /// An informational message from a built-in command ("copied x to
    /// clipboard"). Not an error, not data.
    CliMessage,
    /// Output of a peek command (head, tail, wc, last). Shown in a muted
    /// violet, and skipped by copy by default.
    Peek,
}
impl LineStyle {
    pub fn from_reply_kind(kind: zap_wire::ReplyKind) -> Self {
        use zap_wire::ReplyKind;
        match kind {
            ReplyKind::Ok
            | ReplyKind::Applied
            | ReplyKind::Partial
            | ReplyKind::Whitelisted => LineStyle::Zap,
            ReplyKind::Error
            | ReplyKind::Failed
            | ReplyKind::ParseError => LineStyle::Error,
            ReplyKind::Denied
            | ReplyKind::Cancelled
            | ReplyKind::Timedout => LineStyle::Warning,
        }
    }
}

pub struct Line {
    pub text: String,
    pub style: LineStyle,
    /// When true, `copy` skips this line. `copy all` includes it. Set by
    /// peek commands for their prompt line and every output line.
    pub skip_copy: bool,
}

impl Line {
    pub fn normal(text: impl Into<String>) -> Self { Self { text: text.into(), style: LineStyle::Normal, skip_copy: false } }
    pub fn error(text: impl Into<String>) -> Self { Self { text: text.into(), style: LineStyle::Error, skip_copy: false } }
    pub fn folder(text: impl Into<String>) -> Self { Self { text: text.into(), style: LineStyle::Folder, skip_copy: false } }
    pub fn prompt(text: impl Into<String>) -> Self { Self { text: text.into(), style: LineStyle::Prompt, skip_copy: false } }
    pub fn zap(text: impl Into<String>) -> Self { Self { text: text.into(), style: LineStyle::Zap, skip_copy: false } }
    pub fn cli(text: impl Into<String>) -> Self { Self { text: text.into(), style: LineStyle::CliMessage, skip_copy: false } }
    pub fn peek(text: impl Into<String>) -> Self { Self { text: text.into(), style: LineStyle::Peek, skip_copy: true } }
    pub fn styled(text: impl Into<String>, style: LineStyle) -> Self { Self { text: text.into(), style, skip_copy: false } }
}

pub enum Outcome {
    Print(Vec<Line>),
    /// Print lines that don't get copied with the scrollback. The caller
    /// also marks the just-pushed prompt line skip_copy.
    Peek(Vec<Line>),
    Silent,
    Exit,
    Clear,
    CopyAll { include_peeks: bool },
    PrintAndCopy { lines: Vec<Line>, text: String },
    /// The same peek lines plus the text they should copy on the
    /// clipboard. Used by head and tail so a later scrollback copy skips
    /// them.
    PeekAndCopy { lines: Vec<Line>, text: String },
    /// A connection is open and will stream frames. The UI takes the
    /// Session and drains it each frame.
    Streaming(crate::general_util::socket::Session),
}

pub fn route(input: &str, session: &mut Session) -> Outcome {
    let trimmed = input.trim();

    // A pending chain repair is sent when the user types `y`. Any other
    // non-empty input clears it.
    if trimmed == "y" {
        if let Some(rep) = session.pending_chain_repair.take() {
            let out = core_commands::chain::run(&rep, session);
            return match out {
                Outcome::Silent => {
                    Outcome::Print(vec![Line::cli("zap: retried with the corrected chain")])
                }
                Outcome::Print(mut lines) => {
                    lines.insert(0, Line::cli("zap: retried with the corrected chain"));
                    Outcome::Print(lines)
                }
                other => other,
            };
        }
    } else if !trimmed.is_empty() {
        session.pending_chain_repair = None;
    }

    // zap and overwrite both send their payload to zapgui. zap sends the
    // rest of the line verbatim. overwrite sends "<path>\n<content>" where
    // content can contain newlines (from a paste).
    if let Some(rest) = trimmed.strip_prefix("zap ") {
        return reply_outcome(crate::general_util::socket::send(rest));
    }
    if trimmed == "zap" {
        return reply_outcome(crate::general_util::socket::send(""));
    }
    // Chain verbs take a multi-line block (paste). Forward the raw input,
    // not the trimmed form, so newlines survive. The bare overwrite form
    // (no marker lines) is handled further down.
    if first_word_is_chain_verb(input) {
        return core_commands::chain::run(input, session);
    }

    // retry forwards the raw input, not the trimmed word list, so a
    // chain block pasted after the step numbers survives. Single-line
    // "retry 2 5" produces the same payload it always did.
    if trimmed == "retry" || trimmed.starts_with("retry ") {
        return reply_outcome(crate::general_util::socket::send(trimmed));
    }

    let Some(verb) = trimmed.split_whitespace().next() else {
        return Outcome::Silent;
    };
    let rest = trimmed[verb.len()..].trim_start();
    let owned_args = crate::general_util::path_parsing::split_quoted(rest);
    let args: Vec<&str> = owned_args.iter().map(|s| s.as_str()).collect();

    match verb {
        "run" => {
            let line = trimmed.strip_prefix("run").unwrap_or("").trim_start();
            let args = match zap_wire::argv::split(line) {
                Ok(a) => a,
                Err(e) => return Outcome::Print(vec![Line::error(format!("run: {e}"))]),
            };
            if args.is_empty() {
                return Outcome::Print(vec![Line::error("run: missing file")]);
            }
            let target = crate::general_util::path_parsing::resolve(&args[0], &session.cwd);
            if let Some(msg) = zap_wire::hidden::HiddenSet::check(&target) {
                return Outcome::Print(vec![Line::error(msg)]);
            }
            match crate::general_util::socket::open_run(&session.cwd, &args) {
                Ok(sess) => Outcome::Streaming(sess),
                Err(e) => Outcome::Print(vec![Line::error(e)]),
            }
        }
        "cargo" => {
            let line = trimmed.strip_prefix("cargo").unwrap_or("").trim_start();
            let args = match zap_wire::argv::split(line) {
                Ok(a) => a,
                Err(e) => return Outcome::Print(vec![Line::error(format!("cargo: {e}"))]),
            };
            let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
            if let Err(e) = zap_wire::cargo_gate::check(&refs) {
                return Outcome::Print(vec![Line::error(e)]);
            }
            if let Some(msg) = zap_wire::hidden::HiddenSet::check(&session.cwd) {
                return Outcome::Print(vec![Line::error(msg)]);
            }
            match crate::general_util::socket::open_cargo(&session.cwd, &args) {
                Ok(sess) => Outcome::Streaming(sess),
                Err(e) => Outcome::Print(vec![Line::error(e)]),
            }
        }
        "rg" => {
            let line = trimmed.strip_prefix("rg").unwrap_or("").trim_start();
            let args = match zap_wire::argv::split(line) {
                Ok(a) => a,
                Err(e) => return Outcome::Print(vec![Line::error(format!("rg: {e}"))]),
            };
            let hidden = zap_wire::hidden::HiddenSet::load();
            if let Err(e) = zap_wire::rg_args::plan(&args, &session.cwd, &hidden) {
                return Outcome::PrintAndCopy {
                    lines: vec![Line::error(e.clone())],
                    text: e,
                };
            }
            let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            match crate::general_util::socket::send_rg(&session.cwd, &owned) {
                Ok(reply) => {
                    let body = reply.body.trim_end();
                    if body.is_empty() {
                        Outcome::Silent
                    } else {
                        let style = LineStyle::from_reply_kind(reply.kind);
                        let lines: Vec<Line> =
                            body.lines().map(|l| Line::styled(l, style)).collect();
                        Outcome::PrintAndCopy { lines, text: body.to_string() }
                    }
                }
                Err(e) => Outcome::Print(vec![Line::error(e)]),
            }
        }
        "devstream" => match crate::general_util::socket::open("devstream") {
            Ok(sess) => Outcome::Streaming(sess),
            Err(e) => Outcome::Print(vec![Line::error(e)]),
        },
        "error" if args.is_empty() => {
            match crate::general_util::socket::send("error") {
                Ok(reply) if reply.body.starts_with("zap error:") => {
                    Outcome::Print(vec![Line::error(reply.body)])
                }
                result => reply_outcome(result),
            }
        }
        "error" => Outcome::Print(vec![Line::error("error: takes no arguments")]),
        "cd" => core_commands::cd::run(&args, session),
        "ls" => core_commands::ls::run(&args, session),
        "cat" => core_commands::cat::run(&args, session),
        "rm" => Outcome::Print(vec![Line::error("use delete")]),
        "mv" => Outcome::Print(vec![Line::error("use zapmv")]),
        "head" => core_commands::head::run(&args, session),
        "read" => core_commands::read::run(&args, session),
        "tail" => core_commands::tail::run(&args, session),
        "wc" => core_commands::wc::run(&args, session),
        "last" => core_commands::last::run(&args, session),
        "t" => core_commands::t::run(&args, session),
        "s" | "settings" => core_commands::settings::run(),
        "help" => core_commands::help::run(),
        "whitelist" => core_commands::whitelist::run(),
        "exit" | "quit" => Outcome::Exit,
        "cl" | "cls" | "clear" => Outcome::Clear,
        "copy" => {
            let all = args.first().map(|a| *a == "all").unwrap_or(false);
            Outcome::CopyAll { include_peeks: all }
        }
        _ => Outcome::Print(vec![Line::error(format!("unknown command: {verb}"))]),
    }
}

/// Format a reply from zapgui as history lines. zap replies render in a
/// distinct colour so the user can tell them apart from cli messages.
/// Turn a zapgui reply into peek lines, so the scrollback copier skips
/// them. Used by `last`.
pub fn reply_outcome_peek(result: Result<zap_wire::Reply, String>) -> Outcome {
    match result {
        Ok(reply) => {
            let trimmed = reply.body.trim_end();
            if trimmed.is_empty() {
                Outcome::Silent
            } else {
                Outcome::Peek(trimmed.lines().map(Line::peek).collect())
            }
        }
        Err(e) => Outcome::Print(vec![Line::error(e)]),
    }
}

fn first_word_is_chain_verb(input: &str) -> bool {
    // A block of two or more non-blank lines whose first word is cd,
    // cargo or run is a chain. Single-line cd/cargo/run stay the human
    // verbs and are dispatched below.
    let non_blank: Vec<&str> = input.lines().filter(|l| !l.trim().is_empty()).collect();
    if non_blank.len() >= 2 {
        let first_line = non_blank[0].trim_start();
        let first = first_line.split_whitespace().next().unwrap_or("");
        if first == "cd" {
            // A cd is a chain directive only if it is a bare `cd <folder>`.
            // `cd /path && c c` is a shell idiom; leave it to the
            // single-line dispatcher, which will reject it.
            let rest = first_line[2..].trim();
            if !rest.is_empty()
                && !rest.contains("&&")
                && !rest.contains(';')
                && !rest.contains('|')
            {
                return true;
            }
        } else if matches!(first, "cargo" | "run") {
            return true;
        }
    }

    // Look at the first non-blank line only. A leading blank line or a
    // leading space used to make this return false, so a paste with either
    // went to the bare-overwrite path and the markers landed in the file.
    // That path is gone; the chain parser is the only route for these
    // verbs now. A marker-less overwrite fails loudly in the parser with
    // "expected a marker line".
    let first_line = input.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let trimmed = first_line.trim_start();
    let first = trimmed.split_whitespace().next().unwrap_or("");
    // Single-line cargo/run stay the standalone commands, handled by the
    // router's match arms below.
    if matches!(first, "cargo" | "run") {
        return false;
    }
    if matches!(
        first,
        "create"
            | "replace"
            | "overwrite"
            | "append"
            | "delete"
            | "zapmv"
            | "mkdir"
            | "rmdir"
            | "chmod"
            | "rename"
            | "astgrep"
    ) {
        return trimmed
            .strip_prefix(first)
            .map(|rest| rest.starts_with(' ') || rest.starts_with('\t'))
            .unwrap_or(false);
    }
    // Standalone built-in verbs. Never route to the chain parser, even
    // when edit distance puts them near a chain verb. "read" is close
    // to "create" and "rename", which would otherwise misroute.
    if STANDALONE_VERBS.iter().any(|v| *v == first) {
        return false;
    }
    // A near-miss spelling of a chain verb (e.g. "craete" for "create")
    // routes to the chain parser so the error names a line and the repair
    // module can propose the fix.
    zap_wire::repair::closest_verb(first).is_some()
}

const STANDALONE_VERBS: &[&str] = &[
    "ls", "cd", "cat", "head", "tail", "wc", "last", "t", "rg",
    "read", "s", "settings", "help", "whitelist", "error", "copy",
    "exit", "quit", "cl", "cls", "clear",
];

pub fn reply_outcome(result: Result<zap_wire::Reply, String>) -> Outcome {
    match result {
        Ok(reply) => {
            let trimmed = reply.body.trim_end();
            if trimmed.is_empty() {
                Outcome::Silent
            } else {
                let style = LineStyle::from_reply_kind(reply.kind);
                Outcome::Print(trimmed.lines().map(|l| Line::styled(l, style)).collect())
            }
        }
        Err(e) => Outcome::Print(vec![Line::error(e)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_word_is_chain_verb_rejects_shell_ops_after_cd() {
        assert!(!first_word_is_chain_verb("cd /tmp && c c"));
        assert!(!first_word_is_chain_verb("cd /tmp; ls"));
        assert!(!first_word_is_chain_verb("cd /tmp | cat"));
        assert!(!first_word_is_chain_verb("cd /tmp && c c\ncargo test\n"));
        assert!(first_word_is_chain_verb("cd /tmp\ncargo test\n"));
        assert!(first_word_is_chain_verb("cd /tmp\nrun /tmp/x.sh\n"));
        assert!(first_word_is_chain_verb("  cd /tmp\n  cargo test\n"));
        assert!(first_word_is_chain_verb("\ncd /tmp\ncargo test\n"));
        assert!(!first_word_is_chain_verb("cd /tmp\n"));
    }

    fn tmp_session() -> Session {
        Session {
            cwd: std::env::temp_dir(),
            pending_chain_repair: None,
            pending_chain_input: None,
        }
    }

    #[test]
    fn read_is_not_a_chain_verb() {
        assert!(!first_word_is_chain_verb("read /tmp/a.rs 1:5"));
        assert!(!first_word_is_chain_verb("read /tmp/a.rs 1:5\n"));
    }

    #[test]
    fn route_dispatches_read() {
        let mut s = tmp_session();
        let out = route("read", &mut s);
        match out {
            Outcome::Print(lines) => {
                assert!(
                    lines[0].text.contains("missing file"),
                    "got: {}",
                    lines[0].text
                );
            }
            _ => panic!("expected Print"),
        }
    }

    #[test]
    fn rg_arm_plan_rejects_no_pattern() {
        let mut s = tmp_session();
        let out = route("rg", &mut s);
        match out {
            Outcome::PrintAndCopy { text, .. } => {
                assert!(text.contains("no pattern given"), "got: {text}");
            }
            _ => panic!("expected PrintAndCopy from plan failure"),
        }
    }

    #[test]
    fn route_rejects_cd_with_and_operator() {
        let mut s = tmp_session();
        let before = s.cwd.clone();
        let out = route("cd /tmp && c c", &mut s);
        match out {
            Outcome::Print(lines) => {
                assert_eq!(lines.len(), 1);
                assert!(lines[0].text.contains("shell operators"), "got: {}", lines[0].text);
            }
            _ => panic!("expected Print"),
        }
        assert_eq!(s.cwd, before);
    }

    #[test]
    fn route_rejects_cd_with_semicolon() {
        let mut s = tmp_session();
        let before = s.cwd.clone();
        let out = route("cd /tmp; ls", &mut s);
        match out {
            Outcome::Print(lines) => {
                assert!(lines[0].text.contains("shell operators"), "got: {}", lines[0].text);
            }
            _ => panic!("expected Print"),
        }
        assert_eq!(s.cwd, before);
    }

    #[test]
    fn quoted_args_survive_split() {
        let args = crate::general_util::path_parsing::split_quoted("  \"/a b.txt\" \"/c d.txt\" ");
        assert_eq!(args, vec!["/a b.txt", "/c d.txt"]);
    }

    #[test]
    fn single_quotes_also_work() {
        let args = crate::general_util::path_parsing::split_quoted("'/a b.txt' plain");
        assert_eq!(args, vec!["/a b.txt", "plain"]);
    }

    #[test]
    fn unquoted_args_still_split_on_whitespace() {
        let args = crate::general_util::path_parsing::split_quoted("a b c");
        assert_eq!(args, vec!["a", "b", "c"]);
    }

    #[test]
    fn mismatched_quotes_are_left_as_typed() {
        // A lone quote just stays in the arg; the path resolver will
        // reject it. Not silently mangled.
        let args = crate::general_util::path_parsing::split_quoted("\"/a b");
        assert_eq!(args, vec!["/a b"]);
    }

    #[test]
    fn misspelled_body_verb_routes_to_chain_parser() {
        assert!(first_word_is_chain_verb("craete /tmp/a.rs\n@new\nx\n@end\n"));
        assert!(first_word_is_chain_verb("craete /tmp/a.rs\n"));
        assert!(first_word_is_chain_verb("delet /tmp/a.rs\n"));
    }

    #[test]
    fn short_typos_that_are_not_verb_like_stay_unknown() {
        assert!(!first_word_is_chain_verb("cut\n"));
        assert!(!first_word_is_chain_verb("cats /tmp/x\n"));
    }

    #[test]
    fn single_line_cargo_and_run_stay_standalone() {
        assert!(!first_word_is_chain_verb("cargo test\n"));
        assert!(!first_word_is_chain_verb("run /tmp/x.sh\n"));
    }

    #[test]
    fn route_rejects_cd_with_pipe() {
        let mut s = tmp_session();
        let before = s.cwd.clone();
        let out = route("cd /tmp | cat", &mut s);
        match out {
            Outcome::Print(lines) => {
                assert!(lines[0].text.contains("shell operators"), "got: {}", lines[0].text);
            }
            _ => panic!("expected Print"),
        }
        assert_eq!(s.cwd, before);
    }
}

pub fn settings_file() -> PathBuf {
    zap_wire::config::settings_path()
}

pub fn default_folder() -> PathBuf {
    let path = settings_file();
    if let Ok(s) = std::fs::read_to_string(&path) {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("default_folder=") {
                let p = PathBuf::from(rest.trim());
                if p.is_dir() {
                    return p;
                }
            }
        }
    }
    home_dir()
}
