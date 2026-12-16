//! Retry record ids: how zapgui names a finished chain so that a later
//! `retry` can pick that chain out of several, and the two text shapes
//! the id travels in.
//!
//! The id rides at the end of the report as its own line, `zap-retry:<id>`,
//! the same trailer convention as `fix_offer`. A retry request names the
//! record with a leading `@<id>` token: `retry @<id> 2 5 [body]`. A
//! request with no id token means what it always meant: the one record
//! that exists. (When several exist and no id is given, the caller
//! refuses and asks for one.)

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

const TRAILER_PREFIX: &str = "zap-retry:";
/// The character that marks an id token in a retry request. Chosen so it
/// can't be confused with a step number (`2`) or a drop (`-2`).
const REQUEST_PREFIX: char = '@';

static SEQ: AtomicU64 = AtomicU64::new(1);
static SALT: OnceLock<String> = OnceLock::new();

/// Four lowercase hex digits fixed for the life of the process, so an id
/// from an earlier run of zapgui can't accidentally name a new record.
fn salt() -> &'static str {
    SALT.get_or_init(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let pid = std::process::id() as u128;
        format!("{:04x}", (pid ^ nanos) as u16)
    })
}

fn base36(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut out: Vec<char> = Vec::new();
    while n > 0 {
        let d = (n % 36) as u32;
        out.push(std::char::from_digit(d, 36).unwrap_or('0'));
        n /= 36;
    }
    out.reverse();
    out.into_iter().collect()
}

/// A retry record id. Opaque to clients; only equality and the two text
/// shapes matter. Format: `r<salt>-<seq>`, e.g. `r3f2a-7`. The salt is
/// four lowercase hex digits per process, the sequence counts records in
/// base 36.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RetryId(String);

impl RetryId {
    /// A fresh id, unique within this process.
    pub fn next() -> Self {
        let seq = SEQ.fetch_add(1, Ordering::SeqCst);
        Self(format!("r{}-{}", salt(), base36(seq)))
    }

    /// Parse an id token, without the request's `@`. Only the exact shape
    /// `next` produces is accepted.
    pub fn parse(token: &str) -> Option<Self> {
        let rest = token.strip_prefix('r')?;
        let (salt_part, seq_part) = rest.split_once('-')?;
        if salt_part.len() != 4 {
            return None;
        }
        let hex_lower = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
        if !salt_part.chars().all(hex_lower) {
            return None;
        }
        if seq_part.is_empty() {
            return None;
        }
        if !seq_part.chars().all(|c| c.is_ascii_digit() || ('a'..='z').contains(&c)) {
            return None;
        }
        Some(Self(token.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The trailer line for a report: `zap-retry:<id>`. Callers put it on its
/// own line, last in the report, so `split_report` can find it.
pub fn trailer(id: &RetryId) -> String {
    format!("{TRAILER_PREFIX}{}", id.as_str())
}

/// Strip the retry trailer from a report. Checks the last line first,
/// like `fix_offer::split_reply`. A report can also end in a fix-offer
/// trailer (`zap-fix:...`) that has to stay last for fix_offer to find
/// it; in that case the retry trailer sits on the line before and is
/// removed from there, leaving the fix-offer line in place. Returns the
/// report unchanged with None when no valid trailer is there.
pub fn split_report(report: &str) -> (String, Option<RetryId>) {
    if let Some((head, id)) = take_trailer_line(report) {
        return (head, Some(id));
    }
    let Some(nl) = report.rfind('\n') else {
        return (report.to_string(), None);
    };
    let last = &report[nl + 1..];
    if !last.starts_with("zap-fix:") {
        return (report.to_string(), None);
    }
    match take_trailer_line(&report[..nl]) {
        Some((head, id)) => (format!("{head}\n{last}"), Some(id)),
        None => (report.to_string(), None),
    }
}

/// Split off a trailing `zap-retry:<id>` line if that is the last line.
fn take_trailer_line(report: &str) -> Option<(String, RetryId)> {
    match report.rfind('\n') {
        Some(nl) => {
            let last = &report[nl + 1..];
            let raw = last.strip_prefix(TRAILER_PREFIX)?;
            let id = RetryId::parse(raw)?;
            Some((report[..nl].to_string(), id))
        }
        None => {
            let raw = report.strip_prefix(TRAILER_PREFIX)?;
            let id = RetryId::parse(raw)?;
            Some((String::new(), id))
        }
    }
}

/// Split a retry request's argument text into an optional record id and
/// the rest, byte for byte as it came in (step numbers, drops, and any
/// body after the first newline).
///
/// Only a leading `@<id>` token counts: `retry @r3f2a-7 2 5` gives
/// `(Some(r3f2a-7), " 2 5")`, `retry 2 5` gives `(None, " 2 5")`. A
/// leading `@` token that isn't a valid id is an error, not a step
/// number, so a typo can't silently pick the wrong record.
pub fn split_request(rest: &str) -> Result<(Option<RetryId>, &str), String> {
    let line_end = rest.find('\n').unwrap_or(rest.len());
    let head = &rest[..line_end];
    let start = head.len() - head.trim_start().len();
    let after_ws = &head[start..];
    let tok_len = after_ws
        .find(char::is_whitespace)
        .unwrap_or(after_ws.len());
    let tok = &after_ws[..tok_len];
    let Some(raw) = tok.strip_prefix(REQUEST_PREFIX) else {
        return Ok((None, rest));
    };
    let id = RetryId::parse(raw).ok_or_else(|| format!("zapgui: bad retry id {tok}"))?;
    Ok((Some(id), &rest[start + tok_len..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_ids_are_distinct_and_parse_back() {
        let a = RetryId::next();
        let b = RetryId::next();
        assert_ne!(a, b);
        assert_eq!(RetryId::parse(a.as_str()), Some(a.clone()));
        assert_eq!(RetryId::parse(b.as_str()), Some(b.clone()));
        assert!(a.as_str().starts_with('r'));
    }

    #[test]
    fn parse_rejects_wrong_shapes() {
        assert!(RetryId::parse("").is_none());
        assert!(RetryId::parse("r").is_none());
        assert!(RetryId::parse("r-1").is_none());
        assert!(RetryId::parse("r3f2a-").is_none());
        assert!(RetryId::parse("r3f2-7").is_none());
        assert!(RetryId::parse("r3F2A-7").is_none());
        assert!(RetryId::parse("x3f2a-7").is_none());
        assert!(RetryId::parse("@r3f2a-7").is_none());
        assert!(RetryId::parse("r3f2a-7-1").is_none());
        assert!(RetryId::parse("2").is_none());
    }

    #[test]
    fn trailer_round_trips() {
        let id = RetryId::parse("r3f2a-7").expect("id");
        let report = format!("zap: nothing was written.\n{}", trailer(&id));
        let (body, got) = split_report(&report);
        assert_eq!(got, Some(id));
        assert_eq!(body, "zap: nothing was written.");
    }

    #[test]
    fn no_trailer_passes_through_unchanged() {
        let (body, id) = split_report("zap: nothing was written.");
        assert_eq!(id, None);
        assert_eq!(body, "zap: nothing was written.");
    }

    #[test]
    fn trailer_with_bad_id_is_ignored() {
        let (_, id) = split_report("zap: fail\nzap-retry:nope");
        assert_eq!(id, None);
    }

    #[test]
    fn trailer_lookalike_elsewhere_is_ignored() {
        let (_, id) = split_report("zap-retry:r3f2a-7\nzap: real failure.");
        assert_eq!(id, None);
    }

    #[test]
    fn split_report_finds_the_trailer_before_a_fix_offer_line() {
        let id = RetryId::parse("r3f2a-7").expect("id");
        let report = format!(
            "zap: nothing was written.\n{}\nzap-fix:overwrite-to-create:2",
            trailer(&id)
        );
        let (body, got) = split_report(&report);
        assert_eq!(got, Some(id));
        assert_eq!(body, "zap: nothing was written.\nzap-fix:overwrite-to-create:2");
    }

    #[test]
    fn split_report_ignores_a_retry_line_before_a_non_fix_last_line() {
        let id = RetryId::parse("r3f2a-7").expect("id");
        let report = format!("zap: fail.\n{}\ntrailing note", trailer(&id));
        let (body, got) = split_report(&report);
        assert_eq!(got, None);
        assert_eq!(body, report);
    }

    #[test]
    fn split_request_reads_a_leading_id() {
        let (id, rest) = split_request("@r3f2a-7 2 5").expect("split");
        assert_eq!(id, RetryId::parse("r3f2a-7"));
        assert_eq!(rest, " 2 5");
    }

    #[test]
    fn split_request_without_id_returns_everything() {
        let (id, rest) = split_request("2 5").expect("split");
        assert_eq!(id, None);
        assert_eq!(rest, "2 5");
        let (id, rest) = split_request("").expect("split");
        assert_eq!(id, None);
        assert_eq!(rest, "");
    }

    #[test]
    fn split_request_keeps_the_body_after_a_newline() {
        let (id, rest) =
            split_request("@r3f2a-7 2\ncreate /tmp/a\n@new\nx\n@end").expect("split");
        assert_eq!(id, RetryId::parse("r3f2a-7"));
        assert!(rest.starts_with(" 2\ncreate /tmp/a"), "got: {rest:?}");
    }

    #[test]
    fn split_request_id_only_leaves_the_newline_and_body() {
        let (id, rest) = split_request("@r3f2a-7\ncreate /tmp/a").expect("split");
        assert_eq!(id, RetryId::parse("r3f2a-7"));
        assert_eq!(rest, "\ncreate /tmp/a");
    }

    #[test]
    fn split_request_rejects_a_bad_id_token() {
        let err = split_request("@r3f2a 2 5").expect_err("bad id");
        assert!(err.contains("bad retry id"), "got: {err}");
    }

    #[test]
    fn split_request_never_scans_the_body_for_an_id() {
        let (id, rest) = split_request("2\n@r3f2a-7\n").expect("split");
        assert_eq!(id, None);
        assert_eq!(rest, "2\n@r3f2a-7\n");
    }
}
