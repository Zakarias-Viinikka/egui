use eframe::egui;
use design::colors::{SIDE_MENU_BG, SIDE_MENU_BORDER};
use design::numbers::{
    SIDE_MENU_PAD, SIDE_MENU_TOP_PAD, SIDE_MENU_WIDTH, TOP_MENU_BUTTON_HEIGHT, TOP_MENU_GAP,
};

pub enum TopMenuAction {
    None,
    GoToViewAll,
    GoToProjects,
    GoToJson,
    NewPlus,
}

pub fn top_menu_ui(ui: &mut egui::Ui, hide_on_copy: &mut bool) -> TopMenuAction {
    let mut action = TopMenuAction::None;

    let screen = ui.available_rect_before_wrap();
    let panel = egui::Rect::from_min_max(
        egui::pos2(screen.right() - SIDE_MENU_WIDTH, screen.top()),
        screen.max,
    );
    ui.painter().rect_filled(panel, 0.0, SIDE_MENU_BG);
    ui.painter().line_segment(
        [panel.left_top(), panel.left_bottom()],
        egui::Stroke::new(1.0, SIDE_MENU_BORDER),
    );

    let x = panel.left() + SIDE_MENU_PAD;
    let w = SIDE_MENU_WIDTH - SIDE_MENU_PAD * 2.0;
    let mut y = panel.top() + SIDE_MENU_TOP_PAD;

    let button_at = |ui: &mut egui::Ui, y: f32, label: &str| -> bool {
        let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, TOP_MENU_BUTTON_HEIGHT));
        ui.put(r, egui::Button::new(label)).clicked()
    };

    if button_at(ui, y, "View all") {
        action = TopMenuAction::GoToViewAll;
    }
    y += TOP_MENU_BUTTON_HEIGHT + TOP_MENU_GAP;
    if button_at(ui, y, "Projects") {
        action = TopMenuAction::GoToProjects;
    }
    y += TOP_MENU_BUTTON_HEIGHT + TOP_MENU_GAP;
    if button_at(ui, y, "Json") {
        action = TopMenuAction::GoToJson;
    }
    y += TOP_MENU_BUTTON_HEIGHT + TOP_MENU_GAP;
    if button_at(ui, y, "New +") {
        action = TopMenuAction::NewPlus;
    }
    y += TOP_MENU_BUTTON_HEIGHT + TOP_MENU_GAP;

    let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, TOP_MENU_BUTTON_HEIGHT));
    ui.put(r, egui::Checkbox::new(hide_on_copy, "Hide on copy"));

    action
}