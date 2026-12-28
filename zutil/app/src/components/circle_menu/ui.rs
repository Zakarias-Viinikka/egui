use eframe::egui;
use crate::components::pulse::ui::PulseState;
use crate::globals::MenuItem;
use design::colors::PULSE;
use design::numbers::{
    CIRCLE_ANCESTOR_STEP, CIRCLE_DOT_GAP, CIRCLE_DOT_SIZE, CIRCLE_ITEM_GAP, CIRCLE_PAGE_EXTRA,
    CIRCLE_RADIUS_FRACTION, CIRCLE_SCROLL_GESTURE_GAP_SECS, CIRCLE_SCROLL_POINTS_PER_NOTCH,
    CIRCLE_STROKE_WIDTH, CORNER_SMALL, FADE_DURATION, FADE_RADIUS, SIDE_MENU_WIDTH,
    TEXTBOX_FONT_SIZE, TEXTBOX_MAX_WIDTH, TEXTBOX_PADDING,
};

pub struct CircleMenuState {
    pulses: Vec<PulseState>,
    last_highlighted: Option<usize>,
    last_menu: Vec<String>,
    fade_from: Option<egui::Pos2>,
    fade_started: f64,
    page: usize,
    scroll_accum: f32,
    last_scroll_event: f64,
}

impl Default for CircleMenuState {
    fn default() -> Self {
        Self {
            pulses: Vec::new(),
            last_highlighted: None,
            last_menu: Vec::new(),
            fade_from: None,
            fade_started: 0.0,
            page: 0,
            scroll_accum: 0.0,
            last_scroll_event: f64::NEG_INFINITY,
        }
    }
}

impl CircleMenuState {
    pub fn reset(&mut self) {
        self.last_highlighted = None;
        self.pulses.clear();
        self.page = 0;
        self.scroll_accum = 0.0;
    }
}

pub struct CircleMenuResponse {
    pub clicked: Option<usize>,
    pub right_clicked: Option<usize>,
    pub clicked_shortcut: Option<usize>,
    pub right_clicked_shortcut: Option<usize>,
    pub rects: Vec<egui::Rect>,
    pub shortcut_rects: Vec<egui::Rect>,
}

// full width of a box plus its shortcut and counter, same math as the draw code
fn node_width(ui: &egui::Ui, item: &MenuItem) -> f32 {
    let wrap = TEXTBOX_MAX_WIDTH - TEXTBOX_PADDING * 2.0;
    let galley = ui.painter().layout(
        item.label.clone(),
        egui::FontId::proportional(TEXTBOX_FONT_SIZE),
        egui::Color32::BLACK,
        wrap,
    );
    let box_w = (galley.size().x + TEXTBOX_PADDING * 2.0).min(TEXTBOX_MAX_WIDTH);
    let sc_w = match item.shortcut.as_deref() {
        Some(s) if !s.is_empty() => {
            let g = ui.painter().layout_no_wrap(
                s.to_string(),
                egui::FontId::proportional(12.0),
                egui::Color32::BLACK,
            );
            (g.size().x + 12.0).max(SHORTCUT_BOX_MIN_W)
        }
        _ => SHORTCUT_BOX_MIN_W,
    };
    sc_w + SHORTCUT_GAP + box_w + COUNTER_GAP + COUNTER_BOX_W
}

// largest even count of nodes of this widest size that fit on the ring
fn max_even(count: usize, widest: f32, radius: f32) -> usize {
    let mut n = count;
    while n > 1
        && 2.0 * radius * (std::f32::consts::PI / n as f32).sin() < widest + CIRCLE_ITEM_GAP
    {
        n -= 1;
    }
    n
}

pub fn circle_menu_ui(
    ui: &mut egui::Ui,
    state: &mut CircleMenuState,
    items: &[MenuItem],
) -> CircleMenuResponse {
    let mut clicked: Option<usize> = None;
    let mut right_clicked: Option<usize> = None;
    let mut right_clicked_shortcut: Option<usize> = None;
    let mut clicked_shortcut: Option<usize> = None;
    let n = items.len();
    let mut rects: Vec<egui::Rect> = vec![egui::Rect::NOTHING; n];
    let mut shortcut_rects: Vec<egui::Rect> = vec![egui::Rect::NOTHING; n];

    if crate::globals::modal_open() {
        if !state.pulses.is_empty() {
            ui.ctx().request_repaint();
        }
        state.pulses.retain(|p| !crate::components::pulse::ui::pulse_ui(ui, p));
        return CircleMenuResponse { clicked, right_clicked, clicked_shortcut, right_clicked_shortcut, rects, shortcut_rects };
    }

    let screen = ui
        .ctx()
        .input(|i| i.raw.screen_rect)
        .unwrap_or(ui.available_rect_before_wrap());
    let usable = egui::Rect::from_min_max(
        screen.min,
        egui::pos2(screen.right() - SIDE_MENU_WIDTH, screen.bottom()),
    );
    let center = usable.center();
    let radius = usable.width().min(usable.height()) * CIRCLE_RADIUS_FRACTION;
    let depth = crate::globals::depth().max(1);
    let base = design::colors::CIRCLE_STROKE_BASE_ALPHA as f32;
    let floor = design::colors::CIRCLE_STROKE_FLOOR_ALPHA as f32;
    let decay = design::colors::CIRCLE_STROKE_DECAY;
    let max_ring = usable.size().length() / 2.0;
    for i in 0..depth {
        let ring_radius = radius * CIRCLE_ANCESTOR_STEP.powi(i as i32);
        if ring_radius > max_ring {
            break;
        }
        let alpha = floor + (base - floor) * decay.powi(i as i32);
        let stroke = egui::Stroke::new(CIRCLE_STROKE_WIDTH, light_ring(alpha as u8));
        ui.painter().circle_stroke(center, ring_radius, stroke);
    }

    let now = ui.input(|i| i.time);

    let labels: Vec<String> = items.iter().map(|it| it.label.clone()).collect();
    let menu_changed = labels != state.last_menu;
    if menu_changed {
        state.last_menu = labels;
        state.fade_started = now;
        state.fade_from = if crate::globals::depth() > 1 {
            crate::globals::last_click()
        } else {
            None
        };
        state.pulses.clear();
        state.page = 0;
    }

    if n == 0 {
        state.pulses.retain(|p| !crate::components::pulse::ui::pulse_ui(ui, p));
        return CircleMenuResponse { clicked, right_clicked, clicked_shortcut, right_clicked_shortcut, rects, shortcut_rects };
    }

    // display order: most used first
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| items[b].counter.cmp(&items[a].counter));

    // pack into pages
    let mut pages: Vec<Vec<usize>> = vec![Vec::new()];
    let mut widest = 0.0f32;
    for &oi in &order {
        let w = node_width(ui, &items[oi]);
        let trial = widest.max(w);
        let count_so_far = pages.last().map(|p| p.len()).unwrap_or(0);
        if count_so_far > 0
            && count_so_far + 1 > max_even(count_so_far + 1, trial, radius) + CIRCLE_PAGE_EXTRA
        {
            pages.push(Vec::new());
            widest = 0.0;
        }
        if let Some(p) = pages.last_mut() {
            p.push(oi);
        }
        widest = widest.max(w);
    }
    let page_count = pages.len();
    if state.page >= page_count {
        state.page = 0;
    }

    // arrow keys and wheel step through pages
    let mut step: isize = 0;
    ui.input(|i| {
        if i.key_pressed(egui::Key::ArrowRight) {
            step += 1;
        }
        if i.key_pressed(egui::Key::ArrowLeft) {
            step -= 1;
        }
        for event in &i.events {
            let egui::Event::MouseWheel { unit, delta, .. } = event else {
                continue;
            };
            let notches = match unit {
                egui::MouseWheelUnit::Line => delta.y,
                egui::MouseWheelUnit::Point => delta.y / CIRCLE_SCROLL_POINTS_PER_NOTCH,
                egui::MouseWheelUnit::Page => delta.y,
            };
            if i.time - state.last_scroll_event > CIRCLE_SCROLL_GESTURE_GAP_SECS {
                state.scroll_accum = 0.0;
            }
            state.last_scroll_event = i.time;
            // wheel down (negative delta) moves to the next page
            state.scroll_accum += -notches;
        }
    });
    if state.scroll_accum >= 1.0 {
        state.scroll_accum = 0.0;
        step += 1;
    } else if state.scroll_accum <= -1.0 {
        state.scroll_accum = 0.0;
        step -= 1;
    }
    if step != 0 && page_count > 1 {
        let pc = page_count as isize;
        state.page = (state.page as isize + step).rem_euclid(pc) as usize;
    }

    let current: Vec<usize> = pages.get(state.page).cloned().unwrap_or_default();

    let start = -std::f32::consts::FRAC_PI_2;
    let points: Vec<egui::Pos2> = (0..current.len())
        .map(|i| {
            let angle = start + (i as f32) * std::f32::consts::TAU / (current.len().max(1) as f32);
            egui::pos2(
                center.x + angle.cos() * radius,
                center.y + angle.sin() * radius,
            )
        })
        .collect();

    // the < and + buttons sit in the top left: the mouse there must not pick a box
    let corner = screen.min
        + egui::vec2(design::numbers::SCREEN_CORNER, design::numbers::SCREEN_CORNER);
    let step_x = design::numbers::BACK_BUTTON_CLICK_SIZE;
    let size = egui::vec2(step_x, step_x);
    let buttons = egui::Rect::from_center_size(corner, size).union(
        egui::Rect::from_center_size(corner + egui::vec2(step_x, 0.0), size),
    );

    let mouse = ui
        .ctx()
        .input(|i| i.pointer.latest_pos())
        .filter(|p| p.x < usable.right())
        .filter(|p| !(depth > 1 && buttons.contains(*p)));

    let closest = mouse.and_then(|m| {
        let mut best: Option<usize> = None;
        let mut best_d = f32::MAX;
        for (pos_i, p) in points.iter().enumerate() {
            let d = p.distance(m);
            if d < best_d {
                best_d = d;
                best = current.get(pos_i).copied();
            }
        }
        best
    });

    if menu_changed {
        state.last_highlighted = closest;
    }

    let mut any_fading = false;
    for (disp_i, &oi) in current.iter().enumerate() {
        let p = points[disp_i];
        let item = &items[oi];
        let highlighted = closest == Some(oi);
        let alpha = match state.fade_from {
            Some(from) if from.distance(p) < FADE_RADIUS => {
                let t = ((now - state.fade_started) / FADE_DURATION).min(1.0) as f32;
                if t < 1.0 {
                    any_fading = true;
                }
                t
            }
            _ => 1.0,
        };
        rects[oi] = crate::components::textbox::ui::textbox_ui(
            ui,
            p,
            &item.label,
            TEXTBOX_MAX_WIDTH,
            highlighted,
            alpha,
        );
        draw_counter(ui, rects[oi], item.counter, alpha);
        shortcut_rects[oi] = draw_shortcut_box(ui, oi, rects[oi], item.shortcut.as_deref(), alpha);
    }

    if closest != state.last_highlighted {
        state.pulses.retain(|p| !p.is_cancellable(now));
        if let Some(oi) = closest {
            state.pulses.push(PulseState::new(ui, rects[oi], CORNER_SMALL, PULSE));
        }
    }
    state.last_highlighted = closest;

    let mut dot_clicked = false;
    if page_count > 1 {
        let total = page_count as f32 * CIRCLE_DOT_SIZE
            + (page_count as f32 - 1.0) * CIRCLE_DOT_GAP;
        let mut dx = center.x - total / 2.0 + CIRCLE_DOT_SIZE / 2.0;
        let dy = center.y + radius * 0.55;
        for pi in 0..page_count {
            let dr = egui::Rect::from_center_size(
                egui::pos2(dx, dy),
                egui::vec2(CIRCLE_DOT_SIZE, CIRCLE_DOT_SIZE),
            );
            let resp = ui.interact(dr, egui::Id::new(("circle_dot", pi)), egui::Sense::click());
            let color = if pi == state.page {
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 190)
            } else if resp.hovered() {
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 130)
            } else {
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 46)
            };
            ui.painter().circle_filled(dr.center(), CIRCLE_DOT_SIZE / 2.0, color);
            if resp.clicked() {
                state.page = pi;
                dot_clicked = true;
                ui.ctx().request_repaint();
            }
            dx += CIRCLE_DOT_SIZE + CIRCLE_DOT_GAP;
        }
    }

    let pointer_clicked = ui.input(|i| i.pointer.primary_clicked()) && !dot_clicked;
    let pointer_secondary = ui.input(|i| i.pointer.secondary_clicked());
    let pointer_pos = ui.input(|i| i.pointer.interact_pos());
    if pointer_clicked {
        if let Some(pos) = pointer_pos {
            for i in 0..n {
                if shortcut_rects[i] != egui::Rect::NOTHING && shortcut_rects[i].contains(pos) {
                    clicked_shortcut = Some(i);
                    break;
                }
            }
            if clicked_shortcut.is_none() {
                if let Some(i) = closest {
                    if usable.contains(pos) {
                        clicked = Some(i);
                        crate::globals::record_click(pos);
                    }
                }
            }
        }
    }
    if pointer_secondary {
        if let Some(pos) = pointer_pos {
            for i in 0..n {
                if shortcut_rects[i] != egui::Rect::NOTHING && shortcut_rects[i].contains(pos) {
                    right_clicked_shortcut = Some(i);
                    break;
                }
            }
            if right_clicked_shortcut.is_none() {
                if let Some(i) = closest {
                    if rects[i] != egui::Rect::NOTHING && rects[i].contains(pos) {
                        right_clicked = Some(i);
                    }
                }
            }
        }
    }

    if !state.pulses.is_empty() || any_fading {
        ui.ctx().request_repaint();
    }
    state.pulses.retain(|p| !crate::components::pulse::ui::pulse_ui(ui, p));

    CircleMenuResponse { clicked, right_clicked, clicked_shortcut, right_clicked_shortcut, rects, shortcut_rects }
}

const SHORTCUT_BOX_MIN_W: f32 = 20.0;
const SHORTCUT_BOX_MIN_H: f32 = 20.0;
const SHORTCUT_GAP: f32 = 6.0;

fn draw_shortcut_box(
    ui: &mut egui::Ui,
    index: usize,
    label_rect: egui::Rect,
    shortcut: Option<&str>,
    alpha: f32,
) -> egui::Rect {
    if label_rect == egui::Rect::NOTHING {
        return egui::Rect::NOTHING;
    }
    let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;

    let text = shortcut.unwrap_or("");
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(12.0),
        egui::Color32::from_rgba_premultiplied(a, a, a, a),
    );
    let w = if text.is_empty() {
        SHORTCUT_BOX_MIN_W
    } else {
        (galley.size().x + 12.0).max(SHORTCUT_BOX_MIN_W)
    };
    let h = if text.is_empty() {
        SHORTCUT_BOX_MIN_H
    } else {
        SHORTCUT_BOX_MIN_H.max(galley.size().y + 6.0)
    };

    let rect = egui::Rect::from_min_size(
        egui::pos2(label_rect.left() - SHORTCUT_GAP - w, label_rect.center().y - h / 2.0),
        egui::vec2(w, h),
    );

    let hovered = ui
        .ctx()
        .input(|i| i.pointer.latest_pos())
        .map(|p| rect.contains(p))
        .unwrap_or(false);

    let bg = egui::Color32::from_rgba_premultiplied(40, 40, 40, a);
    ui.painter().rect_filled(rect, 4.0, bg);

    if hovered {
        ui.painter().rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(1.5, egui::Color32::from_rgba_premultiplied(a, a, a, a)),
            egui::StrokeKind::Outside,
        );
    }

    let _ = index;

    if !text.is_empty() {
        ui.painter().galley(
            egui::pos2(
                rect.center().x - galley.size().x / 2.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            egui::Color32::from_rgba_premultiplied(a, a, a, a),
        );
    }

    rect
}

fn light_ring(alpha: u8) -> egui::Color32 {
    let a = alpha as f32 / 255.0;
    let base = design::colors::CIRCLE_STROKE_GRAY as f32;
    let r = (base * a) as u8;
    let g = (base * a) as u8;
    let b = (base * a) as u8;
    egui::Color32::from_rgba_premultiplied(r, g, b, alpha)
}

const COUNTER_BOX_W: f32 = 30.0;
const COUNTER_BOX_H: f32 = 20.0;
const COUNTER_GAP: f32 = 6.0;

fn draw_counter(ui: &mut egui::Ui, box_rect: egui::Rect, counter: u32, alpha: f32) {
    if box_rect == egui::Rect::NOTHING {
        return;
    }
    let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
    let rect = egui::Rect::from_min_size(
        egui::pos2(box_rect.right() + COUNTER_GAP, box_rect.center().y - COUNTER_BOX_H / 2.0),
        egui::vec2(COUNTER_BOX_W, COUNTER_BOX_H),
    );
    let bg = egui::Color32::from_rgba_premultiplied(40, 40, 40, a);
    let fg = egui::Color32::from_rgba_premultiplied(a, a, a, a);
    ui.painter().rect_filled(rect, 4.0, bg);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        counter.to_string(),
        egui::FontId::proportional(12.0),
        fg,
    );
}