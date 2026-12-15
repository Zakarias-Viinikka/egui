//! The left sidebar: the New chat button and one row per saved chat, with
//! rename and delete.

use app_core::controller::{Controller, SidebarEntry};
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
            // Where each row landed this frame, by index into `entries`, so
            // the drop line can be placed against the real rows.
            let mut row_rects: Vec<(usize, egui::Rect)> = Vec::new();
            for (index, entry) in entries.iter().enumerate() {
                let renaming_this =
                    state.renaming.as_ref().is_some_and(|r| r.id == entry.id);
                if renaming_this {
                    draw_rename_row(ui, state, controller);
                    continue;
                }

                let busy = controller.chat_busy(&entry.id);
                let can_delete = !busy;
                let mut select = false;
                let mut action: Option<RowAction> = None;
                let size = theme::small_size(ui);
                let text_color = if entry.depth > 0 && entry.pending {
                    theme::RED
                } else if entry.depth > 0 && busy {
                    theme::AMBER
                } else if entry.is_current {
                    theme::FG
                } else if entry.depth > 0 {
                    theme::SUBAGENT
                } else {
                    theme::DIM
                };
                // The name wraps inside the row: padding each side and room
                // at the right for the "…" button; a subagent row is pushed
                // in by its depth. The row grows to the wrapped text and
                // never gets shorter than before.
                let indent = 12.0 + entry.depth as f32 * 14.0;
                let menu_width = size + 20.0;
                let wrap_width = (ui.available_width() - indent - 12.0 - menu_width).max(20.0);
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
                // The row senses drags as well as clicks: a press that
                // moves starts a reorder, a press that stays a click
                // selects, renames or opens the menu as before.
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), row_height),
                    egui::Sense::click_and_drag(),
                );
                row_rects.push((index, rect));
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
                if response.drag_started() {
                    state.dragging_chat = Some(entry.id.clone());
                }
                if state.dragging_chat.is_none() {
                    response.clone().on_hover_text(entry.name.clone());
                }
                response.context_menu(|ui| {
                    if let Some(a) = row_menu(ui, can_delete) {
                        action = Some(a);
                    }
                });

                let text_rect = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + indent, rect.top()),
                    egui::pos2(rect.right() - 12.0, rect.bottom()),
                );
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

            if let Some(dragged) = state.dragging_chat.clone() {
                handle_drag(ui, state, controller, &entries, &row_rects, &dragged);
            }
        });
}

/// Draws the line where a dragged row would land and, on release, hands the
/// new order of its sibling group to the controller. Only rows that share a
/// parent move: a subagent is reordered among its parent's subagents and
/// never leaves that parent.
fn handle_drag(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
    entries: &[SidebarEntry],
    row_rects: &[(usize, egui::Rect)],
    dragged_id: &str,
) {
    let Some(dragged) = entries.iter().find(|e| e.id == dragged_id) else {
        // The row went away mid-drag (deleted, or the list reloaded without
        // it), so there is nothing left to place.
        state.dragging_chat = None;
        return;
    };
    let rect_of = |id: &str| -> Option<egui::Rect> {
        row_rects.iter().find_map(|(index, rect)| {
            entries
                .get(*index)
                .filter(|entry| entry.id == id)
                .map(|_| *rect)
        })
    };
    // Siblings are the rows under the same parent; they are also the only
    // rows this drag can put the dragged one between.
    let siblings: Vec<&SidebarEntry> = entries
        .iter()
        .filter(|e| e.parent == dragged.parent && e.id != dragged_id)
        .collect();
    let Some(pointer) = ui.input(|i| i.pointer.interact_pos()) else {
        // No pointer position (the window lost it): drop the drag rather
        // than leave the line stuck on screen.
        state.dragging_chat = None;
        return;
    };
    // The slot is the number of sibling rows the pointer has passed: the
    // row goes in before the first sibling whose middle is below it, or at
    // the end when the pointer is under all of them.
    let slot = siblings
        .iter()
        .position(|other| rect_of(&other.id).is_some_and(|rect| pointer.y < rect.center().y))
        .unwrap_or(siblings.len());

    let mut new_order: Vec<String> = siblings.iter().map(|e| e.id.clone()).collect();
    new_order.insert(slot, dragged_id.to_string());

    // The line sits on the top edge of the row it goes before, or under the
    // last sibling when it goes to the end, indented like the row's text.
    let y = match siblings.get(slot) {
        Some(next) => rect_of(&next.id).map(|rect| rect.top()),
        None => siblings
            .last()
            .and_then(|last| rect_of(&last.id))
            .map(|rect| rect.bottom()),
    };
    let base = rect_of(dragged_id)
        .or_else(|| siblings.first().and_then(|first| rect_of(&first.id)));
    if let (Some(y), Some(base)) = (y, base) {
        let indent = 12.0 + dragged.depth as f32 * 14.0;
        let line = egui::Rect::from_min_max(
            egui::pos2(base.left() + indent, y - 1.0),
            egui::pos2(base.right() - 12.0, y + 1.0),
        );
        ui.painter()
            .rect_filled(line, egui::CornerRadius::ZERO, theme::FG);
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);

    // The drag ends when the button comes up anywhere, not only over the
    // list, and the order the line showed is the one kept.
    let (released, down) = ui.input(|i| (i.pointer.any_released(), i.pointer.primary_down()));
    if !released && down {
        return;
    }
    state.dragging_chat = None;
    let old_order: Vec<String> = entries
        .iter()
        .filter(|e| e.parent == dragged.parent)
        .map(|e| e.id.clone())
        .collect();
    if new_order != old_order {
        controller.reorder_chats(&new_order);
    }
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