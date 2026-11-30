//! Handles one result from the zap socket. Applies the error cap, labels
//! the report, and sends it back to the model.

use super::super::core::{Controller, Status};

const ZAP_ERROR_CAP: u32 = 3;

impl Controller {
    pub(crate) fn handle_zap_socket_result(
        &mut self,
        epoch: u64,
        res: Result<(crate::zap_client::ChainKind, String), String>,
    ) {
        use crate::zap_client::ChainKind;
        crate::log::note(
            "handle_zap_socket_result",
            &format!("epoch={epoch} current={}", self.zap_epoch),
        );
        if epoch != self.zap_epoch {
            crate::log::note(
                "handle_zap_socket_result",
                &format!("dropped: stale epoch {epoch}, current {}", self.zap_epoch),
            );
            return;
        }
        self.zap_running = false;
        let (text, kind) = match res {
            Ok((k, s)) => (s, k),
            Err(e) => (format!("zap error: {e}"), ChainKind::Failed),
        };
        let is_error = matches!(
            kind,
            ChainKind::Error | ChainKind::Failed | ChainKind::ParseError
        );
        if is_error {
            self.zap_error_count += 1;
            if self.zap_error_count >= ZAP_ERROR_CAP {
                self.status = Status::Failed(format!(
                    "{ZAP_ERROR_CAP} zap errors in a row. Waiting for you."
                ));
                crate::log::note(
                    "handle_zap_socket_result",
                    &format!("{ZAP_ERROR_CAP} errors in a row, holding the report"),
                );
                self.zap_result = Some(text);
                self.clear_approval_note();
                return;
            }
        } else {
            self.zap_error_count = 0;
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
        let text = self.append_approval_note(text);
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
            self.held_zap_report = Some((label.to_string(), text));
            self.notify_if_unfocused("zap was denied — say why, or dismiss");
            return;
        }
        crate::log::note(
            "handle_zap_socket_result",
            &format!("sending label={label} len={}", text.len()),
        );
        self.send_internal(text, Some(label.to_string()), Vec::new());
    }
}
