//! The shell block's two states in the bottom panel: running, and finished
//! with Send to model / Dismiss.

use app_core::controller::Controller;
use eframe::egui;

pub(super) fn draw_shell_running(ui: &mut egui::Ui, output: &str) {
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

pub(super) fn draw_shell_output(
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
