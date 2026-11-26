use crate::Modals::settings::SettingsModal;
use app_core::chat::Turn;
use app_core::controller::{Controller, Status};
use app_core::reply::Reply;
use eframe::egui;

const SIDEBAR_WIDTH: f32 = 220.0;
const RIGHT_COLUMN_WIDTH: f32 = 180.0;
/// Longest chat name drawn in the sidebar before it is cut with an ellipsis.
const NAME_CHARS: usize = 22;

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
    pending_delete: Option<String>,
    focus_chatbox: bool,
    viewing_turn: Option<usize>,
}

enum RowAction {
    Rename,
    Delete,
}

/// Draws the whole home page: sidebar, right column, main pane.
/// Side panels must be shown before the CentralPanel.
pub fn draw(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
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
        draw_main(ui, state, controller);
    });

    state.settings.draw(ui.ctx(), controller);
}

// ---- sidebar ----

fn draw_chat_list(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    let busy = controller.is_busy();

    let new_chat = egui::Button::new("New chat +").min_size(egui::vec2(ui.available_width(), 0.0));
    if ui.add_enabled(!busy, new_chat).clicked() {
        state.renaming = None;
        state.pending_delete = None;
        state.focus_chatbox = true;
        state.viewing_turn = None;
        state.input.clear();
        controller.new_chat();
    }
    ui.separator();

    egui::ScrollArea::vertical().show(ui, |ui| {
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

            if state.pending_delete.as_deref() == Some(entry.id.as_str()) {
                ui.horizontal(|ui| {
                    ui.label("Delete?");
                    if ui.button("Yes").clicked() {
                        state.pending_delete = None;
                        if entry.is_current {
                            state.viewing_turn = None;
                        }
                        controller.delete_chat(&entry.id);
                    }
                    if ui.button("No").clicked() {
                        state.pending_delete = None;
                    }
                });
                continue;
            }

            let can_delete = !(busy && entry.is_current);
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

            if select && !busy && !entry.is_current {
                state.renaming = None;
                state.pending_delete = None;
                state.viewing_turn = None;
                controller.select_chat(&entry.id);
            }
            match action {
                Some(RowAction::Rename) => {
                    state.pending_delete = None;
                    state.renaming = Some(RenameState {
                        id: entry.id.clone(),
                        buffer: entry.name.clone(),
                        needs_focus: true,
                    });
                }
                Some(RowAction::Delete) => {
                    state.renaming = None;
                    state.pending_delete = Some(entry.id.clone());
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
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
        controller.stop();
    }
    if !controller.has_chat() {
        return;
    }
    if let Some(index) = state.viewing_turn {
        let turns = controller.turns();
        let n = turns.len();
        if index < n {
            draw_history_turn(ui, state, &turns[index], n);
            return;
        }
        state.viewing_turn = None;
    }
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Space)) {
        if controller.pending().is_some() {
            controller.approve_pending();
        } else if controller.shell_output.is_some() {
            controller.send_shell_output();
        } else if !controller.is_busy() {
            state.input = "continue".to_string();
            let text = std::mem::take(&mut state.input);
            controller.send(text);
        }
    }
    if controller.pending().is_some() || controller.shell_output.is_some() {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            if controller.pending().is_some() {
                controller.deny_pending();
            } else {
                controller.dismiss_shell_output();
            }
        }
    }
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let n = controller.turns().len();
            ui.weak(format!(
                "context: {n} turn{}",
                if n == 1 { "" } else { "s" }
            ));
        });
    });
    // Bottom-up: the first thing added (the chatbox) sits at the bottom.
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        let busy = controller.is_busy();
        if let Some(text) = chatbox(ui, state, busy) {
            controller.send(text);
        }
        if busy {
            if ui.button("Stop (Ctrl+S)").clicked() {
                controller.stop();
            }
        }
        if controller.zap_running {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak("zap running...");
            });
        }

        if !busy {
            if let Some(pending) = controller.pending().cloned() {
                draw_pending(ui, controller, &pending);
            }
        }
        if controller.shell_running {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak("shell running...");
            });
        }
        if let Some(output) = controller.shell_output.clone() {
            draw_shell_output(ui, controller, &output);
        }
        if let Status::Failed(message) = &controller.status {
            ui.colored_label(egui::Color32::RED, message);
        }
        if let Some(error) = &controller.storage_error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        ui.separator();

        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    if controller.last_user_message.is_empty() && controller.reply.is_empty() {
                        ui.weak("New chat. Type a message below to start.");
                    }
                    if !controller.last_user_message.is_empty() {
                        ui.weak(&controller.last_user_message);
                        ui.add_space(8.0);
                    }
                    ui.label(&controller.reply);
                });
        });
    });
}

/// Returns the message when the user pressed Enter in the box.
fn chatbox(ui: &mut egui::Ui, state: &mut HomePageState, busy: bool) -> Option<String> {
    let id = egui::Id::new("chatbox_input");
    if state.focus_chatbox {
        ui.ctx().memory_mut(|m| m.request_focus(id));
        state.focus_chatbox = false;
    }
    // Consume Enter before the TextEdit sees it, so it doesn't insert a newline.
    let enter = ui.ctx().memory(|m| m.has_focus(id))
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));

    ui.add(
        egui::TextEdit::multiline(&mut state.input)
            .id(id)
            .desired_rows(3)
            .desired_width(f32::INFINITY)
            .hint_text("Message DeepSeek"),
    );

    if enter && !busy && !state.input.trim().is_empty() {
        return Some(std::mem::take(&mut state.input));
    }
    None
}

// ---- right column ----
fn draw_turn_list(ui: &mut egui::Ui, state: &mut HomePageState, controller: &Controller) {
    let turns = controller.turns();
    if turns.is_empty() {
        ui.weak("No turns yet.");
        return;
    }
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (index, turn) in turns.iter().enumerate() {
            let selected = state.viewing_turn == Some(index);
            if ui
                .selectable_label(selected, (index + 1).to_string())
                .on_hover_text(turn.user.clone())
                .clicked()
            {
                state.viewing_turn = Some(index);
            }
        }
    });
}

// ---- reading an old turn ----
fn draw_history_turn(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    turn: &Turn,
    turn_count: usize,
) {
    ui.horizontal(|ui| {
        if ui.button("← Go back").clicked() {
            state.viewing_turn = None;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.weak(format!(
                "context: {turn_count} turn{}",
                if turn_count == 1 { "" } else { "s" }
            ));
        });
    });
    ui.separator();
    ui.weak("You");
    ui.add_space(4.0);
    ui.label(&turn.user);
    ui.add_space(8.0);
    ui.weak("Assistant");
    ui.add_space(4.0);
    ui.label(&turn.reply);
}

// ---- pending action ----
const PENDING_BODY_MAX_LINES: usize = 12;

fn draw_pending(ui: &mut egui::Ui, controller: &mut Controller, pending: &Reply) {
    let (title, body, accent) = match pending {
        Reply::Zap(b) => ("zap", b.as_str(), egui::Color32::from_rgb(140, 200, 240)),
        Reply::Shell(b) => ("shell", b.as_str(), egui::Color32::from_rgb(220, 180, 120)),
        _ => return,
    };
    let mut frame = egui::Frame::group(ui.style());
    frame.stroke = egui::Stroke::new(1.5, accent);
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(title).strong().color(accent));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Deny").clicked() {
                    controller.deny_pending();
                }
                if ui.button("Approve").clicked() {
                    controller.approve_pending();
                }
            });
        });
        ui.add_space(2.0);
        let label = egui::Label::new(egui::RichText::new(body).monospace())
            .wrap_mode(egui::TextWrapMode::Wrap);
        if body.lines().count() <= PENDING_BODY_MAX_LINES {
            ui.add(label);
        } else {
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(label);
                });
        }
    });
}

fn draw_shell_output(ui: &mut egui::Ui, controller: &mut Controller, output: &str) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.strong("shell output");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Dismiss").clicked() {
                    controller.dismiss_shell_output();
                }
                if ui.button("Send to model").clicked() {
                    controller.send_shell_output();
                }
            });
        });
        ui.add_space(4.0);
        ui.monospace(output);
    });
}
