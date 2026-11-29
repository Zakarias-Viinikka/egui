//! The Controller struct, its constructor, trivial getters, and the
//! chain-counter reset.

use std::sync::Arc;
use std::sync::mpsc;
use crate::chat::{Chat, ChatSummary, Turn};
use crate::deepseek::{self, StreamEvent};
use crate::reply::Reply;
use crate::{settings, storage};

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Idle,
    Streaming,
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct SidebarEntry {
    pub id: String,
    pub name: String,
    pub is_current: bool,
}

pub struct Controller {
    pub(crate) runtime: tokio::runtime::Runtime,
    pub(crate) tx: mpsc::Sender<StreamEvent>,
    pub(crate) rx: mpsc::Receiver<StreamEvent>,
    pub(crate) repaint: Arc<dyn Fn() + Send + Sync>,
    pub(crate) api_key: Option<String>,
    pub(crate) system_prompt: String,
    /// The UI font size the app draws at. The getter is `font_size()`, so
    /// the field needs a different name.
    pub(crate) ui_font_size: f32,
    pub(crate) current: Option<Chat>,
    pub(crate) current_saved: bool,
    pub(crate) chats: Vec<ChatSummary>,
    pub(crate) streaming: bool,
    pub(crate) stream_handle: Option<tokio::task::JoinHandle<()>>,
    pub status: Status,
    pub storage_error: Option<String>,
    pub last_user_message: String,
    pub reply: String,
    pub(crate) pending: Option<Reply>,
    /// Text the model wrote above the block marker. Only meaningful while a
    /// pending block is showing.
    pub(crate) pending_header: Option<String>,
    /// Text the model wrote below the closing marker. Shown after the
    /// command in the pending block.
    pub(crate) pending_footer: Option<String>,
    /// Text typed in the chatbox at the moment of an approval. Appended to
    /// the result that approval sets off, so approving and saying something
    /// are not a choice. Only ever set by a user action, never by an
    /// automatic reply.
    pub(crate) approval_note: String,
    pub zap_running: bool,
    pub zap_result: Option<String>,
    pub(crate) zap_tx: mpsc::Sender<(
        u64,
        Result<(crate::zap_client::ChainKind, String), String>,
    )>,
    pub(crate) zap_rx: mpsc::Receiver<(
        u64,
        Result<(crate::zap_client::ChainKind, String), String>,
    )>,
    pub shell_running: bool,
    pub shell_output: Option<String>,
    pub(crate) shell_auto_send: bool,
    pub(crate) shell_run: Option<crate::shell::ShellRun>,
    pub(crate) format_error_count: u32,
    pub(crate) read_count: u32,
    pub(crate) zap_error_count: u32,
    pub(crate) empty_reply_count: u32,
    pub(crate) zap_epoch: u64,
    pub(crate) thinking: String,
    pub(crate) thinking_buffer: String,
    pub(crate) thinking_full: String,
    pub(crate) thinking_done: bool,
    pub(crate) thinking_tick: std::time::Instant,
}

impl Controller {
    pub fn new(repaint: Arc<dyn Fn() + Send + Sync>) -> Self {
        let (tx, rx) = mpsc::channel();
        let (zap_tx, zap_rx) = mpsc::channel();
        let mut controller = Self {
            runtime: tokio::runtime::Runtime::new().expect("failed to start tokio runtime"),
            tx,
            rx,
            repaint,
            api_key: settings::load_api_key(),
            system_prompt: settings::load_system_prompt(),
            ui_font_size: settings::load_font_size(),
            current: None,
            current_saved: false,
            chats: storage::list(),
            streaming: false,
            stream_handle: None,
            status: Status::Idle,
            storage_error: None,
            last_user_message: String::new(),
            reply: String::new(),
            pending: None,
            pending_header: None,
            pending_footer: None,
            approval_note: String::new(),
            zap_running: false,
            zap_result: None,
            zap_tx,
            zap_rx,
            shell_running: false,
            shell_output: None,
            shell_auto_send: false,
            shell_run: None,
            format_error_count: 0,
            read_count: 0,
            zap_error_count: 0,
            empty_reply_count: 0,
            zap_epoch: 0,
            thinking: String::new(),
            thinking_buffer: String::new(),
            thinking_full: String::new(),
            thinking_done: false,
            thinking_tick: std::time::Instant::now(),
        };
        // `storage::list` is newest first, so the first entry is the newest
        // chat. That's what the app opens on at startup.
        if let Some(newest) = controller.chats.first().map(|c| c.id.clone()) {
            controller.select_chat(&newest);
        }
        controller
    }

    pub fn pending(&self) -> Option<&Reply> {
        self.pending.as_ref()
    }

    /// The header the model wrote above the current pending block, if any.
    pub fn pending_header(&self) -> Option<&str> {
        self.pending_header.as_deref()
    }

    /// The footer the model wrote below the current pending block, if any.
    pub fn pending_footer(&self) -> Option<&str> {
        self.pending_footer.as_deref()
    }

    /// Text the user typed that is being held to ride along with the next
    /// result. None when nothing is held.
    pub fn approval_note(&self) -> Option<&str> {
        let t = self.approval_note.trim();
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    }

    /// Hands the held text back, so the UI can put it in the chatbox again
    /// instead of losing it.
    pub fn take_approval_note(&mut self) -> String {
        std::mem::take(&mut self.approval_note)
    }

    pub fn thinking(&self) -> &str {
        &self.thinking
    }

    pub fn thinking_full(&self) -> &str {
        &self.thinking_full
    }

    pub fn thinking_done(&self) -> bool {
        self.thinking_done
    }

    pub fn has_chat(&self) -> bool {
        self.current.is_some()
    }

    pub fn turns(&self) -> &[Turn] {
        self.current
            .as_ref()
            .map(|chat| chat.turns.as_slice())
            .unwrap_or(&[])
    }

    pub fn fake_triggers(&self) -> &'static [(&'static str, &'static str)] {
        if deepseek::USE_FAKE_RESPONSES {
            deepseek::FAKE_TRIGGERS
        } else {
            &[]
        }
    }

    /// Puts the user's approval note after `text`, the same way chips go
    /// ahead of the message. Consumed, so it can't leak into a later send.
    pub(crate) fn append_approval_note(&mut self, text: String) -> String {
        let note = std::mem::take(&mut self.approval_note);
        if note.trim().is_empty() {
            return text;
        }
        format!("{text}\n\n{}", note.trim())
    }

    pub fn is_busy(&self) -> bool {
        self.streaming || self.shell_running || self.zap_running
    }

    pub(crate) fn reset_chain_counters(&mut self) {
        self.format_error_count = 0;
        self.read_count = 0;
        self.zap_error_count = 0;
        self.empty_reply_count = 0;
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
        self.thinking_tick = std::time::Instant::now();
    }
}
