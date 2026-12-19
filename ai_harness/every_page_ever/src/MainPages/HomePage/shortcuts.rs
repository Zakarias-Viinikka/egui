//! Every keyboard shortcut the main pane owns, in one place, checked in the
//! order they have to win in.

use app_core::controller::Controller;
use eframe::egui;

use super::held_note::append_to_deny_reason;
use super::state::{HomePageState, RenameState};

/// Runs the shortcuts that act on their own: new chat, tab selection, Stop.
/// Called before the main pane knows whether a chat is open.
pub(super) fn handle_global_keys(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N))
        && !controller.is_busy()
    {
        state.renaming = None;
        state.focus_chatbox = true;
        state.viewing_turn = None;
        state.input.clear();
        state.pending_chips.clear();
        controller.new_chat();
    }
    // Ctrl+1 to Ctrl+5 bring the tab in that position forward. A slot with
    // no tab behind it does nothing, so the keys stay harmless with one tab
    // open.
    for (slot, key) in [
        egui::Key::Num1,
        egui::Key::Num2,
        egui::Key::Num3,
        egui::Key::Num4,
        egui::Key::Num5,
    ]
    .into_iter()
    .enumerate()
    {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, key)) {
            let id = controller.tabs().get(slot).map(|tab| tab.id.clone());
            if let Some(id) = id {
                controller.select_chat(&id);
            }
        }
    }
    // Ctrl+Alt+Space closes the tab in front, the same as its x. A tab that
    // is still working is refused inside the controller. Claimed here, in
    // the global pass, so plain Ctrl+Space never sees it: consume_key
    // ignores an extra modifier.
    if ui.input_mut(|i| {
        i.consume_key(
            egui::Modifiers::COMMAND | egui::Modifiers::ALT,
            egui::Key::Space,
        )
    }) {
        let id = controller
            .tabs()
            .into_iter()
            .find(|tab| tab.is_active)
            .map(|tab| tab.id);
        if let Some(id) = id {
            controller.close_tab(&id);
        }
    }
    // Checked before plain Ctrl+S: consume_key ignores an extra Shift, so
    // this has to claim Ctrl+Shift+S first or the plain shortcut would eat
    // it and stop the shell as well as the reply.
    if ui.input_mut(|i| {
        i.consume_key(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::S,
        )
    }) {
        controller.stop_streaming();
        state.focus_chatbox = true;
    } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
        controller.stop();
        state.focus_chatbox = true;
    }
}

/// Runs the shortcuts that need a chat open: leaving the history view, asking
/// for a rephrase, approving, denying and sending.
pub(super) fn handle_chat_keys(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    if controller.pending().is_none() && state.deny_reason_open {
        state.deny_reason_open = false;
        state.deny_reason.clear();
    }
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
        state.viewing_turn = None;
        state.focus_chatbox = true;
    }
    // F2 renames the chat in front. It opens the same field the sidebar's
    // rename does, in the sidebar row, so there is one place a name is
    // edited. Ignored while a rename is already open, since the field it
    // would start would throw away what is being typed in it.
    if state.renaming.is_none()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F2))
    {
        if let Some(tab) = controller.tabs().into_iter().find(|tab| tab.is_active) {
            state.renaming = Some(RenameState {
                id: tab.id,
                buffer: tab.name,
                needs_focus: true,
            });
        }
    }
    // Esc leaves the history view. It has to sit above the early return in
    // draw_main, because the key handling further down never runs while a
    // turn is open and the only way back was the Go back button.
    if state.viewing_turn.is_some()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        state.viewing_turn = None;
        state.focus_chatbox = true;
    }
    // Ctrl+W asks for the last reply again in plainer words. Ctrl+E asks for
    // one thing at a time. Ctrl+R tells the model the user has no context
    // for what it is talking about. Only the tagged word goes out; the
    // system prompt says what each means.
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::W))
        && !controller.is_busy()
        && controller.pending().is_none()
    {
        controller.send("[rephrase]".to_string());
        state.focus_chatbox = true;
    }
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::E))
        && !controller.is_busy()
        && controller.pending().is_none()
    {
        controller.send("[one thing at a time]".to_string());
        state.focus_chatbox = true;
    }
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::R))
        && !controller.is_busy()
        && controller.pending().is_none()
    {
        controller.send("[context]".to_string());
        state.focus_chatbox = true;
    }
    // Ctrl+Shift+Space approves a pending block and, when that block is a
    // shell, auto-sends its output. Checked before plain Ctrl+Space, whose
    // consume_key also matches an extra Shift.
    let ctrl_shift_space = ui.input_mut(|i| {
        let pressed = i.events.iter().any(|e| matches!(
            e,
            egui::Event::Key { key: egui::Key::Space, pressed: true, modifiers, .. }
                if modifiers.ctrl && modifiers.shift
        ));
        if pressed {
            i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::Space,
            );
        }
        pressed
    });
    if ctrl_shift_space {
        if controller.pending().is_some() && !state.deny_reason_open {
            let note = std::mem::take(&mut state.input);
            controller.approve_pending_with_auto_send(note);
            state.focus_chatbox = true;
        }
    } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Space)) {
        if controller.held_zap_report().is_some() {
            let note = std::mem::take(&mut state.zap_note);
            state.zap_note_armed = false;
            controller.send_held_zap_report(note);
            state.focus_chatbox = true;
        } else if state.deny_reason_open {
            append_to_deny_reason(state);
            let reason = std::mem::take(&mut state.deny_reason);
            state.deny_reason_open = false;
            controller.deny_pending_with_reason(&reason);
            state.focus_chatbox = true;
        } else if controller.pending().is_some() {
            let note = std::mem::take(&mut state.input);
            controller.approve_pending(note);
            state.focus_chatbox = true;
        } else if controller.shell_output().is_some() && !controller.shell_running() {
            controller.send_shell_output(std::mem::take(&mut state.input));
            state.focus_chatbox = true;
        } else if !controller.is_busy() {
            let can_send =
                !state.input.trim().is_empty() || !state.pending_chips.is_empty();
            if can_send {
                let text = std::mem::take(&mut state.input);
                let chips = std::mem::take(&mut state.pending_chips);
                if chips.is_empty() {
                    controller.send(text);
                } else {
                    controller.send_with_chips(text, chips);
                }
            } else {
                controller.send("continue".to_string());
            }
            state.focus_chatbox = true;
        }
    }
    if controller.held_zap_report().is_some() {
        // Esc on a held report sends it without a reason, the same as
        // Dismiss. The field is a single line, so it has no other use here.
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            state.zap_note.clear();
            state.zap_note_armed = false;
            controller.send_held_zap_report(String::new());
            state.focus_chatbox = true;
        }
    }
    if controller.pending().is_some() || controller.shell_output().is_some() {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            if state.deny_reason_open {
                state.deny_reason_open = false;
                state.deny_reason.clear();
            } else if controller.pending().is_some() {
                state.deny_reason_open = true;
                state.deny_reason_needs_focus = true;
                state.deny_reason.clear();
                append_to_deny_reason(state);
            } else if controller.shell_running() {
                controller.stop();
                state.focus_chatbox = true;
            } else {
                controller.dismiss_shell_output();
                state.focus_chatbox = true;
            }
        }
    }
}
