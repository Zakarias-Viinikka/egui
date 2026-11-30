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

    pub zap_running: bool,
    pub zap_result: Option<String>,
    /// A zap report the app is holding instead of sending: denials and
    /// cancellations, so the user gets to type a note first. Lives only in
    /// memory, like shell output.
    pub(crate) held_zap_report: Option<(String, String)>,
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
    /// Whether the app's window has the focus. The UI updates it every
    /// frame; app_core can't ask egui. Starts true so nothing pops up
    /// before the first frame has been drawn.
    pub(crate) app_focused: bool,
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

            zap_running: false,
            zap_result: None,
            held_zap_report: None,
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
            app_focused: true,
        };
        // Reopen whatever was open last time, if it still exists. The saved id
        // can point at a chat that was deleted outside the app, so it is only
        // used when the chat list still has it. Falling back to the newest
        // chat keeps the first run, and a stale id, from opening nothing.
        // `storage::list` is newest first, so the first entry is the newest.
        let reopen = settings::load_last_chat()
            .filter(|id| controller.chats.iter().any(|c| &c.id == id))
            .or_else(|| controller.chats.first().map(|c| c.id.clone()));
        if let Some(id) = reopen {
            controller.select_chat(&id);
        }
        controller
    }

    /// The block waiting for Approve or Deny, if any. Lives on the chat that
    /// owns it so it is saved and restored with everything else.
    pub fn pending(&self) -> Option<&Reply> {
        self.current.as_ref().and_then(|c| c.pending.as_ref())
    }

    /// The header the model wrote above the current pending block, if any.
    pub fn pending_header(&self) -> Option<&str> {
        self.current
            .as_ref()
            .and_then(|c| c.pending_header.as_deref())
    }

    /// The footer the model wrote below the current pending block, if any.
    pub fn pending_footer(&self) -> Option<&str> {
        self.current
            .as_ref()
            .and_then(|c| c.pending_footer.as_deref())
    }

    /// Puts a block in front of the user, with the note it came with, and
    /// saves right away: from the moment it arrives the decision is on disk
    /// and survives a restart.
    pub(crate) fn put_pending(
        &mut self,
        block: Reply,
        header: Option<String>,
        footer: Option<String>,
    ) {
        let Some(current) = &mut self.current else {
            return;
        };
        let what = match &block {
            Reply::Zap(_) => "a zap block needs your approval",
            Reply::Shell(_) => "a shell command needs your approval",
            Reply::ProposePreApprove(_) => "a pre-approval needs your approval",
            _ => "waiting for your approval",
        };
        current.pending = Some(block);
        current.pending_header = header;
        current.pending_footer = footer;
        self.save_current();
        self.notify_if_unfocused(what);
    }

    /// Records whether the app's window has the focus. Called by the UI
    /// every frame.
    pub fn set_app_focused(&mut self, focused: bool) {
        self.app_focused = focused;
    }

    /// Pops up a notification that the harness is waiting, but only when the
    /// window isn't focused — otherwise the pending block is already on
    /// screen and a box over it is noise.
    pub(crate) fn notify_if_unfocused(&self, text: &str) {
        if self.app_focused {
            return;
        }
        crate::popup::notify(text);
    }

    /// Drops the pending block and the notes around it. Saved, so a block
    /// that was answered or replaced doesn't come back on the next load.
    pub(crate) fn clear_pending(&mut self) {
        let Some(current) = &mut self.current else {
            return;
        };
        if current.pending.is_none()
            && current.pending_header.is_none()
            && current.pending_footer.is_none()
        {
            return;
        }
        current.pending = None;
        current.pending_header = None;
        current.pending_footer = None;
        self.save_current();
    }


    /// Holds text so it rides along with the next result: what was typed
    /// while the app was busy, or what was typed in the chatbox when a block
    /// was approved. Added to whatever is already held, because Enter twice
    /// without a result in between must not throw the first text away. Saved,
    /// since a note held across a restart is still a note the user meant to
    /// send.
    pub fn hold_approval_note(&mut self, text: String) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let Some(current) = &mut self.current else {
            return;
        };
        if current.approval_note.trim().is_empty() {
            current.approval_note = text.to_string();
        } else {
            current.approval_note.push_str("\n\n");
            current.approval_note.push_str(text);
        }
        self.save_current();
    }

    /// Drops the held note. Saved, so it doesn't come back on the next load.
    pub(crate) fn clear_approval_note(&mut self) {
        let Some(current) = &mut self.current else {
            return;
        };
        if current.approval_note.is_empty() {
            return;
        }
        current.approval_note.clear();
        self.save_current();
    }

    /// Text the user typed that is being held to ride along with the next
    /// result. None when nothing is held.
    pub fn approval_note(&self) -> Option<&str> {
        let t = self
            .current
            .as_ref()
            .map(|c| c.approval_note.trim())
            .unwrap_or("");
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    }

    /// Hands the held text back, so the UI can put it in the chatbox again
    /// instead of losing it.
    pub fn take_approval_note(&mut self) -> String {
        let note = self
            .current
            .as_mut()
            .map(|c| std::mem::take(&mut c.approval_note))
            .unwrap_or_default();
        self.save_current();
        note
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
        let note = self
            .current
            .as_mut()
            .map(|c| std::mem::take(&mut c.approval_note))
            .unwrap_or_default();
        self.save_current();
        if note.trim().is_empty() {
            return text;
        }
        format!("{text}\n\n{}", note.trim())
    }

    /// The held zap report as its label and text, if one is waiting.
    pub fn held_zap_report(&self) -> Option<(&str, &str)> {
        self.held_zap_report
            .as_ref()
            .map(|(label, text)| (label.as_str(), text.as_str()))
    }

    /// Sends the held zap report, with the user's note after it when there is
    /// one. Nothing is sent when no report is held.
    pub fn send_held_zap_report(&mut self, note: String) {
        let Some((label, text)) = self.held_zap_report.take() else {
            return;
        };
        let note = note.trim();
        let text = if note.is_empty() {
            text
        } else {
            format!("{text}\n\n{note}")
        };
        crate::log::note("send_held_zap_report", &format!("label={label} len={}", text.len()));
        self.send_internal(text, Some(label), Vec::new());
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
