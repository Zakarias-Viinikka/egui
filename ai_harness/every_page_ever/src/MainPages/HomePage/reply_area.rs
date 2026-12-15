//! The top row of the main pane and the live reply under it.

use app_core::controller::Controller;
use eframe::egui;

use super::reply_text::{
    draw_assistant_head, draw_reply_text, draw_sent_chips, selectable_label,
};
use super::state::HomePageState;
use crate::ReusableComponents::theme;

/// The stage's own inset, as in the mock: the reply sits in a wide margin so
/// it reads as a page rather than a column of widgets.
pub(super) const STAGE_X: i8 = 24;
pub(super) const STAGE_Y: i8 = 20;

/// A borderless link that brightens to the foreground colour under the
/// pointer, so the top row's controls say they can be clicked. `enabled`
/// false draws it in the faint colour, the same as a disabled button looks.
///
/// Not a Button: theme::apply sets override_text_color on every style, and a
/// button's text colour reads that before the widget state's own stroke, so
/// no state colour ever reaches the label. Here the text is laid out by hand
/// and painted in the colour the state calls for.
pub(super) fn hover_link(ui: &mut egui::Ui, text: &str, color: egui::Color32, enabled: bool) -> egui::Response {
    let size = theme::small_size(ui);
    let family = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|font| font.family.clone())
        .unwrap_or(egui::FontFamily::Monospace);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), egui::FontId::new(size, family), color);
    let (rect, response) =
        ui.allocate_exact_size(galley.size(), egui::Sense::click());
    let shown = if !enabled {
        theme::FAINT
    } else if response.hovered() || response.is_pointer_button_down_on() {
        theme::FG
    } else {
        color
    };
    // The galley carries the colour it was laid out with, so painting it
    // plain would ignore `shown`; this call overrides every glyph's colour.
    ui.painter()
        .galley_with_override_text_color(rect.left_top(), galley, shown);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Copy reply, Regenerate and the context label. A strip of links with a
/// hairline under it, the label at the far right in the faint colour.
pub(super) fn draw_top_row(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    let strip = egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                // A copy says so on the button itself for a moment: the
                // clipboard gives no other sign that it worked.
                let copy_id = egui::Id::new("copy_reply_top");
                let copied = theme::copied(ui, copy_id);
                let label = if copied { "copied" } else { "copy" };
                let color = if copied { theme::OK } else { theme::DIM };
                if hover_link(ui, label, color, true).clicked()
                    && !controller.reply().is_empty()
                {
                    ui.ctx().copy_text(controller.reply().to_string());
                    theme::mark_copied(ui.ctx(), copy_id);
                }
                ui.label(
                    egui::RichText::new("|")
                        .size(theme::small_size(ui))
                        .color(theme::FAINT),
                );
                let can_regenerate = !controller.is_busy() && !controller.turns().is_empty();
                if hover_link(ui, "regenerate", theme::DIM, can_regenerate)
                    .on_hover_text(
                        "Asks the model to redo its last reply. The message it answered stays.",
                    )
                    .clicked()
                {
                    controller.regenerate_last_reply();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let n = controller.turns().len();
                    let size = theme::small_size(ui);
                    ui.label(
                        egui::RichText::new(format!(
                            "context: {n} turn{}",
                            if n == 1 { "" } else { "s" }
                        ))
                        .size(size)
                        .color(theme::FAINT),
                    );
                });
            });
        });
    ui.painter().hline(
        strip.response.rect.x_range(),
        strip.response.rect.bottom(),
        egui::Stroke::new(1.0, theme::LINE),
    );
}

/// How close to the end a scroll-down has to land before the reply takes the
/// view back. egui re-sticks only once the offset is exactly the end, and a
/// reply that is still streaming keeps pushing that end down, so a wheel
/// tick on its own could never catch it.
const GLUE_SLACK: f32 = 24.0;

/// The live turn: the user message (or the label saying the app wrote it),
/// the thinking display, then the reply. A small uppercase label names who
/// wrote each part, and the user's message is a left-bordered quote rather
/// than a bubble.
pub(super) fn draw_reply(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    let auto_label = controller.turns().last().and_then(|t| t.auto_sent.clone());
    // The wheel is read before the scroll area, since it takes the delta out
    // of the input on the frame it uses it.
    let wheel = if ui.rect_contains_pointer(ui.available_rect_before_wrap()) {
        ui.input(|i| i.smooth_scroll_delta().y)
    } else {
        0.0
    };
    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
        let output = egui::ScrollArea::vertical()
            .id_salt("main_reply_scroll")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            // Twice the normal wheel step: one notch of the wheel barely
            // moves a long reply.
            .wheel_scroll_multiplier(egui::vec2(1.0, 2.0))
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        left: STAGE_X,
                        right: STAGE_X,
                        top: STAGE_Y,
                        bottom: STAGE_Y,
                    })
                    .show(ui, |ui| {
                        draw_stage(ui, state, controller, auto_label.as_deref());
                    });
            });
        // Scrolling down to within a line of the end puts the view back on
        // the reply, the same as scrolling all the way to it. The offset is
        // asked for past the end: egui clamps it to the end on the next
        // frame, and landing exactly on the end is what re-arms its
        // stick-to-bottom.
        let end = (output.content_size.y - output.inner_rect.height()).max(0.0);
        if wheel < 0.0 && output.state.offset.y > end - GLUE_SLACK && output.state.offset.y < end
        {
            let mut scroll = output.state;
            scroll.offset.y = output.content_size.y;
            scroll.store(ui.ctx(), output.id);
            ui.ctx().request_repaint();
        }
    });
}

fn draw_stage(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
    auto_label: Option<&str>,
) {
    if controller.turns().is_empty() {
        let size = theme::small_size(ui);
        theme::section(ui, "no turns");
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new("New chat. Type a message below to start.")
                .size(size)
                .color(theme::FAINT)
                .italics(),
        );
    }
    let last_chips: Vec<String> = controller
        .turns()
        .last()
        .map(|t| t.chips.clone())
        .unwrap_or_default();
    if !last_chips.is_empty() {
        draw_sent_chips(ui, &last_chips, &mut state.chip_preview);
        ui.add_space(4.0);
    }
    if !controller.last_user_message().is_empty() {
        match auto_label {
            Some(label) => {
                theme::section(ui, &format!("app · {label}"));
                ui.add_space(4.0);
                draw_quote(ui, controller.last_user_message(), true);
            }
            None => {
                theme::section(ui, "you");
                ui.add_space(4.0);
                draw_quote(ui, controller.last_user_message(), false);
            }
        }
        ui.add_space(16.0);
    }
    draw_thinking(ui, state, controller);
    ui.add_space(2.0);
    draw_assistant_head(ui, state, "assistant", controller.reply());
    ui.add_space(6.0);
    draw_reply_text(ui, controller.reply());
    draw_subagent_cards(ui, controller);
}

/// The subagent cards under the live reply, one per subagent this chat has
/// started. They sit in the reply's own flow, drawn in the blue-grey that
/// marks a subagent as its own kind of block; each shows the subagent's
/// last reply and the deliberate replies it sent back.
fn draw_subagent_cards(ui: &mut egui::Ui, controller: &Controller) {
    let subs = controller.subagents_of_active();
    if subs.is_empty() {
        return;
    }
    ui.add_space(16.0);
    for sub in &subs {
        theme::subagent_card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            egui::Frame::NONE
                .fill(theme::SUBAGENT_BG)
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let title = if sub.busy {
                        format!(
                            "subagent {} · running {}",
                            sub.id,
                            theme::running_dots(ui.ctx())
                        )
                    } else {
                        format!("subagent {}", sub.id)
                    };
                    theme::caption(ui, &title, theme::SUBAGENT);
                });
            ui.separator();
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .id_salt(("subagent_card", &sub.id))
                        .max_height(220.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if sub.reply.is_empty() && sub.deliberate.is_empty() {
                                let size = theme::small_size(ui);
                                ui.label(
                                    egui::RichText::new("no reply yet")
                                        .size(size)
                                        .color(theme::FAINT)
                                        .italics(),
                                );
                            } else if !sub.reply.is_empty() {
                                draw_reply_text(ui, &sub.reply);
                            }
                            for d in &sub.deliberate {
                                ui.add_space(6.0);
                                theme::caption(ui, "deliberate reply", theme::SUBAGENT);
                                ui.add_space(2.0);
                                let size = theme::small_size(ui);
                                selectable_label(
                                    ui,
                                    egui::Label::new(
                                        egui::RichText::new(d.as_str())
                                            .size(size)
                                            .color(theme::DIM),
                                    )
                                    .wrap_mode(egui::TextWrapMode::Wrap),
                                );
                            }
                        });
                });
        });
        ui.add_space(6.0);
    }
}

/// A message as a quote: a line down its left edge and the text beside it.
/// One the app wrote gets a dashed edge, since it was not typed.
pub(super) fn draw_quote(ui: &mut egui::Ui, text: &str, dashed: bool) {
    let size = theme::small_size(ui);
    let stroke_color = if dashed { theme::FAINT } else { theme::LINE2 };
    let stroke = egui::Stroke::new(2.0, stroke_color);
    let response = egui::Frame::NONE
        .inner_margin(egui::Margin {
            left: 12,
            right: 0,
            top: 4,
            bottom: 4,
        })
        .show(ui, |ui| {
            selectable_label(
                ui,
                egui::Label::new(
                    egui::RichText::new(text)
                        .size(size)
                        .color(theme::DIM),
                )
                .wrap_mode(egui::TextWrapMode::Wrap),
            );
        })
        .response;
    let rect = response.rect;
    let x = rect.left();
    if dashed {
        ui.painter().extend(egui::Shape::dashed_line(
            &[egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            stroke,
            4.0,
            3.0,
        ));
    } else {
        ui.painter().vline(x, rect.y_range(), stroke);
    }
}

/// The reasoning trace: a small square and the current snippet while it comes
/// in, a "stopped thinking" label once it is over. Both open the snapshot
/// window. The box is dashed and the label spaced out, as in the mock.
fn draw_thinking(ui: &mut egui::Ui, state: &mut HomePageState, controller: &Controller) {
    if controller.thinking_full().is_empty() {
        return;
    }
    let size = theme::small_size(ui);
    let running = !controller.thinking_done();
    let box_response = egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(9, 5))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                // The square blinks between amber and grey while the
                // reasoning is still arriving: a still square beside a still
                // word gives no sign that the stream is alive.
                if running {
                    let color = if theme::blink_on(ui.ctx()) {
                        theme::AMBER
                    } else {
                        theme::FAINT
                    };
                    theme::dot(ui, color);
                }
                // While the reasoning is still arriving the word carries the
                // same running dots a running block's head carries, so the
                // label keeps moving between snippets too.
                let text = if running {
                    format!("thinking {}", theme::running_dots(ui.ctx()))
                } else {
                    "thinking".to_string()
                };
                let label = egui::RichText::new(text)
                    .size(size * 0.92)
                    .extra_letter_spacing(size * 0.1)
                    .color(theme::DIM);
                if ui
                    .add(egui::Button::new(label).frame(false))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("click to view")
                    .clicked()
                {
                    state.thinking_popup = Some(controller.thinking_full().to_string());
                }
            });
            // The snippet is the model's own words, so it sits on its own
            // line under the label instead of trailing after it.
            if running && !controller.thinking().is_empty() {
                let snippet = egui::RichText::new(controller.thinking())
                    .size(size)
                    .italics()
                    .color(theme::DIM);
                ui.add(egui::Label::new(snippet).truncate());
            }
        })
        .response;
    let rect = box_response.rect;
    theme::dashed_rect(ui, rect, egui::Stroke::new(1.0, theme::LINE2));
    if box_response.interact(egui::Sense::click()).clicked() {
        state.thinking_popup = Some(controller.thinking_full().to_string());
    }
    ui.add_space(10.0);
}