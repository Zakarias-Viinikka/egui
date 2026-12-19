//! Stopping: the model's reply, a running shell, a running zap chain, or
//! all of them at once. Every one of them applies to the tab in front; a
//! background tab is left alone.

use super::controller_state::Controller;
use super::types::Status;

impl Controller {
    /// Cancels only the in-flight model reply. The reply is saved with the
    /// turn marked interrupted. Anything else that is running is left alone,
    /// so cancelling the AI can't kill a shell block or orphan a zap chain
    /// the user wants to keep.
    pub fn stop_streaming(&mut self) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        self.stop_streaming_of(&chat_id);
    }

    pub(crate) fn stop_streaming_of(&mut self, chat_id: &str) {
        let streaming = self.session(chat_id).is_some_and(|s| s.streaming);
        if !streaming {
            return;
        }
        self.with_session(chat_id, |session| {
            if let Some(handle) = session.stream_handle.take() {
                handle.abort();
            }
            session.streaming = false;
            session.request_started_at = None;
            // Any chunk still in the channel belongs to the request that was
            // just cancelled, so bumping the epoch throws it away.
            session.stream_epoch += 1;
            session.thinking.clear();
            session.thinking_buffer.clear();
            session.mark_thinking_done();
            let reply = session.reply.clone();
            if let Some(turn) = session.chat.turns.last_mut() {
                turn.reply = reply;
                turn.interrupted = true;
            }
            if matches!(session.status, Status::Streaming) {
                session.status = Status::Idle;
            }
        });
        self.save_session(chat_id);
    }

    /// Stops whatever is running on the tab in front: the shell block's
    /// process group, the zap chain, and the model's reply. This is the Stop
    /// button and Ctrl+S.
    pub fn stop(&mut self) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        self.stop_chat(&chat_id);
        // A subagent has no tab of its own, so Stop is the only way to stop
        // one: it takes every subagent under this chat too, however deep.
        self.stop_subagents_of(&chat_id);
    }

    /// Stops whatever is running on one chat, the tab in front or a
    /// subagent: its queued chain, its chain, its shell, its search and its
    /// reply.
    pub(crate) fn stop_chat(&mut self, chat_id: &str) {
        // A subagent that was stopped will not reply, so no parent is still
        // waiting on it.
        self.subagent_awaiting.retain(|(_, c)| c != chat_id);
        // A chain of this chat still waiting for the socket will never run.
        self.zap_queue.retain(|(id, _)| id != chat_id);
        self.with_session(chat_id, |session| {
            if session.zap_running {
                session.zap_epoch += 1;
                session.zap_running = false;
            }
        });
        // Keyed on the run, not on `shell_running`. Clearing that flag here
        // used to hide the Stop button and turn Esc into "dismiss", so a
        // process that survived the first signal could never be signalled
        // again. `shell_running` now goes false in `poll`, when the process
        // has actually exited. A second press escalates to SIGKILL.
        if let Some(run) = self.session(chat_id).and_then(|s| s.shell_run.as_ref()) {
            crate::shell::interrupt(run);
            self.with_session(chat_id, |session| session.shell_auto_send = false);
        }
        self.stop_web_search_of(chat_id);
        // A held note survives the stop. It is text the user meant to send,
        // and stopping is not a send; wiping it here would drop exactly the
        // typing this feature is here to keep. The bottom panel shows it with
        // an x that puts it back in the chatbox.
        self.stop_streaming_of(chat_id);
    }
}