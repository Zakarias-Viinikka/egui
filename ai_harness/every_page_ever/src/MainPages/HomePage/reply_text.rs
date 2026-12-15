//! Drawing reply text: fenced code blocks in their own box, prose with inline
//! code spans. Used by the main pane and the history view alike.

use eframe::egui;

use super::reply_area::hover_link;
use crate::ReusableComponents::theme;

/// How much larger the model's reply draws than the rest of the UI. Read from
/// the current style, so it follows the font size setting.
const REPLY_FONT_SCALE: f32 = 1.15;

/// The code block's body inset, as in the mock's card body.
const CODE_PAD: i8 = 10;

/// A label whose text stays selectable even while it is scrolled out of the
/// view.
///
/// Label::ui hands its text to egui's label selection only when the label's
/// rect is visible, and the selection state drops the whole selection at the
/// end of any pass that didn't see both of its ends. Dragging across a reply
/// long enough to scroll therefore lost the selection the moment one end
/// went past the clip rect. This does what Label::ui does, minus the
/// visibility test, so the selection state sees every reply label every
/// frame, off screen included; egui's painter clips the shapes anyway.
pub(super) fn selectable_label(ui: &mut egui::Ui, label: egui::Label) -> egui::Response {
    let (galley_pos, galley, response) = label.layout_in_ui(ui);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), galley.text())
    });
    // Non-interactive labels draw in the plain text colour, with the
    // underline Label::ui gives a focused or highlighted one.
    let color = ui.style().visuals.text_color();
    let underline = if response.has_focus() || response.highlighted() {
        egui::Stroke::new(1.0, color)
    } else {
        egui::Stroke::NONE
    };
    egui::text_selection::LabelSelectionState::label_text_selection(
        ui,
        &response,
        galley_pos,
        galley,
        color,
        underline,
    );
    response
}

/// The copy button a code block carries, drawn the one way everywhere: a
/// hairline box with the word in it.
fn copy_button(ui: &mut egui::Ui, code: &str) -> egui::Response {
    // One id per block body, so two code blocks on screen each say "copied"
    // for themselves, and the pinned copy of the head button shares the id
    // and the state with it.
    let id = egui::Id::new(("copy_code", code));
    let copied = theme::copied(ui, id);
    let size = theme::small_size(ui);
    let (label, color) = if copied {
        ("copied", theme::OK)
    } else {
        ("copy", theme::DIM)
    };
    let button = egui::Button::new(egui::RichText::new(label).size(size).color(color))
        .stroke(egui::Stroke::new(1.0, theme::LINE2));
    let response = ui.add(button);
    if response.clicked() {
        ui.ctx().copy_text(code.to_string());
        theme::mark_copied(ui.ctx(), id);
    }
    response
}

/// The assistant label above a reply, with a memory link beside it when the
/// reply carries a memory section. Clicking the link opens what the model
/// wrote in it.
pub(super) fn draw_assistant_head(
    ui: &mut egui::Ui,
    state: &mut super::state::HomePageState,
    label: &str,
    reply: &str,
) {
    ui.horizontal(|ui| {
        theme::section(ui, label);
        if let Some(memory) = app_core::reply::memory_section(reply) {
            ui.label(
                egui::RichText::new("|")
                    .size(theme::tiny_size(ui))
                    .color(theme::FAINT),
            );
            if hover_link(ui, "[memory]", theme::DIM, true)
                .on_hover_text("What the model wrote in this reply's memory section")
                .clicked()
            {
                state.memory_popup = Some(memory);
            }
        }
    });
}

/// Draws reply text, giving fenced code blocks their own card: a head strip
/// naming the language, the code in monospace under it, and wrapped rather
/// than scrolled sideways.
pub(super) fn draw_reply_text(ui: &mut egui::Ui, text: &str) {
    // The memory section stays in the saved reply, since the model reads it
    // next turn, but it is not shown.
    let memory = app_core::reply::memory_section(text);
    let text = app_core::reply::strip_memory(text);
    let text = text.as_str();
    // A reply that is nothing but its memory section has nothing else to
    // show, so the section is drawn as a slightly blue card instead of
    // being hidden.
    if text.trim().is_empty() {
        if let Some(memory) = memory {
            draw_memory_block(ui, &memory);
            return;
        }
    }
    let body = theme::body_size(ui);
    let mono = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Monospace)
        .map(|font| font.size)
        .unwrap_or(app_core::settings::FONT_SIZE_DEFAULT);
    for segment in app_core::code_blocks::split(text) {
        match segment {
            app_core::code_blocks::Segment::Text(prose) => {
                draw_inline_prose(ui, &prose, body * REPLY_FONT_SCALE);
            }
            app_core::code_blocks::Segment::Code { lang, body: code } => {
                let block = theme::card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    // The head strip: the language's name in the small spaced
                    // capitals the structural labels use, and the copy button
                    // at its right end.
                    theme::card_head_with(ui, &lang, theme::DIM, |ui| {
                        copy_button(ui, &code);
                    });
                    // Wrapped rather than scrolled sideways: a long line in a
                    // reply ran off the right edge and could only be read by
                    // dragging the block. Alignment of code is worth less than
                    // being able to read it.
                    egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(CODE_PAD, 8))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            selectable_label(
                                ui,
                                egui::Label::new(
                                    egui::RichText::new(code.clone())
                                        .monospace()
                                        .size(mono * REPLY_FONT_SCALE)
                                        .color(theme::FG),
                                )
                                .wrap_mode(egui::TextWrapMode::Wrap),
                            );
                        });
                });
                // The box can be taller than the window, and its copy button
                // sits at the top of it. Once that top scrolls out of view
                // the button goes with it, so a second one is drawn pinned to
                // whatever part of the box is still on screen.
                let box_rect = block.response.rect;
                let clip = ui.clip_rect();
                let visible = box_rect.intersect(clip);
                if box_rect.top() < clip.top() - 1.0 && visible.height() > 28.0 {
                    // Wide enough for "copied", the longer of the two words
                    // the button shows.
                    let size = egui::vec2(60.0, 20.0);
                    let pos =
                        egui::pos2(visible.right() - size.x - 6.0, visible.top() + 6.0);
                    let rect = egui::Rect::from_min_size(pos, size);
                    // A child ui instead of ui.put: put moves the reply's cursor
                    // to the pinned button, so everything drawn after the code
                    // block lands on top of it and the content height changes
                    // every frame, which the reply area answers by re-sticking
                    // to a new bottom. A child ui draws and senses without
                    // taking space in the parent.
                    let mut pinned = ui.new_child(
                        egui::UiBuilder::new().max_rect(rect).layout(
                            egui::Layout::centered_and_justified(egui::Direction::TopDown),
                        ),
                    );
                    copy_button(&mut pinned, &code);
                }
            }
        }
    }
}

/// The memory section as a card of its own, for a reply with no other text:
/// a slightly blue fill, the word memory in the blue the websearch head
/// uses, and the section's text under it.
fn draw_memory_block(ui: &mut egui::Ui, memory: &str) {
    let mono = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Monospace)
        .map(|font| font.size)
        .unwrap_or(app_core::settings::FONT_SIZE_DEFAULT);
    egui::Frame::NONE
        .fill(theme::MEMORY_BG)
        .stroke(egui::Stroke::new(1.0, theme::LINE2))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    theme::caption(ui, "memory", theme::WEB);
                });
            ui.separator();
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(CODE_PAD, 8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    selectable_label(
                        ui,
                        egui::Label::new(
                            egui::RichText::new(memory.to_string())
                                .monospace()
                                .size(mono * REPLY_FONT_SCALE)
                                .color(theme::FG),
                        )
                        .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                });
        });
}

/// Draws reply prose with each pair of backticks and what is between them
/// read as an inline code span: monospace, on a tinted background, ticks
/// removed. A single unmatched tick is drawn as ordinary prose.
fn draw_inline_prose(ui: &mut egui::Ui, prose: &str, size: f32) {
    if !prose.contains('`') {
        selectable_label(
            ui,
            egui::Label::new(egui::RichText::new(prose).size(size))
                .wrap_mode(egui::TextWrapMode::Wrap),
        );
        return;
    }
    // Both families come from the style rather than FontId::proportional and
    // FontId::monospace: the theme puts every text style in the monospace
    // family, and asking for the proportional one by name would slip a
    // different typeface into the middle of a paragraph.
    let body_family = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|font| font.family.clone())
        .unwrap_or(egui::FontFamily::Monospace);
    let mono_family = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Monospace)
        .map(|font| font.family.clone())
        .unwrap_or(egui::FontFamily::Monospace);
    let body_font = egui::FontId::new(size, body_family);
    let mono_font = egui::FontId::new(size * 0.95, mono_family);
    let color = ui.visuals().text_color();
    let bg = theme::CODE;
    let mut job = egui::text::LayoutJob::default();
    let mut rest = prose;
    while let Some(start) = rest.find('`') {
        let Some(end_rel) = rest[start + 1..].find('`') else {
            break;
        };
        if start > 0 {
            job.append(
                &rest[..start],
                0.0,
                egui::TextFormat {
                    font_id: body_font.clone(),
                    color,
                    ..Default::default()
                },
            );
        }
        let code = &rest[start + 1..start + 1 + end_rel];
        job.append(
            code,
            0.0,
            egui::TextFormat {
                font_id: mono_font.clone(),
                color,
                background: bg,
                expand_bg: 2.0,
                ..Default::default()
            },
        );
        rest = &rest[start + 1 + end_rel + 1..];
    }
    if !rest.is_empty() {
        job.append(
            rest,
            0.0,
            egui::TextFormat {
                font_id: body_font,
                color,
                ..Default::default()
            },
        );
    }
    job.wrap.max_width = ui.available_width();
    selectable_label(ui, egui::Label::new(job));
}

/// Right-aligned chips for a sent message (main pane and history). Each chip
/// shows only the size; clicking opens the full text in the preview window.
pub(super) fn draw_sent_chips(
    ui: &mut egui::Ui,
    chips: &[String],
    preview: &mut Option<String>,
) {
    if chips.is_empty() {
        return;
    }
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
        // A chip is a hairline box, as the mock draws it, not egui's
        // selectable label: the highlight that one paints on hover is a
        // filled rectangle, and nothing on this page fills on hover.
        for i in (0..chips.len()).rev() {
            let n = chips[i].chars().count();
            let size = theme::small_size(ui);
            let label = egui::RichText::new(format!("pasted {n} chars"))
                .size(size)
                .color(theme::DIM);
            if ui
                .add(egui::Button::new(label).stroke(egui::Stroke::new(1.0, theme::LINE2)))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("click to preview")
                .clicked()
            {
                *preview = Some(chips[i].clone());
            }
        }
    });
}
