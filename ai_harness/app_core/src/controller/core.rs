//! The Controller struct, one Session per open tab, the constructor,
//! trivial getters, and the per-session counters.

use std::sync::Arc;
use std::sync::mpsc;

use crate::chat::{Chat, ChatSummary, Turn};
use crate::deepseek::{self, StreamEvent};
use crate::reply::Reply;
use crate::zap_client::ChainKind;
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

/// One entry in the tab row.
#[derive(Debug, Clone)]
pub struct TabEntry {
    pub id: String,
    pub name: String,
    pub is_active: bool,
    pub busy: bool,
}

/// One open tab: a chat and everything about the work in flight on it.
/// Keeping this per chat is what lets a background tab keep streaming while
/// the user reads another one.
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
    pub thinking_tick: std::time::Instant,
    pub zap_running: bool,
    pub zap_epoch: u64,
    pub zap_result: Option<String>,
    /// A zap report the app holds instead of sending: denials and
    /// cancellations, so the user gets to type a note first. Memory only.
    pub held_zap_report: Option<(String, String)>,
    pub shell_running: bool,
    pub shell_output: Option<String>,
    pub shell_auto_send: bool,
    pub shell_run: Option<crate::shell::ShellRun>,
    /// A web search is out to Gemini for this chat.
    pub search_running: bool,
    /// Bumped when a search is dropped, so a late answer is thrown away.
    pub search_epoch: u64,
    pub search_handle: Option<tokio::task::JoinHandle<()>>,
    pub format_error_count: u32,
    pub read_count: u32,
    pub zap_error_count: u32,
    pub empty_reply_count: u32,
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
            thinking_tick: std::time::Instant::now(),
            zap_running: false,
            zap_epoch: 0,
            zap_result: None,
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

    pub(crate) fn flush_thinking(&mut self) {
        if !self.thinking_buffer.is_empty() {
            self.thinking = std::mem::take(&mut self.thinking_buffer);
        }
    }

    /// Points the displayed message and reply at this chat's last turn.
    pub(crate) fn show_latest_turn(&mut self) {
        let latest = self.chat.turns.last();
        self.last_user_message = latest.map(|turn| turn.user.clone()).unwrap_or_default();
        self.reply = latest.map(|turn| turn.reply.clone()).unwrap_or_default();
    }
}

pub struct Controller {
    pub(crate) runtime: tokio::runtime::Runtime,
    /// `(chat id, stream epoch, event)`. The id is what puts a chunk in the
    /// right tab; the epoch drops one from a task that was cancelled.
    pub(crate) tx: mpsc::Sender<(String, u64, StreamEvent)>,
    pub(crate) rx: mpsc::Receiver<(String, u64, StreamEvent)>,
    pub(crate) repaint: Arc<dyn Fn() + Send + Sync>,
    pub(crate) api_key: Option<String>,
    /// The Gemini key, used by the websearch block's search. Not a backend
    /// choice: nothing about a chat can send DeepSeek elsewhere.
    pub(crate) gemini_api_key: Option<String>,
    /// One websearch request at a time, whatever tab it came from, because
    /// Google's quota is per project.
    pub(crate) gemini_gate: Arc<tokio::sync::Semaphore>,
    pub(crate) system_prompt: String,
    /// The UI font size the app draws at. The getter is `font_size()`, so
    /// the field needs a different name.
    pub(crate) ui_font_size: f32,
    /// One per open tab, in tab order.
    pub(crate) sessions: Vec<Session>,
    /// The id of the tab the user is talking to.
    pub(crate) active: Option<String>,
    pub(crate) chats: Vec<ChatSummary>,
    pub storage_error: Option<String>,
    pub(crate) zap_tx: mpsc::Sender<(String, u64, Result<(ChainKind, String), String>)>,
    pub(crate) zap_rx: mpsc::Receiver<(String, u64, Result<(ChainKind, String), String>)>,
    /// `(chat id, search epoch, answer or failure)`. The epoch drops the
    /// answer to a search the user stopped or replaced.
    pub(crate) search_tx: mpsc::Sender<(String, u64, Result<String, String>)>,
    pub(crate) search_rx: mpsc::Receiver<(String, u64, Result<String, String>)>,
    /// The chat whose chain holds zapgui's socket, if any. The socket runs
    /// one chain at a time, so a second chat's chain waits in the queue.
    pub(crate) socket_chain: Option<String>,
    /// Chains waiting for the socket, in arrival order.
    pub(crate) zap_queue: Vec<(String, String)>,
    /// Whether the app's window has the focus. The UI updates it every
    /// frame; app_core can't ask egui. Starts true so nothing pops up
    /// before the first frame has been drawn.
    pub(crate) app_focused: bool,
}

impl Controller {
    pub fn new(repaint: Arc<dyn Fn() + Send + Sync>) -> Self {
        // The day may have rolled over since the app last ran, so the
        // counter's file is read once before anything can send.
        crate::usage::refresh();
        let (tx, rx) = mpsc::channel();
        let (zap_tx, zap_rx) = mpsc::channel();
        let (search_tx, search_rx) = mpsc::channel();
        let controller = Self {
            runtime: tokio::runtime::Runtime::new().expect("failed to start tokio runtime"),
            tx,
            rx,
            repaint,
            api_key: settings::load_api_key(),
            gemini_api_key: settings::load_gemini_api_key(),
            gemini_gate: Arc::new(tokio::sync::Semaphore::new(1)),
            system_prompt: settings::load_system_prompt(),
            ui_font_size: settings::load_font_size(),
            sessions: Vec::new(),
            active: None,
            chats: storage::list(),
            storage_error: None,
            zap_tx,
            zap_rx,
            search_tx,
            search_rx,
            socket_chain: None,
            zap_queue: Vec::new(),
            app_focused: true,
        };
        let mut controller = controller;
        // Reopen whatever was in front last time, if it still exists, and
        // exactly one tab: the other chats the user had open are not
        // remembered. The saved id can point at a chat that was deleted
        // outside the app, so it is only used when the chat list still has
        // it. Falling back to the newest chat keeps the first run, and a
        // stale id, from opening nothing. `storage::list` is newest first,
        // so the first entry is the newest.
        let reopen = settings::load_last_chat()
            .filter(|id| controller.chats.iter().any(|c| &c.id == id))
            .or_else(|| controller.chats.first().map(|c| c.id.clone()));
        if let Some(id) = reopen {
            controller.select_chat(&id);
        }
        controller
    }

    /// Searches sent to Gemini today, counted locally. One number for every
    /// chat, because Google's quota is per project rather than per chat.
    pub fn gemini_requests_today(&self) -> u32 {
        crate::usage::used_today()
    }

    // ---- sessions ----

    pub(crate) fn session(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id() == id)
    }

    pub(crate) fn session_mut(&mut self, id: &str) -> Option<&mut Session> {
        self.sessions.iter_mut().find(|s| s.id() == id)
    }

    /// Runs `f` against one session. `None` when no tab has that id, which
    /// a stream that outlived its tab can produce.
    pub(crate) fn with_session<R>(
        &mut self,
        id: &str,
        f: impl FnOnce(&mut Session) -> R,
    ) -> Option<R> {
        self.session_mut(id).map(f)
    }

    pub(crate) fn active_index(&self) -> Option<usize> {
        let id = self.active.as_deref()?;
        self.sessions.iter().position(|s| s.id() == id)
    }

    pub fn active_session(&self) -> Option<&Session> {
        self.sessions.get(self.active_index()?)
    }

    pub(crate) fn active_session_mut(&mut self) -> Option<&mut Session> {
        let index = self.active_index()?;
        self.sessions.get_mut(index)
    }

    pub fn active_chat_id(&self) -> Option<&str> {
        self.active.as_deref()
    }

    pub fn tabs(&self) -> Vec<TabEntry> {
        self.sessions
            .iter()
            .map(|s| TabEntry {
                id: s.chat.id.clone(),
                name: s.chat.name.clone(),
                is_active: self.active.as_deref() == Some(s.chat.id.as_str()),
                busy: s.is_busy(),
            })
            .collect()
    }

    // ---- what the UI reads about the tab in front ----

    pub fn status(&self) -> Status {
        self.active_session()
            .map(|s| s.status.clone())
            .unwrap_or(Status::Idle)
    }

    pub fn reply(&self) -> &str {
        self.active_session().map(|s| s.reply.as_str()).unwrap_or("")
    }

    pub fn last_user_message(&self) -> &str {
        self.active_session()
            .map(|s| s.last_user_message.as_str())
            .unwrap_or("")
    }

    pub fn shell_running(&self) -> bool {
        self.active_session().is_some_and(|s| s.shell_running)
    }

    pub fn shell_output(&self) -> Option<&str> {
        self.active_session()
            .and_then(|s| s.shell_output.as_deref())
    }

    pub fn zap_running(&self) -> bool {
        self.active_session().is_some_and(|s| s.zap_running)
    }

    pub fn web_search_running(&self) -> bool {
        self.active_session().is_some_and(|s| s.search_running)
    }

    pub fn thinking(&self) -> &str {
        self.active_session()
            .map(|s| s.thinking.as_str())
            .unwrap_or("")
    }

    pub fn thinking_full(&self) -> &str {
        self.active_session()
            .map(|s| s.thinking_full.as_str())
            .unwrap_or("")
    }

    pub fn thinking_done(&self) -> bool {
        self.active_session().is_some_and(|s| s.thinking_done)
    }

    pub fn has_chat(&self) -> bool {
        self.active.is_some()
    }

    /// True while anything is running on any tab.
    pub fn any_busy(&self) -> bool {
        self.sessions.iter().any(|s| s.is_busy())
    }

    /// True while this particular chat has work in flight, whether or not
    /// its tab is the one in front.
    pub fn chat_busy(&self, id: &str) -> bool {
        self.session(id).is_some_and(|s| s.is_busy())
    }

    pub fn turns(&self) -> &[Turn] {
        self.active_session()
            .map(|s| s.chat.turns.as_slice())
            .unwrap_or(&[])
    }

    pub fn fake_triggers(&self) -> &'static [(&'static str, &'static str)] {
        if deepseek::USE_FAKE_RESPONSES {
            deepseek::FAKE_TRIGGERS
        } else {
            &[]
        }
    }

    /// The block waiting for Approve or Deny, if any. Lives on the chat that
    /// owns it so it is saved and restored with everything else.
    pub fn pending(&self) -> Option<&Reply> {
        self.active_session().and_then(|s| s.chat.pending.as_ref())
    }

    /// The header the model wrote above the current pending block, if any.
    pub fn pending_header(&self) -> Option<&str> {
        self.active_session()
            .and_then(|s| s.chat.pending_header.as_deref())
    }

    /// The footer the model wrote below the current pending block, if any.
    pub fn pending_footer(&self) -> Option<&str> {
        self.active_session()
            .and_then(|s| s.chat.pending_footer.as_deref())
    }

    /// The held zap report as its label and text, if one is waiting.
    pub fn held_zap_report(&self) -> Option<(&str, &str)> {
        self.active_session()
            .and_then(|s| s.held_zap_report.as_ref())
            .map(|(label, text)| (label.as_str(), text.as_str()))
    }

    pub fn is_busy(&self) -> bool {
        self.active_session().is_some_and(|s| s.is_busy())
    }

    /// Sends the held zap report, with the user's note after it when there is
    /// one. Nothing is sent when no report is held.
    pub fn send_held_zap_report(&mut self, note: String) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        let Some((label, text)) = self
            .with_session(&chat_id, |session| session.held_zap_report.take())
            .flatten()
        else {
            return;
        };
        let note = note.trim();
        let text = if note.is_empty() {
            text
        } else {
            format!("{text}\n\n{note}")
        };
        crate::log::note(
            "send_held_zap_report",
            &format!("label={label} len={}", text.len()),
        );
        self.send_internal(&chat_id, text, Some(label), Vec::new());
    }

    // ---- pending block ----

    /// Puts a block in front of the user, with the note it came with, and
    /// saves right away: from the moment it arrives the decision is on disk
    /// and survives a restart.
    pub(crate) fn put_pending(
        &mut self,
        chat_id: &str,
        block: Reply,
        header: Option<String>,
        footer: Option<String>,
    ) {
        let what = match &block {
            Reply::Zap(_) => "a zap block needs your approval",
            Reply::Shell(_) => "a shell command needs your approval",
            Reply::ProposePreApprove(_) => "a pre-approval needs your approval",
            Reply::WebSearch(_) => "a web search needs your approval",
            _ => "waiting for your approval",
        };
        let placed = self.with_session(chat_id, |session| {
            session.chat.pending = Some(block);
            session.chat.pending_header = header;
            session.chat.pending_footer = footer;
        });
        if placed.is_none() {
            return;
        }
        self.save_session(chat_id);
        self.notify_if_not_visible(chat_id, what);
    }

    /// Records whether the app's window has the focus. Called by the UI
    /// every frame.
    pub fn set_app_focused(&mut self, focused: bool) {
        self.app_focused = focused;
    }

    /// Pops up a notification that a chat is waiting on the user, but only
    /// when they can't already see it: the window is unfocused, or the chat
    /// isn't the tab in front. A block landing in a background tab is
    /// invisible otherwise, which is exactly what a tab must not do.
    pub(crate) fn notify_if_not_visible(&self, chat_id: &str, text: &str) {
        if self.app_focused && self.active.as_deref() == Some(chat_id) {
            return;
        }
        crate::popup::notify(text);
    }

    /// Drops the pending block and the notes around it. Saved, so a block
    /// that was answered or replaced doesn't come back on the next load.
    pub(crate) fn clear_pending(&mut self, chat_id: &str) {
        let changed = self
            .with_session(chat_id, |session| {
                let chat = &mut session.chat;
                if chat.pending.is_none()
                    && chat.pending_header.is_none()
                    && chat.pending_footer.is_none()
                {
                    return false;
                }
                chat.pending = None;
                chat.pending_header = None;
                chat.pending_footer = None;
                true
            })
            .unwrap_or(false);
        if changed {
            self.save_session(chat_id);
        }
    }

    // ---- held note ----

    /// Holds text so it rides along with the next result: what was typed
    /// while the app was busy, or what was typed in the chatbox when a block
    /// was approved. Added to whatever is already held, because Enter twice
    /// without a result in between must not throw the first text away. Saved,
    /// since a note held across a restart is still a note the user meant to
    /// send.
    pub fn hold_approval_note(&mut self, chat_id: &str, text: String) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let held = self.with_session(chat_id, |session| {
            if session.chat.approval_note.trim().is_empty() {
                session.chat.approval_note = text.to_string();
            } else {
                session.chat.approval_note.push_str("\n\n");
                session.chat.approval_note.push_str(text);
            }
        });
        if held.is_none() {
            return;
        }
        self.save_session(chat_id);
    }

    /// Holds big pastes so they ride along with the next result too. A paste
    /// made while the app was busy belongs with the note typed beside it, not
    /// with whatever gets typed after the result arrives. Added to whatever
    /// is already held.
    pub fn hold_approval_chips(&mut self, chat_id: &str, chips: Vec<String>) {
        if chips.is_empty() {
            return;
        }
        let held = self.with_session(chat_id, |session| {
            session.chat.approval_chips.extend(chips);
        });
        if held.is_none() {
            return;
        }
        self.save_session(chat_id);
    }

    /// Chips held to ride along with a result, in the order they were pasted.
    /// Empty when none.
    pub fn approval_chips(&self) -> &[String] {
        self.active_session()
            .map(|s| s.chat.approval_chips.as_slice())
            .unwrap_or(&[])
    }

    /// Drops the held note and its chips. Saved, so they don't come back on
    /// the next load.
    pub(crate) fn clear_approval_note(&mut self, chat_id: &str) {
        let changed = self
            .with_session(chat_id, |session| {
                if session.chat.approval_note.is_empty()
                    && session.chat.approval_chips.is_empty()
                {
                    return false;
                }
                session.chat.approval_note.clear();
                session.chat.approval_chips.clear();
                true
            })
            .unwrap_or(false);
        if changed {
            self.save_session(chat_id);
        }
    }

    /// Text the user typed that is being held to ride along with the next
    /// result. None when nothing is held.
    pub fn approval_note(&self) -> Option<&str> {
        let t = self
            .active_session()
            .map(|s| s.chat.approval_note.trim())
            .unwrap_or("");
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    }

    /// Hands the held text and chips back, so the UI can put them in the
    /// composer again instead of losing them.
    pub fn take_approval_note(&mut self) -> (String, Vec<String>) {
        let Some(chat_id) = self.active.clone() else {
            return (String::new(), Vec::new());
        };
        let taken = self
            .with_session(&chat_id, |session| {
                let text = std::mem::take(&mut session.chat.approval_note);
                let chips = std::mem::take(&mut session.chat.approval_chips);
                (text, chips)
            })
            .unwrap_or_default();
        self.save_session(&chat_id);
        taken
    }

    /// Puts the user's approval note after `text`, the same way chips go
    /// ahead of the message. Consumed, so it can't leak into a later send.
    pub(crate) fn append_approval_note(
        &mut self,
        chat_id: &str,
        text: String,
    ) -> (String, Vec<String>) {
        let (note, chips) = self
            .with_session(chat_id, |session| {
                let note = std::mem::take(&mut session.chat.approval_note);
                let chips = std::mem::take(&mut session.chat.approval_chips);
                (note, chips)
            })
            .unwrap_or_default();
        self.save_session(chat_id);
        if note.trim().is_empty() {
            return (text, chips);
        }
        (format!("{text}\n\n{}", note.trim()), chips)
    }

    // ---- counters ----

    pub(crate) fn reset_chain_counters(&mut self, chat_id: &str) {
        if let Some(session) = self.session_mut(chat_id) {
            session.reset_chain_counters();
        }
    }

    pub(crate) fn reset_thinking(&mut self, chat_id: &str) {
        if let Some(session) = self.session_mut(chat_id) {
            session.reset_thinking();
        }
    }
}