//! The home page, and the order its regions are drawn in.
//!
//! Where each piece lives:
//! - state.rs: everything remembered between frames, per tab.
//! - tabs.rs: the tab row at the top of the central pane.
//! - sidebar.rs: the left column, the chat list, rename and delete.
//! - turn_list.rs: the right column, one row per turn.
//! - shortcuts.rs: every keyboard shortcut, in the order they have to win.
//! - reply_area.rs: the main pane's top row and the live reply.
//! - bottom_panel.rs: status, shell output, held note, Stop, the chatbox and
//!   the pending block.
//! - chatbox.rs: the composer itself, its chips and its paste handling.
//! - pending.rs: the pending block and the held zap report box.
//! - history.rs: reading one old turn.
//! - windows.rs: the preview, thinking, triggers and commands windows.
//! - reply_text.rs: drawing reply prose and code blocks.
//! - shell_panels.rs: the shell block's running and finished boxes.
//! - held_note.rs: the held-text box and the helpers that move text around.
//! - shorten.rs: cutting a chat name to fit.

pub use super::state::HomePageState;

use app_core::controller::Controller;
use eframe::egui;

use super::bottom_panel::draw_bottom_panel;
use super::pending::draw_pending;
use super::reply_area::{draw_reply, draw_top_row};
use super::shortcuts::{handle_chat_keys, handle_global_keys};
use super::sidebar::draw_chat_list;
use super::tabs::draw_tab_bar;
use super::turn_list::draw_turn_list;
use super::windows::{
    draw_chip_preview, draw_commands, draw_thinking_popup, draw_triggers,
};
use super::history::draw_history_turn;
use crate::ReusableComponents::theme;

/// The mock's own widths. The sidebar is a little narrower there because its
/// rows carry one line of small text, and the turn rail is narrow on purpose:
/// a number and a word, nothing else.
const SIDEBAR_WIDTH: f32 = 210.0;
const RIGHT_COLUMN_WIDTH: f32 = 110.0;

/// Paints the panel's own background as a vertical fade from one colour at
/// its top edge to another at its bottom edge, over the whole panel rect.
/// Called first inside the panel, so everything drawn after sits on top.
fn paint_fade(ui: &egui::Ui, top: egui::Color32, bottom: egui::Color32) {
    ui.painter().add(egui::Shape::gradient_rect(
        ui.max_rect(),
        egui::Direction::TopDown,
        [top, bottom],
    ));
}

/// A side panel: the panel fill, a hairline down the edge that meets the
/// middle, and room inside.
fn side_panel() -> egui::Frame {
    egui::Frame::NONE
        .fill(theme::PANEL)
        .inner_margin(egui::Margin {
            left: 0,
            right: 0,
            top: 0,
            bottom: 0,
        })
}

/// Draws the whole home page: sidebar, right column, main pane.
/// Side panels must be shown before the CentralPanel.
pub fn draw(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    state.sync_active(controller.active_chat_id());
    egui::Panel::left("sidebar_v2")
        .resizable(true)
        .default_size(SIDEBAR_WIDTH)
        .show_separator_line(false)
        .frame(side_panel())
        .show(ui, |ui| {
            // The chats column fades from the panel fill at the top into the
            // page background at the bottom, so its foot meets the main pane
            // without a colour step.
            paint_fade(ui, theme::PANEL, theme::BG);
            // The header is a strip of its own: a small uppercase label with a
            // hairline under it, and the two buttons it carries at its right.
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    // Measured inside the frame, after its inset: a width
                    // taken outside and imposed in here adds the inset back
                    // on top and pushes the strip past the panel's edge.
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        theme::section(ui, "chats");
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if theme::link(ui, "⚙")
                                    .on_hover_text("Settings")
                                    .clicked()
                                {
                                    state.settings.open();
                                }
                                if !controller.fake_triggers().is_empty()
                                    && theme::link(ui, "Fake")
                                        .on_hover_text("Fake model triggers")
                                        .clicked()
                                {
                                    state.show_triggers = !state.show_triggers;
                                }
                            },
                        );
                    });
                });
            ui.separator();
            draw_chat_list(ui, state, controller);
        });

    egui::Panel::right("turns_column_v2")
        .resizable(true)
        .default_size(RIGHT_COLUMN_WIDTH)
        .show_separator_line(false)
        .frame(side_panel())
        .show(ui, |ui| {
            // The turns column fades the other way: page background at the
            // top, down into the panel fill at the foot.
            paint_fade(ui, theme::BG, theme::PANEL);
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    theme::section(ui, "turns");
                });
            ui.separator();
            draw_turn_list(ui, state, controller);
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(theme::BG))
        .show(ui, |ui| {
            draw_tab_bar(ui, state, controller);
            draw_main(ui, state, controller);
        });

    state.settings.draw(ui.ctx(), controller);
    draw_triggers(ui.ctx(), state, controller);
    draw_commands(ui.ctx(), state, controller);
    draw_thinking_popup(ui.ctx(), state);
    draw_chip_preview(ui.ctx(), state);
}

fn draw_main(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    handle_global_keys(ui, state, controller);
    if !controller.has_chat() {
        // The mock's empty stage: a small uppercase label naming what is
        // missing, then the line in the faint italic it uses for a reply that
        // isn't there.
        egui::Frame::NONE
            .inner_margin(egui::Margin {
                left: super::reply_area::STAGE_X,
                right: super::reply_area::STAGE_X,
                top: super::reply_area::STAGE_Y,
                bottom: super::reply_area::STAGE_Y,
            })
            .show(ui, |ui| {
                theme::section(ui, "no chat");
                ui.add_space(4.0);
                let size = theme::small_size(ui) * 1.15;
                ui.label(
                    egui::RichText::new("No chat open. New chat (Ctrl+N).")
                        .size(size)
                        .color(theme::FAINT)
                        .italics(),
                );
            });
        return;
    }
    handle_chat_keys(ui, state, controller);
    if let Some(index) = state.viewing_turn {
        let n = controller.turns().len();
        // A turn that is no longer an old one falls back to the live view:
        // the latest turn, or a chat that lost turns since the click.
        if index + 1 < n {
            // Cloned so the reset button can call back into the controller
            // while the turn is still drawn.
            let turn = controller.turns()[index].clone();
            draw_history_turn(ui, state, controller, &turn, index, n);
            return;
        }
        state.viewing_turn = None;
    }
    draw_top_row(ui, state, controller);
    draw_bottom_panel(ui, state, controller);
    // The pending block takes the central pane, so the reply is only drawn
    // when nothing is waiting.
    if !controller.is_busy() && controller.pending().is_some() {
        let pending = match controller.pending().cloned() {
            Some(pending) => pending,
            None => return,
        };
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
        return;
    }
    draw_reply(ui, state, controller);
}

