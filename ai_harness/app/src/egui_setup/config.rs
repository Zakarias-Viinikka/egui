pub fn fullscreen_no_menu() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_fullscreen(true)
            .with_decorations(false),
        ..Default::default()
    }
}

pub fn normal_menu() -> eframe::NativeOptions {
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([800.0, 600.0])
        .with_decorations(true);
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    }
}

/// The robot in app/assets/icon.png, decoded to the RGBA pixels eframe wants.
/// Returns None if the embedded PNG can't be decoded, so the window just keeps
/// the default icon.
fn window_icon() -> Option<eframe::egui::IconData> {
    const PNG: &[u8] = include_bytes!("../../assets/icon.png");
    let image = match image::load_from_memory_with_format(PNG, image::ImageFormat::Png) {
        Ok(image) => image.to_rgba8(),
        Err(e) => {
            app_core::log::note("window_icon", &format!("decoding icon.png: {e}"));
            return None;
        }
    };
    let (width, height) = image.dimensions();
    Some(eframe::egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}
