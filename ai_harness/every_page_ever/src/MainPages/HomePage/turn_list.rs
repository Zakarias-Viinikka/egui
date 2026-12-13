//! The right column: one row per turn, newest at the bottom. Clicking a row
//! opens that turn in the history view, except the newest one, which is
//! already what the main pane shows.

use app_core::controller::Controller;
use eframe::egui;

use super::state::HomePageState;

pub(super) fn draw_turn_list(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &Controller,
) {
    let turns = controller.turns();
    if turns.is_empty() {
        ui.weak("No turns yet.");
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("turn_list_scroll")
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (index, turn) in turns.iter().enumerate() {
                let selected = state.viewing_turn == Some(index);
                let mut text = (index + 1).to_string();
                if turn.interrupted {
                    text.push_str(" ×");
                }
                if turn.auto_sent.is_some() {
                    text.push_str(" · auto-sent");
                }
                if turn.auto {
                    text.push_str(" · read");
                }
                let label = if turn.auto || turn.auto_sent.is_some() {
                    egui::RichText::new(text).weak()
                } else {
                    egui::RichText::new(text)
                };
                let is_auto = turn.auto || turn.auto_sent.is_some();
                let mut frame = egui::Frame::group(ui.style());
                frame.stroke = egui::Stroke::NONE;
                let response = frame.show(ui, |ui| {
                    ui.selectable_label(selected, label)
                        .on_hover_text(turn.user.clone())
                        .clicked()
                });
                if is_auto {
                    let rect = response.response.rect;
                    let stroke = egui::Stroke::new(1.0, egui::Color32::from_gray(110));
                    let dash = 4.0;
                    let gap = 3.0;
                    let painter = ui.painter();
                    painter.extend(egui::Shape::dashed_line(
                        &[rect.left_top(), rect.right_top()],
                        stroke,
                        dash,
                        gap,
                    ));
                    painter.extend(egui::Shape::dashed_line(
                        &[rect.right_top(), rect.right_bottom()],
                        stroke,
                        dash,
                        gap,
                    ));
                    painter.extend(egui::Shape::dashed_line(
                        &[rect.right_bottom(), rect.left_bottom()],
                        stroke,
                        dash,
                        gap,
                    ));
                    painter.extend(egui::Shape::dashed_line(
                        &[rect.left_bottom(), rect.left_top()],
                        stroke,
                        dash,
                        gap,
                    ));
                }
                if response.inner {
                    // The latest turn is already what the main pane shows, so
                    // clicking it leaves the history view instead of opening a
                    // read-only copy of the reply that is still being streamed.
                    let is_latest = index + 1 == turns.len();
                    state.viewing_turn = if is_latest { None } else { Some(index) };
                    state.reset_confirm = false;
                }
            }
        });
}
