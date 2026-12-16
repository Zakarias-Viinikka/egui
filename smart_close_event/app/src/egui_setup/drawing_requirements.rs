use std::sync::Arc;

use eframe::egui::{self, mutex::Mutex};

use every_page_ever::smart_router::history::{send_history_message, HistoryMessage};
use every_page_ever::smart_router::{every_page::PageToRouteTo, router};

use crate::egui_setup::history_manager::HistoryManager;

pub struct NecessaryStructForEgui {
    page_enum: Arc<Mutex<PageToRouteTo>>,
    history_manager: HistoryManager,
}

impl<'a> NecessaryStructForEgui {
    pub fn new(history_manager: HistoryManager) -> Self {
        Self {
            page_enum: history_manager.shown_page(),
            history_manager,
        }
    }
}

impl eframe::App for NecessaryStructForEgui {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.history_manager.pump(ui.ctx());
        egui::CentralPanel::default().show(ui, |ui| {
            let tx = self.page_enum.lock().tx().clone();
            if ui.button("Back").clicked() {
                send_history_message(&tx, HistoryMessage::Back);
            }
            ui.separator();
            let ctx = CtxForActuallyDrawing {
                ui: ui,
                page_enum: Arc::clone(&self.page_enum),
            };
            (Self::literally_draw_the_page)(ctx);
        });
    }
}

pub trait LiterallyDrawThePage {
    fn literally_draw_the_page(ctx: CtxForActuallyDrawing);
}

impl LiterallyDrawThePage for NecessaryStructForEgui {
    fn literally_draw_the_page<'a>(ctx: CtxForActuallyDrawing<'a>) {
        let CtxForActuallyDrawing { ui, page_enum } = ctx;
        router::literally_draw_the_page(page_enum, ui);
    }
}

pub struct CtxForActuallyDrawing<'a> {
    pub ui: &'a mut egui::Ui,
    pub page_enum: Arc<Mutex<PageToRouteTo>>,
}