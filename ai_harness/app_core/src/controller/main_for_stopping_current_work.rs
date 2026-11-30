//! Stopping: the model's reply, a running shell, a running zap chain, or
//! all of them at once.

use super::core::{Controller, Status};

impl Controller {
    /// Cancels only the in-flight model reply. The reply is saved with the
    /// turn marked interrupted. Anything else that is running is left alone,
    /// so cancelling the AI can't kill a shell block or orphan a zap chain
    /// the user wants to keep.
    pub fn stop_streaming(&mut self) {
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

    /// Stops whatever is running: the shell block's process group, the zap
    /// chain, and the model's reply. This is the Stop button and Ctrl+S.
    pub fn stop(&mut self) {
        if self.zap_running {
            self.zap_epoch += 1;
            self.zap_running = false;
        }
        // Keyed on the run, not on `shell_running`. Clearing that flag here
        // used to hide the Stop button and turn Esc into "dismiss", so a
        // process that survived the first signal could never be signalled
        // again. `shell_running` now goes false in `poll`, when the process
        // has actually exited. A second press escalates to SIGKILL.
        if let Some(run) = &self.shell_run {
            crate::shell::interrupt(run);
            self.shell_auto_send = false;
        }
        // A held note survives the stop. It is text the user meant to send,
        // and stopping is not a send; wiping it here would drop exactly the
        // typing this feature is here to keep. The bottom panel shows it with
        // an x that puts it back in the chatbox.
        self.stop_streaming();
    }
}