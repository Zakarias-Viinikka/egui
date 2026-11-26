pub fn normal_menu() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1040.0, 780.0])
            .with_decorations(true),
        centered: true,
        persist_window: false,
        ..Default::default()
    }
}
