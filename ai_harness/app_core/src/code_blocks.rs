//! Splitting a reply's text into prose, fenced code blocks and the reply's
//! special blocks, so the UI can draw each block in its own box instead of
//! running it into the paragraph. Parsing keeps the fences here rather than
//! in reply.rs: a fenced block inside a reply is presentation, not protocol.
//!
//! A fence opens with three or more backticks and the language name after
//! them, and closes with a line of backticks only. An unclosed fence runs to
//! the end of the text, which is what a reply looks like mid-stream.
//!
//! A special block is a marker line alone on its own line opening it and the
//! matching closer ending it: the zap, shell, propose or list marker, the
//! websearch tag, a subagent start or talk tag closed by its own end tag, or
//! a deliberate reply tag. It is drawn as a code block of its own, titled
//! with the kind of block.

use crate::reply::{
    subagent_tag, DELIBERATE_REPLY_MARKER, LIST_MARKER, PROPOSE_MARKER, SHELL_MARKER,
    WEBSEARCH_MARKER, ZAP_MARKER,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    /// A run of prose, with edge blank lines trimmed.
    Text(String),
    /// A fenced block. `lang` is the word after the opening fence, empty
    /// when there wasn't one.
    Code { lang: String, body: String },
    /// One of the reply's marker-delimited blocks. `body` is what sits
    /// between the markers.
    Special { kind: SpecialKind, body: String },
}

/// Which special block a marker pair opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecialKind {
    Zap,
    Shell,
    Propose,
    List,
    WebSearch,
    SubagentStart,
    SubagentTalk,
    DeliberateReply,
}

impl SpecialKind {
    /// The title the block's head strip shows.
    pub fn title(self) -> &'static str {
        match self {
            SpecialKind::Zap => "zap",
            SpecialKind::Shell => "shell",
            SpecialKind::Propose => "propose",
            SpecialKind::List => "list",
            SpecialKind::WebSearch => "web search",
            SpecialKind::SubagentStart => "subagent start",
            SpecialKind::SubagentTalk => "subagent talk",
            SpecialKind::DeliberateReply => "deliberate reply",
        }
    }
}

pub fn split(text: &str) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    let mut prose: Vec<String> = Vec::new();
    let mut code: Option<(String, Vec<String>)> = None;
    let mut special: Option<(SpecialKind, Option<String>, Vec<String>)> = None;

    for line in text.lines() {
        let trimmed = line.trim();
        if special.is_some() {
            let closes = match &special {
                Some((kind, id, _)) => special_close(trimmed, *kind, id.as_deref()),
                None => false,
            };
            if closes {
                if let Some((kind, _, body)) = special.take() {
                    out.push(Segment::Special {
                        kind,
                        body: body.join("\n"),
                    });
                }
            } else if let Some((_, _, body)) = special.as_mut() {
                body.push(line.to_string());
            }
            continue;
        }
        if code.is_some() && is_fence(trimmed) {
            if let Some((lang, body)) = code.take() {
                push_code(&mut out, lang, body.join("\n"));
            }
            continue;
        }
        if let Some((_, body)) = code.as_mut() {
            body.push(line.to_string());
            continue;
        }
        if let Some(lang) = open_fence(trimmed) {
            flush_prose(&mut prose, &mut out);
            code = Some((lang, Vec::new()));
            continue;
        }
        if let Some((kind, id)) = special_open(trimmed) {
            flush_prose(&mut prose, &mut out);
            special = Some((kind, id, Vec::new()));
            continue;
        }
        prose.push(line.to_string());
    }
    if let Some((kind, _, body)) = special {
        out.push(Segment::Special {
            kind,
            body: body.join("\n"),
        });
    }
    if let Some((lang, body)) = code {
        push_code(&mut out, lang, body.join("\n"));
    }
    flush_prose(&mut prose, &mut out);
    out
}

/// Pushes a finished fenced block, as a special block instead when the
/// language word names one or the body is one whole special block. Models
/// wrap their blocks in backticks often enough that drawing those as plain
/// code would lose the title and the tint.
fn push_code(out: &mut Vec<Segment>, lang: String, body: String) {
    if let Some(kind) = special_lang(&lang) {
        out.push(Segment::Special { kind, body });
        return;
    }
    if let Some((kind, inner)) = whole_special(&body) {
        out.push(Segment::Special {
            kind,
            body: inner,
        });
        return;
    }
    out.push(Segment::Code { lang, body });
}

/// The special kind a fence's language word names, if it names one.
fn special_lang(lang: &str) -> Option<SpecialKind> {
    match special_open(lang.trim()) {
        Some((kind, _)) => Some(kind),
        None => None,
    }
}

/// A fenced body whose first and last non-blank lines are one special
/// block's markers: the kind and what sits between them.
fn whole_special(body: &str) -> Option<(SpecialKind, String)> {
    let lines: Vec<&str> = body.lines().collect();
    let first = lines.iter().position(|l| !l.trim().is_empty())?;
    let last = lines.iter().rposition(|l| !l.trim().is_empty())?;
    if first >= last {
        return None;
    }
    let (kind, id) = special_open(lines[first].trim())?;
    if !special_close(lines[last].trim(), kind, id.as_deref()) {
        return None;
    }
    Some((kind, lines[first + 1..last].join("\n")))
}

/// A marker line that opens a special block: the kind, plus the subagent
/// number for the subagent kinds. None for anything else, including a
/// subagent end tag, which only ever closes.
fn special_open(trimmed: &str) -> Option<(SpecialKind, Option<String>)> {
    if trimmed == ZAP_MARKER {
        return Some((SpecialKind::Zap, None));
    }
    if trimmed == SHELL_MARKER {
        return Some((SpecialKind::Shell, None));
    }
    if trimmed == PROPOSE_MARKER {
        return Some((SpecialKind::Propose, None));
    }
    if trimmed == LIST_MARKER {
        return Some((SpecialKind::List, None));
    }
    if trimmed == WEBSEARCH_MARKER {
        return Some((SpecialKind::WebSearch, None));
    }
    if trimmed == DELIBERATE_REPLY_MARKER {
        return Some((SpecialKind::DeliberateReply, None));
    }
    let (tag, id) = subagent_tag(trimmed)?;
    match tag {
        "start" => Some((SpecialKind::SubagentStart, Some(id.to_string()))),
        "talk" => Some((SpecialKind::SubagentTalk, Some(id.to_string()))),
        _ => None,
    }
}

/// Whether `trimmed` closes a special block of this kind. A subagent block
/// only closes on its own end tag with the same number.
fn special_close(trimmed: &str, kind: SpecialKind, id: Option<&str>) -> bool {
    match kind {
        SpecialKind::Zap => trimmed == ZAP_MARKER,
        SpecialKind::Shell => trimmed == SHELL_MARKER,
        SpecialKind::Propose => trimmed == PROPOSE_MARKER,
        SpecialKind::List => trimmed == LIST_MARKER,
        SpecialKind::WebSearch => trimmed == WEBSEARCH_MARKER,
        SpecialKind::DeliberateReply => trimmed == DELIBERATE_REPLY_MARKER,
        SpecialKind::SubagentStart | SpecialKind::SubagentTalk => {
            matches!(subagent_tag(trimmed), Some(("end", end_id)) if id == Some(end_id))
        }
    }
}

fn flush_prose(prose: &mut Vec<String>, out: &mut Vec<Segment>) {
    if prose.is_empty() {
        return;
    }
    let joined = prose.join("\n");
    prose.clear();
    let trimmed = joined.trim_matches('\n');
    if !trimmed.is_empty() {
        out.push(Segment::Text(trimmed.to_string()));
    }
}

/// Three or more backticks and nothing else.
fn is_fence(trimmed: &str) -> bool {
    trimmed.len() >= 3 && trimmed.chars().all(|c| c == '`')
}

/// A fence that isn't closed yet: three or more backticks at the start of
/// the line. Returns the language word, empty when there is none.
fn open_fence(trimmed: &str) -> Option<String> {
    let rest = trimmed.strip_prefix("```")?;
    if rest.starts_with('`') && !rest.chars().all(|c| c == '`') {
        return None;
    }
    let ticks = rest.chars().take_while(|c| *c == '`').count();
    let lang = rest.get(ticks..).unwrap_or("").trim();
    if lang.contains('`') {
        return None;
    }
    Some(lang.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_is_one_segment() {
        assert_eq!(
            split("hello\nthere"),
            vec![Segment::Text("hello\nthere".to_string())]
        );
    }

    #[test]
    fn a_fence_in_the_middle_splits_into_three() {
        let text = "before\n```rust\nfn foo() {}\n```\nafter";
        assert_eq!(
            split(text),
            vec![
                Segment::Text("before".to_string()),
                Segment::Code {
                    lang: "rust".to_string(),
                    body: "fn foo() {}".to_string(),
                },
                Segment::Text("after".to_string()),
            ]
        );
    }

    #[test]
    fn an_unclosed_fence_runs_to_the_end() {
        assert_eq!(
            split("x\n```sh\nls -l"),
            vec![
                Segment::Text("x".to_string()),
                Segment::Code {
                    lang: "sh".to_string(),
                    body: "ls -l".to_string(),
                },
            ]
        );
    }

    #[test]
    fn a_fence_without_a_language_has_an_empty_label() {
        assert_eq!(
            split("```\ncode\n```"),
            vec![Segment::Code {
                lang: String::new(),
                body: "code".to_string(),
            }]
        );
    }

    #[test]
    fn indented_code_lines_keep_their_indentation() {
        let segments = split("```rust\nfn f() {\n    body\n}\n```");
        let body = match &segments[0] {
            Segment::Code { body, .. } => body.clone(),
            other => panic!("expected code, got {other:?}"),
        };
        assert_eq!(body, "fn f() {\n    body\n}");
    }

    #[test]
    fn an_empty_text_is_no_segments() {
        assert!(split("").is_empty());
        assert!(split("\n\n").is_empty());
    }

    #[test]
    fn an_inline_triple_backtick_mid_line_is_not_a_fence() {
        let segments = split("use ``` here");
        assert_eq!(segments, vec![Segment::Text("use ``` here".to_string())]);
    }

    #[test]
    fn a_zap_block_between_prose_is_special() {
        let text = format!("before\n{ZAP_MARKER}\ncat /tmp/a\n{ZAP_MARKER}\nafter");
        assert_eq!(
            split(&text),
            vec![
                Segment::Text("before".to_string()),
                Segment::Special {
                    kind: SpecialKind::Zap,
                    body: "cat /tmp/a".to_string(),
                },
                Segment::Text("after".to_string()),
            ]
        );
    }

    #[test]
    fn a_shell_block_is_special() {
        let text = format!("{SHELL_MARKER}\nls -l\n{SHELL_MARKER}");
        assert_eq!(
            split(&text),
            vec![Segment::Special {
                kind: SpecialKind::Shell,
                body: "ls -l".to_string(),
            }]
        );
    }

    #[test]
    fn a_subagent_talk_block_is_special() {
        let text = "<subagent talk 5>\ndo more\n<subagent end 5>";
        assert_eq!(
            split(text),
            vec![Segment::Special {
                kind: SpecialKind::SubagentTalk,
                body: "do more".to_string(),
            }]
        );
    }

    #[test]
    fn a_deliberate_reply_is_special() {
        let text = format!("{DELIBERATE_REPLY_MARKER}\nback to you\n{DELIBERATE_REPLY_MARKER}");
        assert_eq!(
            split(&text),
            vec![Segment::Special {
                kind: SpecialKind::DeliberateReply,
                body: "back to you".to_string(),
            }]
        );
    }

    #[test]
    fn a_marker_inside_a_line_is_prose() {
        let text = format!("say {ZAP_MARKER} inline");
        assert_eq!(split(&text), vec![Segment::Text(text)]);
    }

    #[test]
    fn a_fenced_wrapped_special_block_is_special() {
        let text = format!("```\n{ZAP_MARKER}\ncat /tmp/a\n{ZAP_MARKER}\n```");
        assert_eq!(
            split(&text),
            vec![Segment::Special {
                kind: SpecialKind::Zap,
                body: "cat /tmp/a".to_string(),
            }]
        );
    }

    #[test]
    fn a_special_marker_inside_a_code_fence_stays_code() {
        let text = "```sh\necho hi\n```";
        assert_eq!(
            split(text),
            vec![Segment::Code {
                lang: "sh".to_string(),
                body: "echo hi".to_string(),
            }]
        );
    }
}