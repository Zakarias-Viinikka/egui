use eframe::egui;

use crate::egui_setup::{
    config,
    drawing_requirements::{self},
    post_init_config,
};

pub fn run() -> eframe::Result<()> {
    // Move an oversized log aside before anything appends to it, so the
    // rotation can never race a write.
    app_core::log::rotate_at_startup();
    let options = config::normal_menu();

    let post_init_options = get_all_post_init_options();

    eframe::run_native(
        "hello",
        options,
        // The |cc| { ... } below is a closure. eframe calls it ONE time.
        // It's called after the window exists, before the first frame is drawn.
        // There is no Ui yet. cc.egui_ctx is the Context, and it exists here.
        Box::new(move |cc| {
            // runs ONE time
            cc.egui_ctx.set_theme(eframe::egui::ThemePreference::Dark);
            install_fonts(&cc.egui_ctx);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            draw_once_on_startup(&cc.egui_ctx, post_init_options);
            // runs ONE time. Hands the App to eframe.
            // After this, eframe calls App::ui every frame, forever.
            Ok(Box::new(drawing_requirements::NecessaryStructForEgui::new(
                cc.egui_ctx.clone(),
            )))
        }),
    )
}

/// System fonts pushed onto egui's defaults as fallbacks, so text beyond Latin
/// renders: egui's own fonts have no CJK and cover few other scripts.
const FALLBACK_FONTS: &[&str] = &[
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansMath-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansHebrew-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansThai-Regular.ttf",
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
];

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for path in FALLBACK_FONTS {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) => {
                app_core::log::note("install_fonts", &format!("{path}: {e}"));
                continue;
            }
        };
        let name = match std::path::Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
        {
            Some(name) => name.to_string(),
            None => {
                app_core::log::note(
                    "install_fonts",
                    &format!("no file name in {path}"),
                );
                continue;
            }
        };
        fonts
            .font_data
            .insert(name.clone(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        for family in [egui::FontFamily::Monospace, egui::FontFamily::Proportional] {
            fonts.families.entry(family).or_default().push(name.clone());
        }
    }
    ctx.set_fonts(fonts);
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
