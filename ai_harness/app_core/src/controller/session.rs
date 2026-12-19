//! One open tab: the chat plus everything about the work in flight on it.
//! Keeping this per chat is what lets a background tab keep streaming while
//! the user reads another one.

use crate::chat::Chat;

use super::types::Status;

pub struct Session {
    pub chat: Chat,
    /// The chat has a file on disk.
    pub saved: bool,
    pub status: Status,
    pub reply: String,
    pub streaming: bool,
    pub stream_handle: Option<tokio::task::JoinHandle<()>>,
    /// Bumped on every start and stop. Stream events carry it, so a
    /// straggler from a cancelled task can't land in the next reply.
    pub stream_epoch: u64,
    pub last_user_message: String,
    pub thinking: String,
    pub thinking_buffer: String,
    pub thinking_full: String,
    pub thinking_done: bool,
    /// When the first reasoning chunk of this reply arrived.
    pub thinking_started: Option<std::time::Instant>,
    /// How long the reasoning lasted, recorded when it ended.
    pub thinking_time: Option<std::time::Duration>,
    pub thinking_tick: std::time::Instant,
    pub zap_running: bool,
    pub zap_epoch: u64,
    pub zap_result: Option<String>,
    /// A zap error report went back to the model and it hasn't answered
    /// with a retry or the skip phrase yet. While set, a zap edit that is
    /// neither is refused instead of run, so the model is made to use
    /// retry rather than redoing the whole chain.
    pub must_retry: bool,
    /// The retry id zapgui put on the last failed chain (`zap-retry:<id>`
    /// at the end of the report), if the report carried one. A bare retry
    /// from the model gets this id put in, so the right record is picked
    /// when zapgui holds several.
    pub retry_id: Option<String>,
    /// A zap report the app holds instead of sending: denials and
    /// cancellations, so the user gets to type a note first. Memory only.
    pub held_zap_report: Option<(String, String)>,
    pub shell_running: bool,
    pub shell_output: Option<String>,
    pub shell_auto_send: bool,
    pub shell_run: Option<crate::shell::ShellRun>,
    /// A web search is out for this chat.
    pub search_running: bool,
    /// Bumped when a search is dropped, so a late answer is thrown away.
    pub search_epoch: u64,
    pub search_handle: Option<tokio::task::JoinHandle<()>>,

    pub format_error_count: u32,
    pub read_count: u32,
    pub zap_error_count: u32,
    pub empty_reply_count: u32,
    /// The context handover ask went out and no plain-text reply has come
    /// back yet. While set, the reply that answers it opens the new chat.
    pub handover_pending: bool,
    /// When the request now streaming was started. Set in `start_stream`,
    /// taken in the Done handler before dispatch, because dispatch can
    /// start a new stream (regenerate, correction send) and overwrite it.
    /// Restart events inside a stream do not reset it.
    pub(crate) request_started_at: Option<std::time::Instant>,
    /// Time the last finished reply took, from `start_stream` to Done.
    pub(crate) last_reply_elapsed: Option<std::time::Duration>,
    /// The turn index that was already auto-regenerated after a fast
    /// model-output failure. Once per turn: a second failure on the same
    /// turn takes today's correction path. Self-clears on a fresh send
    /// because the turn index changes.
    pub(crate) auto_regen_turn: Option<usize>,
    /// What the user last typed into this subagent's own tab, held so the
    /// next reply it sends its parent starts with it. Taken when sent.
    pub user_said: Option<String>,
}

impl Session {
    pub fn new(chat: Chat, saved: bool) -> Self {
        let mut session = Self {
            chat,
            saved,
            status: Status::Idle,
            reply: String::new(),
            streaming: false,
            stream_handle: None,
            stream_epoch: 0,
            last_user_message: String::new(),
            thinking: String::new(),
            thinking_buffer: String::new(),
            thinking_full: String::new(),
            thinking_done: false,
            thinking_started: None,
            thinking_time: None,
            thinking_tick: std::time::Instant::now(),
            zap_running: false,
            zap_epoch: 0,
            zap_result: None,
            must_retry: false,
            retry_id: None,
            held_zap_report: None,
            shell_running: false,
            shell_output: None,
            shell_auto_send: false,
            shell_run: None,
            search_running: false,
            search_epoch: 0,
            search_handle: None,

            format_error_count: 0,
            read_count: 0,
            zap_error_count: 0,
            empty_reply_count: 0,
            handover_pending: false,
            request_started_at: None,
            last_reply_elapsed: None,
            auto_regen_turn: None,
            user_said: None,
        };
        session.show_latest_turn();
        session
    }

    pub fn id(&self) -> &str {
        &self.chat.id
    }

    pub fn is_busy(&self) -> bool {
        self.streaming || self.shell_running || self.zap_running || self.search_running
    }

    pub(crate) fn reset_chain_counters(&mut self) {
        self.format_error_count = 0;
        self.read_count = 0;
        self.zap_error_count = 0;
        self.empty_reply_count = 0;
        self.must_retry = false;
        self.reset_thinking();
    }

    /// Clears the reasoning trace and puts it back in the "still coming"
    /// state. Separate from `reset_chain_counters` because the automatic
    /// sends (zap report, shell output, format correction) must not reset
    /// the caps but must reset this: otherwise `thinking_done` stays true
    /// from the last turn and the UI says "Stopped Thinking" while the
    /// model is reasoning.
    pub(crate) fn reset_thinking(&mut self) {
        self.thinking.clear();
        self.thinking_buffer.clear();
        self.thinking_full.clear();
        self.thinking_done = false;
        self.thinking_started = None;
        self.thinking_time = None;
        self.thinking_tick = std::time::Instant::now();
    }

    pub(crate) fn flush_thinking(&mut self) {
        if !self.thinking_buffer.is_empty() {
            self.thinking = std::mem::take(&mut self.thinking_buffer);
        }
    }

    /// Marks the reasoning over and records how long it lasted, once.
    pub(crate) fn mark_thinking_done(&mut self) {
        self.thinking_done = true;
        if self.thinking_time.is_none() {
            if let Some(started) = self.thinking_started {
                self.thinking_time = Some(started.elapsed());
            }
        }
    }

    /// Points the displayed message and reply at this chat's last turn.
    pub(crate) fn show_latest_turn(&mut self) {
        let latest = self.chat.turns.last();
        self.last_user_message = latest.map(|turn| turn.user.clone()).unwrap_or_default();
        self.reply = latest.map(|turn| turn.reply.clone()).unwrap_or_default();
    }
}
