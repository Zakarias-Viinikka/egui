//! The top row of the main pane and the live reply under it.

use app_core::controller::Controller;
use eframe::egui;

use super::reply_text::{draw_reply_text, draw_sent_chips};
use super::state::HomePageState;

/// Commands, Copy reply, Regenerate and the context label.
pub(super) fn draw_top_row(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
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
            ui.weak(format!(
                "context: {n} turn{}",
                if n == 1 { "" } else { "s" }
            ));
        });
    });
}

/// The live turn: the user message (or the label saying the app wrote it),
/// the thinking display, then the reply.
pub(super) fn draw_reply(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    let auto_label = controller.turns().last().and_then(|t| t.auto_sent.clone());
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
                draw_thinking(ui, state, controller);
                draw_reply_text(ui, controller.reply());
            });
    });
}

/// The reasoning trace: a spinner and the current snippet while it comes in,
/// a "Stopped Thinking" label once it is over. Both open the snapshot window.
fn draw_thinking(ui: &mut egui::Ui, state: &mut HomePageState, controller: &Controller) {
    if controller.thinking_full().is_empty() {
        return;
    }
    let dim = egui::Color32::from_gray(150);
    if controller.thinking_done() {
        let label = egui::RichText::new("Stopped Thinking").small().color(dim);
        if ui
            .selectable_label(false, label)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("click to view")
            .clicked()
        {
            state.thinking_popup = Some(controller.thinking_full().to_string());
        }
    } else {
        ui.horizontal(|ui| {
            ui.spinner();
            let label = egui::RichText::new("Thinking").strong().color(dim);
            if ui
                .selectable_label(false, label)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("click to view")
                .clicked()
            {
                state.thinking_popup = Some(controller.thinking_full().to_string());
            }
        });
        if !controller.thinking().is_empty() {
            let label = egui::RichText::new(controller.thinking()).italics().color(dim);
            if ui
                .selectable_label(false, label)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("click to view")
                .clicked()
            {
                state.thinking_popup = Some(controller.thinking_full().to_string());
            }
        }
    }
    ui.add_space(8.0);
}
