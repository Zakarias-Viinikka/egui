use std::sync::Arc;

use eframe::egui::{self, mutex::Mutex};

use crate::smart_router::every_page::PageToRouteTo;

pub trait DrawMe {
    fn draw_me(&self, ui: &mut egui::Ui, shown: &Arc<Mutex<PageToRouteTo>>);
}