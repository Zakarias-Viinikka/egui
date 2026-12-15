//! What the home page remembers between frames, and the per-tab composer
//! state it swaps when the tab in front changes.
//!
//! Every field is `pub(super)` because the sibling modules under HomePage are
//! the only things that read them, and they are one module tree.

use eframe::egui;

use crate::Modals::settings::SettingsModal;

pub(super) struct RenameState {
    pub(super) id: String,
    pub(super) buffer: String,
    pub(super) needs_focus: bool,
}

#[derive(Default)]
pub struct HomePageState {
    pub input: String,
    pub settings: SettingsModal,
    pub(super) renaming: Option<RenameState>,
    /// The chat row being dragged in the sidebar. None when no drag is in
    /// flight; cleared on drop or when the row goes away mid-drag.
    pub(super) dragging_chat: Option<String>,
    /// The tab being dragged in the tab bar, and where the press that
    /// started it landed: a press that moves becomes a drag, a press that
    /// stays is the tab's own click.
    pub(super) dragging_tab: Option<String>,
    pub(super) tab_press: Option<(String, egui::Pos2)>,
    pub(super) focus_chatbox: bool,
    pub(super) viewing_turn: Option<usize>,
    /// Turns whose app-written message is opened in the history view. A turn
    /// that isn't in here draws that message folded to a single row.
    pub(super) expanded_auto: std::collections::HashSet<usize>,
    pub(super) show_triggers: bool,
    pub(super) show_commands: bool,
    /// A snapshot of the full reasoning trace, open in a window. None means
    /// the window is closed.
    pub(super) thinking_popup: Option<String>,
    /// What one reply's memory section said, open in a window. None means
    /// the window is closed.
    pub(super) memory_popup: Option<String>,
    /// Big pastes queued in the composer, one chip per entry. Sent with the
    /// next message; cleared on send or chat change.
    pub(super) pending_chips: Vec<String>,
    /// The pasted content shown in the preview window, if open.
    pub(super) chip_preview: Option<String>,
    pub(super) deny_reason_open: bool,
    pub(super) deny_reason: String,
    pub(super) deny_reason_needs_focus: bool,
    /// What the user typed to go with a held zap report.
    pub(super) zap_note: String,
    /// The report's field has taken the caret once, so it doesn't take it
    /// back every frame.
    pub(super) zap_note_armed: bool,
    /// "Reset convo to here" was clicked once and is waiting for a Yes/No.
    pub(super) reset_confirm: bool,
    /// The tab whose composer state is sitting in the fields above.
    current_tab: Option<String>,
    /// Composer state per tab, so switching tabs doesn't carry half-typed
    /// text, chips or an open history view into another chat.
    saved_tabs: std::collections::HashMap<String, SavedTabUi>,
}

/// Everything in the composer that belongs to one tab rather than to the
/// window. Only this file touches it.
#[derive(Default)]
struct SavedTabUi {
    input: String,
    pending_chips: Vec<String>,
    viewing_turn: Option<usize>,
    expanded_auto: std::collections::HashSet<usize>,
    deny_reason_open: bool,
    deny_reason: String,
    zap_note: String,
    zap_note_armed: bool,
    reset_confirm: bool,
    thinking_popup: Option<String>,
    memory_popup: Option<String>,
    chip_preview: Option<String>,
}

impl HomePageState {
    /// Ask for the caret in the chatbox on the next frame it is drawn.
    pub fn request_chatbox_focus(&mut self) {
        self.focus_chatbox = true;
    }

    /// Puts the leaving tab's composer state away and brings the arriving
    /// tab's back. A tab that was never visited starts with an empty box.
    pub(super) fn sync_active(&mut self, id: Option<&str>) {
        let id = id.map(str::to_string);
        if self.current_tab == id {
            return;
        }
        if let Some(previous) = self.current_tab.take() {
            let saved = SavedTabUi {
                input: std::mem::take(&mut self.input),
                pending_chips: std::mem::take(&mut self.pending_chips),
                viewing_turn: self.viewing_turn.take(),
                expanded_auto: std::mem::take(&mut self.expanded_auto),
                deny_reason_open: self.deny_reason_open,
                deny_reason: std::mem::take(&mut self.deny_reason),
                zap_note: std::mem::take(&mut self.zap_note),
                zap_note_armed: self.zap_note_armed,
                reset_confirm: self.reset_confirm,
                thinking_popup: self.thinking_popup.take(),
                memory_popup: self.memory_popup.take(),
                chip_preview: self.chip_preview.take(),
            };
            self.saved_tabs.insert(previous, saved);
        }
        self.input.clear();
        self.pending_chips.clear();
        self.viewing_turn = None;
        self.expanded_auto.clear();
        self.deny_reason_open = false;
        self.deny_reason.clear();
        self.zap_note.clear();
        self.zap_note_armed = false;
        self.reset_confirm = false;
        self.thinking_popup = None;
        self.memory_popup = None;
        self.chip_preview = None;
        if let Some(id) = &id {
            if let Some(saved) = self.saved_tabs.remove(id) {
                self.input = saved.input;
                self.pending_chips = saved.pending_chips;
                self.viewing_turn = saved.viewing_turn;
                self.expanded_auto = saved.expanded_auto;
                self.deny_reason_open = saved.deny_reason_open;
                self.deny_reason = saved.deny_reason;
                self.zap_note = saved.zap_note;
                self.zap_note_armed = saved.zap_note_armed;
                self.reset_confirm = saved.reset_confirm;
                self.thinking_popup = saved.thinking_popup;
                self.memory_popup = saved.memory_popup;
                self.chip_preview = saved.chip_preview;
            }
        }
        self.current_tab = id;
        self.focus_chatbox = true;
    }
}
