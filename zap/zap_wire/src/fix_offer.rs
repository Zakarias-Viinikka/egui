//! Structured fix offers that zapgui hands back to zapcli: a step number
//! asking zapcli to resend the chain with an overwrite turned into a
//! create. The corrected chain is verified by re-parsing and comparing
//! step by step, so it provably differs only by that one verb.

use crate::chain::{parse_with_lines, ParseConfig, Verb};

const TRAILER_PREFIX: &str = "zap-fix:overwrite-to-create:";

/// A verified verb-swap offer.
pub struct Offer {
    /// The corrected chain text, ready to send.
    pub corrected: String,
    /// The overwrite step's original path, for the hint line.
    pub path: String,
    /// The 1-based step number that was swapped.
    pub step_number: usize,
}

/// One trailer line for the reply to zapcli. Callers append it on its
/// own line after the failure sentence.
pub fn trailer(step_number: usize) -> String {
    format!("{}{}", TRAILER_PREFIX, step_number)
}

/// Strip a trailer line if present. Looks only at the last line.
pub fn split_reply(reply: &str) -> (String, Option<usize>) {
    if let Some(nl) = reply.rfind('\n') {
        let last = &reply[nl + 1..];
        if let Some(rest) = last.strip_prefix(TRAILER_PREFIX) {
            if let Ok(n) = rest.parse::<usize>() {
                if n >= 1 {
                    return (reply[..nl].to_string(), Some(n));
                }
            }
        }
    }
    (reply.to_string(), None)
}

/// Turn step N from overwrite to create in the chain text and verify the
/// result is a verb-swap and nothing else. None when the swap can't be
/// made (out of range, wrong verb, re-parse mismatch, body differs by
/// more than create's trailing-newline rule).
pub fn overwrite_to_create(
    input: &str,
    step_number: usize,
    config: &ParseConfig,
) -> Option<Offer> {
    if step_number == 0 {
        return None;
    }
    let original = parse_with_lines(input, config).ok()?;
    let orig_idx = step_number - 1;
    let (orig_step, header_line) = original.get(orig_idx)?;
    if orig_step.verb != Verb::Overwrite {
        return None;
    }

    // Rewrite only the header line's first word.
    let mut corrected = String::with_capacity(input.len());
    for (i, line) in input.split_inclusive('\n').enumerate() {
        if i + 1 == *header_line {
            let trimmed = line.trim_start();
            let word_end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
            if &trimmed[..word_end] != "overwrite" {
                return None;
            }
            let lead_len = line.len() - trimmed.len();
            corrected.push_str(&line[..lead_len]);
            corrected.push_str("create");
            corrected.push_str(&trimmed[word_end..]);
        } else {
            corrected.push_str(line);
        }
    }

    // Re-parse and compare step by step.
    let new_parsed = parse_with_lines(&corrected, config).ok()?;
    if new_parsed.len() != original.len() {
        return None;
    }
    for (i, (new_step, _)) in new_parsed.iter().enumerate() {
        let (old_step, _) = &original[i];
        if i == orig_idx {
            if new_step.verb != Verb::Create {
                return None;
            }
            if new_step.path != old_step.path
                || new_step.dest != old_step.dest
                || new_step.count != old_step.count
                || new_step.no_newline != old_step.no_newline
                || new_step.args != old_step.args
                || new_step.cwd != old_step.cwd
            {
                return None;
            }
            let body_ok = new_step.new_text == old_step.new_text
                || new_step.new_text == format!("{}\n", old_step.new_text);
            if !body_ok {
                return None;
            }
        } else if new_step != old_step {
            return None;
        }
    }

    Some(Offer {
        corrected,
        path: orig_step.path.clone(),
        step_number,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> ParseConfig {
        ParseConfig::empty()
    }

    #[test]
    fn trailer_round_trips() {
        let t = trailer(3);
        let reply = format!("zap: nothing was written.\n{}", t);
        let (body, n) = split_reply(&reply);
        assert_eq!(n, Some(3));
        assert_eq!(body, "zap: nothing was written.");
    }

    #[test]
    fn no_trailer_passes_through_unchanged() {
        let (body, n) = split_reply("zap: nothing was written.");
        assert_eq!(n, None);
        assert_eq!(body, "zap: nothing was written.");
    }

    #[test]
    fn trailer_with_bad_number_is_ignored() {
        let (_, n) = split_reply("zap: fail\nzap-fix:overwrite-to-create:abc");
        assert_eq!(n, None);
    }

    #[test]
    fn trailer_zero_is_ignored() {
        let (_, n) = split_reply("zap: fail\nzap-fix:overwrite-to-create:0");
        assert_eq!(n, None);
    }

    #[test]
    fn trailer_lookalike_elsewhere_is_ignored() {
        let (_, n) = split_reply("zap-fix:overwrite-to-create:3\nzap: real failure.");
        assert_eq!(n, None);
    }

    #[test]
    fn overwrite_to_create_swaps_the_right_step() {
        let input = "delete /tmp/a\noverwrite /tmp/b\n@new\ncontent\n@end\n";
        let offer = overwrite_to_create(input, 2, &cfg()).expect("offer");
        assert_eq!(offer.path, "/tmp/b");
        assert!(offer.corrected.contains("create /tmp/b"));
        assert!(offer.corrected.contains("delete /tmp/a"));
    }

    #[test]
    fn overwrite_to_create_ignores_body_text_mentioning_overwrite() {
        let input = "overwrite /tmp/a\n@new\nthis mentions overwrite\n@end\n";
        let offer = overwrite_to_create(input, 1, &cfg()).expect("offer");
        assert!(offer.corrected.starts_with("create /tmp/a"));
        assert!(offer.corrected.contains("this mentions overwrite"));
    }

    #[test]
    fn overwrite_to_create_refuses_non_overwrite_step() {
        assert!(overwrite_to_create("delete /tmp/a\n", 1, &cfg()).is_none());
        assert!(overwrite_to_create("create /tmp/a\n@new\nx\n@end\n", 1, &cfg()).is_none());
    }

    #[test]
    fn overwrite_to_create_refuses_out_of_range() {
        let input = "overwrite /tmp/a\n@new\nx\n@end\n";
        assert!(overwrite_to_create(input, 2, &cfg()).is_none());
        assert!(overwrite_to_create(input, 0, &cfg()).is_none());
    }

    #[test]
    fn overwrite_to_create_handles_quoted_path() {
        let input = "overwrite \"/tmp/a b\"\n@new\nx\n@end\n";
        let offer = overwrite_to_create(input, 1, &cfg()).expect("offer");
        assert_eq!(offer.path, "/tmp/a b");
        assert!(offer.corrected.contains("create \"/tmp/a b\""));
    }

    #[test]
    fn overwrite_to_create_handles_multi_path_delete_before() {
        let input = "delete /a /b /c\noverwrite /tmp/d\n@new\nx\n@end\n";
        let offer = overwrite_to_create(input, 4, &cfg()).expect("offer");
        assert_eq!(offer.path, "/tmp/d");
    }

    #[test]
    fn overwrite_to_create_handles_crlf() {
        let input = "overwrite /tmp/a\r\n@new\r\nx\r\n@end\r\n";
        let offer = overwrite_to_create(input, 1, &cfg()).expect("offer");
        assert!(offer.corrected.contains("\r\n"));
    }
}
