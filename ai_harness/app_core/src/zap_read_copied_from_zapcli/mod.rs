//! Read verbs copied from zapcli.
//!
//! zapcli's read verbs run inside the zapcli process and never reach
//! zapgui, so nothing on the zap side answers them: a read sent over the
//! socket comes back as "zapgui: got ...". The originals are under
//! zap/zapcli/app_core/src/command_router/core_commands/.
//!
//! This copy keeps their messages, limits and hidden.txt checks. It drops
//! the Line styling and the clipboard, and it resolves relative paths
//! against the same scratch folder zap runs chains in. If something
//! changes in zapcli's copy, change it here.

mod cat;
mod head;
mod ls;
mod path;
mod t;
mod tail;
mod wc;

use std::path::PathBuf;

/// The folder zap runs chains in. Relative paths resolve against it, the
/// same way zapgui resolves them in a chain.
pub const CWD: &str = "/tmp/ai_harness_scratch";

/// The verbs this module answers. Every line of a block that goes here
/// must start with one of them.
pub const VERBS: [&str; 6] = ["cat", "head", "tail", "wc", "ls", "t"];

/// Runs one read block. Each non-blank line is one command, the way zapcli
/// treats its input. The first failing command returns its error and the
/// rest of the block does not run.
pub fn run_block(block: &str) -> Result<String, String> {
    let cwd = PathBuf::from(CWD);
    let mut out = String::new();
    for line in block.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let words = tokenize(trimmed);
        let Some((verb, args)) = words.split_first() else {
            continue;
        };
        let text = match verb.as_str() {
            "cat" => cat::run(args, &cwd),
            "head" => head::run(args, &cwd),
            "tail" => tail::run(args, &cwd),
            "wc" => wc::run(args, &cwd),
            "ls" => ls::run(args, &cwd),
            "t" => t::run(args, &cwd),
            other => Err(format!("{other}: not a read verb")),
        }?;
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&text);
    }
    Ok(out)
}

/// Splits on whitespace; one matching pair of quotes around a token is
/// stripped. No escapes, no expansions. Copied from zapcli's
/// general_util/path_parsing.rs split_quoted.
fn tokenize(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_quote: Option<char> = None;
    for c in line.chars() {
        match in_quote {
            Some(q) => {
                if c == q {
                    in_quote = None;
                } else {
                    current.push(c);
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    in_quote = Some(c);
                } else if c.is_whitespace() {
                    if !current.is_empty() {
                        out.push(std::mem::take(&mut current));
                    }
                } else {
                    current.push(c);
                }
            }
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenize_keeps_a_quoted_space() {
        assert_eq!(tokenize("cat \"/a b.txt\""), vec!["cat", "/a b.txt"]);
    }

    #[test]
    fn run_block_rejects_a_line_that_is_not_a_read() {
        let err = run_block("create /tmp/x").unwrap_err();
        assert!(err.contains("not a read verb"), "got: {err}");
    }
}
