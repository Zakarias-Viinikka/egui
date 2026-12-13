//! The tab row at the top of the central pane.

use app_core::controller::Controller;
use eframe::egui;

use super::shorten::shorten;
use crate::ReusableComponents::theme;

/// One button per open chat, the one in front marked, each with an x to
/// close it, and a + that opens a new chat in a new tab. A tab that is
/// still working can't be closed; closing would orphan its stream, its
/// shell process or a chain waiting in zapgui.
///
/// Drawn as a strip of cells divided by hairlines. The tab in front sits on
/// the selected fill with a short line along its bottom edge, a working tab
/// is italic, and a tab with nothing running is waiting on the user, so it
/// carries a red line down its left edge that says so. The strip wraps rather than running
/// off the right edge, since there is no way to reach a tab that isn't
/// drawn.
pub(super) fn draw_tab_bar(ui: &mut egui::Ui, controller: &mut Controller) {
    let tabs = controller.tabs();
    let mut switch_to: Option<String> = None;
    let mut close: Option<String> = None;
    let size = theme::small_size(ui);
    let bar = egui::Frame::NONE.fill(theme::BG).show(ui, |ui| {
        // Cells touch, so the hairline between two tabs is their shared edge.
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        ui.horizontal_wrapped(|ui| {
            for tab in &tabs {
                let fill = if tab.is_active {
                    theme::HOVER
                } else {
                    theme::BG
                };
                let cell = egui::Frame::NONE
                    .fill(fill)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let mut text = egui::RichText::new(shorten(&tab.name))
                                .size(size)
                                .color(if tab.is_active {
                                    theme::FG
                                } else {
                                    theme::DIM
                                });
                            if tab.busy {
                                text = text.italics();
                            }
                            let hover = if tab.busy {
                                format!("{} (working)", tab.name)
                            } else {
                                tab.name.clone()
                            };
                            if ui
                                .add(egui::Button::new(text).frame(false))
                                .on_hover_text(hover)
                                .clicked()
                                && !tab.is_active
                            {
                                switch_to = Some(tab.id.clone());
                            }
                            // The bar's own spacing is zero so the cells'
                            // hairlines meet; the gap between a name and its x
                            // has to be put in by hand.
                            ui.add_space(8.0);
                            let closable = !tab.busy;
                            let x = egui::RichText::new("×").size(size).color(
                                if closable { theme::FAINT } else { theme::LINE2 },
                            );
                            if ui
                                .add_enabled(closable, egui::Button::new(x).frame(false))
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
                    })
                    .response;
                let rect = cell.rect;
                let painter = ui.painter();
                painter.vline(
                    rect.right(),
                    rect.y_range(),
                    egui::Stroke::new(1.0, theme::LINE),
                );
                if tab.is_active {
                    painter.hline(
                        rect.x_range(),
                        rect.bottom() - 1.0,
                        egui::Stroke::new(2.0, theme::FAINT),
                    );
                }
                // A tab with nothing running is the model waiting on the
                // user, the tab in front and an empty new chat included. It
                // carries a line down its left edge rather than a box around
                // it: a box on every resting tab is a row of red frames, and
                // the edge reads as one mark beside the name.
                if !tab.busy {
                    painter.vline(
                        rect.left(),
                        rect.y_range(),
                        egui::Stroke::new(2.0, theme::RED),
                    );
                }
            }
            // Room between the last tab's edge and the +, so it reads as its
            // own cell rather than part of the tab beside it.
            ui.add_space(10.0);
            let plus = egui::RichText::new("+").size(size).color(theme::FAINT);
            if ui
                .add(egui::Button::new(plus).frame(false))
                .on_hover_text("New tab")
                .clicked()
            {
                controller.new_chat();
            }
        });
    });
    // The strip's own hairline, separating it from the pane under it.
    let rect = bar.response.rect;
    ui.painter().hline(
        rect.x_range(),
        rect.bottom(),
        egui::Stroke::new(1.0, theme::LINE),
    );
    if let Some(id) = close {
        controller.close_tab(&id);
    }
    if let Some(id) = switch_to {
        controller.select_chat(&id);
    }
}