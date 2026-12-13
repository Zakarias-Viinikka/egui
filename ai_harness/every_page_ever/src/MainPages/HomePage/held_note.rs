//! The box showing text and pastes that are being held to ride along with a
//! result, and the two helpers that move text between it, the chatbox and the
//! deny reason box.

use eframe::egui;

use super::state::HomePageState;

/// Moves whatever is typed in the chatbox into the deny reason box, so the
/// user's text goes with the denial instead of becoming a separate message.
pub(super) fn append_to_deny_reason(state: &mut HomePageState) {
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
/// taken back. Returns true when the x was clicked.
pub(super) fn draw_held_note(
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
pub(super) fn return_to_chatbox(state: &mut HomePageState, text: &str) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    if !state.input.trim().is_empty() {
        state.input.push('\n');
    }
    state.input.push_str(text);
}
