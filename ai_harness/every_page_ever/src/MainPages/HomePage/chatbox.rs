//! The composer: the chatbox itself, the chips above it, the paste handling
//! and the Enter key.

use eframe::egui;

use super::state::HomePageState;
use crate::ReusableComponents::theme;

/// A single paste at or above this many characters becomes a chip.
const PASTE_CHIP_CHARS: usize = 1000;
/// How much larger the chatbox text draws than the rest of the UI.
const CHATBOX_FONT_SCALE: f32 = 1.1;
/// Rows the chatbox starts at, before it grows or scrolls.
const CHATBOX_ROWS: usize = 8;
/// The tallest the chatbox text gets before it scrolls.
const CHATBOX_MAX_HEIGHT: f32 = 450.0;
/// Corner radius of the chatbox, in pixels.
const CHATBOX_RADIUS: u8 = 8;
/// How dark the right end of the box is next to the left: each colour
/// channel of theme::BG is scaled by this for the fade's right colour.
const CHATBOX_FADE_END: f32 = 0.8;

/// theme::BG with each channel scaled by `scale`, kept fully opaque. Scaling
/// alpha instead would only make the box see-through, and it would composite
/// back to the page colour, leaving no fade at all.
fn opaque_shade(scale: f32) -> egui::Color32 {
    let c = theme::BG;
    let ch = |v: u8| (v as f32 * scale).round().clamp(0.0, 255.0) as u8;
    egui::Color32::from_rgb(ch(c.r()), ch(c.g()), ch(c.b()))
}

/// The fade's two-colour texture, made once and kept in the context.
fn chatbox_gradient_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::new("chatbox_gradient_texture");
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return handle;
    }
    let image = egui::ColorImage::new(
        [2, 1],
        vec![theme::BG, opaque_shade(CHATBOX_FADE_END)],
    );
    let handle = ctx.load_texture(
        "chatbox_gradient",
        image,
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    handle
}

/// What the chatbox did with a press of Enter.
pub(super) enum ChatboxAction {
    /// Nothing to send.
    None,
    /// Enter with text and the app idle: send it.
    Send(String),
    /// Enter while the app is busy: hold the text and any chips so they ride
    /// along with the next result. The stream keeps running and no request
    /// starts.
    Hold(String, Vec<String>),
    /// Enter or the send button on an empty box with the app idle: send the
    /// held note as the message itself. `Controller::send_held_note` decides
    /// whether there is one to send and whether anything is waiting that it
    /// should ride along with instead.
    SendHeld,
}

/// The height the chatbox takes at its default size: the rows it asks for, in
/// its own font, plus the frame drawn around it. The bottom panel is held to
/// at least this, so the box gets its room on the first frame as well.
pub(super) fn chatbox_min_height(ui: &egui::Ui) -> f32 {
    let body = theme::body_size(ui);
    let font = egui::FontId::new(body * CHATBOX_FONT_SCALE, egui::FontFamily::Monospace);
    let row = ui.fonts_mut(|f| f.row_height(&font)) + ui.spacing().extra_text_line_spacing;
    // Room for the box's inner margin and the frame around it.
    row * CHATBOX_ROWS as f32 + 24.0
}

/// Returns the message when the user pressed Enter in the box.
pub(super) fn chatbox(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    busy: bool,
    has_turns: bool,
) -> ChatboxAction {
    let id = egui::Id::new("chatbox_input");
    if state.focus_chatbox {
        ui.ctx().memory_mut(|m| m.request_focus(id));
        state.focus_chatbox = false;
    }
    // A big paste becomes a chip instead of going into the text. Intercept
    // the event before the TextEdit sees it.
    if ui.ctx().memory(|m| m.has_focus(id)) {
        let pasted = ui.ctx().input_mut(|i| {
            let mut taken = None;
            i.events.retain(|ev| match ev {
                egui::Event::Paste(text) => {
                    taken = Some(text.clone());
                    false
                }
                _ => true,
            });
            taken
        });
        if let Some(text) = pasted {
            // Trailing blank lines are noise, in the composer and in a chip
            // alike, so the paste is cut at its last visible character. A
            // paste that lands in the text gets one line break back, which
            // puts the caret on a fresh line instead of a stack of empty ones.
            let text = text.trim_end().to_string();
            if !text.is_empty() {
                if text.chars().count() >= PASTE_CHIP_CHARS {
                    state.pending_chips.push(text);
                } else {
                    state.input.push_str(&text);
                    state.input.push('\n');
                    // The paste is appended to the end of the text, so put
                    // the caret there too. Without this the caret stays where
                    // it was and the next keystroke lands in front of what
                    // was pasted.
                    let end = state.input.chars().count();
                    if let Some(mut edit) = egui::TextEdit::load_state(ui.ctx(), id) {
                        edit.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                            egui::text::CCursor::new(end),
                        )));
                        edit.store(ui.ctx(), id);
                    }
                }
            }
        }
    }
    // Bare Enter sends. The check refuses anything with a modifier held, so
    // Shift+Enter reaches the TextEdit and its own return_key breaks the line.
    // consume_key can't be used here: it ignores an extra Shift, which is why
    // Shift+Enter was sending the message.
    let enter = ui.ctx().memory(|m| m.has_focus(id))
        && ui.input_mut(|i| {
            let mut found = false;
            i.events.retain(|ev| match ev {
                egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.shift
                    && !modifiers.ctrl
                    && !modifiers.command
                    && !modifiers.alt =>
                {
                    found = true;
                    false
                }
                _ => true,
            });
            found
        });
    // Ctrl+Shift+Enter reads as Shift+Enter: the Ctrl is dropped so the
    // TextEdit's return_key (Modifiers::NONE + Enter) sees a plain Shift+Enter
    // and inserts the line break. That check does look at Ctrl, so without
    // this the key was matched by nobody and did nothing at all.
    if ui.ctx().memory(|m| m.has_focus(id)) {
        ui.input_mut(|i| {
            for ev in &mut i.events {
                if let egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } = ev
                {
                    if modifiers.shift && (modifiers.ctrl || modifiers.command) {
                        modifiers.ctrl = false;
                        modifiers.command = false;
                    }
                }
            }
        });
    }

    // The composer sits on the page's own background, the same colour the
    // reply is drawn on, so it reads as part of the page rather than a
    // darker well in the dock. Pastes sit on one wrapping row above the
    // text, each a small two-line card; the send button sits inside the
    // field at the right, and the hint runs under a hairline at the bottom.
    // The box is four fifths of the dock and sits in the middle of it.
    // A soft drop shadow under the box marks its edge, since the box has no
    // border in any state. The box itself fades left to right from the page
    // colour to a slightly darker one, clipped to its rounded corners; the
    // shadow's interior sits behind that opaque fade. The blur reaches half
    // its width past the rect on every side, so the shadow is shifted left
    // by that much: the right edge then has none of it, and the left gets
    // the full penumbra.
    const SHADOW_BLUR: u8 = 16;
    let shadow = egui::epaint::Shadow {
        offset: [-(SHADOW_BLUR as i8) / 2, 4],
        blur: SHADOW_BLUR,
        spread: 0,
        color: egui::Color32::from_black_alpha(64),
    };
    let frame = egui::Frame::NONE
        .fill(theme::BG)
        .stroke(egui::Stroke::new(1.0, theme::BG))
        .corner_radius(egui::CornerRadius::from(CHATBOX_RADIUS))
        .shadow(shadow)
        .inner_margin(egui::Margin::symmetric(12, 10));
    let mut send_clicked = false;
    let mut gradient_slot = None;
    // The bottom panel is held to the chatbox's floor height, so the box
    // itself fills that height instead of leaving a gap under the dock. The
    // frame's own insets are taken off here, so the floor is about the
    // content alone.
    let frame_content_min =
        (chatbox_min_height(ui) - frame.total_margin().sum().y).max(0.0);
    // The box is four fifths of the dock, centred in it. The width is set on
    // the content inside the frame, with the frame's own insets taken off.
    // The card gets a child ui of its own, laid out top-down, so its contents
    // stack from the top-left instead of running along the dock's row.
    let outer_width = (ui.available_width() * 0.8).max(0.0);
    let card_width = (outer_width - frame.total_margin().sum().x).max(0.0);
    let avail = ui.available_rect_before_wrap();
    let side = ((avail.width() - outer_width) * 0.5).max(0.0);
    let card_rect = egui::Rect::from_min_size(
        egui::pos2(avail.min.x + side, avail.min.y),
        egui::vec2(outer_width, avail.height()),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(card_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            let frame_response = frame.show(ui, |ui| {
                ui.set_min_width(card_width);
                ui.set_min_height(frame_content_min);
                // Reserve a paint slot for the box's fade. The frame put its
                // own background in the layer before running this closure, so
                // a shape written to this slot lands above the shadow and
                // under every child.
                gradient_slot = Some(ui.painter().add(egui::Shape::Noop));
        if !state.pending_chips.is_empty() {
            let mut remove: Option<usize> = None;
            let mut preview: Option<usize> = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                for (i, chip) in state.pending_chips.iter().enumerate() {
                    let n = chip.chars().count();
                    let name_size = theme::small_size(ui);
                    let count_size = theme::tiny_size(ui);
                    egui::Frame::NONE
                        .fill(theme::CARD)
                        .stroke(egui::Stroke::new(1.0, theme::LINE2))
                        .corner_radius(egui::CornerRadius::from(7))
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                let body = ui
                                    .vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new("pasted")
                                                    .size(name_size)
                                                    .color(theme::FG),
                                            )
                                            .selectable(false),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(format!("{n} chars"))
                                                    .size(count_size)
                                                    .color(theme::FAINT),
                                            )
                                            .selectable(false),
                                        );
                                    })
                                    .response;
                                if ui
                                    .interact(
                                        body.rect,
                                        ui.id().with(("chip_preview", i)),
                                        egui::Sense::click(),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text("click to preview")
                                    .clicked()
                                {
                                    preview = Some(i);
                                }
                                let x = egui::RichText::new("×")
                                    .size(name_size)
                                    .color(theme::FAINT);
                                if ui
                                    .add(egui::Button::new(x).frame(false))
                                    .on_hover_text("remove")
                                    .clicked()
                                {
                                    remove = Some(i);
                                }
                            });
                        });
                }
            });
            if let Some(i) = remove {
                state.pending_chips.remove(i);
            }
            if let Some(i) = preview {
                state.chip_preview = Some(state.pending_chips[i].clone());
            }
            ui.add_space(6.0);
        }
        // The send button's width plus the gap before it, taken off the text
        // field's width. The field comes first, top-aligned; the button sits
        // in a column of its own beside it, at the bottom of that column.
        const SEND_WIDTH: f32 = 68.0;
        const SEND_GAP: f32 = 8.0;
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = SEND_GAP;
            let text_width = (ui.available_width() - SEND_WIDTH - SEND_GAP).max(0.0);
            let text_region = ui.allocate_ui_with_layout(
                egui::vec2(text_width, CHATBOX_MAX_HEIGHT),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_width(text_width);
                    egui::ScrollArea::vertical()
                        .id_salt("chatbox_scroll")
                        .max_height(CHATBOX_MAX_HEIGHT)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            // The composer reads a little larger than the UI,
                            // so what is being written stands out from the
                            // reply above it. Taken from the current style, so
                            // it follows the font size setting.
                            let body = theme::body_size(ui);
                            ui.add(
                                egui::TextEdit::multiline(&mut state.input)
                                    .id(id)
                                    .desired_rows(CHATBOX_ROWS)
                                    .desired_width(f32::INFINITY)
                                    .font(egui::FontId::new(
                                        body * CHATBOX_FONT_SCALE,
                                        egui::FontFamily::Monospace,
                                    ))
                                    .hint_text("Message DeepSeek")
                                    .frame(egui::Frame::NONE),
                            );
                        });
                },
            );
            // The requested height is only a ceiling: the scope advances the
            // cursor by what the text actually used, so the column beside it
            // is just as tall as the field on screen.
            let text_height = text_region.response.rect.height();
            ui.allocate_ui_with_layout(
                egui::vec2(SEND_WIDTH, text_height),
                egui::Layout::bottom_up(egui::Align::Max),
                |ui| {
                    let send_size = theme::tiny_size(ui);
                    let send = egui::Button::new(
                        egui::RichText::new("enter ⏎").size(send_size).color(theme::DIM),
                    )
                    .stroke(egui::Stroke::new(1.0, theme::LINE2))
                    .corner_radius(egui::CornerRadius::from(5))
                    .min_size(egui::vec2(SEND_WIDTH, 0.0));
                    if ui.add(send).clicked() {
                        send_clicked = true;
                    }
                },
            );
        });
        // The hint is only for an empty chat: once there are turns the
        // composer's own look says enough.
        if !has_turns {
            ui.add_space(4.0);
            ui.separator();
            let hint_size = theme::tiny_size(ui);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(
                        "enter send · shift+enter newline · paste 1000+ chars becomes a card",
                    )
                    .size(hint_size)
                    .color(theme::FAINT),
                )
                .selectable(false),
            );
        }
            });
            // The fade goes into the reserved slot now that the box's final
            // rect is known. The uv is inset because the sampler reads texel
            // centres: 0..1 over a two-texel texture would leave the outer
            // quarters flat and squeeze the fade into the middle half.
            let box_rect = frame_response.response.rect;
            match gradient_slot {
                Some(slot) => {
                    let uv = egui::Rect::from_min_max(
                        egui::pos2(0.25, 0.0),
                        egui::pos2(0.75, 1.0),
                    );
                    let shape = egui::epaint::RectShape::filled(
                        box_rect,
                        egui::CornerRadius::from(CHATBOX_RADIUS),
                        egui::Color32::WHITE,
                    )
                    .with_texture(chatbox_gradient_texture(ui.ctx()).id(), uv);
                    ui.painter().set(slot, egui::Shape::Rect(shape));
                }
                None => app_core::log::note(
                    "chatbox",
                    "gradient slot was not reserved; the box fade is skipped",
                ),
            }
        },
    );

    let can_send = !state.input.trim().is_empty() || !state.pending_chips.is_empty();
    if (enter || send_clicked) && can_send {
        if busy {
            // Nothing is sent while the app is busy, so the text and any
            // chips are held rather than dropped: they go out with whatever
            // the app sends to the model next. Taking both empties the
            // composer.
            return ChatboxAction::Hold(
                std::mem::take(&mut state.input),
                std::mem::take(&mut state.pending_chips),
            );
        }
        return ChatboxAction::Send(std::mem::take(&mut state.input));
    }
    // Enter on an empty box sends the held note: the note is what rides
    // along with a result, so with nothing running and no result coming it
    // goes as a message of its own.
    if (enter || send_clicked) && !busy {
        return ChatboxAction::SendHeld;
    }
    ChatboxAction::None
}

