//! Parses a model reply into one proposed action.
//! See docs/reply_format.md.

/// Marker for a zap block (a chain, or a read built-in).
pub const ZAP_MARKER: &str = "©©";
/// Marker for a shell block.
pub const SHELL_MARKER: &str = "¥¥";

/// Marker for a propose-pre-approval block.
pub const PROPOSE_MARKER: &str = "€€";

/// Marker for a list-pre-approvals block.
pub const LIST_MARKER: &str = "§§";

/// Marker for a websearch block. Not one of the special Unicode ones: it is
/// an ordinary tagged line, so it reads as what it does.
pub const WEBSEARCH_MARKER: &str = "<websearch>";

/// Marker for the memory section every reply must carry: a summary of what
/// the model figured out this turn, since its reasoning output is thrown
/// away. Same tagged-line shape as the websearch marker.
pub const MEMORY_MARKER: &str = "<memory>";

/// The start of the model's tool-call token. It is not part of this app's
/// reply format, so a reply carrying it is the model's own plumbing leaking
/// into the text instead of an answer.
pub const FAILED_OUTPUT_TOKEN: &str = "<｜｜DSML｜｜";

/// Marker around a subagent's message back to the chat that started it,
/// alone on its own line at both ends. Only a subagent writes one; the text
/// inside reaches the parent as a user message.
pub const DELIBERATE_REPLY_MARKER: &str = "<deliberate reply>";

/// A parsed reply. Saved with a chat when it is waiting for approval, so a
/// pending block survives a restart; every variant round-trips through a
/// chat file.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Reply {
    Text(String),
    Zap(String),
    Shell(String),
    ProposePreApprove(String),
    ListPreApprovals,
    /// A research prompt to hand to Tavily's search. The answer comes
    /// back as a plain user message.
    WebSearch(String),
    /// Start subagent `id` with the task text inside the block. Starting an
    /// id that already exists sends it the text instead.
    SubagentStart(String, String),
    /// Send subagent `id` a message.
    SubagentTalk(String, String),
    FormatError(String),
    /// A reply that was otherwise fine but carried no usable memory
    /// section. Kept apart from FormatError so the dispatcher can ask for
    /// the same reply again with the section added, instead of sending the
    /// format correction, which throws the reply away.
    MemoryError(String),
}

/// A parsed reply plus the text above and below the block markers. Both are
/// optional; None when there was no text before/after the markers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedReply {
    pub header: Option<String>,
    pub reply: Reply,
    pub footer: Option<String>,
}

/// Zap read built-ins. A zap block made only of these is a read.
const READ_VERBS: &[&str] = &["cat", "ls", "head", "tail", "wc", "last", "rg", "t"];

/// Whether a zap block is a read (auto-runs) rather than an edit (needs approval).
/// Every non-blank line must start with a read built-in. A chain verb or any
/// body line makes it an edit, and an empty block is not a read.
pub fn is_read(block: &str) -> bool {
    let mut any = false;
    for line in block.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let verb = line.split_whitespace().next().unwrap_or("");
        if !READ_VERBS.contains(&verb) {
            return false;
        }
        any = true;
    }
    any
}

/// Zap chain verbs that write text or move things around: the kind zapgui
/// keeps a retry record for and a retry can rebuild. cargo and run are not
/// here: zapgui refuses to retry a run step, so a run chain has to be
/// resent whole.
const EDIT_VERBS: &[&str] = &[
    "create", "replace", "overwrite", "append", "delete", "zapmv", "mkdir", "rmdir",
    "chmod", "rename", "astgrep",
];

/// Whether a zap block is a chain of edit steps only, the kind the retry
/// gate applies to. A run chain (a cd line with cargo or run under it), a
/// retry or last request, and an empty or unrecognised block are not.
/// Lines inside a create, replace, overwrite or append body are skipped,
/// since they are content and can start with anything.
pub fn is_edit_chain(block: &str) -> bool {
    let mut any = false;
    let mut in_body = false;
    for line in block.lines() {
        let t = line.trim();
        if in_body {
            if t == "@end" {
                in_body = false;
            }
            continue;
        }
        if t.is_empty() {
            continue;
        }
        let verb = t.split_whitespace().next().unwrap_or("");
        if !EDIT_VERBS.contains(&verb) {
            return false;
        }
        any = true;
        if matches!(verb, "create" | "replace" | "overwrite" | "append") {
            in_body = true;
        }
    }
    any
}

/// Why a reply has no usable memory section, if it has none. Every reply
/// carries one: MEMORY_MARKER on its own line, the summary, the marker
/// again.
fn memory_error(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let marks: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.trim() == MEMORY_MARKER)
        .map(|(i, _)| i)
        .collect();
    match marks.len() {
        0 => Some(format!(
            "every reply needs a memory section: {MEMORY_MARKER} on its own line, what you figured out, then {MEMORY_MARKER} again"
        )),
        1 => Some(format!(
            "the memory section has no closing {MEMORY_MARKER} line"
        )),
        n if n > 2 => Some("more than one memory section; send exactly one".to_string()),
        _ => {
            let body = lines[marks[0] + 1..marks[1]].join("\n");
            if body.trim().is_empty() {
                Some(
                    "the memory section is empty; write what you figured out inside it"
                        .to_string(),
                )
            } else {
                None
            }
        }
    }
}

/// The text inside the memory section, when the reply has exactly one
/// well-formed section. Used by the UI to show what the model remembered.
pub fn memory_section(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let marks: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.trim() == MEMORY_MARKER)
        .map(|(i, _)| i)
        .collect();
    if marks.len() != 2 {
        return None;
    }
    let body = lines[marks[0] + 1..marks[1]].join("\n");
    if body.trim().is_empty() {
        None
    } else {
        Some(body)
    }
}

/// Parse a reply into one of the four shapes, discarding any header.
pub fn parse(text: &str) -> Reply {
    parse_with_header(text).reply
}

/// Drop the memory section, marker lines and all. The section is kept in
/// the saved reply itself, so it still reaches the model next turn; the
/// parser only needs to look past it, and the UI hides it with this.
/// One marker with no closing one (a reply still streaming, or a malformed
/// one) drops everything from that line on.
pub fn strip_memory(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let marks: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.trim() == MEMORY_MARKER)
        .map(|(i, _)| i)
        .collect();
    if marks.is_empty() || marks.len() > 2 {
        return text.to_string();
    }
    let mut kept: Vec<&str> = Vec::new();
    kept.extend_from_slice(&lines[..marks[0]]);
    if marks.len() == 2 {
        kept.extend_from_slice(&lines[marks[1] + 1..]);
    }
    kept.join("\n")
}

/// Parse a reply, capturing the text above the opening marker as `header`.
/// Text before the marker is a header, not a format error. Text after the
/// closing marker is still an error.
pub fn parse_with_header(text: &str) -> ParsedReply {
    if let Some(e) = memory_error(text) {
        return ParsedReply {
            header: None,
            reply: Reply::MemoryError(e),
            footer: None,
        };
    }
    let text = strip_memory(text);
    if let Some(e) = deliberate_error(&text) {
        return ParsedReply {
            header: None,
            reply: Reply::FormatError(e),
            footer: None,
        };
    }
    let text = strip_deliberate(&text);
    let text = text.as_str();
    let body: String = match strip_fence(text) {
        Some(stripped) if has_marker(&stripped) => stripped,
        _ => text.to_string(),
    };
    let lines: Vec<&str> = body.lines().collect();
    let mut sub_tags: Vec<(usize, &str, &str)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if let Some((kind, id)) = subagent_tag(line) {
            sub_tags.push((i, kind, id));
        }
    }
    if !sub_tags.is_empty() {
        return parse_subagent_block(&lines, &sub_tags);
    }
    let mut marks: Vec<(usize, Marker)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        match line.trim() {
            ZAP_MARKER => marks.push((i, Marker::Zap)),
            SHELL_MARKER => marks.push((i, Marker::Shell)),
            PROPOSE_MARKER => marks.push((i, Marker::Propose)),
            LIST_MARKER => marks.push((i, Marker::List)),
            WEBSEARCH_MARKER => marks.push((i, Marker::WebSearch)),
            _ => {}
        }
    }
    if marks.is_empty() {
        return ParsedReply {
            header: None,
            reply: Reply::Text(body.trim().to_string()),
            footer: None,
        };
    }
    let header_text = lines[..marks[0].0].join("\n");
    let header_text = header_text.trim();
    let header = if header_text.is_empty() {
        None
    } else {
        Some(header_text.to_string())
    };
    if marks.len() < 2 {
        return ParsedReply {
            header,
            reply: Reply::FormatError(
                "unclosed block; the closing marker is missing".to_string(),
            ),
            footer: None,
        };
    }
    if marks.len() > 2 {
        return ParsedReply {
            header,
            reply: Reply::FormatError(
                "more than one block; send exactly one block per reply".to_string(),
            ),
            footer: None,
        };
    }
    let (open_i, open_kind) = marks[0];
    let (close_i, close_kind) = marks[1];
    if open_kind != close_kind {
        return ParsedReply {
            header,
            reply: Reply::FormatError(format!(
                "block opened with {} but closed with {}",
                open_kind.marker(),
                close_kind.marker()
            )),
            footer: None,
        };
    }
    let footer_text = lines[close_i + 1..].join("\n");
    let footer_text = footer_text.trim();
    let footer = if footer_text.is_empty() {
        None
    } else {
        Some(footer_text.to_string())
    };
    let block = lines[open_i + 1..close_i].join("\n");
    let block = strip_fence(&block).unwrap_or(block);
    let reply = match open_kind {
        Marker::Zap => Reply::Zap(block),
        Marker::Shell => Reply::Shell(block),
        Marker::Propose => Reply::ProposePreApprove(block),
        Marker::List => Reply::ListPreApprovals,
        // The prompt is free text, so only a body that was fenced is
        // stripped; the block is otherwise the research prompt as written.
        // An empty one has nothing to search for, so it goes back to the
        // model as a format error rather than to the user as a decision.
        Marker::WebSearch if block.trim().is_empty() => Reply::FormatError(
            "a websearch block needs a research prompt inside it".to_string(),
        ),
        Marker::WebSearch => Reply::WebSearch(block),
    };
    ParsedReply { header, reply, footer }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    Zap,
    Shell,
    Propose,
    List,
    WebSearch,
}

impl Marker {
    fn marker(self) -> &'static str {
        match self {
            Marker::Zap => ZAP_MARKER,
            Marker::Shell => SHELL_MARKER,
            Marker::Propose => PROPOSE_MARKER,
            Marker::List => LIST_MARKER,
            Marker::WebSearch => WEBSEARCH_MARKER,
        }
    }
}

/// If `text` is wrapped in one triple-backtick fence, return the content
/// between the fences. Otherwise None.
fn strip_fence(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let first = lines.iter().position(|l| !l.trim().is_empty())?;
    let last = lines.iter().rposition(|l| !l.trim().is_empty())?;
    if first >= last {
        return None;
    }
    if !lines[first].trim_start().starts_with("```") {
        return None;
    }
    if lines[last].trim() != "```" {
        return None;
    }
    let kept: Vec<&str> = lines
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != first && *i != last)
        .map(|(_, l)| *l)
        .collect();
    Some(kept.join("\n"))
}

fn has_marker(text: &str) -> bool {
    text.lines().any(|l| {
        let l = l.trim();
        l == ZAP_MARKER
            || l == SHELL_MARKER
            || l == PROPOSE_MARKER
            || l == LIST_MARKER
            || l == WEBSEARCH_MARKER
            || subagent_tag(l).is_some()
    })
}

/// Reads a subagent tag line into its kind and id: `<subagent start 5>`,
/// `<subagent talk 5>` or `<subagent end 5>`. None for anything else.
fn subagent_tag(line: &str) -> Option<(&str, &str)> {
    let rest = line
        .trim()
        .strip_prefix("<subagent ")?
        .strip_suffix('>')?;
    let mut parts = rest.split_whitespace();
    let kind = parts.next()?;
    let id = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    if !matches!(kind, "start" | "talk" | "end") {
        return None;
    }
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }
    Some((kind, id))
}

/// Parses a reply holding a subagent block: `<subagent start N>` or
/// `<subagent talk N>` opens it, `<subagent end N>` with the same number
/// closes it. Header and footer are collected the way they are for any
/// other block.
fn parse_subagent_block(lines: &[&str], tags: &[(usize, &str, &str)]) -> ParsedReply {
    let header_of = |open_i: usize| {
        let t = lines[..open_i].join("\n");
        let t = t.trim();
        if t.is_empty() {
            None
        } else {
            Some(t.to_string())
        }
    };
    if tags.len() == 1 {
        return ParsedReply {
            header: header_of(tags[0].0),
            reply: Reply::FormatError(format!(
                "unclosed subagent block; close it with <subagent end {}>",
                tags[0].2
            )),
            footer: None,
        };
    }
    if tags.len() > 2 {
        return ParsedReply {
            header: header_of(tags[0].0),
            reply: Reply::FormatError(
                "more than one block; send exactly one block per reply".to_string(),
            ),
            footer: None,
        };
    }
    let (open_i, open_kind, open_id) = tags[0];
    let (close_i, close_kind, close_id) = tags[1];
    if !matches!(open_kind, "start" | "talk") || close_kind != "end" {
        return ParsedReply {
            header: header_of(open_i),
            reply: Reply::FormatError(format!(
                "a subagent block opens with <subagent start N> or <subagent talk N> and closes with <subagent end N>, got <subagent {open_kind} {open_id}> and <subagent {close_kind} {close_id}>"
            )),
            footer: None,
        };
    }
    if open_id != close_id {
        return ParsedReply {
            header: header_of(open_i),
            reply: Reply::FormatError(format!(
                "subagent block opened for {open_id} but closed with <subagent end {close_id}>"
            )),
            footer: None,
        };
    }
    let footer_text = lines[close_i + 1..].join("\n");
    let footer_text = footer_text.trim();
    let footer = if footer_text.is_empty() {
        None
    } else {
        Some(footer_text.to_string())
    };
    let block = lines[open_i + 1..close_i].join("\n");
    let block = strip_fence(&block).unwrap_or(block);
    let header = header_of(open_i);
    if block.trim().is_empty() {
        return ParsedReply {
            header,
            reply: Reply::FormatError(format!(
                "a subagent {open_kind} block needs the task or message inside it"
            )),
            footer: None,
        };
    }
    let id = open_id.to_string();
    let reply = if open_kind == "start" {
        Reply::SubagentStart(id, block)
    } else {
        Reply::SubagentTalk(id, block)
    };
    ParsedReply { header, reply, footer }
}

/// Why a reply's deliberate reply markers don't pair up, if they don't.
fn deliberate_error(text: &str) -> Option<String> {
    let n = text
        .lines()
        .filter(|l| l.trim() == DELIBERATE_REPLY_MARKER)
        .count();
    if n % 2 == 1 {
        Some(format!(
            "a deliberate reply block has no closing {DELIBERATE_REPLY_MARKER} line"
        ))
    } else {
        None
    }
}

/// Every deliberate reply section's text, in the order written. Empty when
/// the reply has none.
pub fn deliberate_replies(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut body: Vec<&str> = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line.trim() == DELIBERATE_REPLY_MARKER {
            if inside {
                let t = body.join("\n");
                let t = t.trim();
                if !t.is_empty() {
                    out.push(t.to_string());
                }
                body.clear();
            }
            inside = !inside;
            continue;
        }
        if inside {
            body.push(line);
        }
    }
    out
}

/// Drops the deliberate reply sections, markers and all, so the rest of the
/// reply can be parsed and drawn. The saved reply keeps them, the same as
/// the memory section.
pub fn strip_deliberate(text: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line.trim() == DELIBERATE_REPLY_MARKER {
            inside = !inside;
            continue;
        }
        if !inside {
            kept.push(line);
        }
    }
    kept.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEM: &str = "<memory>\nfigured out\n<memory>";

    #[test]
    fn text_only_is_text() {
        assert_eq!(parse("hello\n<memory>\nfigured out\n<memory>"), Reply::Text("hello".into()));
        assert_eq!(
            parse("hello\nworld\n<memory>\nfigured out\n<memory>"),
            Reply::Text("hello\nworld".into())
        );
    }

    #[test]
    fn missing_memory_is_memory_error() {
        assert!(matches!(parse("hello"), Reply::MemoryError(_)));
    }

    #[test]
    fn unclosed_memory_is_memory_error() {
        assert!(matches!(
            parse("hello\n<memory>\nfigured out"),
            Reply::MemoryError(_)
        ));
    }

    #[test]
    fn empty_memory_is_memory_error() {
        assert!(matches!(
            parse("hello\n<memory>\n\n<memory>"),
            Reply::MemoryError(_)
        ));
    }

    #[test]
    fn a_block_without_memory_is_memory_error() {
        assert!(matches!(
            parse("©©\ncat /tmp/a\n©©"),
            Reply::MemoryError(_)
        ));
    }

    #[test]
    fn lone_zap_block() {
        assert_eq!(
            parse("©©\ncat /tmp/a\n©©\n<memory>\nfigured out\n<memory>"),
            Reply::Zap("cat /tmp/a".into())
        );
    }

    #[test]
    fn lone_shell_block() {
        assert_eq!(
            parse("¥¥\ncd ~/x && cargo build\n¥¥\n<memory>\nfigured out\n<memory>"),
            Reply::Shell("cd ~/x && cargo build".into())
        );
    }

    #[test]
    fn unclosed_block_is_error() {
        assert!(matches!(
            parse("©©\ncat /tmp/a\n<memory>\nfigured out\n<memory>"),
            Reply::FormatError(_)
        ));
    }

    #[test]
    fn lone_propose_block() {
        assert_eq!(
            parse("€€\necho hi\n€€\n<memory>\nfigured out\n<memory>"),
            Reply::ProposePreApprove("echo hi".into())
        );
    }

    #[test]
    fn lone_list_block() {
        assert!(matches!(
            parse("§§\n§§\n<memory>\nfigured out\n<memory>"),
            Reply::ListPreApprovals
        ));
    }

    #[test]
    fn mismatched_propose_list_is_error() {
        assert!(matches!(
            parse("€€\necho hi\n§§\n<memory>\nfigured out\n<memory>"),
            Reply::FormatError(_)
        ));
    }

    #[test]
    fn lone_websearch_block() {
        assert_eq!(
            parse("<websearch>\nwhat changed in Rust 1.90\n<websearch>\n<memory>\nfigured out\n<memory>"),
            Reply::WebSearch("what changed in Rust 1.90".into())
        );
    }

    #[test]
    fn empty_websearch_is_format_error() {
        assert!(matches!(
            parse("<websearch>\n\n<websearch>\n<memory>\nfigured out\n<memory>"),
            Reply::FormatError(_)
        ));
    }

    #[test]
    fn websearch_header_and_footer() {
        let parsed = parse_with_header(
            "looking this up\n<websearch>\nq\n<websearch>\ndone\n<memory>\nfigured out\n<memory>",
        );
        assert_eq!(parsed.header.as_deref(), Some("looking this up"));
        assert_eq!(parsed.reply, Reply::WebSearch("q".into()));
        assert_eq!(parsed.footer.as_deref(), Some("done"));
    }

    #[test]
    fn two_blocks_is_error() {
        assert!(matches!(
            parse("©©\na\n©©\n¥¥\nb\n¥¥\n<memory>\nfigured out\n<memory>"),
            Reply::FormatError(_)
        ));
    }

    #[test]
    fn header_plus_block_keeps_header() {
        let parsed = parse_with_header("explain\n©©\na\n©©\n<memory>\nfigured out\n<memory>");
        assert_eq!(parsed.header.as_deref(), Some("explain"));
        assert_eq!(parsed.reply, Reply::Zap("a".into()));
    }

    #[test]
    fn text_after_block_becomes_footer() {
        let parsed = parse_with_header("©©\na\n©©\nexplain\n<memory>\nfigured out\n<memory>");
        assert_eq!(parsed.footer.as_deref(), Some("explain"));
        assert_eq!(parsed.reply, Reply::Zap("a".into()));
    }

    #[test]
    fn memory_above_and_between_and_below() {
        assert_eq!(
            parse("<memory>\nfigured out\n<memory>\nhello"),
            Reply::Text("hello".into())
        );
        let parsed = parse_with_header("explain\n<memory>\nfigured out\n<memory>\n©©\na\n©©\ndone");
        assert_eq!(parsed.header.as_deref(), Some("explain"));
        assert_eq!(parsed.footer.as_deref(), Some("done"));
        assert_eq!(parsed.reply, Reply::Zap("a".into()));
    }

    #[test]
    fn mismatched_markers_is_error() {
        assert!(matches!(
            parse("©©\na\n¥¥\n<memory>\nfigured out\n<memory>"),
            Reply::FormatError(_)
        ));
    }

    #[test]
    fn backtick_wrapped_zap_block() {
        assert_eq!(
            parse("```\n©©\ncat /tmp/a\n©©\n```\n<memory>\nfigured out\n<memory>"),
            Reply::Zap("cat /tmp/a".into())
        );
    }

    #[test]
    fn backtick_wrapped_content() {
        assert_eq!(
            parse("©©\n```\ncat /tmp/a\n```\n©©\n<memory>\nfigured out\n<memory>"),
            Reply::Zap("cat /tmp/a".into())
        );
    }

    #[test]
    fn cat_is_read() {
        assert!(is_read("cat /a /b"));
        assert!(is_read("  tail -n 20 /a  "));
    }

    #[test]
    fn chain_is_not_read() {
        assert!(!is_read("create /a\n@new\ncat x\n@end"));
        assert!(!is_read("delete /a"));
        assert!(!is_read(""));
    }

    #[test]
    fn edit_chain_covers_write_verbs_only() {
        assert!(is_edit_chain("create /a\n@new\nx\n@end"));
        assert!(is_edit_chain("delete /a\nmkdir /b"));
        assert!(is_edit_chain("astgrep rename /p a b"));
        assert!(!is_edit_chain("cd /tmp\ncargo check"));
        assert!(!is_edit_chain("cd /tmp\nrun /tmp/x.sh"));
        assert!(!is_edit_chain("retry 2\nreplace /a\n@old\nx\n@new\ny\n@end"));
        assert!(!is_edit_chain("last"));
        assert!(!is_edit_chain(""));
    }

    #[test]
    fn edit_chain_ignores_lines_inside_a_body() {
        assert!(is_edit_chain("create /a\n@new\ncd /tmp\ndelete /x\n@end"));
    }

    #[test]
    fn subagent_start_and_talk_parse() {
        let s = parse("<subagent start 5>\ndo the thing\n<subagent end 5>\n<memory>\nfigured out\n<memory>");
        assert_eq!(s, Reply::SubagentStart("5".into(), "do the thing".into()));
        let t = parse("<subagent talk 5>\nmore please\n<subagent end 5>\n<memory>\nfigured out\n<memory>");
        assert_eq!(t, Reply::SubagentTalk("5".into(), "more please".into()));
    }

    #[test]
    fn subagent_mismatch_and_unclosed_are_format_errors() {
        assert!(matches!(
            parse("<subagent start 5>\nx\n<subagent end 6>\n<memory>\nfigured out\n<memory>"),
            Reply::FormatError(_)
        ));
        assert!(matches!(
            parse("<subagent start 5>\nx\n<memory>\nfigured out\n<memory>"),
            Reply::FormatError(_)
        ));
        assert!(matches!(
            parse("<subagent start 5>\n\n<subagent end 5>\n<memory>\nfigured out\n<memory>"),
            Reply::FormatError(_)
        ));
    }

    #[test]
    fn deliberate_replies_are_pulled_out_and_stripped() {
        let reply = "done\n<memory>\nfigured out\n<memory>\n<deliberate reply>\nfor the parent\n<deliberate reply>\nmore text";
        assert_eq!(
            deliberate_replies(reply),
            vec!["for the parent".to_string()]
        );
        let rest = strip_deliberate(&strip_memory(reply));
        assert_eq!(rest.trim(), "done\nmore text");
        let odd = "done\n<memory>\nfigured out\n<memory>\n<deliberate reply>\nno end";
        assert!(matches!(parse(odd), Reply::FormatError(_)));
    }

    #[test]
    fn plain_code_block_stays_text() {
        let s = "```rust\nfn foo() {}\n```";
        assert_eq!(
            parse(&format!("{s}\n<memory>\nfigured out\n<memory>")),
            Reply::Text(s.into())
        );
    }
}
