use std::sync::mpsc::Sender;
use std::sync::Arc;

use eframe::egui::{self, mutex::Mutex};

use crate::draw_me::DrawMe;
use crate::MainPages::AboutPage::view::AboutPageDrawer;
use crate::Modals::{Modal, PageModal};
use crate::smart_router::every_page::PageToRouteTo;
use crate::smart_router::history::{send_history_message, HistoryMessage};

#[derive(Clone)]
pub struct SettingsPageDrawer {
    pub tx: Sender<HistoryMessage>,
    pub modal: PageModal,
}

impl SettingsPageDrawer {
    pub fn new(tx: Sender<HistoryMessage>) -> Self {
        Self {
            tx,
            modal: PageModal::default(),
        }
    }
}

impl DrawMe for SettingsPageDrawer {
    fn draw_me(&self, ui: &mut egui::Ui, shown: &Arc<Mutex<PageToRouteTo>>) {
        draw_the_page(ui, &self.tx, shown);
    }
}

pub fn draw_the_page(
    ui: &mut egui::Ui,
    tx: &Sender<HistoryMessage>,
    shown: &Arc<Mutex<PageToRouteTo>>,
) {
    ui.heading("SettingsPage");
    ui.separator();
    if ui.button("Go to About page").clicked() {
        send_history_message(
            tx,
            HistoryMessage::PushPage(PageToRouteTo::About(AboutPageDrawer::new(tx.clone()))),
        );
    }
    if ui.button("Open Confirm modal").clicked() {
        send_history_message(tx, HistoryMessage::PushModal(Modal::Confirm));
    }
    if ui.button("Emit back").clicked() {
        send_history_message(tx, HistoryMessage::Back);
    }
    if ui.button("Show About directly through the route slot").clicked() {
        *shown.lock() = PageToRouteTo::About(AboutPageDrawer::new(tx.clone()));
    }
}
