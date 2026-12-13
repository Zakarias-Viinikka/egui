//! Reading an old turn: one turn shown read-only, with Go back, Copy reply
//! and the option to drop every turn after it.

use app_core::chat::Turn;
use app_core::controller::Controller;
use eframe::egui;

use super::reply_text::{draw_reply_text, draw_sent_chips};
use super::state::HomePageState;

pub(super) fn draw_history_turn(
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
            // A message the app wrote was not typed by the user and is often
            // long, so it starts folded: one row naming what it was, which
            // clicking opens or folds again. A message the user typed always
            // draws in full.
            match &turn.auto_sent {
                Some(label) => {
                    let expanded = state.expanded_auto.contains(&index);
                    let hint = if expanded { "click to hide" } else { "click to show" };
                    let row = ui
                        .selectable_label(
                            false,
                            egui::RichText::new(format!(
                                "App, auto-sent ({label}) — {hint}"
                            ))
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
