//! The box showing text and pastes that are being held to ride along with a
//! result, and the two helpers that move text between it, the chatbox and the
//! deny reason box.

use eframe::egui;

use super::state::HomePageState;
use crate::ReusableComponents::theme;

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

/// The user's typed text that will ride along with a result: a box with a
/// caption saying so, and an x when it is already held and can be taken
/// back. Returns true when the x was clicked.
pub(super) fn draw_held_note(
    ui: &mut egui::Ui,
    text: &str,
    chips: &[String],
    caption: &str,
    closable: bool,
) -> bool {
    let mut closed = false;
    let size = theme::small_size(ui);
    // Dashed rather than solid: the box is a note about what will happen, not
    // a card holding something that is already there.
    let response = egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(9, 6))
        .show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if closable {
                    let x = egui::RichText::new("×").size(size).color(theme::FAINT);
                    if ui
                        .add(egui::Button::new(x).frame(false))
                        .on_hover_text("put it back in the chatbox")
                        .clicked()
                    {
                        closed = true;
                    }
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    theme::caption(ui, caption, theme::AMBER);
                    if !text.trim().is_empty() {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(text).size(size).color(theme::DIM),
                            )
                            .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    }
                    for chip in chips {
                        let n = chip.chars().count();
                        theme::caption(ui, &format!("pasted {n} chars"), theme::AMBER);
                    }
                });
            });
        });
    })
    .response;
    theme::dashed_rect(ui, response.rect, egui::Stroke::new(1.0, theme::AMBER));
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