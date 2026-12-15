//! The Controller struct and its constructor.
//!
//! One Controller for the whole app. It owns the tokio runtime, the tabs, the
//! channels the background tasks report on, and the settings that are read
//! once at startup. Everything about the work in flight on a chat lives on its
//! Session, not here.

use std::sync::mpsc;
use std::sync::Arc;

use crate::chat::ChatSummary;
use crate::deepseek::StreamEvent;
use crate::zap_client::ChainKind;
use crate::{settings, storage};

use super::session::Session;

pub struct Controller {
    pub(crate) runtime: tokio::runtime::Runtime,
    /// `(chat id, stream epoch, event)`. The id is what puts a chunk in the
    /// right tab; the epoch drops one from a task that was cancelled.
    pub(crate) tx: mpsc::Sender<(String, u64, StreamEvent)>,
    pub(crate) rx: mpsc::Receiver<(String, u64, StreamEvent)>,
    pub(crate) repaint: Arc<dyn Fn() + Send + Sync>,
    pub(crate) api_key: Option<String>,
    /// The Tavily key, used by the websearch block's search. Not a backend
    /// choice: nothing about a chat can send DeepSeek elsewhere.
    pub(crate) tavily_api_key: Option<String>,
    /// One websearch request at a time, whatever tab it came from.
    pub(crate) tavily_gate: Arc<tokio::sync::Semaphore>,
    pub(crate) system_prompt: String,
    /// The UI font size the app draws at. The getter is `font_size()`, so
    /// the field needs a different name.
    pub(crate) ui_font_size: f32,
    /// One per open tab, in tab order.
    pub(crate) sessions: Vec<Session>,
    /// Open subagents of any tab, in the order they were started. Never a
    /// tab, never in the sidebar; a parent chat owns them.
    pub(crate) subagents: Vec<Session>,
    /// Deliberate replies waiting for a parent that was busy when they
    /// arrived: `(parent chat id, subagent id, text)`.
    pub(crate) subagent_inbox: Vec<(String, String, String)>,
    /// Messages a parent sent to a subagent that was still busy, in
    /// arrival order: `(subagent chat id, text)`. Sent when its turn ends.
    pub(crate) subagent_queue: Vec<(String, String)>,
    /// Parents waiting on a subagent's deliberate reply:
    /// `(parent chat id, subagent chat id, nudged yet)`.
    pub(crate) subagent_awaiting: Vec<(String, String, bool)>,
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
    /// Counters of the model's slips, loaded from the config folder and
    /// saved on every bump.
    pub(crate) error_stats: crate::error_stats::ErrorStats,
    /// Whether the app's window has the focus. The UI updates it every
    /// frame; app_core can't ask egui. Starts true so nothing pops up
    /// before the first frame has been drawn.
    pub(crate) app_focused: bool,
}

impl Controller {
    pub fn new(repaint: Arc<dyn Fn() + Send + Sync>) -> Self {
        let (tx, rx) = mpsc::channel();
        let (zap_tx, zap_rx) = mpsc::channel();
        let (search_tx, search_rx) = mpsc::channel();
        let controller = Self {
            runtime: tokio::runtime::Runtime::new().expect("failed to start tokio runtime"),
            tx,
            rx,
            repaint,
            api_key: settings::load_api_key(),
            tavily_api_key: settings::load_tavily_api_key(),
            tavily_gate: Arc::new(tokio::sync::Semaphore::new(1)),
            system_prompt: settings::load_system_prompt(),
            ui_font_size: settings::load_font_size(),
            sessions: Vec::new(),
            subagents: Vec::new(),
            subagent_inbox: Vec::new(),
            subagent_queue: Vec::new(),
            subagent_awaiting: Vec::new(),
            active: None,
            chats: storage::list(),
            storage_error: None,
            zap_tx,
            zap_rx,
            search_tx,
            search_rx,
            socket_chain: None,
            zap_queue: Vec::new(),
            error_stats: crate::error_stats::ErrorStats::load(),
            app_focused: true,
        };
        let mut controller = controller;
        // Reopen every tab that was open last time, in the order it was in,
        // with the one that was in front coming forward. A saved id can
        // point at a chat that was deleted outside the app, so only ids
        // still in the chat list are used. With nothing left to reopen the
        // newest chat opens instead, so the first run and a stale list both
        // leave the app with a chat. `storage::list` is newest first, so the
        // first entry is the newest.
        let (active, open_ids) = settings::load_open_tabs();
        let mut restored: Vec<String> = Vec::new();
        for id in open_ids {
            if restored.contains(&id) {
                continue;
            }
            if controller.chats.iter().any(|c| &c.id == &id) {
                restored.push(id);
            }
        }
        if restored.is_empty() {
            let fallback = controller
                .chats
                .iter()
                .find(|c| c.parent.is_none())
                .map(|c| c.id.clone());
            if let Some(id) = fallback {
                controller.select_chat(&id);
            }
        } else {
            for id in &restored {
                controller.select_chat(id);
            }
            if let Some(active) = active.filter(|a| restored.contains(a)) {
                controller.select_chat(&active);
            }
        }
        controller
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
}
