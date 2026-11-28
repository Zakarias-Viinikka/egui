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
        if let Some(oldest) = controller.chats.last().map(|c| c.id.clone()) {
            controller.select_chat(&oldest);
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

    pub fn is_busy(&self) -> bool {
        self.streaming || self.shell_running || self.zap_running
    }

    pub(crate) fn reset_chain_counters(&mut self) {
        self.format_error_count = 0;
        self.read_count = 0;
        self.zap_error_count = 0;
        self.empty_reply_count = 0;
        self.thinking.clear();
        self.thinking_buffer.clear();
        self.thinking_full.clear();
        self.thinking_done = false;
        self.thinking_tick = std::time::Instant::now();
    }
}
