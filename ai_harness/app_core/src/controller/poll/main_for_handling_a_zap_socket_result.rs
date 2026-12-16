//! Handles one result from the zap socket. Applies the error cap, labels
//! the report, and sends it back to the model.

use super::super::controller_state::Controller;
use super::super::types::Status;

const ZAP_ERROR_CAP: u32 = 3;

impl Controller {
    pub(crate) fn handle_zap_socket_result(
        &mut self,
        chat_id: &str,
        epoch: u64,
        res: Result<(crate::zap_client::ChainKind, String), String>,
    ) {
        // Whether this result is the one holding zapgui's socket. A read
        // never holds it, and a stale epoch belongs to a chain that was
        // given up on but still came back; either way the socket is free
        // once the blocking call returned.
        if self.socket_chain.as_deref() == Some(chat_id) {
            self.socket_chain = None;
        }
        self.handle_zap_result_inner(chat_id, epoch, res);
        // A read never held the socket, so a result from one leaves the
        // socket already free. A queued chain waiting on that is started
        // here all the same.
        if self.socket_chain.is_none() {
            self.start_queued_zap_if_any();
        }
    }

    fn handle_zap_result_inner(
        &mut self,
        chat_id: &str,
        epoch: u64,
        res: Result<(crate::zap_client::ChainKind, String), String>,
    ) {
        use crate::zap_client::ChainKind;
        let current_epoch = match self.session(chat_id) {
            Some(session) => session.zap_epoch,
            None => return,
        };
        crate::log::note(
            "handle_zap_socket_result",
            &format!("chat={chat_id} epoch={epoch} current={current_epoch}"),
        );
        if epoch != current_epoch {
            crate::log::note(
                "handle_zap_socket_result",
                &format!("dropped: stale epoch {epoch}, current {current_epoch}"),
            );
            return;
        }
        self.with_session(chat_id, |session| session.zap_running = false);
        let (text, kind) = match res {
            Ok((k, s)) => (s, k),
            Err(e) => (format!("zap error: {e}"), ChainKind::Failed),
        };
        let is_error = matches!(
            kind,
            ChainKind::Error | ChainKind::Failed | ChainKind::ParseError
        );
        // zapgui keeps a retry record only for a chain it parsed and then
        // could not run, and those reports say "zap: nothing was written.".
        // A parse error, an empty chain or a socket failure leaves nothing
        // for retry to rebuild from, so the model isn't pushed to retry
        // there.
        let can_retry =
            matches!(kind, ChainKind::Failed) && text.starts_with("zap: nothing was written.");
        // zapgui ends a failed report with a `zap-retry:<id>` line naming the
        // record a retry should use. The line is taken off before the model
        // sees the report (the hint below names the id instead) and kept on
        // the session so a bare retry can be given it.
        let (text, retry_id) = if can_retry {
            let (body, id) = zap_wire::retry_id::split_report(&text);
            (body, id)
        } else {
            (text, None)
        };
        let id_text = retry_id.as_ref().map(|id| id.as_str().to_string());
        let text = if can_retry {
            with_retry_hint_if_missing(text, id_text.as_deref())
        } else {
            text
        };
        if is_error {
            // The harness's own refusals go through here as Failed reports
            // too, so they get their own counters rather than reading as
            // zapgui errors.
            let stat = if text.contains("this block did not run: the last zap reported an error") {
                crate::error_stats::RETRY_GATE_REFUSED
            } else if text.contains("the harness could not parse this block") {
                crate::error_stats::UNREADABLE_BLOCK
            } else {
                crate::error_stats::ZAP_ERROR
            };
            self.bump_error(stat);
            let count = self
                .with_session(chat_id, |session| {
                    session.zap_error_count += 1;
                    session.zap_error_count
                })
                .unwrap_or(0);
            if count >= ZAP_ERROR_CAP {
                let reason = format!(
                    "{ZAP_ERROR_CAP} zap errors in a row. Last report: {text}"
                );
                self.with_session(chat_id, |session| {
                    session.status = Status::Failed(format!(
                        "{ZAP_ERROR_CAP} zap errors in a row. Waiting for you."
                    ));
                    session.zap_result = Some(text);
                });
                crate::log::note(
                    "handle_zap_socket_result",
                    &format!("{ZAP_ERROR_CAP} errors in a row, holding the report"),
                );
                self.handle_subagent_stuck(chat_id, &reason);
                return;
            }
        } else {
            self.with_session(chat_id, |session| {
                session.zap_error_count = 0;
            });
        }
        self.with_session(chat_id, |session| {
            session.must_retry = can_retry;
            if can_retry {
                session.retry_id = id_text;
            }
        });
        let label = if is_error {
            "zap error report"
        } else if matches!(kind, ChainKind::Denied) {
            "zap denied"
        } else if matches!(kind, ChainKind::Cancelled | ChainKind::Timedout) {
            "zap cancelled"
        } else {
            "zap report"
        };
        // A denial or a cancellation is the user's own decision, and the model
        // needs to hear why. Those are held here so the screen can offer a
        // note, instead of going out the moment they arrive. Everything else
        // is a result with no decision behind it and is sent straight away.
        if matches!(
            kind,
            ChainKind::Denied | ChainKind::Cancelled | ChainKind::Timedout
        ) {
            crate::log::note(
                "handle_zap_socket_result",
                &format!("holding label={label} len={}", text.len()),
            );
            self.with_session(chat_id, |session| {
                session.held_zap_report = Some((label.to_string(), text));
            });
            self.notify_if_not_visible(chat_id, "zap was denied — say why, or dismiss");
            return;
        }
        crate::log::note(
            "handle_zap_socket_result",
            &format!("sending label={label} len={}", text.len()),
        );
        self.send_internal(chat_id, text, Some(label.to_string()), Vec::new());
    }
}

/// zapgui attaches a "To fix:" paragraph to a failure report only when the
/// chain had more than three steps and the sentence named which ones. A
/// shorter chain's report gets the same paragraph here, so the model is
/// told how to retry whichever chain it was. A Failed report carries no
/// step clauses, only the failure sentence, so the scan sees the failed
/// steps alone.
fn with_retry_hint_if_missing(mut text: String, retry_id: Option<&str>) -> String {
    if text.contains("To fix:") {
        return text;
    }
    let mut failed: Vec<usize> = Vec::new();
    let mut rest = text.as_str();
    while let Some(p) = rest.find("step ") {
        rest = &rest[p + "step ".len()..];
        let n: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if n.is_empty() {
            continue;
        }
        let Some(after) = rest[n.len()..].strip_prefix(" of ") else {
            continue;
        };
        let m: String = after.chars().take_while(char::is_ascii_digit).collect();
        if m.is_empty() || !after[m.len()..].starts_with(" (") {
            continue;
        }
        if let (Ok(n), Ok(m)) = (n.parse::<usize>(), m.parse::<usize>()) {
            if n >= 1 && n <= m {
                failed.push(n);
            }
        }
    }
    if failed.is_empty() {
        return text;
    }
    failed.sort_unstable();
    failed.dedup();
    let nums: Vec<String> = failed.iter().map(usize::to_string).collect();
    // The id zapgui put on the record goes right after retry, so a later
    // retry picks this chain out even with several records around.
    let target = match retry_id {
        Some(id) => format!("@{id} {}", nums.join(" ")),
        None => nums.join(" "),
    };
    text.push_str(&format!(
        " To fix: send `retry {target}` followed by one corrected step body per number, in that order, written like a normal chain step. Step numbers are 1-based; the numbered steps use your new bodies and every other step that did not apply runs again with its original body, so do not resend the steps that were fine. Steps that already applied never rerun. If a step is already done elsewhere and must not run again, `retry -N` drops step N (no body, and several allowed: `retry -2 -5`)."
    ));
    text
}
