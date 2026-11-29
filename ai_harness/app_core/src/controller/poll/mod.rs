//! Called once per frame. Drains each of the three channels in turn.

mod main_for_handling_a_streamed_reply;
mod main_for_dispatching_a_parsed_reply;
mod main_for_handling_a_zap_socket_result;
mod main_for_handling_a_finished_shell_run;

use super::core::Controller;

impl Controller {
    pub fn poll(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            if !self.streaming {
                continue;
            }
            self.handle_stream_event(event);
        }
        while let Ok((epoch, res)) = self.zap_rx.try_recv() {
            crate::log::note("poll", &format!("zap result arrived epoch={epoch}"));
            self.handle_zap_socket_result(epoch, res);
        }
        self.handle_finished_shell_run_if_any();
    }
}
