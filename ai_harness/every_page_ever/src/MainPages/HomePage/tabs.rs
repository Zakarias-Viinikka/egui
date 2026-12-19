//! The tab row at the top of the central pane.

use app_core::controller::Controller;
use eframe::egui;

use super::shorten::shorten;
use super::state::HomePageState;
use crate::ReusableComponents::theme;

/// One button per open chat, the one in front marked, each with an x to
/// close it, and a + that opens a new chat in a new tab. A tab that is
/// still working can't be closed; closing would orphan its stream, its
/// shell process or a chain waiting in zapgui.
///
/// Drawn as a strip of cells divided by hairlines. The tab in front sits on
/// the selected fill with a short line along its bottom edge, a working tab
/// is italic, and a tab with nothing running is waiting on the user, so it
/// carries a red line under its name that says so. The strip wraps rather than running
/// off the right edge, since there is no way to reach a tab that isn't
/// drawn.
pub(super) fn draw_tab_bar(ui: &mut egui::Ui, state: &mut HomePageState, controller: &mut Controller) {
    let tabs = controller.tabs();
    let mut switch_to: Option<String> = None;
    let mut close: Option<String> = None;
    let mut cell_rects: Vec<(String, egui::Rect)> = Vec::new();
    let (pointer_pos, primary_pressed, primary_down, primary_released) = ui.input(|i| {
        (
            i.pointer.interact_pos(),
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.any_released(),
        )
    });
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
                // The resting mark sits under the name alone, so it needs
                // the name button's own rect rather than the cell's.
                let mut name_rect = egui::Rect::NOTHING;
                let cell = egui::Frame::NONE
                    .fill(fill)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let mut text = egui::RichText::new(shorten(&tab.name))
                                .size(size)
                                .color(if tab.is_subagent && tab.pending {
                                    theme::RED
                                } else if tab.is_subagent && tab.busy {
                                    theme::AMBER
                                } else if tab.is_active {
                                    theme::FG
                                } else if tab.is_subagent {
                                    theme::SUBAGENT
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
                            let name = ui
                                .add(egui::Button::new(text).frame(false))
                                .on_hover_text(hover);
                            name_rect = name.rect;
                            if name.clicked() && !tab.is_active {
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
                cell_rects.push((tab.id.clone(), rect));
                if primary_pressed && pointer_pos.is_some_and(|pos| rect.contains(pos)) {
                    state.tab_press = Some((tab.id.clone(), pointer_pos.unwrap_or(pos2_zero())));
                }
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
                // carries a line under its name alone: as wide as the name
                // so it reads as an underline of the tab, not a border
                // around it, and a few pixels above the selected tab's
                // bottom line so the two don't sit on top of each other.
                // A subagent tab that just sent its parent a deliberate
                // reply is waiting on the parent, not the user, so the
                // entry says so and gets no line.
                if tab.awaiting_user {
                    painter.hline(
                        name_rect.x_range(),
                        rect.bottom() - 4.0,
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
    // A press on a tab that moves starts a drag, a press that stays is the
    // tab's own click (handled above through the name button). The drag runs
    // here, after the tabs are drawn, so the drop line goes over them.
    if !primary_down {
        state.tab_press = None;
    }
    if state.dragging_tab.is_none() {
        if let (Some((id, start)), Some(pos)) = (state.tab_press.clone(), pointer_pos) {
            if primary_down && (pos - start).length() > 6.0 {
                state.dragging_tab = Some(id);
            }
        }
    }
    if let Some(dragged_id) = state.dragging_tab.clone() {
        // The click that ended the drag must not also switch or close.
        switch_to = None;
        close = None;
        if let Some(pos) = pointer_pos {
            let others: Vec<&app_core::controller::TabEntry> = tabs
                .iter()
                .filter(|t| t.id != dragged_id)
                .collect();
            let rect_of = |id: &str| -> Option<egui::Rect> {
                cell_rects.iter().find_map(|(cid, r)| (cid == id).then_some(*r))
            };
            let slot = others
                .iter()
                .position(|t| rect_of(&t.id).is_some_and(|r| pos.x < r.center().x))
                .unwrap_or(others.len());
            let mut new_order: Vec<String> = others.iter().map(|t| t.id.clone()).collect();
            new_order.insert(slot, dragged_id.clone());
            let x = match others.get(slot) {
                Some(next) => rect_of(&next.id).map(|r| r.left()),
                None => others.last().and_then(|last| rect_of(&last.id)).map(|r| r.right()),
            };
            if let Some(x) = x {
                ui.painter().vline(
                    x,
                    rect.y_range(),
                    egui::Stroke::new(2.0, theme::FG),
                );
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if primary_released {
                state.dragging_tab = None;
                state.tab_press = None;
                let old_order: Vec<String> = tabs.iter().map(|t| t.id.clone()).collect();
                if new_order != old_order {
                    controller.reorder_tabs(&new_order);
                }
            }
        } else if primary_released {
            state.dragging_tab = None;
            state.tab_press = None;
        }
    }
    if let Some(id) = close {
        controller.close_tab(&id);
    }
    if let Some(id) = switch_to {
        controller.select_chat(&id);
    }
}

fn pos2_zero() -> egui::Pos2 {
    egui::pos2(0.0, 0.0)
}