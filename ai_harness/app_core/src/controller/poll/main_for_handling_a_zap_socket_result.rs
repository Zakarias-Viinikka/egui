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
        if epoch != self.zap_epoch {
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
                self.zap_result = Some(text);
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
        self.send_internal(text, Some(label.to_string()), Vec::new());
    }
}
