//! The right column: one row per turn, newest at the bottom. Clicking a row
//! opens that turn in the history view, except the newest one, which is
//! already what the main pane shows.

use app_core::controller::Controller;
use eframe::egui;

use super::state::HomePageState;
use crate::ReusableComponents::theme;

pub(super) fn draw_turn_list(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &Controller,
) {
    let turns = controller.turns();
    if turns.is_empty() {
        let size = theme::small_size(ui);
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("none")
                        .size(size)
                        .color(theme::FAINT)
                        .italics(),
                );
            });
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("turn_list_scroll")
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let size = theme::small_size(ui);
            let row_height = size * 2.0 + 6.0;
            // Labels in the row are not selectable: a selectable label
            // senses click and drag, so it lands on top of the row's own
            // click area and swallows the click whenever the pointer is over
            // the text.
            let row_label = |ui: &mut egui::Ui, text: egui::RichText| {
                ui.add(egui::Label::new(text).selectable(false))
            };
            for (index, turn) in turns.iter().enumerate() {
                let selected = state.viewing_turn == Some(index);
                let is_auto = turn.auto || turn.auto_sent.is_some();
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), row_height),
                    egui::Sense::click(),
                );
                let fill = if selected {
                    theme::SEL
                } else if response.hovered() {
                    theme::HOVER
                } else {
                    egui::Color32::TRANSPARENT
                };
                if fill != egui::Color32::TRANSPARENT {
                    ui.painter().rect_filled(rect, egui::CornerRadius::ZERO, fill);
                }
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom(),
                    egui::Stroke::new(1.0, theme::LINE),
                );
                if selected {
                    ui.painter().vline(
                        rect.left(),
                        rect.y_range(),
                        egui::Stroke::new(2.0, theme::FAINT),
                    );
                }
                // An auto turn is the app's own doing rather than the user's,
                // so it reads quieter: faint, italic, and marked by a dashed
                // edge down its left side.
                if is_auto {
                    let stroke = egui::Stroke::new(1.0, theme::FAINT);
                    let x = rect.left() + 0.5;
                    let painter = ui.painter();
                    painter.extend(egui::Shape::dashed_line(
                        &[egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                        stroke,
                        4.0,
                        3.0,
                    ));
                }

                let mut row_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(egui::vec2(10.0, 0.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                // The number is padded to two digits so a long chat's rows
                // still line up.
                let number = egui::RichText::new(format!("{:02}", index + 1))
                    .size(size)
                    .color(if is_auto { theme::FAINT } else { theme::FG });
                row_label(&mut row_ui, number);
                if turn.interrupted {
                    row_label(
                        &mut row_ui,
                        egui::RichText::new("×")
                            .size(size)
                            .color(theme::RED),
                    );
                }
                let tag = if turn.auto {
                    "read"
                } else if turn.auto_sent.is_some() {
                    "auto"
                } else {
                    ""
                };
                if !tag.is_empty() {
                    let mut text = egui::RichText::new(tag)
                        .size(size)
                        .color(theme::FAINT);
                    if turn.auto {
                        text = text.italics();
                    }
                    row_label(&mut row_ui, text);
                }
                response.clone().on_hover_text(turn.user.clone());

                if response.clicked() {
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