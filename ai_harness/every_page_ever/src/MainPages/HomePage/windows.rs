//! The windows the home page opens on top of itself: pasted-content preview,
//! the thinking snapshot, the fake model's triggers, and this chat's
//! pre-approved commands. All four are drawn from the egui Context rather
//! than from the panel tree.

use app_core::controller::Controller;
use eframe::egui;

use super::state::HomePageState;

pub(super) fn draw_chip_preview(ctx: &egui::Context, state: &mut HomePageState) {
    let Some(snapshot) = state.chip_preview.clone() else {
        return;
    };
    let mut open = true;
    egui::Window::new("Pasted content")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(500.0)
        .show(ctx, |ui| {
            ui.weak("Read-only. Close to return.");
            egui::ScrollArea::vertical()
                .id_salt("chip_preview_scroll")
                .max_height(400.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(&snapshot).monospace())
                            .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                });
        });
    if !open {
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
    egui::Window::new("Thinking (snapshot)")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(500.0)
        .show(ctx, |ui| {
            ui.weak("Frozen at the moment you clicked. Close and reopen to refresh.");
            egui::ScrollArea::vertical()
                .id_salt("thinking_popup_scroll")
                .max_height(400.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(&snapshot).italics())
                            .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                });
        });
    if !open {
        state.thinking_popup = None;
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
    egui::Window::new("Fake model triggers")
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| {
            ui.weak("Click one to put it in the chatbox, then press Enter.");
            ui.weak("Start a New chat + between tests; the scenario sticks to a chat.");
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("fake_triggers_scroll")
                .max_height(400.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (word, what) in triggers {
                        ui.horizontal(|ui| {
                            if ui.button(egui::RichText::new(*word).monospace()).clicked()
                            {
                                state.input = (*word).to_string();
                                state.viewing_turn = None;
                                state.focus_chatbox = true;
                            }
                            ui.label(*what);
                        });
                    }
                });
        });
    if !open {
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
    egui::Window::new("Pre-approved commands")
        .open(&mut open)
        .resizable(true)
        .default_width(500.0)
        .show(ctx, |ui| {
            ui.label("Commands in this chat:");
            ui.add_space(4.0);
            let current: Vec<String> = controller.pre_approved().to_vec();
            if current.is_empty() {
                ui.weak("None. The model proposes one with a propose block.");
            } else {
                for cmd in &current {
                    ui.horizontal(|ui| {
                        if ui.small_button("remove").clicked() {
                            controller.remove_pre_approved(cmd);
                        }
                        ui.add(
                            egui::Label::new(egui::RichText::new(cmd).monospace())
                                .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    });
                }
            }
        });
    if !open {
        state.show_commands = false;
    }
}
