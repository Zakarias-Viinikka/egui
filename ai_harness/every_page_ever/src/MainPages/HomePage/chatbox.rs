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

    // The composer is its own frame: a darker fill than the dock, a hairline
    // border, and nothing rounded. It brightens its edge while it holds the
    // caret, which is the only thing on the page that changes on focus.
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    let mut frame = egui::Frame::NONE
        .fill(theme::FIELD)
        .stroke(egui::Stroke::new(
            1.0,
            if focused { theme::DIM } else { theme::LINE2 },
        ))
        .inner_margin(egui::Margin::same(6));
    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        if !state.pending_chips.is_empty() {
            let mut remove: Option<usize> = None;
            let mut preview: Option<usize> = None;
            ui.horizontal_wrapped(|ui| {
                for (i, chip) in state.pending_chips.iter().enumerate() {
                    let n = chip.chars().count();
                    let size = theme::tiny_size(ui);
                    let text = egui::RichText::new(format!("pasted {n} chars"))
                        .size(size)
                        .color(theme::DIM);
                    let chip_response = ui
                        .add(
                            egui::Button::new(text)
                                .stroke(egui::Stroke::new(1.0, theme::LINE2)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("click to preview");
                    if chip_response.clicked() {
                        preview = Some(i);
                    }
                    let x = egui::RichText::new("×").size(size).color(theme::FAINT);
                    if ui
                        .add(egui::Button::new(x).frame(false))
                        .on_hover_text("remove")
                        .clicked()
                    {
                        remove = Some(i);
                    }
                }
            });
            if let Some(i) = remove {
                state.pending_chips.remove(i);
            }
            if let Some(i) = preview {
                state.chip_preview = Some(state.pending_chips[i].clone());
            }
            ui.add_space(4.0);
        }
        egui::ScrollArea::vertical()
            .id_salt("chatbox_scroll")
            .max_height(450.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                // The composer reads a little larger than the UI, so what is
                // being written stands out from the reply above it. Taken from
                // the current style, so it follows the font size setting.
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
    });

    let can_send = !state.input.trim().is_empty() || !state.pending_chips.is_empty();
    if enter && can_send {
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
    ChatboxAction::None
}