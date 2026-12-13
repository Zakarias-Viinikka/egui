//! The left sidebar: the New chat button and one row per saved chat, with
//! rename and delete.

use app_core::controller::Controller;
use eframe::egui;

use super::shorten::shorten;
use super::state::{HomePageState, RenameState};

enum RowAction {
    Rename,
    Delete,
}

pub(super) fn draw_chat_list(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
) {
    let new_chat =
        egui::Button::new("New chat +").min_size(egui::vec2(ui.available_width(), 0.0));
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
                ui.weak(
                    "No saved chats yet. A chat is saved when you send its first message.",
                );
            }
            for entry in entries {
                let renaming_this =
                    state.renaming.as_ref().is_some_and(|r| r.id == entry.id);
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
                            egui::Button::selectable(
                                entry.is_current,
                                shorten(&entry.name),
                            ),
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
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.menu_button("…", |ui| {
                                if let Some(a) = row_menu(ui, can_delete) {
                                    action = Some(a);
                                }
                            });
                        },
                    );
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
fn draw_rename_row(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
) {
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
