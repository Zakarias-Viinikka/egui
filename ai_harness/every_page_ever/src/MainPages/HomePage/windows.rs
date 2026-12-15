//! The windows the home page opens on top of itself: pasted-content preview,
//! the thinking snapshot, the fake model's triggers, and this chat's
//! pre-approved commands. All four are drawn from the egui Context rather
//! than from the panel tree.

use app_core::controller::Controller;
use eframe::egui;

use super::state::HomePageState;
use crate::ReusableComponents::theme;

/// A window's title, drawn the way every other structural label is: small,
/// uppercase, spaced out and grey. The window's own title bar carries it, so
/// the window still moves and still closes from its corner.
fn window_title(ctx: &egui::Context, text: &str) -> egui::RichText {
    let size = ctx
        .style_of(egui::Theme::Dark)
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|font| font.size)
        .unwrap_or(app_core::settings::FONT_SIZE_DEFAULT)
        * 0.72;
    egui::RichText::new(text.to_uppercase())
        .size(size)
        .extra_letter_spacing(size * 0.16)
        .color(theme::DIM)
}

/// The button the windows carry: a hairline box, as the mock draws every
/// button it has.
fn window_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let size = theme::small_size(ui);
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(size).color(theme::FG))
            .stroke(egui::Stroke::new(1.0, theme::LINE2)),
    )
}

/// The foot strip along the bottom of each window: a hairline, then the close
/// button at its right, which is the one button the mock's overlays put there.
/// The click is reported back rather than written to the window's open flag,
/// because that flag is already lent to the window itself.
fn window_foot(ui: &mut egui::Ui) -> bool {
    ui.separator();
    ui.add_space(4.0);
    let mut closed = false;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if window_button(ui, "close").clicked() {
                closed = true;
            }
        });
    });
    ui.add_space(4.0);
    closed
}

/// A line of explanation above a window's body: small and quiet.
fn window_note(ui: &mut egui::Ui, text: &str) {
    let size = theme::small_size(ui);
    ui.label(egui::RichText::new(text).size(size).color(theme::FAINT));
}

pub(super) fn draw_chip_preview(ctx: &egui::Context, state: &mut HomePageState) {
    let Some(snapshot) = state.chip_preview.clone() else {
        return;
    };
    let mut open = true;
    let mut close_clicked = false;
    egui::Window::new(window_title(ctx, "pasted content"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(500.0)
        .show(ctx, |ui| {
            window_note(ui, "Read-only.");
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .id_salt("chip_preview_scroll")
                .max_height(400.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let size = theme::small_size(ui);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&snapshot)
                                .size(size)
                                .monospace()
                                .color(theme::FG),
                        )
                        .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                });
            if window_foot(ui) {
                close_clicked = true;
            }
        });
    if !open || close_clicked {
        state.chip_preview = None;
    }
}

/// Frozen snapshot of the full reasoning trace, taken when the user clicked
/// the thinking display.
pub(super) fn draw_thinking_popup(ctx: &egui::Context, state: &mut HomePageState) {
    let Some(snapshot) = state.thinking_popup.clone() else {
        return;
    };
    let mut open = true;
    let mut close_clicked = false;
    egui::Window::new(window_title(ctx, "thinking (snapshot)"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(500.0)
        .show(ctx, |ui| {
            window_note(
                ui,
                "Frozen at the moment you clicked. Close and reopen to refresh.",
            );
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .id_salt("thinking_popup_scroll")
                .max_height(400.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let size = theme::small_size(ui);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&snapshot)
                                .size(size)
                                .italics()
                                .color(theme::DIM),
                        )
                        .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                });
            if window_foot(ui) {
                close_clicked = true;
            }
        });
    if !open || close_clicked {
        state.thinking_popup = None;
    }
}

/// What one reply's memory section said, opened by the memory link beside the
/// assistant label.
pub(super) fn draw_memory_popup(ctx: &egui::Context, state: &mut HomePageState) {
    let Some(snapshot) = state.memory_popup.clone() else {
        return;
    };
    let mut open = true;
    let mut close_clicked = false;
    egui::Window::new(window_title(ctx, "memory"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(500.0)
        .show(ctx, |ui| {
            window_note(
                ui,
                "What the model wrote in the reply's memory section. Kept in the history it sees next turn, hidden in the reply itself.",
            );
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .id_salt("memory_popup_scroll")
                .max_height(400.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let size = theme::small_size(ui);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&snapshot)
                                .size(size)
                                .color(theme::DIM),
                        )
                        .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                });
            if window_foot(ui) {
                close_clicked = true;
            }
        });
    if !open || close_clicked {
        state.memory_popup = None;
    }
}

/// Window listing the fake model's trigger words. Clicking one fills the chatbox.
pub(super) fn draw_triggers(
    ctx: &egui::Context,
    state: &mut HomePageState,
    controller: &Controller,
) {
    if !state.show_triggers {
        return;
    }
    let triggers = controller.fake_triggers();
    let mut open = true;
    let mut close_clicked = false;
    egui::Window::new(window_title(ctx, "fake model triggers"))
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| {
            window_note(ui, "Click one to put it in the chatbox, then press Enter.");
            window_note(ui, "Start a New chat + between tests; the scenario sticks to a chat.");
            ui.add_space(4.0);
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("fake_triggers_scroll")
                .max_height(400.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let size = theme::small_size(ui);
                    for (word, what) in triggers {
                        ui.horizontal(|ui| {
                            if window_button(ui, word).clicked() {
                                state.input = (*word).to_string();
                                state.viewing_turn = None;
                                state.focus_chatbox = true;
                            }
                            ui.label(
                                egui::RichText::new(*what).size(size).color(theme::DIM),
                            );
                        });
                    }
                });
            if window_foot(ui) {
                close_clicked = true;
            }
        });
    if !open || close_clicked {
        state.show_triggers = false;
    }
}

/// Window showing this chat's pre-approved commands, each with a remove
/// button. The list itself is the model's to grow, through a propose block.
pub(super) fn draw_commands(
    ctx: &egui::Context,
    state: &mut HomePageState,
    controller: &mut Controller,
) {
    if !state.show_commands {
        return;
    }
    let mut open = true;
    let mut close_clicked = false;
    egui::Window::new(window_title(ctx, "pre-approved commands"))
        .open(&mut open)
        .resizable(true)
        .default_width(500.0)
        .show(ctx, |ui| {
            theme::section(ui, "commands in this chat");
            ui.add_space(4.0);
            let current: Vec<String> = controller.pre_approved().to_vec();
            if current.is_empty() {
                let size = theme::small_size(ui);
                ui.label(
                    egui::RichText::new("None. The model proposes one with a propose block.")
                        .size(size)
                        .color(theme::FAINT),
                );
            } else {
                for cmd in &current {
                    ui.horizontal(|ui| {
                        if window_button(ui, "remove").clicked() {
                            controller.remove_pre_approved(cmd);
                        }
                        let size = theme::small_size(ui);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(cmd)
                                    .size(size)
                                    .monospace()
                                    .color(theme::FG),
                            )
                            .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    });
                }
            }
            if window_foot(ui) {
                close_clicked = true;
            }
        });
    if !open || close_clicked {
        state.show_commands = false;
    }
}