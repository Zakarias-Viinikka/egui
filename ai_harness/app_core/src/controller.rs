//! Owns the tokio runtime and the state the UI reads. No drawing here.
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use crate::chat::{Chat, ChatSummary, DEFAULT_NAME, Turn};
use crate::deepseek::{self, ApiMessage, StreamEvent};
use crate::reply::{self, Reply};

const FORMAT_ERROR_CAP: u32 = 3;
const READ_CHAIN_CAP: u32 = 10;
const ZAP_ERROR_CAP: u32 = 3;
use crate::{settings, storage};
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Idle,
    Streaming,
    Failed(String),
}
/// One row of the sidebar.
#[derive(Debug, Clone)]
pub struct SidebarEntry {
    pub id: String,
    pub name: String,
    pub is_current: bool,
}
pub struct Controller {
    runtime: tokio::runtime::Runtime,
    tx: mpsc::Sender<StreamEvent>,
    rx: mpsc::Receiver<StreamEvent>,
    repaint: Arc<dyn Fn() + Send + Sync>,
    api_key: Option<String>,
    /// User-written prompt sent as the first message on every request.
    /// Empty means no system message is sent.
    system_prompt: String,
    /// The chat shown in the main pane. None means no chat is open.
    current: Option<Chat>,
    /// Whether `current` has a file on disk. Always false when `current` is None.
    current_saved: bool,
    /// Saved chats, newest first.
    chats: Vec<ChatSummary>,
    /// True while a request is in flight.
    streaming: bool,
    /// Handle to the spawned request, so Stop can abort it.
    stream_handle: Option<tokio::task::JoinHandle<()>>,
    pub status: Status,
    pub storage_error: Option<String>,
    pub last_user_message: String,
    pub reply: String,
    /// A parsed Zap or Shell block waiting for Approve/Deny.
    pending: Option<Reply>,
    /// True while a zap chain is running on the socket.
    pub zap_running: bool,
    /// The report from the last zap chain, shown in the main pane until
    /// the next message is sent.
    pub zap_result: Option<String>,
    /// Results carry the epoch they started in, so Stop can orphan a running chain.
    zap_tx: mpsc::Sender<(u64, Result<String, String>)>,
    zap_rx: mpsc::Receiver<(u64, Result<String, String>)>,
    pub shell_running: bool,
    pub shell_output: Option<String>,
    shell_run: Option<crate::shell::ShellRun>,
    format_error_count: u32,
    /// Auto-run zap reads so far in the current chain.
    read_count: u32,
    /// Consecutive failed zap chains.
    zap_error_count: u32,
    /// Bumped by Stop. A zap result from an older epoch is dropped.
    zap_epoch: u64,
    /// The reasoning snippet shown above the reply. Replaced at most every
    /// 1.5 s so the display does not flicker with each stream chunk.
    thinking: String,
    /// Reasoning chunks since the last display swap.
    thinking_buffer: String,
    /// Every reasoning chunk received for the current turn, for the full
    /// trace popup. Cleared on a new send or chat change, not on Stop.
    thinking_full: String,
    /// True once reasoning is over for the current turn (content started,
    /// Stop, Done or Failed). Drives the "Stopped Thinking" state.
    thinking_done: bool,
    /// When the display last changed. Paces the swap.
    thinking_tick: std::time::Instant,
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
            zap_running: false,
            zap_result: None,
            zap_tx,
            zap_rx,
            shell_running: false,
            shell_output: None,
            shell_run: None,
            format_error_count: 0,
            read_count: 0,
            zap_error_count: 0,
            zap_epoch: 0,
            thinking: String::new(),
            thinking_buffer: String::new(),
            thinking_full: String::new(),
            thinking_done: false,
            thinking_tick: std::time::Instant::now(),
        };
        // Open the oldest saved chat on startup if there is one.
        if let Some(oldest) = controller.chats.last().map(|c| c.id.clone()) {
            controller.select_chat(&oldest);
        }
        controller
    }
    /// The parsed action waiting for Approve/Deny, if any.
    pub fn pending(&self) -> Option<&Reply> {
        self.pending.as_ref()
    }

    /// The reasoning snippet shown above the reply.
    pub fn thinking(&self) -> &str {
        &self.thinking
    }

    /// The full reasoning trace for this turn (for the popup).
    pub fn thinking_full(&self) -> &str {
        &self.thinking_full
    }

    /// True once reasoning has ended for the current turn.
    pub fn thinking_done(&self) -> bool {
        self.thinking_done
    }
    /// Approve the pending action. A Zap block runs through zapgui's
    /// socket; a Shell block still uses a stub for now.
    pub fn approve_pending(&mut self) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        match pending {
            Reply::Zap(block) => self.start_zap(block),
            Reply::Shell(block) => {
                if self.shell_running {
                    return;
                }
                self.shell_output = Some(String::new());
                match crate::shell::spawn_block(&block, self.repaint.clone()) {
                    Ok(run) => {
                        self.shell_running = true;
                        self.shell_run = Some(run);
                    }
                    Err(e) => {
                        self.shell_output = Some(format!("shell error: {e}"));
                    }
                }
            }
            _ => {}
        }
    }
    /// Runs a zap chain on the socket. The result comes back through `poll`.
    fn start_zap(&mut self, block: String) {
        if self.zap_running {
            return;
        }
        self.zap_running = true;
        self.zap_result = None;
        let epoch = self.zap_epoch;
        let tx = self.zap_tx.clone();
        let repaint = self.repaint.clone();
        self.runtime.spawn_blocking(move || {
            let res = crate::zap_client::run_chain(&block);
            let _ = tx.send((epoch, res));
            (*repaint)();
        });
    }

    fn reset_chain_counters(&mut self) {
        self.format_error_count = 0;
        self.read_count = 0;
        self.zap_error_count = 0;
        self.thinking.clear();
        self.thinking_buffer.clear();
        self.thinking_full.clear();
        self.thinking_done = false;
        self.thinking_tick = std::time::Instant::now();
    }

    /// Shows whatever is buffered, even if the 1.5 s swap timer has not fired.
    fn flush_thinking(&mut self) {
        if !self.thinking_buffer.is_empty() {
            self.thinking = std::mem::take(&mut self.thinking_buffer);
        }
    }

    /// Deny the pending action. `reason` is trimmed; an empty reason sends the
    /// bare denial sentence.
    pub fn deny_pending_with_reason(&mut self, reason: &str) {
        if self.pending.take().is_none() {
            return;
        }
        let reason = reason.trim();
        let text = if reason.is_empty() {
            "denied, not run".to_string()
        } else {
            format!("denied, not run. reason: {reason}")
        };
        self.send(text);
    }

    pub fn dismiss_shell_output(&mut self) {
        self.shell_output = None;
    }

    pub fn send_shell_output(&mut self) {
        if let Some(text) = self.shell_output.take() {
            self.send(text);
        }
    }
    /// Trigger words and descriptions for the fake model. Empty when the real
    /// API is in use.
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

    fn build_api_messages(&self) -> Vec<ApiMessage> {
        let Some(current) = &self.current else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(current.turns.len() * 2 + 1);
        if !self.system_prompt.trim().is_empty() {
            out.push(ApiMessage::system(self.system_prompt.clone()));
        }
        for turn in &current.turns {
            out.push(ApiMessage::user(expand_chips(&turn.user, &turn.chips)));
            if !turn.reply.is_empty() {
                out.push(ApiMessage::assistant(turn.reply.clone()));
            }
        }
        out
    }
    /// Whether there is a chat open in the main pane.
    pub fn has_chat(&self) -> bool {
        self.current.is_some()
    }
    /// The current chat's turns, oldest first. Empty when no chat is open.
    pub fn turns(&self) -> &[Turn] {
        self.current
            .as_ref()
            .map(|chat| chat.turns.as_slice())
            .unwrap_or(&[])
    }
    // ---- chats ----
    /// The rows to draw. The current chat appears on top if it's never been
    /// saved; saved chats follow, newest first.
    pub fn sidebar(&self) -> Vec<SidebarEntry> {
        let mut entries: Vec<SidebarEntry> = Vec::new();
        if let Some(current) = &self.current {
            if !self.current_saved {
                entries.push(SidebarEntry {
                    id: current.id.clone(),
                    name: current.name.clone(),
                    is_current: true,
                });
            }
        }
        for chat in &self.chats {
            entries.push(SidebarEntry {
                id: chat.id.clone(),
                name: chat.name.clone(),
                is_current: self.current_saved
                    && self.current.as_ref().is_some_and(|c| c.id == chat.id),
            });
        }
        entries
    }
    /// Creates a new unsaved chat and opens it.
    pub fn new_chat(&mut self) {
        if self.is_busy() {
            return;
        }
        self.current = Some(Chat::new());
        self.current_saved = false;
        self.status = Status::Idle;
        self.storage_error = None;
        self.last_user_message.clear();
        self.reply.clear();
        self.pending = None;
        self.shell_output = None;
        self.reset_chain_counters();
    }
    pub fn select_chat(&mut self, id: &str) {
        if self.is_busy() {
            return;
        }
        if self.current.as_ref().is_some_and(|c| c.id == id) {
            return;
        }
        match storage::load(id) {
            Ok(chat) => {
                self.current = Some(chat);
                self.current_saved = true;
                self.storage_error = None;
                self.status = Status::Idle;
                self.reset_chain_counters();
                self.show_latest_turn();
            }
            Err(error) => self.storage_error = Some(error),
        }
    }
    pub fn rename_chat(&mut self, id: &str, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if self.current.as_ref().is_some_and(|c| c.id == id) {
            if let Some(current) = &mut self.current {
                current.name = name.to_string();
            }
            if self.current_saved {
                self.save_current();
            }
            return;
        }
        match storage::rename(id, name) {
            Ok(()) => {
                if let Some(summary) = self.chats.iter_mut().find(|c| c.id == id) {
                    summary.name = name.to_string();
                }
                self.storage_error = None;
            }
            Err(error) => self.storage_error = Some(error),
        }
    }
    pub fn delete_chat(&mut self, id: &str) {
        let is_current = self.current.as_ref().is_some_and(|c| c.id == id);
        if is_current && self.is_busy() {
            return;
        }
        if is_current && !self.current_saved {
            // Nothing on disk yet: just close it.
            self.clear_current();
            return;
        }
        match storage::delete(id) {
            Ok(()) => {
                self.chats.retain(|c| c.id != id);
                self.storage_error = None;
                if is_current {
                    self.clear_current();
                }
            }
            Err(error) => self.storage_error = Some(error),
        }
    }
    fn clear_current(&mut self) {
        self.current = None;
        self.current_saved = false;
        self.status = Status::Idle;
        self.storage_error = None;
        self.last_user_message.clear();
        self.reply.clear();
        self.pending = None;
        self.reset_chain_counters();
    }
    /// The main pane shows only the latest turn.
    fn show_latest_turn(&mut self) {
        let latest = self.current.as_ref().and_then(|chat| chat.turns.last());
        self.last_user_message = latest.map(|turn| turn.user.clone()).unwrap_or_default();
        self.reply = latest.map(|turn| turn.reply.clone()).unwrap_or_default();
    }
    fn save_current(&mut self) {
        let Some(current) = &self.current else {
            return;
        };
        match storage::save(current) {
            Ok(()) => {
                self.current_saved = true;
                self.storage_error = None;
                let summary = ChatSummary {
                    id: current.id.clone(),
                    name: current.name.clone(),
                    created_ms: current.created_ms,
                };
                match self.chats.iter_mut().find(|c| c.id == summary.id) {
                    Some(existing) => *existing = summary,
                    None => self.chats.insert(0, summary),
                }
            }
            Err(error) => self.storage_error = Some(error),
        }
    }
    // ---- talking to the model ----
    /// Starts a request for `text`. Ignored while a reply is still streaming,
    /// or when no chat is open.
    pub fn send(&mut self, text: String) {
        self.reset_chain_counters();
        self.send_internal(text, None, Vec::new());
    }

    /// Like `send`, but carries big pastes as chips. Chip bodies are
    /// prepended to the typed text when the request is built.
    pub fn send_with_chips(&mut self, text: String, chips: Vec<String>) {
        self.reset_chain_counters();
        self.send_internal(text, None, chips);
    }

    /// `auto_label` is Some when the app wrote the message (zap report, format
    /// correction) rather than the user.
    fn send_internal(
        &mut self,
        text: String,
        auto_label: Option<String>,
        chips: Vec<String>,
    ) {
        if self.streaming {
            return;
        }
        self.pending = None;
        self.zap_result = None;
        self.shell_output = None;
        if !deepseek::USE_FAKE_RESPONSES && self.api_key.is_none() {
            self.status = Status::Failed(
                "No API key set. Open settings (the cogwheel) and enter it.".to_string(),
            );
            return;
        }
        let api_key = self.api_key.clone().unwrap_or_default();
        let Some(current) = &mut self.current else {
            return;
        };
        if current.turns.is_empty() && current.name == DEFAULT_NAME {
            current.name = title_from(&text);
        }
        current.turns.push(Turn {
            user: text.clone(),
            reply: String::new(),
            auto: false,
            auto_sent: auto_label,
            interrupted: false,
            chips,
        });
        self.save_current();
        self.last_user_message = text.clone();
        self.reply.clear();
        self.status = Status::Streaming;
        self.streaming = true;
        let messages = self.build_api_messages();
        self.stream_handle = Some(self.runtime.spawn(deepseek::stream_chat(
            api_key,
            messages,
            self.tx.clone(),
            self.repaint.clone(),
        )));
    }
    // ---- settings ----
    pub fn has_api_key(&self) -> bool {
        self.api_key.is_some()
    }
    /// Where the key is stored, for display in the settings window.
    pub fn api_key_location(&self) -> String {
        settings::api_key_path()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(unknown)".to_string())
    }
    pub fn system_prompt(&self) -> &str {
        &self.system_prompt
    }
    pub fn system_prompt_location(&self) -> String {
        settings::system_prompt_path()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(unknown)".to_string())
    }
    /// Saves the prompt and starts using it right away.
    pub fn save_system_prompt(&mut self, text: &str) -> Result<(), String> {
        settings::save_system_prompt(text)?;
        self.system_prompt = text.to_string();
        Ok(())
    }
    /// Saves the key to the config folder and starts using it right away.
    pub fn save_api_key(&mut self, key: &str) -> Result<(), String> {
        settings::save_api_key(key)?;
        self.api_key = Some(key.trim().to_string());
        if matches!(self.status, Status::Failed(_)) {
            self.status = Status::Idle;
        }
        Ok(())
    }
    /// Call once per frame: drains events from the worker into state.
    pub fn poll(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            if !self.streaming {
                continue;
            }
            match event {
                StreamEvent::Reasoning(text) => {
                    self.thinking_buffer.push_str(&text);
                    self.thinking_full.push_str(&text);
                    if self.thinking_tick.elapsed() >= std::time::Duration::from_millis(1500) {
                        self.thinking = std::mem::take(&mut self.thinking_buffer);
                        self.thinking_tick = std::time::Instant::now();
                    }
                }
                StreamEvent::Content(text) => {
                    self.thinking_done = true;
                    self.flush_thinking();
                    self.reply.push_str(&text);
                }
                StreamEvent::Done => {
                    self.thinking_done = true;
                    self.flush_thinking();
                    self.streaming = false;
                    self.stream_handle = None;
                    if let Some(current) = &mut self.current {
                        if let Some(turn) = current.turns.last_mut() {
                            turn.reply = self.reply.clone();
                        }
                    }
                    self.save_current();
                    self.status = Status::Idle;
                    let parsed = reply::parse(&self.reply);
                    match parsed {
                        Reply::Zap(block) if reply::is_read(&block) => {
                            self.pending = None;
                            self.format_error_count = 0;
                            if self.read_count < READ_CHAIN_CAP {
                                self.read_count += 1;
                                if let Some(current) = &mut self.current {
                                    if let Some(turn) = current.turns.last_mut() {
                                        turn.auto = true;
                                    }
                                }
                                self.save_current();
                                self.start_zap(block);
                            } else {
                                self.status = Status::Failed(format!(
                                    "{READ_CHAIN_CAP} reads in a row. Waiting for you; Continue lets it go on."
                                ));
                            }
                        }
                        Reply::Zap(block) => {
                            self.pending = Some(Reply::Zap(block));
                            self.format_error_count = 0;
                            self.read_count = 0;
                        }
                        Reply::Shell(block) => {
                            self.pending = Some(Reply::Shell(block));
                            self.format_error_count = 0;
                            self.read_count = 0;
                        }
                        Reply::Text(_) => {
                            self.pending = None;
                            self.format_error_count = 0;
                            self.read_count = 0;
                        }
                        Reply::FormatError(e) => {
                            self.pending = None;
                            self.format_error_count += 1;
                            if self.format_error_count < FORMAT_ERROR_CAP {
                                let correction = format!(
                                    "Format error: {e}. One block per message, and no text alongside a block. Resend."
                                );
                                self.send_internal(
                                    correction,
                                    Some("format correction".to_string()),
                                    Vec::new(),
                                );
                            } else {
                                self.status = Status::Failed(format!(
                                    "{FORMAT_ERROR_CAP} format errors in a row. Waiting for you."
                                ));
                            }
                        }
                    }
                }
                StreamEvent::Failed(message) => {
                    self.thinking_done = true;
                    self.streaming = false;
                    self.stream_handle = None;
                    self.status = Status::Failed(message);
                }
            }
        }
        while let Ok((epoch, res)) = self.zap_rx.try_recv() {
            if epoch != self.zap_epoch {
                // Stop was pressed while this chain ran. Drop its result.
                continue;
            }
            self.zap_running = false;
            let (text, is_error) = match res {
                Ok(s) => {
                    let is_error = crate::zap_client::is_error_report(&s);
                    (s, is_error)
                }
                Err(e) => (format!("zap error: {e}"), true),
            };
            if is_error {
                self.zap_error_count += 1;
                if self.zap_error_count >= ZAP_ERROR_CAP {
                    self.status = Status::Failed(format!(
                        "{ZAP_ERROR_CAP} zap errors in a row. Waiting for you."
                    ));
                    self.zap_result = Some(text);
                    continue;
                }
            } else {
                self.zap_error_count = 0;
            }
            let label = if is_error { "zap error report" } else { "zap report" };
            self.send_internal(text, Some(label.to_string()), Vec::new());
        }
        if let Some(run) = self.shell_run.take() {
            let finished = run.done.load(Ordering::SeqCst);
            if let Ok(buf) = run.output.lock() {
                self.shell_output = Some(buf.clone());
            }
            if finished {
                self.shell_running = false;
            } else {
                self.shell_run = Some(run);
            }
        }
    }

    /// Aborts the in-flight request, if there is one. A partial reply stays
    /// visible in the main pane but is not added to the turn history.
    pub fn stop(&mut self) {
        if self.zap_running {
            // The chain keeps running inside zapgui; we just ignore its result.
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
/// Prepends chip bodies to the typed user text with a blank line separator.
/// Empty chips means the user text goes out unchanged.
fn expand_chips(user: &str, chips: &[String]) -> String {
    if chips.is_empty() {
        return user.to_string();
    }
    let mut out = String::new();
    for (i, chip) in chips.iter().enumerate() {
        if i > 0 {
            out.push_str("\n\n");
        }
        out.push_str(chip);
    }
    if !user.trim().is_empty() {
        out.push_str("\n\n");
        out.push_str(user);
    }
    out
}

/// A chat's first name: the first line of its first message, cut to 40 characters.
fn title_from(text: &str) -> String {
    const MAX: usize = 40;
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let mut title: String = line.chars().take(MAX).collect();
    if line.chars().count() > MAX {
        title.push('…');
    }
    if title.is_empty() {
        DEFAULT_NAME.to_string()
    } else {
        title
    }
}