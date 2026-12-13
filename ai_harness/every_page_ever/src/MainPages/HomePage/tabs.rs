//! The tab row at the top of the central pane.

use app_core::controller::Controller;
use eframe::egui;

use super::shorten::shorten;

/// One button per open chat, the one in front marked, each with an x to
/// close it, and a + that opens a new chat in a new tab. A tab that is
/// still working can't be closed; closing would orphan its stream, its
/// shell process or a chain waiting in zapgui.
pub(super) fn draw_tab_bar(ui: &mut egui::Ui, controller: &mut Controller) {
    let tabs = controller.tabs();
    let mut switch_to: Option<String> = None;
    let mut close: Option<String> = None;
    ui.horizontal_wrapped(|ui| {
        for tab in &tabs {
            // A tab with nothing running is the model waiting on the user,
            // so it gets a red edge and stands out from the busy ones.
            let mut frame = egui::Frame::group(ui.style());
            if !tab.busy {
                frame.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(200, 60, 60));
            }
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    if tab.is_active {
                        ui.selectable_label(true, egui::RichText::new(shorten(&tab.name)))
                            .on_hover_text(tab.name.clone());
                    } else {
                        let mut text = egui::RichText::new(shorten(&tab.name));
                        if tab.busy {
                            text = text.italics();
                        }
                        let hover = if tab.busy {
                            format!("{} (working)", tab.name)
                        } else {
                            tab.name.clone()
                        };
                        let response = ui.selectable_label(false, text).on_hover_text(hover);
                        if response.clicked() {
                            switch_to = Some(tab.id.clone());
                        }
                    }
                    let closable = !tab.busy;
                    if ui
                        .add_enabled(closable, egui::Button::new("×").small())
                        .on_hover_text(if closable {
                            "Close this tab. The chat stays saved."
                        } else {
                            "Working. Stop it before closing."
                        })
                        .clicked()
                    {
                        close = Some(tab.id.clone());
                    }
                });
            });
            ui.add_space(4.0);
        }
        if ui.button("+").on_hover_text("New tab").clicked() {
            controller.new_chat();
        }
    });
    if let Some(id) = close {
        controller.close_tab(&id);
    }
    if let Some(id) = switch_to {
        controller.select_chat(&id);
    }
}
