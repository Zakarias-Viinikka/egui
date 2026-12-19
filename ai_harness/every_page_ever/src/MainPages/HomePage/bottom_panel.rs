//! The bottom panel under the reply: status, held zap report, shell output,
//! the running indicators, the held note, Stop, the chatbox, and the pending
//! block when there is one (which takes the central pane instead).

use app_core::controller::{Controller, Status};
use eframe::egui;

use super::chatbox::{chatbox, chatbox_min_height, ChatboxAction};
use super::held_note::{draw_held_note, return_to_chatbox};
use super::pending::draw_held_zap_report;
use super::shell_panels::{draw_shell_output, draw_shell_running};
use super::state::HomePageState;
use crate::ReusableComponents::theme;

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
    // The dock sits on the page's own background, the same colour the reply
    // is drawn on, with a hairline along its top edge, so the composer reads
    // as part of the page rather than a strip of its own.
    let dock = egui::Frame::NONE
        .fill(theme::BG)
        .inner_margin(egui::Margin {
            left: 12,
            right: 12,
            top: 10,
            bottom: 12,
        });
    // egui lays a non-resizable panel out into the rect it stored last frame,
    // and the ScrollArea inside sizes itself from last frame's content, so a
    // change in what the dock shows lands one frame late: the composer is
    // pushed past the panel's bottom edge (or a gap opens under it) for one
    // frame. The height the panel is given is compared with the one it drew
    // at below, and the frame is re-run when they disagree, so the stale size
    // is never shown. The cascade can need two re-runs, so the pass cap is
    // raised to 3 here, since egui_main.rs is out of reach.
    match std::num::NonZeroUsize::new(3) {
        Some(n) => ui.ctx().options_mut(|o| {
            if o.max_passes < n {
                o.max_passes = n;
            }
        }),
        None => app_core::log::note(
            "draw_bottom_panel",
            "3 is not a valid NonZeroUsize; max_passes left as it was",
        ),
    }
    let mut given_h = 0.0f32;
    let mut chatbox_was_none = true;
    let panel_response = egui::Panel::bottom("main_bottom")
        .resizable(false)
        .min_size(chatbox_height)
        .show_separator_line(false)
        .frame(egui::Frame::NONE)
        .show(ui, |ui| {
            let panel_max = ui.max_rect();
            given_h = panel_max.height();
            let top = panel_max.top();
            ui.painter().hline(
                panel_max.x_range(),
                top,
                egui::Stroke::new(1.0, theme::LINE2),
            );
            dock.show(ui, |ui| {
                let busy = controller.is_busy();
                egui::ScrollArea::vertical()
                    .id_salt("bottom_panel_scroll")
                    .max_height(600.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 7.0;
                        if let Status::Failed(message) = &controller.status() {
                            egui::ScrollArea::vertical()
                                .id_salt("status_scroll")
                                .max_height(80.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    let size = theme::small_size(ui);
                                    ui.label(
                                        egui::RichText::new(message)
                                            .size(size)
                                            .color(theme::RED),
                                    );
                                });
                        }
                        if let Some(error) = &controller.storage_error {
                            let size = theme::small_size(ui);
                            ui.label(
                                egui::RichText::new(error).size(size).color(theme::RED),
                            );
                        }
                        if let Some((label, text)) = controller
                            .held_zap_report()
                            .map(|(label, text)| (label.to_string(), text.to_string()))
                        {
                            draw_held_zap_report(ui, state, controller, &label, &text);
                        }
                        if controller.shell_running() {
                            let output =
                                controller.shell_output().unwrap_or("").to_string();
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


                        // Both of these are work still in flight, so each is a
                        // card whose head carries the square and the word, and
                        // the dots that say the work is alive. The square
                        // stands where a spinner would and the dots are the
                        // only thing on the page that moves.
                        if controller.zap_running() {
                            theme::card().show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                theme::card_head_running(ui, "zap running", theme::ZAP);
                            });
                        }
                        if controller.web_search_running() {
                            theme::card().show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                theme::card_head_running(
                                    ui,
                                    "searching the web",
                                    theme::WEB,
                                );
                            });
                        }
                        if let Some(label) = controller.awaiting_subagent_label() {
                            theme::card().show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                theme::card_head_running(ui, &label, theme::SUBAGENT);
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
                            let size = theme::small_size(ui);
                            // The chatbox is four fifths of the dock and sits
                            // centred, so its left edge is a tenth of the
                            // dock in from ours. Stop starts there too, so it
                            // lines up with the box instead of the dock.
                            let side = (ui.available_width() * 0.1).max(0.0);
                            ui.horizontal(|ui| {
                                ui.add_space(side);
                                let stop = egui::Button::new(
                                    egui::RichText::new("stop")
                                        .size(size)
                                        .color(theme::RED),
                                )
                                .stroke(egui::Stroke::new(1.0, theme::RED));
                                if ui.add(stop).clicked() {
                                    controller.stop();
                                    state.focus_chatbox = true;
                                }
                            });
                        }
                    });

                let has_turns = !controller.turns().is_empty();
                match chatbox(ui, state, busy, has_turns) {
                    ChatboxAction::None => {}
                    ChatboxAction::Hold(text, chips) => {
                        chatbox_was_none = false;
                        if let Some(chat_id) =
                            controller.active_chat_id().map(str::to_string)
                        {
                            controller.hold_approval_note(&chat_id, text);
                            controller.hold_approval_chips(&chat_id, chips);
                        }
                    }
                    ChatboxAction::SendHeld => {
                        chatbox_was_none = false;
                        controller.send_held_note();
                    }
                    ChatboxAction::Send(text) => {
                        chatbox_was_none = false;
                        let chips = std::mem::take(&mut state.pending_chips);
                        if chips.is_empty() {
                            controller.send(text);
                        } else {
                            controller.send_with_chips(text, chips);
                        }
                    }
                }
            });
        });

    // The panel drew at a different height than the one it was handed. A
    // discard re-runs the pass with the stored height, so the user never sees
    // the stale frame. Not done on a frame where the chatbox acted: those
    // side effects already happened, and the next frame catches the change.
    let stored_h = panel_response.response.rect.height();
    if chatbox_was_none && (given_h - stored_h).abs() > 0.5 {
        let ctx = ui.ctx();
        let pass = ctx.current_pass_index();
        let max_passes = ctx.options(|o| o.max_passes.get());
        if pass + 1 < max_passes {
            ctx.request_discard("bottom panel resized");
            app_core::log::note(
                "bottom_panel_resized",
                &format!(
                    "given={given_h:.1} stored={stored_h:.1} pass={pass}, re-running the frame"
                ),
            );
        }
    }
}