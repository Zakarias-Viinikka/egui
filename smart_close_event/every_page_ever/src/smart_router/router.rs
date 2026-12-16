use std::sync::Arc;

use crate::draw_me::DrawMe;
use crate::smart_router::every_page::PageToRouteTo;
use eframe::egui::{self, mutex::Mutex};

pub fn literally_draw_the_page(page_to_route_to: Arc<Mutex<PageToRouteTo>>, ui: &mut egui::Ui) {
    // clone the page out so the lock is free while the page draws
    let page = page_to_route_to.lock().clone();
    let tx = page.tx().clone();

    page.draw_me(ui, &page_to_route_to);

    if let Some(modal) = page.modal().innermost().copied() {
        egui::Window::new(modal.title())
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                modal.draw_me(ui, &tx);
            });
    }
}