use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;

use eframe::egui::{self, mutex::Mutex};

use every_page_ever::MainPages::HomePage::view::HomePageDrawer;
use every_page_ever::smart_router::every_page::PageToRouteTo;
use every_page_ever::smart_router::history::{log_error, HistoryMessage};

pub struct HistoryManager {
    history: Vec<PageToRouteTo>,
    shown: Arc<Mutex<PageToRouteTo>>,
    rx: Receiver<HistoryMessage>,
}

impl HistoryManager {
    pub fn new() -> (Self, Sender<HistoryMessage>) {
        let (tx, rx) = mpsc::channel();
        let first_page = PageToRouteTo::Home(HomePageDrawer::new(tx.clone()));
        let history = vec![first_page.clone()];
        let shown = Arc::new(Mutex::new(first_page));
        (Self { history, shown, rx }, tx)
    }

    pub fn shown_page(&self) -> Arc<Mutex<PageToRouteTo>> {
        Arc::clone(&self.shown)
    }

    pub fn pump(&mut self, ctx: &egui::Context) {
        // a page can write into the route slot directly; keep the stack top in step with it
        self.sync_top();

        loop {
            match self.rx.try_recv() {
                Ok(message) => self.apply(message),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    log_error(
                        "pump",
                        "app/src/egui_setup/history_manager.rs",
                        "history channel disconnected",
                    );
                    break;
                }
            }
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.apply(HistoryMessage::Back);
        }
    }

    fn apply(&mut self, message: HistoryMessage) {
        match message {
            HistoryMessage::PushPage(page) => self.push_page(page),
            HistoryMessage::PopPage => self.pop_page(),
            HistoryMessage::PushModal(modal) => {
                self.mutate_shown(|current| current.modal_mut().push(modal));
            }
            HistoryMessage::PopModal => {
                self.mutate_shown(|current| current.modal_mut().pop());
            }
            HistoryMessage::Back => self.handle_back(),
        }
    }

    fn handle_back(&mut self) {
        let closed_a_modal = self.mutate_shown(|current| current.modal_mut().pop());
        if closed_a_modal {
            return;
        }
        self.pop_page();
    }

    fn push_page(&mut self, page: PageToRouteTo) {
        self.sync_top();
        self.history.push(page.clone());
        *self.shown.lock() = page;
    }

    fn pop_page(&mut self) {
        self.sync_top();
        if self.history.len() <= 1 {
            return; // first page: nothing to go back to
        }
        self.history.pop();
        if let Some(top) = self.history.last() {
            *self.shown.lock() = top.clone();
        }
    }

    fn mutate_shown<R>(&mut self, change: impl FnOnce(&mut PageToRouteTo) -> R) -> R {
        let mut guard = self.shown.lock();
        let result = change(&mut guard);
        if let Some(top) = self.history.last_mut() {
            *top = (*guard).clone();
        }
        result
    }

    fn sync_top(&mut self) {
        let shown = self.shown.lock().clone();
        match self.history.last_mut() {
            Some(top) => *top = shown,
            None => log_error(
                "sync_top",
                "app/src/egui_setup/history_manager.rs",
                "history is empty",
            ),
        }
    }
}
