//! The shell block's two states in the bottom panel: running, and finished
//! with Send to model / Dismiss.

use app_core::controller::Controller;
use eframe::egui;

use crate::ReusableComponents::theme;

pub(super) fn draw_shell_running(ui: &mut egui::Ui, output: &str) {
    theme::card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    // A running shell has to read as running, so it keeps the
                    // square and the word, the dots that say output is still
                    // coming, and the key that stops it at the right where the
                    // mock puts it.
                    theme::dot(ui, theme::SHELL);
                    let title =
                        format!("shell running {}", theme::running_dots(ui.ctx()));
                    theme::caption(ui, &title, theme::SHELL);
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            theme::caption(ui, "esc to interrupt", theme::FAINT);
                        },
                    );
                });
            });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("shell_output_scroll")
            .max_height(180.0)
            .auto_shrink([false, true])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        let size = theme::small_size(ui);
                        if output.is_empty() {
                            ui.label(
                                egui::RichText::new("(no output yet)")
                                    .size(size)
                                    .color(theme::FAINT),
                            );
                        } else {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(output)
                                        .size(size)
                                        .monospace()
                                        .color(theme::SHELL_TEXT),
                                )
                                .wrap_mode(egui::TextWrapMode::Wrap),
                            );
                        }
                    });
            });
    });
}

pub(super) fn draw_shell_output(
    ui: &mut egui::Ui,
    controller: &mut Controller,
    output: &str,
    input: &mut String,
    focus_chatbox: &mut bool,
) {
    theme::card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                // The exit code is part of the output text the controller
                // builds, so the head only names the block.
                theme::caption(ui, "shell output", theme::SHELL);
            });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("shell_output_scroll")
            .max_height(180.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        let size = theme::small_size(ui);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(output)
                                    .size(size)
                                    .monospace()
                                    .color(theme::SHELL_TEXT),
                            )
                            .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    });
            });
        ui.separator();
        let size = theme::small_size(ui);
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let deliver = egui::Button::new(
                            egui::RichText::new("send to model")
                                .size(size)
                                .color(theme::FG),
                        )
                        .stroke(egui::Stroke::new(1.0, theme::LINE2));
                        let dismiss = egui::Button::new(
                            egui::RichText::new("dismiss").size(size).color(theme::DIM),
                        )
                        .stroke(egui::Stroke::new(1.0, theme::LINE2));
                        if ui.add(deliver).clicked() {
                            controller.send_shell_output(std::mem::take(input));
                            *focus_chatbox = true;
                        }
                        if ui.add(dismiss).clicked() {
                            controller.dismiss_shell_output();
                            *focus_chatbox = true;
                        }
                    });
                });
            });
    });
}