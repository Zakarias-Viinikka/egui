//! Building the API message list and starting a request.

use super::core::{Controller, Status};
use crate::chat::{DEFAULT_NAME, Turn};
use crate::deepseek::{self, ApiMessage};

impl Controller {
    pub fn send(&mut self, text: String) {
        self.reset_chain_counters();
        self.send_internal(text, None, Vec::new());
    }

    pub fn send_with_chips(&mut self, text: String, chips: Vec<String>) {
        self.reset_chain_counters();
        self.send_internal(text, None, chips);
    }

    pub(crate) fn send_internal(
        &mut self,
        text: String,
        auto_label: Option<String>,
        chips: Vec<String>,
    ) {
        if self.streaming {
            crate::log::note("send_internal", "dropped: a reply is still streaming");
            return;
        }
        self.pending = None;
        self.pending_header = None;
        self.pending_footer = None;
        self.approval_note.clear();
        self.reset_thinking();
        self.zap_result = None;
        self.shell_output = None;
        if !deepseek::USE_FAKE_RESPONSES && self.api_key.is_none() {
            self.status = Status::Failed(
                "No API key set. Open settings (the cogwheel) and enter it.".to_string(),
            );
            return;
        }
        let api_key = self.api_key.clone().unwrap_or_default();
        let Some(current) = &mut self.current else {
            return;
        };
        if current.turns.is_empty() && current.name == DEFAULT_NAME {
            current.name = title_from(&text);
        }
        current.turns.push(Turn {
            user: text.clone(),
            reply: String::new(),
            auto: false,
            auto_sent: auto_label,
            interrupted: false,
            chips,
        });
        self.save_current();
        self.last_user_message = text.clone();
        self.reply.clear();
        self.status = Status::Streaming;
        self.streaming = true;
        let messages = self.build_api_messages();
        self.stream_handle = Some(self.runtime.spawn(deepseek::stream_chat(
            api_key,
            messages,
            self.tx.clone(),
            self.repaint.clone(),
        )));
    }

    fn build_api_messages(&self) -> Vec<ApiMessage> {
        let Some(current) = &self.current else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(current.turns.len() * 2 + 1);
        if !self.system_prompt.trim().is_empty() {
            out.push(ApiMessage::system(self.system_prompt.clone()));
        }
        for turn in &current.turns {
            out.push(ApiMessage::user(expand_chips(&turn.user, &turn.chips)));
            if !turn.reply.is_empty() {
                out.push(ApiMessage::assistant(turn.reply.clone()));
            }
        }
        out
    }
}

fn expand_chips(user: &str, chips: &[String]) -> String {
    if chips.is_empty() {
        return user.to_string();
    }
    let mut out = String::new();
    for (i, chip) in chips.iter().enumerate() {
        if i > 0 {
            out.push_str("\n\n");
        }
        out.push_str(chip);
    }
    if !user.trim().is_empty() {
        out.push_str("\n\n");
        out.push_str(user);
    }
    out
}

fn title_from(text: &str) -> String {
    const MAX: usize = 40;
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let mut title: String = line.chars().take(MAX).collect();
    if line.chars().count() > MAX {
        title.push('…');
    }
    if title.is_empty() {
        DEFAULT_NAME.to_string()
    } else {
        title
    }
}
