//! Drawing reply text: fenced code blocks in their own box, prose with inline
//! code spans. Used by the main pane and the history view alike.

use eframe::egui;

/// How much larger the model's reply draws than the rest of the UI. Read from
/// the current style, so it follows the font size setting.
const REPLY_FONT_SCALE: f32 = 1.15;

/// Draws reply text, giving fenced code blocks their own box: monospaced,
/// the language named above it, and wrapped rather than scrolled sideways.
pub(super) fn draw_reply_text(ui: &mut egui::Ui, text: &str) {
    let body = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|font| font.size)
        .unwrap_or(app_core::settings::FONT_SIZE_DEFAULT);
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
                let mut frame = egui::Frame::group(ui.style());
                frame.fill = egui::Color32::from_rgb(26, 28, 34);
                frame.stroke = egui::Stroke::new(1.0, egui::Color32::from_gray(80));
                let block = frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if !lang.is_empty() {
                            ui.weak(egui::RichText::new(&lang).small());
                        }
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.small_button("copy").clicked() {
                                    ui.ctx().copy_text(code.clone());
                                }
                            },
                        );
                    });
                    // Wrapped rather than scrolled sideways: a long line in a
                    // reply ran off the right edge and could only be read by
                    // dragging the block. Alignment of code is worth less than
                    // being able to read it.
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(code.clone())
                                .monospace()
                                .size(mono * REPLY_FONT_SCALE),
                        )
                        .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                });
                // The box can be taller than the window, and its copy button
                // sits at the top of it. Once that top scrolls out of view
                // the button goes with it, so a second one is drawn pinned to
                // whatever part of the box is still on screen.
                let box_rect = block.response.rect;
                let clip = ui.clip_rect();
                let visible = box_rect.intersect(clip);
                if box_rect.top() < clip.top() - 1.0 && visible.height() > 28.0 {
                    let size = egui::vec2(44.0, 20.0);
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
                    let button =
                        egui::Button::new(egui::RichText::new("copy").small()).small();
                    if pinned.add(button).clicked() {
                        ui.ctx().copy_text(code.clone());
                    }
                }
            }
        }
    }
}

/// Draws reply prose with each pair of backticks and what is between them
/// read as an inline code span: monospace, on a tinted background, ticks
/// removed. A single unmatched tick is drawn as ordinary prose.
fn draw_inline_prose(ui: &mut egui::Ui, prose: &str, size: f32) {
    if !prose.contains('`') {
        ui.add(
            egui::Label::new(egui::RichText::new(prose).size(size))
                .wrap_mode(egui::TextWrapMode::Wrap),
        );
        return;
    }
    let body_font = egui::FontId::proportional(size);
    let mono_font = egui::FontId::monospace(size * 0.95);
    let color = ui.visuals().text_color();
    let bg = egui::Color32::from_rgb(44, 48, 56);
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
    ui.add(egui::Label::new(job));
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
        for i in (0..chips.len()).rev() {
            let n = chips[i].chars().count();
            if ui
                .selectable_label(false, format!("pasted {n} chars"))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("click to preview")
                .clicked()
            {
                *preview = Some(chips[i].clone());
            }
        }
    });
}
