//! The bottom panel under the reply: status, held zap report, shell output,
//! the running indicators, the held note, Stop, the chatbox, and the pending
//! block when there is one (which takes the central pane instead).

use app_core::controller::{Controller, Status};
use eframe::egui;

use super::chatbox::{chatbox, chatbox_min_height, ChatboxAction};
use super::held_note::{draw_held_note, return_to_chatbox};
use super::pending::{draw_held_zap_report, draw_pending};
use super::shell_panels::{draw_shell_output, draw_shell_running};
use super::state::HomePageState;

pub(super) fn draw_bottom_panel(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
) {
    // Everything below the reply lives in a bottom panel, so the reply area
    // only gets the space that is left and can never be drawn under it.
    // A panel remembers the size it had last frame, and the content here is a
    // ScrollArea that shrinks to whatever it is given, so the two can settle at
    // almost nothing and stay there. A minimum is a floor the stored size can't
    // fall below. The floor is the chatbox's own height, so the box always has
    // room to draw in and no gap is left under it.
    let chatbox_height = chatbox_min_height(ui);
    egui::Panel::bottom("main_bottom")
        .resizable(false)
        .min_size(chatbox_height)
        .show(ui, |ui| {
            let busy = controller.is_busy();
            egui::ScrollArea::vertical()
                .id_salt("bottom_panel_scroll")
                .max_height(600.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if let Status::Failed(message) = &controller.status() {
                        egui::ScrollArea::vertical()
                            .id_salt("status_scroll")
                            .max_height(80.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.colored_label(egui::Color32::RED, message);
                            });
                    }
                    if let Some(error) = &controller.storage_error {
                        ui.colored_label(egui::Color32::LIGHT_RED, error);
                    }
                    if let Some((label, text)) = controller
                        .held_zap_report()
                        .map(|(label, text)| (label.to_string(), text.to_string()))
                    {
                        draw_held_zap_report(ui, state, controller, &label, &text);
                    }
                    if controller.shell_running() {
                        let output = controller.shell_output().unwrap_or("").to_string();
                        draw_shell_running(ui, &output);
                    } else if let Some(output) =
                        controller.shell_output().map(str::to_string)
                    {
                        draw_shell_output(
                            ui,
                            controller,
                            &output,
                            &mut state.input,
                            &mut state.focus_chatbox,
                        );
                    }

                    if controller.zap_running() {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.weak("zap running...");
                        });
                    }
                    if controller.web_search_running() {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.weak("searching the web...");
                        });
                    }
                    // Text being held to ride along with a result. Visible the
                    // whole time it is held, with an x that puts it back in the
                    // chatbox, so it can't disappear into something the user
                    // didn't expect.
                    let held_note = controller.approval_note().map(str::to_string);
                    let held_chips: Vec<String> = controller.approval_chips().to_vec();
                    if held_note.is_some() || !held_chips.is_empty() {
                        let closed = draw_held_note(
                            ui,
                            held_note.as_deref().unwrap_or(""),
                            &held_chips,
                            "will be sent with the next result",
                            true,
                        );
                        if closed {
                            let (back, chips) = controller.take_approval_note();
                            return_to_chatbox(state, &back);
                            state.pending_chips.extend(chips);
                            state.focus_chatbox = true;
                        }
                    }
                    if busy {
                        if ui.button("Stop (Ctrl+S)").clicked() {
                            controller.stop();
                            state.focus_chatbox = true;
                        }
                    }
                });

            match chatbox(ui, state, busy) {
                ChatboxAction::None => {}
                ChatboxAction::Hold(text, chips) => {
                    if let Some(chat_id) = controller.active_chat_id().map(str::to_string)
                    {
                        controller.hold_approval_note(&chat_id, text);
                        controller.hold_approval_chips(&chat_id, chips);
                    }
                }
                ChatboxAction::Send(text) => {
                    let chips = std::mem::take(&mut state.pending_chips);
                    if chips.is_empty() {
                        controller.send(text);
                    } else {
                        controller.send_with_chips(text, chips);
                    }
                }
            }
        });
    if !controller.is_busy() {
        if let Some(pending) = controller.pending().cloned() {
            let header = controller.pending_header().map(str::to_string);
            let footer = controller.pending_footer().map(str::to_string);
            draw_pending(
                ui,
                state,
                controller,
                &pending,
                header.as_deref(),
                footer.as_deref(),
            );
        }
    }
}
