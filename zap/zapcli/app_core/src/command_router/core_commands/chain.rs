use super::super::{Line, Outcome, Session};

/// Forward a chain block to zapgui. Parse first so invalid chains are rejected
/// before the chain request is sent. Parse errors are separately forwarded for
/// clipboard copying. `input` is what the user typed, verbatim, including any
/// newlines from a paste.
pub fn run(input: &str, session: &mut Session) -> Outcome {
    let steps = match zap_wire::chain::parse(input) {
        Ok(s) => s,
        Err(e) => {
            let mut message = format!("zap: nothing was sent. {e}.");
            if let Some(rep) = zap_wire::repair::repair(input, &e) {
                message.push_str(&format!(
                    " Proposed fix: {}. Type y to send the corrected chain.",
                    rep.changes.join("; ")
                ));
                session.pending_chain_repair = Some(rep.corrected);
            }
            let copy_request = format!("copy-error\n{message}");
            match crate::general_util::socket::send(&copy_request) {
                Ok(reply) if reply.starts_with("zap error:") => {
                    return Outcome::Print(vec![
                        Line::error(message),
                        Line::error(reply),
                    ]);
                }
                Ok(_) => {}
                Err(copy_error) => {
                    return Outcome::Print(vec![
                        Line::error(message),
                        Line::error(format!(
                            "zap: could not send the error to zapgui for clipboard copying: {copy_error}"
                        )),
                    ]);
                }
            }
            return Outcome::Print(vec![Line::error(message)]);
        }
    };
    let cwd = session.cwd.display().to_string();
    let payload = format!("chain {}\n{}", cwd, input);
    if steps.iter().any(|s| s.verb.is_run()) {
        let run_payload = format!("{}\n{}", cwd, input);
        return match crate::general_util::socket::open_chain_run(&run_payload) {
            Ok(sess) => Outcome::Streaming(sess),
            Err(e) => Outcome::Print(vec![Line::error(e)]),
        };
    }
    outcome_for_reply(crate::general_util::socket::send(&payload), input, session)
}

fn outcome_for_reply(
    result: Result<String, String>,
    input: &str,
    session: &mut Session,
) -> Outcome {
    let reply = match result {
        Err(e) => return Outcome::Print(vec![Line::error(e)]),
        Ok(r) => r,
    };
    let (body, fix_n) = zap_wire::fix_offer::split_reply(&reply);
    let trimmed_body = body.trim_end();
    let mut lines: Vec<Line> = if trimmed_body.is_empty() {
        Vec::new()
    } else {
        trimmed_body.lines().map(Line::zap).collect()
    };
    if let Some(n) = fix_n {
        let config = zap_wire::chain::ParseConfig::load();
        if let Some(offer) = zap_wire::fix_offer::overwrite_to_create(input, n, &config) {
            session.pending_chain_repair = Some(offer.corrected);
            lines.push(Line::cli(format!(
                "zap: step {n} tried to overwrite a file that doesn't exist ({}). Type y to resend the whole chain with that step as create; anything else drops the offer.",
                offer.path
            )));
        }
    }
    if lines.is_empty() {
        Outcome::Silent
    } else {
        Outcome::Print(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        Session {
            cwd: std::env::temp_dir(),
            pending_chain_repair: None,
        }
    }

    #[test]
    fn outcome_for_reply_sets_pending_on_trailer() {
        let input = "overwrite /tmp/zap_fix_offer_test_zzz\n@new\ncontent\n@end\n";
        let reply = "zap: nothing was written. step 1 of 1 (overwrite /tmp/zap_fix_offer_test_zzz) failed: /tmp/zap_fix_offer_test_zzz does not exist.\nzap-fix:overwrite-to-create:1";
        let mut s = session();
        let _ = outcome_for_reply(Ok(reply.to_string()), input, &mut s);
        let pending = s.pending_chain_repair.as_deref().unwrap_or("");
        assert!(
            pending.contains("create /tmp/zap_fix_offer_test_zzz"),
            "got: {pending:?}"
        );
    }

    #[test]
    fn outcome_for_reply_leaves_pending_alone_without_trailer() {
        let mut s = session();
        let _ = outcome_for_reply(
            Ok("zap: something failed".to_string()),
            "delete /tmp/a\n",
            &mut s,
        );
        assert!(s.pending_chain_repair.is_none());
    }

    #[test]
    fn outcome_for_reply_adds_no_offer_when_swap_fails() {
        let input = "delete /tmp/a\n";
        let reply = "zap: something failed\nzap-fix:overwrite-to-create:1";
        let mut s = session();
        let _ = outcome_for_reply(Ok(reply.to_string()), input, &mut s);
        assert!(s.pending_chain_repair.is_none());
    }
}