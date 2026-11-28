//! Turn a ParsedTokens into (patterns, path-words, optional note).
//!
//! When -e was given, every positional is a path. Otherwise the first
//! positional is the pattern and the remaining ones are read from the
//! END backwards, collecting path-ish tokens until the first token that
//! is not path-ish. Everything before that boundary joins into the
//! pattern with single spaces.

use std::path::Path;

use crate::hidden::HiddenSet;

use super::parse_tokens::ParsedTokens;
use super::path_checks::expand_path;

pub(crate) fn decide(
    parsed: &ParsedTokens,
    cwd: &Path,
    hidden: &HiddenSet,
) -> (Vec<String>, Vec<String>, Option<String>) {
    if parsed.had_e {
        return (parsed.patterns_from_e.clone(), parsed.positionals.clone(), None);
    }
    let Some(first) = parsed.positionals.first().cloned() else {
        return (Vec::new(), Vec::new(), None);
    };
    let rest = &parsed.positionals[1..];
    let mut path_start = rest.len();
    while path_start > 0 {
        if !is_path_ish(&rest[path_start - 1], cwd, hidden) {
            break;
        }
        path_start -= 1;
    }
    let (pattern_words, pwords) = rest.split_at(path_start);
    let mut joined = first;
    for w in pattern_words {
        joined.push(' ');
        joined.push_str(w);
    }
    let note = if !pattern_words.is_empty() {
        Some(format!(
            "pattern was read as {:?} because {:?} is not a path; quote multi-word patterns.",
            joined, pattern_words[0]
        ))
    } else {
        None
    };
    (vec![joined], pwords.to_vec(), note)
}

fn is_path_ish(tok: &str, cwd: &Path, hidden: &HiddenSet) -> bool {
    let expanded = expand_path(tok, cwd);
    if hidden.is_hidden(&expanded) {
        return true;
    }
    if tok.contains('/') {
        return true;
    }
    expanded.exists()
}
