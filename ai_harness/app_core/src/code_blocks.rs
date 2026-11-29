//! Splitting a reply's text into prose and fenced code blocks, so the UI
//! can draw code in a monospaced block instead of running it into the
//! paragraph. Parsing keeps the fences here rather than in reply.rs: a
//! fenced block inside a reply is presentation, not protocol.
//!
//! A fence opens with three or more backticks and the language name after
//! them, and closes with a line of backticks only. An unclosed fence runs to
//! the end of the text, which is what a reply looks like mid-stream.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    /// A run of prose, with edge blank lines trimmed.
    Text(String),
    /// A fenced block. `lang` is the word after the opening fence, empty
    /// when there wasn't one.
    Code { lang: String, body: String },
}

pub fn split(text: &str) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    let mut prose: Vec<String> = Vec::new();
    let mut code: Option<(String, Vec<String>)> = None;

    for line in text.lines() {
        let trimmed = line.trim();
        if code.is_some() && is_fence(trimmed) {
            if let Some((lang, body)) = code.take() {
                out.push(Segment::Code {
                    lang,
                    body: body.join("\n"),
                });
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
        prose.push(line.to_string());
    }
    if let Some((lang, body)) = code {
        out.push(Segment::Code {
            lang,
            body: body.join("\n"),
        });
    }
    flush_prose(&mut prose, &mut out);
    out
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
}
