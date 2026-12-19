//! The pending block: the one thing the model proposed that the user has to
//! approve or deny. It fills the central pane while it exists.

use app_core::controller::Controller;
use app_core::reply::Reply;
use eframe::egui;

use super::held_note::{append_to_deny_reason, draw_held_note};
use super::reply_area::{STAGE_X, STAGE_Y};
use super::state::HomePageState;
use crate::ReusableComponents::theme;

/// The body's cap, as the layout doc sets it.
const BODY_CAP: f32 = 180.0;

/// One of the model's notes around the command, as its own quote: a line
/// down the left edge and the text beside it, so the eye lands on it before
/// the command instead of taking it for part of the same block.
fn draw_side_note(ui: &mut egui::Ui, text: &str) {
    let size = theme::small_size(ui);
    let response = egui::Frame::NONE
        .fill(theme::SEL)
        .inner_margin(egui::Margin {
            left: 10,
            right: 8,
            top: 6,
            bottom: 6,
        })
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(text).size(size).color(theme::DIM))
                    .wrap_mode(egui::TextWrapMode::Wrap),
            );
        })
        .response;
    let rect = response.rect;
    ui.painter().vline(
        rect.left(),
        rect.y_range(),
        egui::Stroke::new(2.0, theme::LINE2),
    );
}

/// Splits a shell command at each `&&`, `||` and `|` so a chained command
/// draws one step per line. The operator stays at the end of the line it
/// closes, which is how a shell line continuation reads. An operator inside
/// single or double quotes is part of an argument, not a chain, so it is
/// left alone.
fn shell_display_lines(body: &str) -> String {
    let chars: Vec<char> = body.chars().collect();
    let mut out = String::with_capacity(body.len() + 8);
    let mut quote: Option<char> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = quote {
            out.push(c);
            if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == '\'' || c == '"' {
            quote = Some(c);
            out.push(c);
            i += 1;
            continue;
        }
        let op: Option<&str> = match (c, chars.get(i + 1)) {
            ('&', Some('&')) => Some("&&"),
            ('|', Some('|')) => Some("||"),
            ('|', _) => Some("|"),
            _ => None,
        };
        if let Some(op) = op {
            out.push_str(op);
            i += op.len();
            // The space after the operator would indent the next line by
            // one and read as a mistake once it starts the line.
            while i < chars.len() && chars[i] == ' ' {
                i += 1;
            }
            out.push('\n');
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

pub(super) fn draw_pending(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
    pending: &Reply,
    header: Option<&str>,
    footer: Option<&str>,
) {
    let (title, body, accent, is_shell) = match pending {
        Reply::Zap(b) => ("Zap", b.as_str(), theme::ZAP, false),
        Reply::Shell(b) => ("Shell", b.as_str(), theme::SHELL, true),
        Reply::ProposePreApprove(b) => {
            let cmd = b.trim();
            let is_dup = controller
                .pre_approved()
                .iter()
                .any(|c| c.as_str() == cmd);
            if is_dup {
                ("Pre-approve", b.as_str(), theme::AMBER, false)
            } else {
                ("Pre-approve", b.as_str(), theme::SHELL, false)
            }
        }
        Reply::WebSearch(prompt) => ("Web search", prompt.as_str(), theme::WEB, false),
        _ => return,
    };
    // The block is a card: a head strip naming the type, a body holding the
    // command, a foot strip holding the buttons, hairlines between them. It
    // sits at the top of the pane in the same inset the reply uses and is
    // sized to what it holds. Stretched to the whole pane it read as broken:
    // the command stranded at the top and the buttons at the very bottom of
    // the window, with a wall of empty card between them.
    egui::Frame::NONE
        .inner_margin(egui::Margin {
            left: STAGE_X,
            right: STAGE_X,
            top: STAGE_Y,
            bottom: STAGE_Y,
        })
        .show(ui, |ui| {
            let mut frame = theme::card();
            frame.stroke = egui::Stroke::new(1.0, theme::LINE2);
            frame.show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                draw_pending_head(ui, title, accent, is_shell);
                ui.separator();
                draw_pending_body(ui, body, header, footer, is_shell);
                ui.separator();
                draw_pending_foot(ui, state, controller);
            });
        });
}

/// How much larger the Zap and Shell heads read than every other head in
/// the app. Their two are the commands the user acts on; the rest name a
/// thing that has no buttons.
const HEAD_SCALE: f32 = 1.35;
/// The shell icon's side.
const HEAD_ICON: f32 = 32.0;

/// The head strip: the block's type in the small spaced capitals, tinted to
/// its accent. A zap reads larger than the rest, and a shell draws its icon
/// alone at HEAD_ICON, with no word beside it.
fn draw_pending_head(ui: &mut egui::Ui, title: &str, accent: egui::Color32, is_shell: bool) {
    let size = if title == "Zap" {
        theme::body_size(ui) * HEAD_SCALE
    } else {
        theme::tiny_size(ui)
    };
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                if is_shell {
                    ui.add(
                        egui::Image::new(egui::ImageSource::Bytes {
                            uri: "bytes://shell.png".into(),
                            bytes: egui::load::Bytes::Static(include_bytes!(concat!(
                                env!("CARGO_MANIFEST_DIR"),
                                "/assets/shell.png"
                            ))),
                        })
                        .fit_to_exact_size(egui::vec2(HEAD_ICON, HEAD_ICON))
                        .tint(accent),
                    );
                } else {
                    theme::caption_at(ui, title, accent, size);
                }
            });
        });
}

/// The body: the model's note above the command, the command itself, then
/// the note below it. Capped and scrolled, so a long command can't push the
/// buttons off the screen.
fn draw_pending_body(
    ui: &mut egui::Ui,
    body: &str,
    header: Option<&str>,
    footer: Option<&str>,
    is_shell: bool,
) {
    egui::ScrollArea::vertical()
        .id_salt("pending_contents_scroll")
        .max_height(BODY_CAP)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let inset = egui::Margin::symmetric(10, 8);
            if let Some(h) = header {
                if !h.trim().is_empty() {
                    egui::Frame::NONE.inner_margin(inset).show(ui, |ui| {
                        draw_side_note(ui, h);
                    });
                }
            }
            egui::Frame::NONE.inner_margin(inset).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let size = theme::small_size(ui);
                // A shell command split at its `&&`, `||` and `|` reads as
                // steps, one per line. What runs is still `body` unchanged.
                let shown = if is_shell {
                    shell_display_lines(body)
                } else {
                    body.to_string()
                };
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(shown)
                            .size(size)
                            .monospace()
                            .color(theme::FG),
                    )
                    .wrap_mode(egui::TextWrapMode::Wrap),
                );
            });
            if let Some(f) = footer {
                if !f.trim().is_empty() {
                    egui::Frame::NONE.inner_margin(inset).show(ui, |ui| {
                        draw_side_note(ui, f);
                    });
                }
            }
        });
}

/// The foot strip: the note that will ride along with the approval, then
/// Approve and Deny at the right, or the reason box once Deny is pressed.
fn draw_pending_foot(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
) {
    let size = theme::small_size(ui);
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            if state.deny_reason_open {
                ui.horizontal(|ui| {
                    let reason_id = egui::Id::new("deny_reason_input");
                    let enter = ui.ctx().memory(|m| m.has_focus(reason_id))
                        && ui
                            .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                    ui.label(
                        egui::RichText::new("reason (optional)")
                            .size(size)
                            .color(theme::DIM),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut state.deny_reason)
                            .id(reason_id)
                            .desired_width(f32::INFINITY)
                            .hint_text("Enter or Ctrl+Space to send, Esc to cancel"),
                    );
                    if state.deny_reason_needs_focus {
                        resp.request_focus();
                        state.deny_reason_needs_focus = false;
                    }
                    // Enter and Esc are the keys the deny box has always
                    // answered to; nothing here adds a click target.
                    if enter {
                        let reason = std::mem::take(&mut state.deny_reason);
                        state.deny_reason_open = false;
                        controller.deny_pending_with_reason(&reason);
                        state.focus_chatbox = true;
                    }
                });
                return;
            }
            if !state.input.trim().is_empty() {
                draw_held_note(
                    ui,
                    state.input.trim(),
                    &[],
                    "will be appended to whatever you approve",
                    false,
                );
                ui.add_space(6.0);
            }
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let approve = egui::Button::new(
                        egui::RichText::new("approve").size(size).color(theme::FG),
                    )
                    .stroke(egui::Stroke::new(1.0, theme::LINE2));
                    let deny = egui::Button::new(
                        egui::RichText::new("deny").size(size).color(theme::DIM),
                    )
                    .stroke(egui::Stroke::new(1.0, theme::LINE2));
                    if ui.add(approve).clicked() {
                        let note = std::mem::take(&mut state.input);
                        controller.approve_pending(note);
                        state.focus_chatbox = true;
                    }
                    if ui.add(deny).clicked() {
                        state.deny_reason_open = true;
                        state.deny_reason_needs_focus = true;
                        state.deny_reason.clear();
                        append_to_deny_reason(state);
                    }
                });
            });
        });
}

/// A zap result the user decided on: denied or cancelled. It waits here with a
/// field for a reason, because the model needs to hear why, and the app must
/// not answer on the user's behalf.
pub(super) fn draw_held_zap_report(
    ui: &mut egui::Ui,
    state: &mut HomePageState,
    controller: &mut Controller,
    label: &str,
    text: &str,
) {
    let size = theme::small_size(ui);
    let mut frame = theme::card();
    frame.stroke = egui::Stroke::new(1.0, theme::AMBER);
    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                theme::caption(ui, label, theme::AMBER);
            });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("held_zap_report_scroll")
            .max_height(120.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(text)
                                    .size(size)
                                    .monospace()
                                    .color(theme::DIM),
                            )
                            .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    });
            });
        ui.separator();
        let note_id = egui::Id::new("held_zap_note_input");
        let enter = ui.ctx().memory(|m| m.has_focus(note_id))
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        // The field takes the caret as the report appears, so the reason can
        // be typed without clicking. `zap_note_armed` keeps it from stealing
        // focus back on every frame.
        let mut send = false;
        let mut send_bare = false;
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("reason (optional)")
                            .size(size)
                            .color(theme::DIM),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut state.zap_note)
                            .id(note_id)
                            .desired_width(f32::INFINITY)
                            .hint_text("Enter or Ctrl+Space to send, Esc to send without"),
                    );
                    if !state.zap_note_armed {
                        resp.request_focus();
                        state.zap_note_armed = true;
                    }
                    let dismiss = egui::Button::new(
                        egui::RichText::new("dismiss").size(size).color(theme::DIM),
                    )
                    .stroke(egui::Stroke::new(1.0, theme::LINE2));
                    let send_button = egui::Button::new(
                        egui::RichText::new("send").size(size).color(theme::FG),
                    )
                    .stroke(egui::Stroke::new(1.0, theme::LINE2));
                    if ui.add(dismiss).clicked() {
                        send_bare = true;
                    }
                    if ui.add(send_button).clicked() {
                        send = true;
                    }
                });
            });
        if enter {
            send = true;
        }
        if send || send_bare {
            let note = if send {
                std::mem::take(&mut state.zap_note)
            } else {
                String::new()
            };
            // Cleared either way, so a note can't ride along with a later,
            // unrelated send.
            state.zap_note.clear();
            state.zap_note_armed = false;
            controller.send_held_zap_report(note);
            state.focus_chatbox = true;
        }
    });
}