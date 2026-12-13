//! The pending block: the one thing the model proposed that the user has to
//! approve or deny. It fills the central pane while it exists.

use app_core::controller::Controller;
use app_core::reply::Reply;
use eframe::egui;

use super::held_note::{append_to_deny_reason, draw_held_note};
use super::state::HomePageState;

/// One of the model's notes around the command: its own box, a lighter
/// background, an accent edge and room inside, so the eye lands on it
/// before the command instead of taking it for part of the same block.
fn draw_side_note(ui: &mut egui::Ui, text: &str) {
    let mut frame = egui::Frame::group(ui.style());
    frame.fill = egui::Color32::from_rgb(40, 46, 58);
    frame.stroke = egui::Stroke::new(1.5, egui::Color32::from_rgb(110, 150, 200));
    frame.inner_margin = egui::Margin::same(8);
    frame.show(ui, |ui| {
        ui.add(egui::Label::new(text.to_string()).wrap_mode(egui::TextWrapMode::Wrap));
    });
}

/// Splits a shell command at each `&&` so a chained command draws one step
/// per line. The `&&` stays at the end of the line it closes, which is how
/// a shell line continuation reads. A `&&` inside single or double quotes
/// is part of an argument, not a chain, so it is left alone.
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
        if c == '&' && chars.get(i + 1) == Some(&'&') {
            out.push_str("&&");
            i += 2;
            // The space after `&&` would indent the next line by one and
            // read as a mistake once it starts the line.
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
    let (title, body, accent, fill, is_shell) = match pending {
        Reply::Zap(b) => (
            "Zap",
            b.as_str(),
            egui::Color32::from_rgb(140, 200, 240),
            egui::Color32::from_rgb(28, 38, 50),
            false,
        ),
        Reply::Shell(b) => (
            "Shell",
            b.as_str(),
            egui::Color32::from_rgb(220, 180, 120),
            egui::Color32::from_rgb(46, 38, 26),
            true,
        ),
        Reply::ProposePreApprove(b) => {
            let cmd = b.trim();
            let is_dup = controller
                .pre_approved()
                .iter()
                .any(|c| c.as_str() == cmd);
            if is_dup {
                (
                    "Pre-approve",
                    b.as_str(),
                    egui::Color32::from_rgb(220, 180, 120),
                    egui::Color32::from_rgb(46, 38, 26),
                    false,
                )
            } else {
                (
                    "Pre-approve",
                    b.as_str(),
                    egui::Color32::from_rgb(140, 220, 140),
                    egui::Color32::from_rgb(26, 44, 30),
                    false,
                )
            }
        }
        Reply::WebSearch(prompt) => (
            "Web search",
            prompt.as_str(),
            egui::Color32::from_rgb(160, 200, 255),
            egui::Color32::from_rgb(24, 32, 46),
            false,
        ),
        _ => return,
    };
    let mut frame = egui::Frame::group(ui.style());
    frame.stroke = egui::Stroke::new(1.5, accent);
    frame.fill = fill;
    frame.show(ui, |ui| {
        ui.set_min_height(ui.available_height());
        ui.set_max_height(ui.available_height());
        ui.vertical_centered(|ui| {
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
                        .fit_to_exact_size(egui::vec2(24.0, 24.0))
                        .tint(accent),
                    );
                }
                ui.label(
                    egui::RichText::new(title)
                        .heading()
                        .strong()
                        .color(accent),
                );
            });
        });
        egui::Panel::bottom("pending_buttons_row")
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                if state.deny_reason_open {
                    ui.horizontal(|ui| {
                        let reason_id = egui::Id::new("deny_reason_input");
                        let enter = ui.ctx().memory(|m| m.has_focus(reason_id))
                            && ui.input_mut(|i| {
                                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                            });
                        ui.label("Reason (optional):");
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
                        if enter {
                            let reason = std::mem::take(&mut state.deny_reason);
                            state.deny_reason_open = false;
                            controller.deny_pending_with_reason(&reason);
                            state.focus_chatbox = true;
                        }
                    });
                } else {
                    if !state.input.trim().is_empty() {
                        draw_held_note(
                            ui,
                            state.input.trim(),
                            &[],
                            "will be appended to whatever you approve",
                            false,
                        );
                        ui.add_space(4.0);
                    }
                    ui.horizontal(|ui| {
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.button("Deny").clicked() {
                                    state.deny_reason_open = true;
                                    state.deny_reason_needs_focus = true;
                                    state.deny_reason.clear();
                                    append_to_deny_reason(state);
                                }
                                if ui.button("Approve").clicked() {
                                    let note = std::mem::take(&mut state.input);
                                    controller.approve_pending(note);
                                    state.focus_chatbox = true;
                                }
                            },
                        );
                    });
                }
                ui.add_space(4.0);
            });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("pending_contents_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if let Some(h) = header {
                        if !h.trim().is_empty() {
                            draw_side_note(ui, h);
                            ui.add_space(8.0);
                        }
                    }
                    // The command gets its own darker box. Two boxes with
                    // different fills read as two things; one box with a
                    // rule through it does not.
                    let mut cmd_frame = egui::Frame::group(ui.style());
                    cmd_frame.fill = egui::Color32::from_rgb(20, 22, 27);
                    cmd_frame.stroke = egui::Stroke::new(1.0, egui::Color32::from_gray(70));
                    cmd_frame.inner_margin = egui::Margin::same(8);
                    // A shell command split at its `&&` reads as steps, one
                    // per line. What runs is still `body` unchanged.
                    let shown = if is_shell {
                        shell_display_lines(body)
                    } else {
                        body.to_string()
                    };
                    cmd_frame.show(ui, |ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(shown).monospace())
                                .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    });
                    if let Some(f) = footer {
                        if !f.trim().is_empty() {
                            ui.add_space(8.0);
                            draw_side_note(ui, f);
                        }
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
    let mut frame = egui::Frame::group(ui.style());
    frame.fill = egui::Color32::from_rgb(40, 34, 34);
    frame.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(200, 140, 140));
    frame.show(ui, |ui| {
        ui.strong(label);
        egui::ScrollArea::vertical()
            .id_salt("held_zap_report_scroll")
            .max_height(120.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new(text).monospace())
                        .wrap_mode(egui::TextWrapMode::Wrap),
                );
            });
        ui.add_space(4.0);
        let note_id = egui::Id::new("held_zap_note_input");
        let enter = ui.ctx().memory(|m| m.has_focus(note_id))
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        // The field takes the caret as the report appears, so the reason can
        // be typed without clicking. `zap_note_armed` keeps it from stealing
        // focus back on every frame.
        let mut send = false;
        let mut send_bare = false;
        ui.horizontal(|ui| {
            ui.label("Reason (optional):");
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
            if ui.button("Dismiss").clicked() {
                send_bare = true;
            }
            if ui.button("Send").clicked() {
                send = true;
            }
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
