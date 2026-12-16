//! The terminal look, taken from html/page3: one near-black background, a
//! slightly lighter panel, hairlines between everything, hard edges and
//! monospace text. Every colour the UI draws with comes from here.
//!
//! Colour that carries meaning stays legible: an error is red, a waiting tab
//! is red, a running shell reads as running. Everything decorative is grey.

use eframe::egui;

/// The page background. Not near-black: near-white text on near-black glares,
/// and this page is read for long stretches rather than glanced at. The whole
/// surface sits a step up from the mock so the text sits a step down.
pub const BG: egui::Color32 = egui::Color32::from_rgb(0x13, 0x15, 0x18);
/// Panels inside the background: the sidebar, the bottom dock, windows.
pub const PANEL: egui::Color32 = egui::Color32::from_rgb(0x17, 0x19, 0x1c);
/// A block's body.
pub const CARD: egui::Color32 = egui::Color32::from_rgb(0x1a, 0x1d, 0x20);
/// Text fields and the composer, darker than everything else.
pub const FIELD: egui::Color32 = egui::Color32::from_rgb(0x0b, 0x0d, 0x0f);
pub const HOVER: egui::Color32 = egui::Color32::from_rgb(0x1e, 0x21, 0x24);
pub const SEL: egui::Color32 = egui::Color32::from_rgb(0x24, 0x28, 0x2c);
pub const FG: egui::Color32 = egui::Color32::from_rgb(0xba, 0xba, 0xba);
pub const DIM: egui::Color32 = egui::Color32::from_rgb(0x9b, 0xa1, 0xa8);
pub const FAINT: egui::Color32 = egui::Color32::from_rgb(0x7a, 0x81, 0x8a);
pub const LINE: egui::Color32 = egui::Color32::from_rgb(0x28, 0x2c, 0x30);
pub const LINE2: egui::Color32 = egui::Color32::from_rgb(0x3a, 0x3f, 0x45);
pub const ZAP: egui::Color32 = egui::Color32::from_rgb(0x7f, 0xb6, 0xd9);
pub const SHELL: egui::Color32 = egui::Color32::from_rgb(0xbf, 0xa1, 0x7c);
pub const WEB: egui::Color32 = egui::Color32::from_rgb(0x9a, 0x9a, 0xc2);
pub const RED: egui::Color32 = egui::Color32::from_rgb(0xb8, 0x73, 0x73);
pub const AMBER: egui::Color32 = egui::Color32::from_rgb(0xbf, 0xa7, 0x7a);
/// Shell output reads a little lighter than dim, so a wall of it stays legible.
pub const SHELL_TEXT: egui::Color32 = egui::Color32::from_rgb(0xb9, 0xc2, 0xcc);
/// A subagent row and the stats window's numbers: a muted blue-grey.
pub const SUBAGENT: egui::Color32 = egui::Color32::from_rgb(0x8d, 0xa4, 0xb8);

/// Smaller text, as a fraction of the UI font size.
const SMALL: f32 = 0.92;
const TINY: f32 = 0.82;

/// Puts the blank and the type into every style. Called once per frame, but
/// only writes when the style is still egui's own.
pub fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        if style.visuals.dark_mode && style.visuals.panel_fill == BG {
            // Nothing to do beyond keeping the type in the display font.
        } else {
            let v = &mut style.visuals;
            v.dark_mode = true;
            v.panel_fill = BG;
            v.window_fill = PANEL;
            v.extreme_bg_color = FIELD;
            v.text_edit_bg_color = Some(FIELD);
            v.code_bg_color = LINE;
            v.faint_bg_color = HOVER;
            v.override_text_color = Some(FG);
            v.weak_text_color = Some(DIM);
            v.hyperlink_color = DIM;
            v.warn_fg_color = AMBER;
            v.error_fg_color = RED;
            // Hard edges everywhere.
            v.window_corner_radius = egui::CornerRadius::ZERO;
            v.menu_corner_radius = egui::CornerRadius::ZERO;
            v.window_stroke = egui::Stroke::new(1.0, LINE2);
            v.window_shadow = egui::epaint::Shadow::NONE;
            v.popup_shadow = egui::epaint::Shadow::NONE;
            v.button_frame = true;
            v.striped = false;
            v.slider_trailing_fill = false;
            v.selection = egui::style::Selection {
                bg_fill: LINE2,
                stroke: egui::Stroke::new(1.0, DIM),
            };
            let w = &mut v.widgets;
            w.noninteractive.bg_fill = CARD;
            w.noninteractive.weak_bg_fill = CARD;
            w.noninteractive.bg_stroke = egui::Stroke::new(1.0, LINE);
            w.noninteractive.fg_stroke = egui::Stroke::new(1.0, DIM);
            w.noninteractive.corner_radius = egui::CornerRadius::ZERO;
            w.noninteractive.expansion = 0.0;
            w.inactive.bg_fill = CARD;
            w.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
            w.inactive.bg_stroke = egui::Stroke::new(1.0, LINE2);
            w.inactive.fg_stroke = egui::Stroke::new(1.0, FG);
            w.inactive.corner_radius = egui::CornerRadius::ZERO;
            w.inactive.expansion = 0.0;
            w.hovered.bg_fill = HOVER;
            w.hovered.weak_bg_fill = HOVER;
            w.hovered.bg_stroke = egui::Stroke::new(1.0, DIM);
            w.hovered.fg_stroke = egui::Stroke::new(1.0, FG);
            w.hovered.corner_radius = egui::CornerRadius::ZERO;
            w.hovered.expansion = 0.0;
            w.active.bg_fill = SEL;
            w.active.weak_bg_fill = SEL;
            w.active.bg_stroke = egui::Stroke::new(1.0, LINE2);
            w.active.fg_stroke = egui::Stroke::new(1.0, FG);
            w.active.corner_radius = egui::CornerRadius::ZERO;
            w.active.expansion = 0.0;
            w.open.bg_fill = SEL;
            w.open.weak_bg_fill = SEL;
            w.open.bg_stroke = egui::Stroke::new(1.0, LINE2);
            w.open.fg_stroke = egui::Stroke::new(1.0, FG);
            w.open.corner_radius = egui::CornerRadius::ZERO;
            w.open.expansion = 0.0;
        }
        for font in [
            egui::TextStyle::Body,
            egui::TextStyle::Button,
            egui::TextStyle::Small,
            egui::TextStyle::Heading,
            egui::TextStyle::Monospace,
        ] {
            if let Some(existing) = style.text_styles.get(&font) {
                if existing.family != egui::FontFamily::Monospace {
                    style.text_styles.insert(
                        font,
                        egui::FontId::new(existing.size, egui::FontFamily::Monospace),
                    );
                }
            }
        }
    });
}

/// The UI font size, as the style currently has it.
pub fn body_size(ui: &egui::Ui) -> f32 {
    ui.style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|font| font.size)
        .unwrap_or(app_core::settings::FONT_SIZE_DEFAULT)
}

pub fn small_size(ui: &egui::Ui) -> f32 {
    body_size(ui) * SMALL
}

pub fn tiny_size(ui: &egui::Ui) -> f32 {
    body_size(ui) * TINY
}

/// A structural label: small, uppercase, spaced out, grey.
pub fn section(ui: &mut egui::Ui, text: &str) -> egui::Response {
    caption(ui, text, FAINT)
}

/// The same label in a colour the caller picks, for one that names a thing.
pub fn caption(ui: &mut egui::Ui, text: &str, color: egui::Color32) -> egui::Response {
    caption_at(ui, text, color, tiny_size(ui))
}

/// The caption at a size the caller sets, for a label that has to read
/// larger than the rest.
pub fn caption_at(
    ui: &mut egui::Ui,
    text: &str,
    color: egui::Color32,
    size: f32,
) -> egui::Response {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(size)
            .extra_letter_spacing(size * 0.16)
            .color(color),
    )
}

/// A small filled square. Standing in for a spinner where the design wants
/// something still, and marking a block's head.
pub fn dot(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, egui::CornerRadius::ZERO, color);
}

/// The card's own fill pushed slightly toward an accent colour, for a block
/// that wants to read as its own kind without calling attention: a tenth of
/// the accent mixed into CARD.
pub fn tint(accent: egui::Color32) -> egui::Color32 {
    const MIX: f32 = 0.10;
    let mix = |base: u8, a: u8| -> u8 {
        (base as f32 + (a as f32 - base as f32) * MIX).round().clamp(0.0, 255.0) as u8
    };
    egui::Color32::from_rgb(
        mix(CARD.r(), accent.r()),
        mix(CARD.g(), accent.g()),
        mix(CARD.b(), accent.b()),
    )
}

/// A block: hairline edge, its own fill, nothing inside the border.
pub fn card() -> egui::Frame {
    egui::Frame::NONE
        .fill(CARD)
        .stroke(egui::Stroke::new(1.0, LINE2))
        .inner_margin(0)
}

/// The strip across the top of a block, naming what it is, with a hairline
/// under it.
pub fn card_head(ui: &mut egui::Ui, title: &str, color: egui::Color32) {
    card_head_with(ui, title, color, |_| {});
}

/// The same strip, with the caller drawing something at its right end.
pub fn card_head_with(
    ui: &mut egui::Ui,
    title: &str,
    color: egui::Color32,
    right: impl FnOnce(&mut egui::Ui),
) {
    card_head_with_fill(ui, title, color, CARD, right);
}

/// The same strip on a fill of the caller's choosing, for a card whose own
/// fill is tinted and would otherwise show a seam under its head.
pub fn card_head_with_fill(
    ui: &mut egui::Ui,
    title: &str,
    color: egui::Color32,
    fill: egui::Color32,
    right: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::NONE
        .fill(fill)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            // The width is read inside the frame, after its inset has been
            // taken off. A width measured outside and imposed in here adds
            // the inset on top of the pane and pushes the head, and the card
            // around it, past the right edge.
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                caption(ui, title, color);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
            });
        });
    ui.separator();
}

/// The head strip of a block whose work is still running: the square, the
/// name, and the dots after it. The square and the word together are what
/// make a running block read as running once the spinner is gone.
pub fn card_head_running(ui: &mut egui::Ui, title: &str, color: egui::Color32) {
    egui::Frame::NONE
        .fill(CARD)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                dot(ui, color);
                let text = format!("{title} {}", running_dots(ui.ctx()));
                caption(ui, &text, color);
            });
        });
    ui.separator();
}

/// A borderless button that reads as text until it is hovered.
pub fn link(ui: &mut egui::Ui, text: &str) -> egui::Response {
    link_color(ui, text, DIM)
}

/// The same button in a colour the caller picks, for one that has something
/// to report.
pub fn link_color(ui: &mut egui::Ui, text: &str, color: egui::Color32) -> egui::Response {
    let size = small_size(ui);
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(size).color(color)).frame(false),
    )
}

/// How long a copy button says "copied" after it is pressed.
const COPIED_SECS: f64 = 1.2;

/// Whether the copy button with this id was pressed a moment ago, so its
/// label can say so.
pub fn copied(ui: &egui::Ui, id: egui::Id) -> bool {
    let now = ui.input(|i| i.time);
    match ui.data(|d| d.get_temp::<f64>(id)) {
        Some(at) => now - at < COPIED_SECS,
        None => false,
    }
}

/// Records that the copy button with this id was pressed, and asks for one
/// more frame when the label has to change back on its own.
pub fn mark_copied(ctx: &egui::Context, id: egui::Id) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(id, now));
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(COPIED_SECS));
}

/// A rectangle drawn in short dashes. egui strokes are solid, so this paints
/// the four edges itself.
pub fn dashed_rect(ui: &egui::Ui, rect: egui::Rect, stroke: egui::Stroke) {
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
/// The tint behind an inline code span, a shade above the reply's own ground.
pub const CODE: egui::Color32 = egui::Color32::from_rgb(0x24, 0x28, 0x2d);
/// The list special block's accent: a dark blue-grey, a touch blue and not
/// bright, so it reads as its own thing without calling attention.
pub const MEMORY: egui::Color32 = egui::Color32::from_rgb(0x6f, 0x86, 0x96);
/// A confirmation that something was saved. Muted, like everything else, but
/// still readable as a good message rather than a grey one.
pub const OK: egui::Color32 = egui::Color32::from_rgb(0x8f, 0xae, 0x91);

/// Whether a running marker is lit this instant, for a marker that blinks
/// rather than moving. Between lighting and darkening nothing else would
/// wake the frame, so it asks for the next repaint itself.
pub fn blink_on(ctx: &egui::Context) -> bool {
    const HALF_SECS: f64 = 0.55;
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
    ((ctx.input(|i| i.time) / HALF_SECS) as usize) % 2 == 0
}

/// The dots after a label whose work is still running: none, then one, then
/// two, then three, on a slow cycle, so each pass starts from nothing. The
/// restyle took the motion out of the page on
/// purpose, so this is the one place it comes back: a word that never
/// changes gives no sign that a stream is still alive. Asks for a repaint,
/// since nothing else would wake the frame while it waits.
pub fn running_dots(ctx: &egui::Context) -> &'static str {
    const FRAMES: [&str; 4] = ["", ".", ". .", ". . ."];
    const STEP_SECS: f64 = 0.45;
    let step = (ctx.input(|i| i.time) / STEP_SECS) as usize % FRAMES.len();
    ctx.request_repaint_after(std::time::Duration::from_millis(450));
    FRAMES[step]
}
