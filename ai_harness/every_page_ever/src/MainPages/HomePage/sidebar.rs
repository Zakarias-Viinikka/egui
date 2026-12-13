//! The left sidebar: the New chat button and one row per saved chat, with
//! rename and delete.

use app_core::controller::Controller;
use eframe::egui;

use super::shorten::shorten;
use super::state::{HomePageState, RenameState};
use crate::ReusableComponents::theme;

enum RowAction {
    Rename,
    Delete,
}

pub(super) fn draw_chat_list(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
) {
    // The button spans the strip, so it reads as the list's first row rather
    // than a widget floating above it.
    let width = ui.available_width();
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            let text = egui::RichText::new("New chat +")
                .size(theme::small_size(ui))
                .color(theme::FG);
            if ui
                .add_sized(
                    egui::vec2(width - 24.0, 0.0),
                    egui::Button::new(text).frame(true),
                )
                .clicked()
            {
                state.renaming = None;
                state.focus_chatbox = true;
                state.viewing_turn = None;
                state.input.clear();
                state.pending_chips.clear();
                controller.new_chat();
            }
        });
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("sidebar_chats_scroll")
        .max_height(600.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let entries = controller.sidebar();
            if entries.is_empty() {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        let size = theme::small_size(ui);
                        ui.label(
                            egui::RichText::new(
                                "No saved chats yet. A chat is saved when you send its first message.",
                            )
                            .size(size)
                            .color(theme::FAINT),
                        );
                    });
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
                let size = theme::small_size(ui);
                let text_color = if entry.is_current {
                    theme::FG
                } else {
                    theme::DIM
                };
                // The name wraps inside the row: 12 px of padding each side
                // and room at the right for the "…" button. The row grows
                // to the wrapped text and never gets shorter than before.
                let menu_width = size + 20.0;
                let wrap_width = (ui.available_width() - 24.0 - menu_width).max(20.0);
                // The family comes from the style, so a chat name draws in
                // the same monospace as everything else. Asking for the
                // proportional face by name would put a second typeface in
                // the middle of a column of names.
                let family = ui
                    .style()
                    .text_styles
                    .get(&egui::TextStyle::Body)
                    .map(|font| font.family.clone())
                    .unwrap_or(egui::FontFamily::Monospace);
                let galley = ui.painter().layout(
                    entry.name.clone(),
                    egui::FontId::new(size, family),
                    text_color,
                    wrap_width,
                );
                let row_height = (galley.size().y + 16.0).max(size * 2.0 + 8.0);
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), row_height),
                    egui::Sense::click(),
                );
                // The selected row is the one thing in this column that has
                // to be found at a glance, so it takes the brighter fill and
                // a bar down its left edge; the mock's own difference between
                // SEL and PANEL was too small to read.
                let fill = if entry.is_current {
                    theme::LINE2
                } else if response.hovered() {
                    theme::HOVER
                } else {
                    egui::Color32::TRANSPARENT
                };
                if fill != egui::Color32::TRANSPARENT {
                    ui.painter().rect_filled(rect, egui::CornerRadius::ZERO, fill);
                }
                // A hairline under every row, and the selected row marked by
                // a line down its left edge rather than a background alone.
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom(),
                    egui::Stroke::new(1.0, theme::LINE),
                );
                if entry.is_current {
                    ui.painter().vline(
                        rect.left(),
                        rect.y_range(),
                        egui::Stroke::new(3.0, theme::FG),
                    );
                }
                if response.clicked() {
                    select = true;
                }
                if response.double_clicked() {
                    action = Some(RowAction::Rename);
                }
                response.clone().on_hover_text(entry.name.clone());
                response.context_menu(|ui| {
                    if let Some(a) = row_menu(ui, can_delete) {
                        action = Some(a);
                    }
                });

                let text_rect = rect.shrink2(egui::vec2(12.0, 0.0));
                let mut row_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(text_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let text_pos = egui::pos2(
                    text_rect.left(),
                    rect.center().y - galley.size().y / 2.0,
                );
                ui.painter().galley(text_pos, galley, text_color);
                row_ui.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.menu_button(
                            egui::RichText::new("…")
                                .size(size)
                                .color(theme::FAINT),
                            |ui| {
                                if let Some(a) = row_menu(ui, can_delete) {
                                    action = Some(a);
                                }
                            },
                        );
                    },
                );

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
    if menu_button(ui, "rename", true).clicked() {
        action = Some(RowAction::Rename);
        ui.close();
    }
    if menu_button(ui, "delete", can_delete).clicked() {
        action = Some(RowAction::Delete);
        ui.close();
    }
    action
}

/// A row in the context menu: small text in a hairline box, the same button
/// the rest of the page uses, greyed out rather than removed when it can't be
/// pressed.
fn menu_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let size = theme::small_size(ui);
    let color = if enabled { theme::FG } else { theme::FAINT };
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(label).size(size).color(color))
            .stroke(egui::Stroke::new(1.0, theme::LINE2)),
    )
}

/// Enter or clicking away saves the new name, Esc cancels.
fn draw_rename_row(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
) {
    // The row is lifted out of the state for the frame it draws: the text
    // field holds the buffer mutably, and deciding the row's fate afterwards
    // needs the state again. It goes back unless the row ends here.
    let Some(mut rename) = state.renaming.take() else {
        return;
    };
    let mut cancel = false;
    let mut commit = false;
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut rename.buffer)
                    .desired_width(f32::INFINITY),
            );
            if rename.needs_focus {
                response.request_focus();
                rename.needs_focus = false;
            }

            cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
            commit = !cancel && response.lost_focus();
        });
    if cancel {
        return;
    }
    if commit {
        controller.rename_chat(&rename.id, &rename.buffer);
        return;
    }
    state.renaming = Some(rename);
}