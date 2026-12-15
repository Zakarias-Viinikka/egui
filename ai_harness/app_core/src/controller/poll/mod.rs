//! Called once per frame. Drains the stream and zap channels, then looks at
//! every tab's shell run. Each event says which chat it belongs to, so a
//! background tab keeps filling its own buffer while another one is read.

mod main_for_handling_a_streamed_reply;
mod main_for_dispatching_a_parsed_reply;
mod main_for_handling_a_zap_socket_result;
mod main_for_handling_a_finished_shell_run;

pub(crate) use self::main_for_dispatching_a_parsed_reply::EMPTY_REPLY_CAP;

use super::controller_state::Controller;

impl Controller {
    pub fn poll(&mut self) {
        while let Ok((chat_id, epoch, event)) = self.rx.try_recv() {
            self.handle_stream_event(&chat_id, epoch, event);
        }
        while let Ok((chat_id, epoch, res)) = self.zap_rx.try_recv() {
            crate::log::note(
                "poll",
                &format!("zap result arrived chat={chat_id} epoch={epoch}"),
            );
            self.handle_zap_socket_result(&chat_id, epoch, res);
        }
        while let Ok((chat_id, epoch, res)) = self.search_rx.try_recv() {
            self.handle_web_search_result(&chat_id, epoch, res);
        }
        self.flush_subagent_inbox();
        self.flush_subagent_queue();
        self.handle_finished_shell_runs();
    }
}