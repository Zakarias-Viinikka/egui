use std::sync::mpsc::Sender;
use std::sync::Arc;

use eframe::egui::{self, mutex::Mutex};

use crate::draw_me::DrawMe;
use crate::MainPages::SettingsPage::view::SettingsPageDrawer;
use crate::Modals::{Modal, PageModal};
use crate::smart_router::every_page::PageToRouteTo;
use crate::smart_router::history::{send_history_message, HistoryMessage};

#[derive(Clone)]
pub struct HomePageDrawer {
    pub tx: Sender<HistoryMessage>,
    pub modal: PageModal,
}

impl HomePageDrawer {
    pub fn new(tx: Sender<HistoryMessage>) -> Self {
        Self {
            tx,
            modal: PageModal::default(),
        }
    }
}

impl DrawMe for HomePageDrawer {
    fn draw_me(&self, ui: &mut egui::Ui, _shown: &Arc<Mutex<PageToRouteTo>>) {
        draw_the_page(ui, &self.tx);
    }
}

pub fn draw_the_page(ui: &mut egui::Ui, tx: &Sender<HistoryMessage>) {
    ui.heading("HomePage (first page - back does nothing here)");
    ui.separator();
    if ui.button("Go to Settings page").clicked() {
        send_history_message(
            tx,
            HistoryMessage::PushPage(PageToRouteTo::Settings(SettingsPageDrawer::new(
                tx.clone(),
            ))),
        );
    }
    if ui.button("Open Info modal").clicked() {
        send_history_message(tx, HistoryMessage::PushModal(Modal::Info));
    }
    if ui.button("Emit back").clicked() {
        send_history_message(tx, HistoryMessage::Back);
    }
}