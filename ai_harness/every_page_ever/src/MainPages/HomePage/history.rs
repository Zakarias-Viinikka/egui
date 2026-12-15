//! Reading an old turn: one turn shown read-only, with Go back, Copy reply
//! and the option to drop every turn after it.

use app_core::chat::Turn;
use app_core::controller::Controller;
use eframe::egui;

use super::reply_area::{draw_quote, STAGE_X, STAGE_Y};
use super::reply_text::{draw_assistant_head, draw_reply_text, draw_sent_chips};
use super::state::HomePageState;
use crate::ReusableComponents::theme;

pub(super) fn draw_history_turn(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
    turn: &Turn,
    index: usize,
    turn_count: usize,
) {
    draw_top_strip(ui, state, controller, turn, index, turn_count);
    egui::ScrollArea::vertical()
        .id_salt("history_turn_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin {
                    left: STAGE_X,
                    right: STAGE_X,
                    top: STAGE_Y,
                    bottom: STAGE_Y,
                })
                .show(ui, |ui| {
                    draw_old_turn(ui, state, turn, index);
                });
        });
}

/// The strip along the top: the way back, the reset offer, and the context
/// label at the far right, with a hairline under it as in the mock.
fn draw_top_strip(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
    turn: &Turn,
    index: usize,
    turn_count: usize,
) {
    let strip = egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                if theme::link(ui, "← go back").clicked() {
                    state.viewing_turn = None;
                    state.reset_confirm = false;
                }
                // Re-anchoring: drop every turn after this one, so the next
                // request carries this prefix and nothing past it. Hidden on
                // the last turn, where it would do nothing.
                if index + 1 < turn_count {
                    ui.label(
                        egui::RichText::new("|")
                            .size(theme::small_size(ui))
                            .color(theme::FAINT),
                    );
                    if state.reset_confirm {
                        let size = theme::small_size(ui);
                        ui.label(
                            egui::RichText::new("drop every turn after this one?")
                                .size(size)
                                .color(theme::DIM),
                        );
                        let busy = controller.is_busy();
                        let confirmed = ui
                            .add_enabled_ui(!busy, |ui| text_button(ui, "yes", theme::FG))
                            .inner
                            .clicked();
                        if confirmed {
                            controller.reset_chat_to_turn(index);
                            state.viewing_turn = None;
                            state.reset_confirm = false;
                            state.focus_chatbox = true;
                        }
                        let cancelled = ui
                            .add_enabled_ui(!busy, |ui| text_button(ui, "no", theme::DIM))
                            .inner
                            .clicked();
                        if cancelled {
                            state.reset_confirm = false;
                        }
                    } else if theme::link(ui, "reset convo to here")
                        .on_hover_text(
                            "Drops every turn after this one. The model sees only what is left.",
                        )
                        .clicked()
                    {
                        state.reset_confirm = true;
                    }
                    // The same reset, then this turn's reply is asked for
                    // again straight away instead of leaving the user to
                    // click Regenerate afterwards.
                    ui.label(
                        egui::RichText::new("|")
                            .size(theme::small_size(ui))
                            .color(theme::FAINT),
                    );
                    let busy = controller.is_busy();
                    let regenerated = ui
                        .add_enabled_ui(!busy, |ui| {
                            theme::link(ui, "regenerate").on_hover_text(
                                "Drops every turn after this one, then asks for this turn's reply again.",
                            )
                        })
                        .inner
                        .clicked();
                    if regenerated {
                        controller.reset_chat_to_turn(index);
                        controller.regenerate_last_reply();
                        state.viewing_turn = None;
                        state.reset_confirm = false;
                        state.focus_chatbox = true;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let size = theme::small_size(ui);
                    ui.label(
                        egui::RichText::new(format!(
                            "context: {turn_count} turn{}",
                            if turn_count == 1 { "" } else { "s" }
                        ))
                        .size(size)
                        .color(theme::FAINT),
                    );
                    let copy_id = egui::Id::new("copy_reply_history");
                    let copied = theme::copied(ui, copy_id);
                    let label = if copied { "copied" } else { "copy reply" };
                    let color = if copied { theme::OK } else { theme::DIM };
                    if theme::link_color(ui, label, color).clicked()
                        && !turn.reply.is_empty()
                    {
                        ui.ctx().copy_text(turn.reply.clone());
                        theme::mark_copied(ui.ctx(), copy_id);
                    }
                });
            });
        });
    ui.painter().hline(
        strip.response.rect.x_range(),
        strip.response.rect.bottom(),
        egui::Stroke::new(1.0, theme::LINE),
    );
}

/// The turn itself: the chips it carried, one label naming the reply, the
/// user's message as a quote, then the reply.
fn draw_old_turn(ui: &mut egui::Ui, state: &mut HomePageState, turn: &Turn, index: usize) {
    if !turn.chips.is_empty() {
        draw_sent_chips(ui, &turn.chips, &mut state.chip_preview);
        ui.add_space(4.0);
    }
    // One label at the top, naming what the reply is, as the mock draws it,
    // instead of a label above the message and another above the reply.
    if turn.auto {
        draw_assistant_head(ui, state, "assistant (auto-run read, no approval)", &turn.reply);
    } else {
        draw_assistant_head(ui, state, "assistant", &turn.reply);
    }
    ui.add_space(8.0);
    // A message the app wrote was not typed by the user and is often long, so
    // it starts folded: one row naming what it was, which clicking opens or
    // folds again. A message the user typed always draws in full.
    match &turn.auto_sent {
        Some(label) => {
            let expanded = state.expanded_auto.contains(&index);
            let hint = if expanded { "click to hide" } else { "click to show" };
            let size = theme::small_size(ui);
            let text = egui::RichText::new(format!("app, auto-sent ({label}) — {hint}"))
                .size(size)
                .color(theme::AMBER);
            if ui
                .add(egui::Button::new(text).frame(false))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                if expanded {
                    state.expanded_auto.remove(&index);
                } else {
                    state.expanded_auto.insert(index);
                }
            }
            if expanded {
                ui.add_space(4.0);
                draw_quote(ui, &turn.user, true);
            }
        }
        None => draw_quote(ui, &turn.user, false),
    }
    ui.add_space(16.0);
    draw_reply_text(ui, &turn.reply);
}

/// A small bordered button, the only kind the mock draws.
fn text_button(ui: &mut egui::Ui, label: &str, color: egui::Color32) -> egui::Response {
    let size = theme::small_size(ui);
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(size).color(color))
            .stroke(egui::Stroke::new(1.0, theme::LINE2)),
    )
}