//! Stop: abort an in-flight request, orphan a running zap chain's result,
//! and interrupt a running shell.

use super::core::{Controller, Status};

impl Controller {
    pub fn stop(&mut self) {
        if self.zap_running {
            self.zap_epoch += 1;
            self.zap_running = false;
        }
        if self.shell_running {
            if let Some(run) = &self.shell_run {
                crate::shell::interrupt(run);
            }
        }
        if !self.streaming {
            return;
        }
        if let Some(handle) = self.stream_handle.take() {
            handle.abort();
        }
        while self.rx.try_recv().is_ok() {}
        self.streaming = false;
        self.thinking.clear();
        self.thinking_buffer.clear();
        self.thinking_done = true;
        if let Some(current) = &mut self.current {
            if let Some(turn) = current.turns.last_mut() {
                turn.reply = self.reply.clone();
                turn.interrupted = true;
            }
        }
        self.save_current();
        if matches!(self.status, Status::Streaming) {
            self.status = Status::Idle;
        }
    }
}
