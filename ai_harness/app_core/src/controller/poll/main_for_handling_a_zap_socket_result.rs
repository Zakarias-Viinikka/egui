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
        if is_error {
            let count = self
                .with_session(chat_id, |session| {
                    session.zap_error_count += 1;
                    session.zap_error_count
                })
                .unwrap_or(0);
            if count >= ZAP_ERROR_CAP {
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
                return;
            }
        } else {
            self.with_session(chat_id, |session| {
                session.zap_error_count = 0;
                session.must_retry = false;
            });
        }
        if is_error {
            self.with_session(chat_id, |session| session.must_retry = true);
        }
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