use eframe::egui;

use crate::egui_setup::{
    config,
    drawing_requirements::{self},
    history_manager::HistoryManager,
    post_init_config,
};

pub fn run() -> eframe::Result<()> {
    let options = config::normal_menu();

    let (history_manager, tx) = HistoryManager::new();
    // the HistoryManager is owned by the drawer struct, which hands tx down to the pages
    let egui_drawing_for_eternity_main =
        drawing_requirements::NecessaryStructForEgui::new(history_manager);
    // keep the root tx alive; the first page already holds a clone
    let _root_tx = tx;

    let post_init_options = get_all_post_init_options();

    eframe::run_native(
        "smart_close_event",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(eframe::egui::Visuals::light());
            draw_once_on_startup(&cc.egui_ctx, post_init_options);
            Ok(Box::new(egui_drawing_for_eternity_main))
        }),
    )
}

fn get_all_post_init_options() -> Vec<Box<dyn FnOnce(&egui::Context)>> {
    let mut post_init_options: Vec<Box<dyn FnOnce(&egui::Context)>> = vec![];
    post_init_options.push(Box::new(post_init_config::set_windowed_fullscreen));
    post_init_options
}

fn draw_once_on_startup(
    ctx: &egui::Context,
    post_init_options: Vec<Box<dyn FnOnce(&egui::Context)>>,
) {
    for option in post_init_options {
        option(ctx);
    }
}