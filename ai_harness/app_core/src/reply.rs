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
    FormatError(String),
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

/// Parse a reply into one of the four shapes, discarding any header.
pub fn parse(text: &str) -> Reply {
    parse_with_header(text).reply
}

/// Parse a reply, capturing the text above the opening marker as `header`.
/// Text before the marker is a header, not a format error. Text after the
/// closing marker is still an error.
pub fn parse_with_header(text: &str) -> ParsedReply {
    let body: String = match strip_fence(text) {
        Some(stripped) if has_marker(&stripped) => stripped,
        _ => text.to_string(),
    };
    let lines: Vec<&str> = body.lines().collect();
    let mut marks: Vec<(usize, Marker)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        match line.trim() {
            ZAP_MARKER => marks.push((i, Marker::Zap)),
            SHELL_MARKER => marks.push((i, Marker::Shell)),
            PROPOSE_MARKER => marks.push((i, Marker::Propose)),
            LIST_MARKER => marks.push((i, Marker::List)),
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
    };
    ParsedReply { header, reply, footer }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    Zap,
    Shell,
    Propose,
    List,
}

impl Marker {
    fn marker(self) -> &'static str {
        match self {
            Marker::Zap => ZAP_MARKER,
            Marker::Shell => SHELL_MARKER,
            Marker::Propose => PROPOSE_MARKER,
            Marker::List => LIST_MARKER,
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
        l == ZAP_MARKER || l == SHELL_MARKER || l == PROPOSE_MARKER || l == LIST_MARKER
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_only_is_text() {
        assert_eq!(parse("hello"), Reply::Text("hello".into()));
        assert_eq!(parse("hello\nworld"), Reply::Text("hello\nworld".into()));
    }

    #[test]
    fn lone_zap_block() {
        assert_eq!(parse("©©\ncat /tmp/a\n©©"), Reply::Zap("cat /tmp/a".into()));
    }

    #[test]
    fn lone_shell_block() {
        assert_eq!(
            parse("¥¥\ncd ~/x && cargo build\n¥¥"),
            Reply::Shell("cd ~/x && cargo build".into())
        );
    }

    #[test]
    fn unclosed_block_is_error() {
        assert!(matches!(parse("©©\ncat /tmp/a\n"), Reply::FormatError(_)));
    }

    #[test]
    fn lone_propose_block() {
        assert_eq!(
            parse("€€\necho hi\n€€"),
            Reply::ProposePreApprove("echo hi".into())
        );
    }

    #[test]
    fn lone_list_block() {
        assert!(matches!(parse("§§\n§§"), Reply::ListPreApprovals));
    }

    #[test]
    fn mismatched_propose_list_is_error() {
        assert!(matches!(
            parse("€€\necho hi\n§§"),
            Reply::FormatError(_)
        ));
    }

    #[test]
    fn two_blocks_is_error() {
        assert!(matches!(
            parse("©©\na\n©©\n¥¥\nb\n¥¥"),
            Reply::FormatError(_)
        ));
    }

    #[test]
    fn header_plus_block_keeps_header() {
        let parsed = parse_with_header("explain\n©©\na\n©©");
        assert_eq!(parsed.header.as_deref(), Some("explain"));
        assert_eq!(parsed.reply, Reply::Zap("a".into()));
    }

    #[test]
    fn text_after_block_becomes_footer() {
        let parsed = parse_with_header("©©\na\n©©\nexplain");
        assert_eq!(parsed.footer.as_deref(), Some("explain"));
        assert_eq!(parsed.reply, Reply::Zap("a".into()));
    }

    #[test]
    fn mismatched_markers_is_error() {
        assert!(matches!(parse("©©\na\n¥¥"), Reply::FormatError(_)));
    }

    #[test]
    fn backtick_wrapped_zap_block() {
        assert_eq!(
            parse("```\n©©\ncat /tmp/a\n©©\n```"),
            Reply::Zap("cat /tmp/a".into())
        );
    }

    #[test]
    fn backtick_wrapped_content() {
        assert_eq!(
            parse("©©\n```\ncat /tmp/a\n```\n©©"),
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
    fn plain_code_block_stays_text() {
        let s = "```rust\nfn foo() {}\n```";
        assert_eq!(parse(s), Reply::Text(s.into()));
    }
}
