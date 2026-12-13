use crate::Modals::settings::SettingsModal;
use app_core::chat::Turn;
use app_core::controller::{Controller, Status};
use app_core::reply::Reply;
use eframe::egui;

const SIDEBAR_WIDTH: f32 = 220.0;
const RIGHT_COLUMN_WIDTH: f32 = 180.0;
/// Longest chat name drawn in the sidebar before it is cut with an ellipsis.
const NAME_CHARS: usize = 22;
/// A single paste at or above this many characters becomes a chip.
const PASTE_CHIP_CHARS: usize = 1000;
/// How much larger the chatbox text draws than the rest of the UI.
const CHATBOX_FONT_SCALE: f32 = 1.1;
/// Rows the chatbox starts at, before it grows or scrolls.
const CHATBOX_ROWS: usize = 8;
/// How much larger the model's reply draws than the rest of the UI. Read from
/// the current style, so it follows the font size setting.
const REPLY_FONT_SCALE: f32 = 1.15;

/// What the chatbox did with a press of Enter.
enum ChatboxAction {
    /// Nothing to send.
    None,
    /// Enter with text and the app idle: send it.
    Send(String),
    /// Enter while the app is busy: hold the text and any chips so they ride
    /// along with the next result. The stream keeps running and no request
    /// starts.
    Hold(String, Vec<String>),
}

struct RenameState {
    id: String,
    buffer: String,
    needs_focus: bool,
}

#[derive(Default)]
pub struct HomePageState {
    pub input: String,
    pub settings: SettingsModal,
    renaming: Option<RenameState>,
    focus_chatbox: bool,
    viewing_turn: Option<usize>,
    /// Turns whose app-written message is opened in the history view. A turn
    /// that isn't in here draws that message folded to a single row.
    expanded_auto: std::collections::HashSet<usize>,
    show_triggers: bool,
    show_commands: bool,
    /// A snapshot of the full reasoning trace, open in a window. None means
    /// the window is closed.
    thinking_popup: Option<String>,
    /// Big pastes queued in the composer, one chip per entry. Sent with the
    /// next message; cleared on send or chat change.
    pending_chips: Vec<String>,
    /// The pasted content shown in the preview window, if open.
    chip_preview: Option<String>,
    deny_reason_open: bool,
    deny_reason: String,
    deny_reason_needs_focus: bool,
    /// What the user typed to go with a held zap report.
    zap_note: String,
    /// The report's field has taken the caret once, so it doesn't take it
    /// back every frame.
    zap_note_armed: bool,
    /// "Reset convo to here" was clicked once and is waiting for a Yes/No.
    reset_confirm: bool,
    /// The tab whose composer state is sitting in the fields above.
    current_tab: Option<String>,
    /// Composer state per tab, so switching tabs doesn't carry half-typed
    /// text, chips or an open history view into another chat.
    saved_tabs: std::collections::HashMap<String, SavedTabUi>,
}

/// Everything in the composer that belongs to one tab rather than to the
/// window.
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
    chip_preview: Option<String>,
}

impl HomePageState {
    /// Ask for the caret in the chatbox on the next frame it is drawn.
    pub fn request_chatbox_focus(&mut self) {
        self.focus_chatbox = true;
    }

    /// Puts the leaving tab's composer state away and brings the arriving
    /// tab's back. A tab that was never visited starts with an empty box.
    fn sync_active(&mut self, id: Option<&str>) {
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
                self.chip_preview = saved.chip_preview;
            }
        }
        self.current_tab = id;
        self.focus_chatbox = true;
    }
}

enum RowAction {
    Rename,
    Delete,
}

/// Draws the whole home page: sidebar, right column, main pane.
/// Side panels must be shown before the CentralPanel.
pub fn draw(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    state.sync_active(controller.active_chat_id());
    egui::Panel::left("sidebar")
        .resizable(true)
        .default_size(SIDEBAR_WIDTH)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Chats");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("⚙").on_hover_text("Settings").clicked() {
                        state.settings.open();
                    }
                    if !controller.fake_triggers().is_empty()
                        && ui
                            .button("Fake")
                            .on_hover_text("Fake model triggers")
                            .clicked()
                    {
                        state.show_triggers = !state.show_triggers;
                    }
                });
            });
            draw_chat_list(ui, state, controller);
        });

    egui::Panel::right("turns_column")
        .resizable(true)
        .default_size(RIGHT_COLUMN_WIDTH)
        .show(ui, |ui| {
            ui.heading("Turns");
            draw_turn_list(ui, state, controller);
        });

    egui::CentralPanel::default().show(ui, |ui| {
        draw_tab_bar(ui, controller);
        ui.separator();
        draw_main(ui, state, controller);
    });

    state.settings.draw(ui.ctx(), controller);
    draw_triggers(ui.ctx(), state, controller);
    draw_commands(ui.ctx(), state, controller);
    draw_thinking_popup(ui.ctx(), state);
    draw_chip_preview(ui.ctx(), state);
}
fn draw_chip_preview(ctx: &egui::Context, state: &mut HomePageState) {
    let Some(snapshot) = state.chip_preview.clone() else {
        return;
    };
    let mut open = true;
    egui::Window::new("Pasted content")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(500.0)
        .show(ctx, |ui| {
            ui.weak("Read-only. Close to return.");
            egui::ScrollArea::vertical()
                .id_salt("chip_preview_scroll")
                .max_height(400.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(&snapshot).monospace())
                            .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                });
        });
    if !open {
        state.chip_preview = None;
    }
}
/// Right-aligned chips for a sent message (main pane and history). Each chip
/// shows only the size; clicking opens the full text in the preview window.
fn draw_sent_chips(ui: &mut egui::Ui, chips: &[String], preview: &mut Option<String>) {
    if chips.is_empty() {
        return;
    }
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
        for i in (0..chips.len()).rev() {
            let n = chips[i].chars().count();
            if ui
                .selectable_label(false, format!("pasted {n} chars"))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("click to preview")
                .clicked()
            {
                *preview = Some(chips[i].clone());
            }
        }
    });
}

/// Window listing the fake model's trigger words. Clicking one fills the chatbox.
fn draw_thinking_popup(ctx: &egui::Context, state: &mut HomePageState) {
    let Some(snapshot) = state.thinking_popup.clone() else {
        return;
    };
    let mut open = true;
    egui::Window::new("Thinking (snapshot)")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(500.0)
        .show(ctx, |ui| {
            ui.weak("Frozen at the moment you clicked. Close and reopen to refresh.");
            egui::ScrollArea::vertical()
                .id_salt("thinking_popup_scroll")
                .max_height(400.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(&snapshot).italics())
                            .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                });
        });
    if !open {
        state.thinking_popup = None;
    }
}

fn draw_triggers(ctx: &egui::Context, state: &mut HomePageState, controller: &Controller) {
    if !state.show_triggers {
        return;
    }
    let triggers = controller.fake_triggers();
    let mut open = true;
    egui::Window::new("Fake model triggers")
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| {
            ui.weak("Click one to put it in the chatbox, then press Enter.");
            ui.weak("Start a New chat + between tests; the scenario sticks to a chat.");
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("fake_triggers_scroll")
                .max_height(400.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
            for (word, what) in triggers {
                ui.horizontal(|ui| {
                    if ui.button(egui::RichText::new(*word).monospace()).clicked() {
                        state.input = (*word).to_string();
                        state.viewing_turn = None;
                        state.focus_chatbox = true;
                    }
                    ui.label(*what);
                });
            }
            });
        });
    if !open {
        state.show_triggers = false;
    }
}

/// Window showing this chat's pre-approved commands, with a remove button
/// per entry, plus the user's defaults with an add button per entry.
fn draw_commands(ctx: &egui::Context, state: &mut HomePageState, controller: &mut Controller) {
    if !state.show_commands {
        return;
    }
    let mut open = true;
    egui::Window::new("Pre-approved commands")
        .open(&mut open)
        .resizable(true)
        .default_width(500.0)
        .show(ctx, |ui| {
            ui.label("Commands in this chat:");
            ui.add_space(4.0);
            let current: Vec<String> = controller.pre_approved().to_vec();
            if current.is_empty() {
                ui.weak("None. The model proposes one with a propose block.");
            } else {
                for cmd in &current {
                    ui.horizontal(|ui| {
                        if ui.small_button("remove").clicked() {
                            controller.remove_pre_approved(cmd);
                        }
                        ui.add(
                            egui::Label::new(egui::RichText::new(cmd).monospace())
                                .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    });
                }
            }
        });
    if !open {
        state.show_commands = false;
    }
}

// ---- tabs ----

/// One button per open chat, the one in front marked, each with an x to
/// close it, and a + that opens a new chat in a new tab. A tab that is
/// still working can't be closed; closing would orphan its stream, its
/// shell process or a chain waiting in zapgui.
fn draw_tab_bar(ui: &mut egui::Ui, controller: &mut Controller) {
    let tabs = controller.tabs();
    let mut switch_to: Option<String> = None;
    let mut close: Option<String> = None;
    ui.horizontal_wrapped(|ui| {
        for tab in &tabs {
            // A tab with nothing running is the model waiting on the user,
            // so it gets a red edge and stands out from the busy ones.
            let mut frame = egui::Frame::group(ui.style());
            if !tab.busy {
                frame.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(200, 60, 60));
            }
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    if tab.is_active {
                        ui.selectable_label(true, egui::RichText::new(shorten(&tab.name)))
                            .on_hover_text(tab.name.clone());
                    } else {
                        let mut text = egui::RichText::new(shorten(&tab.name));
                        if tab.busy {
                            text = text.italics();
                        }
                        let hover = if tab.busy {
                            format!("{} (working)", tab.name)
                        } else {
                            tab.name.clone()
                        };
                        let response = ui.selectable_label(false, text).on_hover_text(hover);
                        if response.clicked() {
                            switch_to = Some(tab.id.clone());
                        }
                    }
                    let closable = !tab.busy;
                    if ui
                        .add_enabled(closable, egui::Button::new("×").small())
                        .on_hover_text(if closable {
                            "Close this tab. The chat stays saved."
                        } else {
                            "Working. Stop it before closing."
                        })
                        .clicked()
                    {
                        close = Some(tab.id.clone());
                    }
                });
            });
            ui.add_space(4.0);
        }
        if ui.button("+").on_hover_text("New tab").clicked() {
            controller.new_chat();
        }
    });
    if let Some(id) = close {
        controller.close_tab(&id);
    }
    if let Some(id) = switch_to {
        controller.select_chat(&id);
    }
}

// ---- sidebar ----

fn draw_chat_list(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    let new_chat = egui::Button::new("New chat +").min_size(egui::vec2(ui.available_width(), 0.0));
    if ui.add(new_chat).clicked() {
        state.renaming = None;
        state.focus_chatbox = true;
        state.viewing_turn = None;
        state.input.clear();
        state.pending_chips.clear();
        controller.new_chat();
    }
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("sidebar_chats_scroll")
        .max_height(600.0)
        .show(ui, |ui| {
        let entries = controller.sidebar();
        if entries.is_empty() {
            ui.weak("No saved chats yet. A chat is saved when you send its first message.");
        }
        for entry in entries {
            let renaming_this = state.renaming.as_ref().is_some_and(|r| r.id == entry.id);
            if renaming_this {
                draw_rename_row(ui, state, controller);
                continue;
            }

            let can_delete = !controller.chat_busy(&entry.id);
            let mut select = false;
            let mut action: Option<RowAction> = None;
            ui.horizontal(|ui| {
                let label_w = (ui.available_width() - 36.0).max(60.0);
                let response = ui
                    .add_sized(
                        egui::vec2(label_w, ui.spacing().interact_size.y),
                        egui::Button::selectable(entry.is_current, shorten(&entry.name)),
                    )
                    .on_hover_text(entry.name.clone());
                if response.clicked() {
                    select = true;
                }
                if response.double_clicked() {
                    action = Some(RowAction::Rename);
                }
                response.context_menu(|ui| {
                    if let Some(a) = row_menu(ui, can_delete) {
                        action = Some(a);
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button("…", |ui| {
                        if let Some(a) = row_menu(ui, can_delete) {
                            action = Some(a);
                        }
                    });
                });
            });

            if select && !entry.is_current {
                state.renaming = None;
                state.viewing_turn = None;
                state.pending_chips.clear();
                controller.select_chat(&entry.id);
            }
            match action {
                Some(RowAction::Rename) => {
                    state.renaming = Some(RenameState {
                        id: entry.id.clone(),
                        buffer: entry.name.clone(),
                        needs_focus: true,
                    });
                }
                Some(RowAction::Delete) => {
                    state.renaming = None;
                    if entry.is_current {
                        state.viewing_turn = None;
                        state.pending_chips.clear();
                    }
                    controller.delete_chat(&entry.id);
                }
                None => {}
            }
        }
    });
}

fn row_menu(ui: &mut egui::Ui, can_delete: bool) -> Option<RowAction> {
    let mut action = None;
    if ui.button("Rename").clicked() {
        action = Some(RowAction::Rename);
        ui.close();
    }
    if ui
        .add_enabled(can_delete, egui::Button::new("Delete"))
        .clicked()
    {
        action = Some(RowAction::Delete);
        ui.close();
    }
    action
}

/// Enter or clicking away saves the new name, Esc cancels.
fn draw_rename_row(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    let Some(rename) = state.renaming.as_mut() else {
        return;
    };
    let response = ui.add(
        egui::TextEdit::singleline(&mut rename.buffer).desired_width(f32::INFINITY),
    );
    if rename.needs_focus {
        response.request_focus();
        rename.needs_focus = false;
    }

    let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if cancel {
        state.renaming = None;
    } else if response.lost_focus() {
        let id = rename.id.clone();
        let name = rename.buffer.clone();
        state.renaming = None;
        controller.rename_chat(&id, &name);
    }
}

/// Moves whatever is typed in the chatbox into the deny reason box, so the
/// user's text goes with the denial instead of becoming a separate message.
fn append_to_deny_reason(state: &mut HomePageState) {
    let typed = std::mem::take(&mut state.input);
    if typed.trim().is_empty() {
        return;
    }
    if !state.deny_reason.trim().is_empty() {
        state.deny_reason.push_str("\n\n");
    }
    state.deny_reason.push_str(&typed);
}

/// The user's typed text that will ride along with a result: a small box
/// with a caption saying so, and an x when it is already held and can be
/// taken back.
fn draw_held_note(
    ui: &mut egui::Ui,
    text: &str,
    chips: &[String],
    caption: &str,
    closable: bool,
) -> bool {
    let mut closed = false;
    let mut frame = egui::Frame::group(ui.style());
    frame.fill = egui::Color32::from_rgb(44, 40, 30);
    frame.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(200, 170, 100));
    frame.inner_margin = egui::Margin::same(6);
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if closable && ui.small_button("x").clicked() {
                    closed = true;
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.weak(egui::RichText::new(caption).small());
                    if !text.trim().is_empty() {
                        ui.add(
                            egui::Label::new(text.to_string())
                                .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    }
                    for chip in chips {
                        let n = chip.chars().count();
                        ui.weak(format!("pasted {n} chars"));
                    }
                });
            });
        });
    });
    closed
}

/// Puts text the app was holding back into the chatbox, so it can never
/// vanish on the way to a result.
fn return_to_chatbox(state: &mut HomePageState, text: &str) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    if !state.input.trim().is_empty() {
        state.input.push('\n');
    }
    state.input.push_str(text);
}

fn shorten(name: &str) -> String {
    if name.chars().count() <= NAME_CHARS {
        return name.to_string();
    }
    let mut short: String = name.chars().take(NAME_CHARS - 1).collect();
    short.push('…');
    short
}

// ---- main pane ----

fn draw_main(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N))
        && !controller.is_busy()
    {
        state.renaming = None;
        state.focus_chatbox = true;
        state.viewing_turn = None;
        state.input.clear();
        state.pending_chips.clear();
        controller.new_chat();
    }
    // Ctrl+1 to Ctrl+5 bring the tab in that position forward. A slot with
    // no tab behind it does nothing, so the keys stay harmless with one tab
    // open.
    for (slot, key) in [
        egui::Key::Num1,
        egui::Key::Num2,
        egui::Key::Num3,
        egui::Key::Num4,
        egui::Key::Num5,
    ]
    .into_iter()
    .enumerate()
    {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, key)) {
            let id = controller.tabs().get(slot).map(|tab| tab.id.clone());
            if let Some(id) = id {
                controller.select_chat(&id);
            }
        }
    }
    // Checked before plain Ctrl+S: `consume_key` ignores an extra Shift, so
    // this has to claim Ctrl+Shift+S first or the plain shortcut would eat
    // it and stop the shell as well as the reply.
    if ui.input_mut(|i| {
        i.consume_key(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::S,
        )
    }) {
        controller.stop_streaming();
        state.focus_chatbox = true;
    } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
        controller.stop();
        state.focus_chatbox = true;
    }
    if !controller.has_chat() {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.weak("No chat open.");
            ui.weak("Pick one in the sidebar, or press + above to start a new one.");
        });
        return;
    }
    if controller.pending().is_none() && state.deny_reason_open {
        state.deny_reason_open = false;
        state.deny_reason.clear();
    }
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
        state.viewing_turn = None;
        state.focus_chatbox = true;
    }
    // Esc leaves the history view. It has to sit above the early return
    // below, because the key handling further down never runs while a turn
    // is open and the only way back was the Go back button.
    if state.viewing_turn.is_some()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        state.viewing_turn = None;
        state.focus_chatbox = true;
    }
    if let Some(index) = state.viewing_turn {
        let n = controller.turns().len();
        // A turn that is no longer an old one falls back to the live view:
        // the latest turn, or a chat that lost turns since the click.
        if index + 1 < n {
            // Cloned so the reset button can call back into the controller
            // while the turn is still drawn.
            let turn = controller.turns()[index].clone();
            draw_history_turn(ui, state, controller, &turn, index, n);
            return;
        }
        state.viewing_turn = None;
    }
    // Ctrl+W asks for the last reply again in plainer words. Only the one word
    // goes out; the system prompt says what it means.
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::W))
        && !controller.is_busy()
        && controller.pending().is_none()
    {
        controller.send("rephrase".to_string());
        state.focus_chatbox = true;
    }
    // Ctrl+Shift+Space approves a pending block and, when that block is a
    // shell, auto-sends its output. Checked before plain Ctrl+Space, whose
    // consume_key also matches an extra Shift.
    let ctrl_shift_space = ui.input_mut(|i| {
        let pressed = i.events.iter().any(|e| matches!(
            e,
            egui::Event::Key { key: egui::Key::Space, pressed: true, modifiers, .. }
                if modifiers.ctrl && modifiers.shift
        ));
        if pressed {
            i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::Space,
            );
        }
        pressed
    });
    if ctrl_shift_space {
        if controller.pending().is_some() && !state.deny_reason_open {
            let note = std::mem::take(&mut state.input);
            controller.approve_pending_with_auto_send(note);
            state.focus_chatbox = true;
        }
    } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Space)) {
        if controller.held_zap_report().is_some() {
            let note = std::mem::take(&mut state.zap_note);
            state.zap_note_armed = false;
            controller.send_held_zap_report(note);
            state.focus_chatbox = true;
        } else if state.deny_reason_open {
            append_to_deny_reason(state);
            let reason = std::mem::take(&mut state.deny_reason);
            state.deny_reason_open = false;
            controller.deny_pending_with_reason(&reason);
            state.focus_chatbox = true;
        } else if controller.pending().is_some() {
            let note = std::mem::take(&mut state.input);
            controller.approve_pending(note);
            state.focus_chatbox = true;
        } else if controller.shell_output().is_some() && !controller.shell_running() {
            controller.send_shell_output(std::mem::take(&mut state.input));
            state.focus_chatbox = true;
        } else if !controller.is_busy() {
            let can_send =
                !state.input.trim().is_empty() || !state.pending_chips.is_empty();
            if can_send {
                let text = std::mem::take(&mut state.input);
                let chips = std::mem::take(&mut state.pending_chips);
                if chips.is_empty() {
                    controller.send(text);
                } else {
                    controller.send_with_chips(text, chips);
                }
            } else {
                controller.send("continue".to_string());
            }
            state.focus_chatbox = true;
        }
    }
    if controller.held_zap_report().is_some() {
        // Esc on a held report sends it without a reason, the same as
        // Dismiss. The field is a single line, so it has no other use here.
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            state.zap_note.clear();
            state.zap_note_armed = false;
            controller.send_held_zap_report(String::new());
            state.focus_chatbox = true;
        }
    }
    if controller.pending().is_some() || controller.shell_output().is_some() {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            if state.deny_reason_open {
                state.deny_reason_open = false;
                state.deny_reason.clear();
            } else if controller.pending().is_some() {
                state.deny_reason_open = true;
                state.deny_reason_needs_focus = true;
                state.deny_reason.clear();
                append_to_deny_reason(state);
            } else if controller.shell_running() {
                controller.stop();
                state.focus_chatbox = true;
            } else {
                controller.dismiss_shell_output();
                state.focus_chatbox = true;
            }
        }
    }
    ui.horizontal(|ui| {
        if ui.button("Commands").clicked() {
            state.show_commands = !state.show_commands;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Copy reply").clicked() && !controller.reply().is_empty() {
                ui.ctx().copy_text(controller.reply().to_string());
            }
            let can_regenerate = !controller.is_busy() && !controller.turns().is_empty();
            if ui
                .add_enabled(can_regenerate, egui::Button::new("Regenerate"))
                .on_hover_text(
                    "Asks the model to redo its last reply. The message it answered stays.",
                )
                .clicked()
            {
                controller.regenerate_last_reply();
            }
            let n = controller.turns().len();
            // Checks for a new day at most once per frame, and only touches
            // the disk when the date has changed.
            app_core::usage::refresh();
            ui.weak(format!(
                "context: {n} turn{} · Gemini searches: {}/{} today",
                if n == 1 { "" } else { "s" },
                controller.gemini_requests_today(),
                app_core::usage::DAILY_LIMIT
            ));
        });
    });
    let auto_label = controller.turns().last().and_then(|t| t.auto_sent.clone());
    // Everything below the reply lives in a bottom panel, so the reply area
    // only gets the space that is left and can never be drawn under it.
    // A panel remembers the size it had last frame, and the content here is a
    // ScrollArea that shrinks to whatever it is given, so the two can settle at
    // almost nothing and stay there. A minimum is a floor the stored size can't
    // fall below. The floor is the chatbox's own height, so the box always has
    // room to draw in and no gap is left under it.
    let chatbox_height = chatbox_min_height(ui);
    egui::Panel::bottom("main_bottom")
        .resizable(false)
        .min_size(chatbox_height)
        .show(ui, |ui| {
            let busy = controller.is_busy();
            egui::ScrollArea::vertical()
                .id_salt("bottom_panel_scroll")
                .max_height(600.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
            if let Status::Failed(message) = &controller.status() {
                egui::ScrollArea::vertical()
                    .id_salt("status_scroll")
                    .max_height(80.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.colored_label(egui::Color32::RED, message);
                    });
            }
            if let Some(error) = &controller.storage_error {
                ui.colored_label(egui::Color32::LIGHT_RED, error);
            }
            if let Some((label, text)) = controller
                .held_zap_report()
                .map(|(label, text)| (label.to_string(), text.to_string()))
            {
                draw_held_zap_report(ui, state, controller, &label, &text);
            }
            if controller.shell_running() {
                let output = controller.shell_output().unwrap_or("").to_string();
                draw_shell_running(ui, &output);
            } else if let Some(output) = controller.shell_output().map(str::to_string) {
                draw_shell_output(
                    ui,
                    controller,
                    &output,
                    &mut state.input,
                    &mut state.focus_chatbox,
                );
            }

            if controller.zap_running() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.weak("zap running...");
                });
            }
            if controller.web_search_running() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.weak("searching the web...");
                });
            }
            // Text being held to ride along with a result. Visible the whole
            // time it is held, with an x that puts it back in the chatbox,
            // so it can't disappear into something the user didn't expect.
            let held_note = controller.approval_note().map(str::to_string);
            let held_chips: Vec<String> = controller.approval_chips().to_vec();
            if held_note.is_some() || !held_chips.is_empty() {
                let closed = draw_held_note(
                    ui,
                    held_note.as_deref().unwrap_or(""),
                    &held_chips,
                    "will be sent with the next result",
                    true,
                );
                if closed {
                    let (back, chips) = controller.take_approval_note();
                    return_to_chatbox(state, &back);
                    state.pending_chips.extend(chips);
                    state.focus_chatbox = true;
                }
            }
            if busy {
                if ui.button("Stop (Ctrl+S)").clicked() {
                    controller.stop();
                    state.focus_chatbox = true;
                }
            }
            });

            match chatbox(ui, state, busy) {
                ChatboxAction::None => {}
                ChatboxAction::Hold(text, chips) => {
                    if let Some(chat_id) = controller.active_chat_id().map(str::to_string) {
                        controller.hold_approval_note(&chat_id, text);
                        controller.hold_approval_chips(&chat_id, chips);
                    }
                }
                ChatboxAction::Send(text) => {
                    let chips = std::mem::take(&mut state.pending_chips);
                    if chips.is_empty() {
                        controller.send(text);
                    } else {
                        controller.send_with_chips(text, chips);
                    }
                }
            }
        });
        if !controller.is_busy() {
            if let Some(pending) = controller.pending().cloned() {
                let header = controller.pending_header().map(str::to_string);
                let footer = controller.pending_footer().map(str::to_string);
                draw_pending(
                    ui,
                    state,
                    controller,
                    &pending,
                    header.as_deref(),
                    footer.as_deref(),
                );
                return;
            }
        }

        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("main_reply_scroll")
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    if controller.turns().is_empty() {
                        ui.weak("New chat. Type a message below to start.");
                    }
                    let last_chips: Vec<String> = controller
                        .turns()
                        .last()
                        .map(|t| t.chips.clone())
                        .unwrap_or_default();
                    if !last_chips.is_empty() {
                        draw_sent_chips(ui, &last_chips, &mut state.chip_preview);
                        ui.add_space(4.0);
                    }
                    if !controller.last_user_message().is_empty() {
                        if let Some(label) = &auto_label {
                            ui.colored_label(
                                egui::Color32::from_rgb(220, 180, 120),
                                format!("auto-sent by the app: {label}"),
                            );
                        }
                        ui.weak(controller.last_user_message());
                        ui.add_space(8.0);
                    }
                    if !controller.thinking_full().is_empty() {
                        let dim = egui::Color32::from_gray(150);
                        if controller.thinking_done() {
                            let label = egui::RichText::new("Stopped Thinking")
                                .small()
                                .color(dim);
                            if ui
                                .selectable_label(false, label)
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("click to view")
                                .clicked()
                            {
                                state.thinking_popup =
                                    Some(controller.thinking_full().to_string());
                            }
                        } else {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                let label =
                                    egui::RichText::new("Thinking").strong().color(dim);
                                if ui
                                    .selectable_label(false, label)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text("click to view")
                                    .clicked()
                                {
                                    state.thinking_popup =
                                        Some(controller.thinking_full().to_string());
                                }
                            });
                            if !controller.thinking().is_empty() {
                                let label = egui::RichText::new(controller.thinking())
                                    .italics()
                                    .color(dim);
                                if ui
                                    .selectable_label(false, label)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text("click to view")
                                    .clicked()
                                {
                                    state.thinking_popup =
                                        Some(controller.thinking_full().to_string());
                                }
                            }
                        }
                        ui.add_space(8.0);
                    }
                    draw_reply_text(ui, controller.reply());
                });
        });
}


/// The height the chatbox takes at its default size: the rows it asks for, in
/// its own font, plus the frame drawn around it. The bottom panel is held to
/// at least this, so the box gets its room on the first frame as well.
fn chatbox_min_height(ui: &egui::Ui) -> f32 {
    let body = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|font| font.size)
        .unwrap_or(app_core::settings::FONT_SIZE_DEFAULT);
    let font = egui::FontId::proportional(body * CHATBOX_FONT_SCALE);
    let row =
        ui.fonts_mut(|f| f.row_height(&font)) + ui.spacing().extra_text_line_spacing;
    // Room for the box's inner margin and the frame around it.
    row * CHATBOX_ROWS as f32 + 24.0
}

/// Returns the message when the user pressed Enter in the box.
fn chatbox(ui: &mut egui::Ui, state: &mut HomePageState, busy: bool) -> ChatboxAction {
    let id = egui::Id::new("chatbox_input");
    if state.focus_chatbox {
        ui.ctx().memory_mut(|m| m.request_focus(id));
        state.focus_chatbox = false;
    }
    // A big paste becomes a chip instead of going into the text. Intercept
    // the event before the TextEdit sees it.
    if ui.ctx().memory(|m| m.has_focus(id)) {
        let pasted = ui.ctx().input_mut(|i| {
            let mut taken = None;
            i.events.retain(|ev| match ev {
                egui::Event::Paste(text) => {
                    taken = Some(text.clone());
                    false
                }
                _ => true,
            });
            taken
        });
        if let Some(text) = pasted {
            // Trailing blank lines are noise, in the composer and in a chip
            // alike, so the paste is cut at its last visible character. A
            // paste that lands in the text gets one line break back, which
            // puts the caret on a fresh line instead of a stack of empty ones.
            let text = text.trim_end().to_string();
            if !text.is_empty() {
                if text.chars().count() >= PASTE_CHIP_CHARS {
                    state.pending_chips.push(text);
                } else {
                    state.input.push_str(&text);
                    state.input.push('\n');
                    // The paste is appended to the end of the text, so put
                    // the caret there too. Without this the caret stays where
                    // it was and the next keystroke lands in front of what
                    // was pasted.
                    let end = state.input.chars().count();
                    if let Some(mut edit) = egui::TextEdit::load_state(ui.ctx(), id) {
                        edit.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                            egui::text::CCursor::new(end),
                        )));
                        edit.store(ui.ctx(), id);
                    }
                }
            }
        }
    }
    // Bare Enter sends. The check refuses anything with a modifier held, so
    // Shift+Enter reaches the TextEdit and its own return_key breaks the line.
    // consume_key can't be used here: it ignores an extra Shift, which is why
    // Shift+Enter was sending the message.
    let enter = ui.ctx().memory(|m| m.has_focus(id))
        && ui.input_mut(|i| {
            let mut found = false;
            i.events.retain(|ev| match ev {
                egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.shift
                    && !modifiers.ctrl
                    && !modifiers.command
                    && !modifiers.alt =>
                {
                    found = true;
                    false
                }
                _ => true,
            });
            found
        });
    // Ctrl+Shift+Enter reads as Shift+Enter: the Ctrl is dropped so the
    // TextEdit's return_key (Modifiers::NONE + Enter) sees a plain Shift+Enter
    // and inserts the line break. That check does look at Ctrl, so without
    // this the key was matched by nobody and did nothing at all.
    if ui.ctx().memory(|m| m.has_focus(id)) {
        ui.input_mut(|i| {
            for ev in &mut i.events {
                if let egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } = ev
                {
                    if modifiers.shift && (modifiers.ctrl || modifiers.command) {
                        modifiers.ctrl = false;
                        modifiers.command = false;
                    }
                }
            }
        });
    }

    let mut frame = egui::Frame::group(ui.style());
    frame.inner_margin = egui::Margin::same(6);
    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        if !state.pending_chips.is_empty() {
            let mut remove: Option<usize> = None;
            let mut preview: Option<usize> = None;
            ui.horizontal_wrapped(|ui| {
                for (i, chip) in state.pending_chips.iter().enumerate() {
                    let n = chip.chars().count();
                    let resp = ui
                        .selectable_label(false, format!("pasted {n} chars"))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("click to preview");
                    if resp.clicked() {
                        preview = Some(i);
                    }
                    if ui.small_button("x").clicked() {
                        remove = Some(i);
                    }
                }
            });
            if let Some(i) = remove {
                state.pending_chips.remove(i);
            }
            if let Some(i) = preview {
                state.chip_preview = Some(state.pending_chips[i].clone());
            }
            ui.add_space(4.0);
        }
        egui::ScrollArea::vertical()
            .id_salt("chatbox_scroll")
            .max_height(450.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                // The composer reads a little larger than the UI, so what is
                // being written stands out from the reply above it. Taken from
                // the current style, so it follows the font size setting.
                let body = ui
                    .style()
                    .text_styles
                    .get(&egui::TextStyle::Body)
                    .map(|font| font.size)
                    .unwrap_or(app_core::settings::FONT_SIZE_DEFAULT);
                ui.add(
                    egui::TextEdit::multiline(&mut state.input)
                        .id(id)
                        .desired_rows(CHATBOX_ROWS)
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::proportional(body * CHATBOX_FONT_SCALE))
                        .hint_text("Message DeepSeek")
                        .frame(egui::Frame::NONE),
                );
            });
    });

    let can_send = !state.input.trim().is_empty() || !state.pending_chips.is_empty();
    if enter && can_send {
        if busy {
            // Nothing is sent while the app is busy, so the text and any
            // chips are held rather than dropped: they go out with whatever
            // the app sends to the model next. Taking both empties the
            // composer.
            return ChatboxAction::Hold(
                std::mem::take(&mut state.input),
                std::mem::take(&mut state.pending_chips),
            );
        }
        return ChatboxAction::Send(std::mem::take(&mut state.input));
    }
    ChatboxAction::None
}

// ---- right column ----
fn draw_turn_list(ui: &mut egui::Ui, state: &mut HomePageState, controller: &Controller) {
    let turns = controller.turns();
    if turns.is_empty() {
        ui.weak("No turns yet.");
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("turn_list_scroll")
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
        for (index, turn) in turns.iter().enumerate() {
            let selected = state.viewing_turn == Some(index);
            let mut text = (index + 1).to_string();
            if turn.interrupted {
                text.push_str(" ×");
            }
            if turn.auto_sent.is_some() {
                text.push_str(" · auto-sent");
            }
            if turn.auto {
                text.push_str(" · read");
            }
            let label = if turn.auto || turn.auto_sent.is_some() {
                egui::RichText::new(text).weak()
            } else {
                egui::RichText::new(text)
            };
            let is_auto = turn.auto || turn.auto_sent.is_some();
            let mut frame = egui::Frame::group(ui.style());
            frame.stroke = egui::Stroke::NONE;
            let response = frame.show(ui, |ui| {
                ui.selectable_label(selected, label)
                    .on_hover_text(turn.user.clone())
                    .clicked()
            });
            if is_auto {
                let rect = response.response.rect;
                let stroke = egui::Stroke::new(1.0, egui::Color32::from_gray(110));
                let dash = 4.0;
                let gap = 3.0;
                let painter = ui.painter();
                painter.extend(egui::Shape::dashed_line(
                    &[rect.left_top(), rect.right_top()],
                    stroke,
                    dash,
                    gap,
                ));
                painter.extend(egui::Shape::dashed_line(
                    &[rect.right_top(), rect.right_bottom()],
                    stroke,
                    dash,
                    gap,
                ));
                painter.extend(egui::Shape::dashed_line(
                    &[rect.right_bottom(), rect.left_bottom()],
                    stroke,
                    dash,
                    gap,
                ));
                painter.extend(egui::Shape::dashed_line(
                    &[rect.left_bottom(), rect.left_top()],
                    stroke,
                    dash,
                    gap,
                ));
            }
            if response.inner {
                // The latest turn is already what the main pane shows, so
                // clicking it leaves the history view instead of opening a
                // read-only copy of the reply that is still being streamed.
                let is_latest = index + 1 == turns.len();
                state.viewing_turn = if is_latest { None } else { Some(index) };
                state.reset_confirm = false;
            }
        }
    });
}

// ---- reading an old turn ----
fn draw_history_turn(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
    turn: &Turn,
    index: usize,
    turn_count: usize,
) {
    ui.horizontal(|ui| {
        if ui.button("← Go back").clicked() {
            state.viewing_turn = None;
            state.reset_confirm = false;
        }
        // Re-anchoring: drop every turn after this one, so the next request
        // carries this prefix and nothing past it. Hidden on the last turn,
        // where it would do nothing.
        if index + 1 < turn_count {
            if state.reset_confirm {
                ui.label("Drop every turn after this one?");
                let busy = controller.is_busy();
                if ui.add_enabled(!busy, egui::Button::new("Yes")).clicked() {
                    controller.reset_chat_to_turn(index);
                    state.viewing_turn = None;
                    state.reset_confirm = false;
                    state.focus_chatbox = true;
                }
                if ui.add_enabled(!busy, egui::Button::new("No")).clicked() {
                    state.reset_confirm = false;
                }
            } else if ui
                .button("Reset convo to here")
                .on_hover_text(
                    "Drops every turn after this one. The model sees only what is left.",
                )
                .clicked()
            {
                state.reset_confirm = true;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Copy reply").clicked() && !turn.reply.is_empty() {
                ui.ctx().copy_text(turn.reply.clone());
            }
            ui.weak(format!(
                "context: {turn_count} turn{}",
                if turn_count == 1 { "" } else { "s" }
            ));
        });
    });
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt("history_turn_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
    if !turn.chips.is_empty() {
        draw_sent_chips(ui, &turn.chips, &mut state.chip_preview);
        ui.add_space(4.0);
    }
    // A message the app wrote was not typed by the user and is often long, so
    // it starts folded: one row naming what it was, which clicking opens or
    // folds again. A message the user typed always draws in full.
    match &turn.auto_sent {
        Some(label) => {
            let expanded = state.expanded_auto.contains(&index);
            let hint = if expanded { "click to hide" } else { "click to show" };
            let row = ui
                .selectable_label(
                    false,
                    egui::RichText::new(format!("App, auto-sent ({label}) — {hint}"))
                        .weak(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if row.clicked() {
                if expanded {
                    state.expanded_auto.remove(&index);
                } else {
                    state.expanded_auto.insert(index);
                }
            }
            if expanded {
                ui.add_space(4.0);
                ui.label(&turn.user);
            }
        }
        None => {
            ui.weak("You");
            ui.add_space(4.0);
            ui.label(&turn.user);
        }
    }
    ui.add_space(8.0);
    ui.weak(if turn.auto {
        "Assistant (auto-run read, no approval)"
    } else {
        "Assistant"
    });
    ui.add_space(4.0);
    draw_reply_text(ui, &turn.reply);
    });
}

// ---- pending action ----

/// One of the model's notes around the command: its own box, a lighter
/// background, an accent edge and room inside, so the eye lands on it
/// before the command instead of taking it for part of the same block.
fn draw_side_note(ui: &mut egui::Ui, text: &str) {
    let mut frame = egui::Frame::group(ui.style());
    frame.fill = egui::Color32::from_rgb(40, 46, 58);
    frame.stroke = egui::Stroke::new(1.5, egui::Color32::from_rgb(110, 150, 200));
    frame.inner_margin = egui::Margin::same(8);
    frame.show(ui, |ui| {
        ui.add(egui::Label::new(text.to_string()).wrap_mode(egui::TextWrapMode::Wrap));
    });
}

/// Splits a shell command at each `&&` so a chained command draws one step
/// per line. The `&&` stays at the end of the line it closes, which is how
/// a shell line continuation reads. A `&&` inside single or double quotes
/// is part of an argument, not a chain, so it is left alone.
fn shell_display_lines(body: &str) -> String {
    let chars: Vec<char> = body.chars().collect();
    let mut out = String::with_capacity(body.len() + 8);
    let mut quote: Option<char> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = quote {
            out.push(c);
            if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == '\'' || c == '"' {
            quote = Some(c);
            out.push(c);
            i += 1;
            continue;
        }
        if c == '&' && chars.get(i + 1) == Some(&'&') {
            out.push_str("&&");
            i += 2;
            // The space after `&&` would indent the next line by one and
            // read as a mistake once it starts the line.
            while i < chars.len() && chars[i] == ' ' {
                i += 1;
            }
            out.push('\n');
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn draw_pending(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
    pending: &Reply,
    header: Option<&str>,
    footer: Option<&str>,
) {
    let (title, body, accent, fill, is_shell) = match pending {
        Reply::Zap(b) => (
            "Zap",
            b.as_str(),
            egui::Color32::from_rgb(140, 200, 240),
            egui::Color32::from_rgb(28, 38, 50),
            false,
        ),
        Reply::Shell(b) => (
            "Shell",
            b.as_str(),
            egui::Color32::from_rgb(220, 180, 120),
            egui::Color32::from_rgb(46, 38, 26),
            true,
        ),
        Reply::ProposePreApprove(b) => {
            let cmd = b.trim();
            let is_dup = controller
                .pre_approved()
                .iter()
                .any(|c| c.as_str() == cmd);
            if is_dup {
                (
                    "Pre-approve",
                    b.as_str(),
                    egui::Color32::from_rgb(220, 180, 120),
                    egui::Color32::from_rgb(46, 38, 26),
                    false,
                )
            } else {
                (
                    "Pre-approve",
                    b.as_str(),
                    egui::Color32::from_rgb(140, 220, 140),
                    egui::Color32::from_rgb(26, 44, 30),
                    false,
                )
            }
        }
        Reply::WebSearch(prompt) => (
            "Web search",
            prompt.as_str(),
            egui::Color32::from_rgb(160, 200, 255),
            egui::Color32::from_rgb(24, 32, 46),
            false,
        ),
        _ => return,
    };
    let mut frame = egui::Frame::group(ui.style());
    frame.stroke = egui::Stroke::new(1.5, accent);
    frame.fill = fill;
    frame.show(ui, |ui| {
        ui.set_min_height(ui.available_height());
        ui.set_max_height(ui.available_height());
        ui.vertical_centered(|ui| {
            ui.horizontal(|ui| {
                if is_shell {
                    ui.add(
                        egui::Image::new(egui::ImageSource::Bytes {
                            uri: "bytes://shell.png".into(),
                            bytes: egui::load::Bytes::Static(include_bytes!(concat!(
                                env!("CARGO_MANIFEST_DIR"),
                                "/assets/shell.png"
                            ))),
                        })
                        .fit_to_exact_size(egui::vec2(24.0, 24.0))
                        .tint(accent),
                    );
                }
                ui.label(
                    egui::RichText::new(title)
                        .heading()
                        .strong()
                        .color(accent),
                );
            });
        });
        egui::Panel::bottom("pending_buttons_row")
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                if state.deny_reason_open {
                    ui.horizontal(|ui| {
                        let reason_id = egui::Id::new("deny_reason_input");
                        let enter = ui.ctx().memory(|m| m.has_focus(reason_id))
                            && ui.input_mut(|i| {
                                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                            });
                        ui.label("Reason (optional):");
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut state.deny_reason)
                                .id(reason_id)
                                .desired_width(f32::INFINITY)
                                .hint_text("Enter or Ctrl+Space to send, Esc to cancel"),
                        );
                        if state.deny_reason_needs_focus {
                            resp.request_focus();
                            state.deny_reason_needs_focus = false;
                        }
                        if enter {
                            let reason = std::mem::take(&mut state.deny_reason);
                            state.deny_reason_open = false;
                            controller.deny_pending_with_reason(&reason);
                            state.focus_chatbox = true;
                        }
                    });
                } else {
                    if !state.input.trim().is_empty() {
                        draw_held_note(
                            ui,
                            state.input.trim(),
                            &[],
                            "will be appended to whatever you approve",
                            false,
                        );
                        ui.add_space(4.0);
                    }
                    ui.horizontal(|ui| {
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.button("Deny").clicked() {
                                    state.deny_reason_open = true;
                                    state.deny_reason_needs_focus = true;
                                    state.deny_reason.clear();
                                    append_to_deny_reason(state);
                                }
                                if ui.button("Approve").clicked() {
                                    let note = std::mem::take(&mut state.input);
                                    controller.approve_pending(note);
                                    state.focus_chatbox = true;
                                }
                            },
                        );
                    });
                }
                ui.add_space(4.0);
            });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("pending_contents_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if let Some(h) = header {
                        if !h.trim().is_empty() {
                            draw_side_note(ui, h);
                            ui.add_space(8.0);
                        }
                    }
                    // The command gets its own darker box. Two boxes with
                    // different fills read as two things; one box with a
                    // rule through it does not.
                    let mut cmd_frame = egui::Frame::group(ui.style());
                    cmd_frame.fill = egui::Color32::from_rgb(20, 22, 27);
                    cmd_frame.stroke =
                        egui::Stroke::new(1.0, egui::Color32::from_gray(70));
                    cmd_frame.inner_margin = egui::Margin::same(8);
                    // A shell command split at its `&&` reads as steps, one
                    // per line. What runs is still `body` unchanged.
                    let shown = if is_shell {
                        shell_display_lines(body)
                    } else {
                        body.to_string()
                    };
                    cmd_frame.show(ui, |ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(shown).monospace())
                                .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    });
                    if let Some(f) = footer {
                        if !f.trim().is_empty() {
                            ui.add_space(8.0);
                            draw_side_note(ui, f);
                        }
                    }
                });
        });
    });
}

/// A zap result the user decided on: denied or cancelled. It waits here with a
/// field for a reason, because the model needs to hear why, and the app must
/// not answer on the user's behalf.
fn draw_held_zap_report(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
    label: &str,
    text: &str,
) {
    let mut frame = egui::Frame::group(ui.style());
    frame.fill = egui::Color32::from_rgb(40, 34, 34);
    frame.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(200, 140, 140));
    frame.show(ui, |ui| {
        ui.strong(label);
        egui::ScrollArea::vertical()
            .id_salt("held_zap_report_scroll")
            .max_height(120.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new(text).monospace())
                        .wrap_mode(egui::TextWrapMode::Wrap),
                );
            });
        ui.add_space(4.0);
        let note_id = egui::Id::new("held_zap_note_input");
        let enter = ui.ctx().memory(|m| m.has_focus(note_id))
            && ui
                .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        // The field takes the caret as the report appears, so the reason can
        // be typed without clicking. `zap_note_armed` keeps it from stealing
        // focus back on every frame.
        let mut send = false;
        let mut send_bare = false;
        ui.horizontal(|ui| {
            ui.label("Reason (optional):");
            let resp = ui.add(
                egui::TextEdit::singleline(&mut state.zap_note)
                    .id(note_id)
                    .desired_width(f32::INFINITY)
                    .hint_text("Enter or Ctrl+Space to send, Esc to send without"),
            );
            if !state.zap_note_armed {
                resp.request_focus();
                state.zap_note_armed = true;
            }
            if ui.button("Dismiss").clicked() {
                send_bare = true;
            }
            if ui.button("Send").clicked() {
                send = true;
            }
        });
        if enter {
            send = true;
        }
        if send || send_bare {
            let note = if send {
                std::mem::take(&mut state.zap_note)
            } else {
                String::new()
            };
            // Cleared either way, so a note can't ride along with a later,
            // unrelated send.
            state.zap_note.clear();
            state.zap_note_armed = false;
            controller.send_held_zap_report(note);
            state.focus_chatbox = true;
        }
    });
}

fn draw_shell_running(ui: &mut egui::Ui, output: &str) {
    let mut frame = egui::Frame::group(ui.style());
    frame.fill = egui::Color32::from_rgb(36, 36, 42);
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.strong("shell running");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak("Esc to interrupt");
            });
        });
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .id_salt("shell_output_scroll")
            .max_height(180.0)
            .auto_shrink([false, true])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if output.is_empty() {
                    ui.weak("(no output yet)");
                } else {
                    ui.add(
                        egui::Label::new(egui::RichText::new(output).monospace())
                            .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                }
            });
    });
}

fn draw_shell_output(
    ui: &mut egui::Ui,
    controller: &mut Controller,
    output: &str,
    input: &mut String,
    focus_chatbox: &mut bool,
) {
    let mut frame = egui::Frame::group(ui.style());
    frame.fill = egui::Color32::from_rgb(36, 36, 42);
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.strong("shell output");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Dismiss").clicked() {
                    controller.dismiss_shell_output();
                    *focus_chatbox = true;
                }
                if ui.button("Send to model").clicked() {
                    controller.send_shell_output(std::mem::take(input));
                    *focus_chatbox = true;
                }
            });
        });
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .id_salt("shell_output_scroll")
            .max_height(180.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new(output).monospace())
                        .wrap_mode(egui::TextWrapMode::Wrap),
                );
            });
    });
}

/// Draws reply text, giving fenced code blocks their own box: monospaced,
/// the language named above it, and no wrapping so alignment survives.
/// Long lines scroll sideways instead.
fn draw_reply_text(ui: &mut egui::Ui, text: &str) {
    let body = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|font| font.size)
        .unwrap_or(app_core::settings::FONT_SIZE_DEFAULT);
    let mono = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Monospace)
        .map(|font| font.size)
        .unwrap_or(app_core::settings::FONT_SIZE_DEFAULT);
    for segment in app_core::code_blocks::split(text) {
        match segment {
            app_core::code_blocks::Segment::Text(prose) => {
                draw_inline_prose(ui, &prose, body * REPLY_FONT_SCALE);
            }
            app_core::code_blocks::Segment::Code { lang, body: code } => {
                let mut frame = egui::Frame::group(ui.style());
                frame.fill = egui::Color32::from_rgb(26, 28, 34);
                frame.stroke =
                    egui::Stroke::new(1.0, egui::Color32::from_gray(80));
                let block = frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if !lang.is_empty() {
                            ui.weak(egui::RichText::new(&lang).small());
                        }
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.small_button("copy").clicked() {
                                    ui.ctx().copy_text(code.clone());
                                }
                            },
                        );
                    });
                    // Wrapped rather than scrolled sideways: a long line in a
                    // reply ran off the right edge and could only be read by
                    // dragging the block. Alignment of code is worth less than
                    // being able to read it.
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(code.clone())
                                .monospace()
                                .size(mono * REPLY_FONT_SCALE),
                        )
                        .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                });
                // The box can be taller than the window, and its copy button
                // sits at the top of it. Once that top scrolls out of view
                // the button goes with it, so a second one is drawn pinned to
                // whatever part of the box is still on screen.
                let box_rect = block.response.rect;
                let clip = ui.clip_rect();
                let visible = box_rect.intersect(clip);
                if box_rect.top() < clip.top() - 1.0 && visible.height() > 28.0 {
                    let size = egui::vec2(44.0, 20.0);
                    let pos = egui::pos2(visible.right() - size.x - 6.0, visible.top() + 6.0);
                    let rect = egui::Rect::from_min_size(pos, size);
                    // A child ui instead of ui.put: put moves the reply's cursor
                    // to the pinned button, so everything drawn after the code
                    // block lands on top of it and the content height changes
                    // every frame, which the reply area answers by re-sticking
                    // to a new bottom. A child ui draws and senses without
                    // taking space in the parent.
                    let mut pinned = ui.new_child(
                        egui::UiBuilder::new().max_rect(rect).layout(
                            egui::Layout::centered_and_justified(
                                egui::Direction::TopDown,
                            ),
                        ),
                    );
                    let button =
                        egui::Button::new(egui::RichText::new("copy").small()).small();
                    if pinned.add(button).clicked() {
                        ui.ctx().copy_text(code.clone());
                    }
                }
            }
        }
    }
}

/// Draws reply prose with each pair of backticks and what is between them
/// read as an inline code span: monospace, on a tinted background, ticks
/// removed. A single unmatched tick is drawn as ordinary prose.
fn draw_inline_prose(ui: &mut egui::Ui, prose: &str, size: f32) {
    if !prose.contains('`') {
        ui.add(
            egui::Label::new(egui::RichText::new(prose).size(size))
                .wrap_mode(egui::TextWrapMode::Wrap),
        );
        return;
    }
    let body_font = egui::FontId::proportional(size);
    let mono_font = egui::FontId::monospace(size * 0.95);
    let color = ui.visuals().text_color();
    let bg = egui::Color32::from_rgb(44, 48, 56);
    let mut job = egui::text::LayoutJob::default();
    let mut rest = prose;
    while let Some(start) = rest.find('`') {
        let Some(end_rel) = rest[start + 1..].find('`') else {
            break;
        };
        if start > 0 {
            job.append(
                &rest[..start],
                0.0,
                egui::TextFormat {
                    font_id: body_font.clone(),
                    color,
                    ..Default::default()
                },
            );
        }
        let code = &rest[start + 1..start + 1 + end_rel];
        job.append(
            code,
            0.0,
            egui::TextFormat {
                font_id: mono_font.clone(),
                color,
                background: bg,
                expand_bg: 2.0,
                ..Default::default()
            },
        );
        rest = &rest[start + 1 + end_rel + 1..];
    }
    if !rest.is_empty() {
        job.append(
            rest,
            0.0,
            egui::TextFormat {
                font_id: body_font,
                color,
                ..Default::default()
            },
        );
    }
    job.wrap.max_width = ui.available_width();
    ui.add(egui::Label::new(job));
}
