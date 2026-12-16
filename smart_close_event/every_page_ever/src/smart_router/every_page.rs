use std::sync::mpsc::Sender;
use std::sync::Arc;

use eframe::egui::{self, mutex::Mutex};

use crate::draw_me::DrawMe;
use crate::MainPages::*;
use crate::Modals::PageModal;
use crate::smart_router::history::HistoryMessage;

#[derive(Clone)]
pub enum PageToRouteTo {
    Home(HomePage::view::HomePageDrawer),
    Settings(SettingsPage::view::SettingsPageDrawer),
    About(AboutPage::view::AboutPageDrawer),
}

impl PageToRouteTo {
    pub fn tx(&self) -> &Sender<HistoryMessage> {
        match self {
            PageToRouteTo::Home(page) => &page.tx,
            PageToRouteTo::Settings(page) => &page.tx,
            PageToRouteTo::About(page) => &page.tx,
        }
    }

    pub fn modal(&self) -> &PageModal {
        match self {
            PageToRouteTo::Home(page) => &page.modal,
            PageToRouteTo::Settings(page) => &page.modal,
            PageToRouteTo::About(page) => &page.modal,
        }
    }

    pub fn modal_mut(&mut self) -> &mut PageModal {
        match self {
            PageToRouteTo::Home(page) => &mut page.modal,
            PageToRouteTo::Settings(page) => &mut page.modal,
            PageToRouteTo::About(page) => &mut page.modal,
        }
    }
}

impl DrawMe for PageToRouteTo {
    fn draw_me(&self, ui: &mut egui::Ui, shown: &Arc<Mutex<PageToRouteTo>>) {
        match self {
            PageToRouteTo::Home(page) => page.draw_me(ui, shown),
            PageToRouteTo::Settings(page) => page.draw_me(ui, shown),
            PageToRouteTo::About(page) => page.draw_me(ui, shown),
        }
    }
}