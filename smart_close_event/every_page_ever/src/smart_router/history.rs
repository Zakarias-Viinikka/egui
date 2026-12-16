use std::sync::mpsc::Sender;

use crate::Modals::Modal;
use crate::smart_router::every_page::PageToRouteTo;

pub enum HistoryMessage {
    PushPage(PageToRouteTo),
    PopPage,
    PushModal(Modal),
    PopModal,
    Back,
}

pub fn send_history_message(tx: &Sender<HistoryMessage>, message: HistoryMessage) {
    if let Err(error) = tx.send(message) {
        log_error(
            "send_history_message",
            "every_page_ever/src/smart_router/history.rs",
            &error.to_string(),
        );
    }
}

pub fn log_error(method: &str, file: &str, err_msg: &str) {
    eprintln!("error: {err_msg} (method: {method}, file: {file})");
}
