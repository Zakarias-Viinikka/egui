use std::sync::mpsc::Sender;

use eframe::egui;

use crate::smart_router::history::{send_history_message, HistoryMessage};

#[derive(Clone, Copy, Debug)]
pub enum Modal {
    Info,
    Confirm,
    NestedDetail,
}

impl Modal {
    pub fn title(&self) -> &'static str {
        match self {
            Modal::Info => "Info modal",
            Modal::Confirm => "Confirm modal",
            Modal::NestedDetail => "Nested detail modal",
        }
    }

    pub fn draw_me(&self, ui: &mut egui::Ui, tx: &Sender<HistoryMessage>) {
        ui.label(match self {
            Modal::Info => "This is the Info modal.",
            Modal::Confirm => "Are you sure?",
            Modal::NestedDetail => "This modal was opened from inside another modal.",
        });
        ui.separator();
        if ui.button("Close this modal (back)").clicked() {
            send_history_message(tx, HistoryMessage::Back);
        }
        if ui.button("Open nested modal").clicked() {
            send_history_message(tx, HistoryMessage::PushModal(Modal::NestedDetail));
        }
    }
}

#[derive(Clone)]
pub struct ModalNode {
    pub modal: Modal,
    pub next: Option<Box<ModalNode>>,
}

#[derive(Clone, Default)]
pub struct PageModal {
    pub chain: Option<Box<ModalNode>>,
}

impl PageModal {
    pub fn push(&mut self, modal: Modal) {
        push_node(&mut self.chain, modal);
    }

    pub fn pop(&mut self) -> bool {
        pop_node(&mut self.chain)
    }

    pub fn innermost(&self) -> Option<&Modal> {
        let mut node = self.chain.as_deref();
        while let Some(current) = node {
            if current.next.is_none() {
                return Some(&current.modal);
            }
            node = current.next.as_deref();
        }
        None
    }

    pub fn is_empty(&self) -> bool {
        self.chain.is_none()
    }
}

fn push_node(slot: &mut Option<Box<ModalNode>>, modal: Modal) {
    match slot {
        Some(node) => push_node(&mut node.next, modal),
        None => *slot = Some(Box::new(ModalNode { modal, next: None })),
    }
}

fn pop_node(slot: &mut Option<Box<ModalNode>>) -> bool {
    match slot {
        None => false,
        Some(node) if node.next.is_none() => {
            *slot = None;
            true
        }
        Some(node) => pop_node(&mut node.next),
    }
}