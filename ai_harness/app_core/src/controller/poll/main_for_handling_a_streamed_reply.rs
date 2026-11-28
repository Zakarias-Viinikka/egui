//! Handles one streamed event from the model. On Done, parses the reply
//! and hands it to the dispatcher.

use super::super::core::{Controller, Status};
use crate::deepseek::StreamEvent;

impl Controller {
    pub(crate) fn handle_stream_event(&mut self, event: StreamEvent) {
        match event {
            StreamEvent::Reasoning(text) => {
                self.thinking_buffer.push_str(&text);
                self.thinking_full.push_str(&text);
                if self.thinking_tick.elapsed() >= std::time::Duration::from_millis(1500) {
                    self.thinking = std::mem::take(&mut self.thinking_buffer);
                    self.thinking_tick = std::time::Instant::now();
                }
            }
            StreamEvent::Content(text) => {
                self.thinking_done = true;
                self.flush_thinking();
                self.reply.push_str(&text);
            }
            StreamEvent::Done => {
                self.thinking_done = true;
                self.flush_thinking();
                self.streaming = false;
                self.stream_handle = None;
                if let Some(current) = &mut self.current {
                    if let Some(turn) = current.turns.last_mut() {
                        turn.reply = self.reply.clone();
                    }
                }
                self.save_current();
                self.status = Status::Idle;
                let parsed = crate::reply::parse_with_header(&self.reply);
                self.dispatch_parsed_reply(parsed);
            }
            StreamEvent::Failed(message) => {
                self.thinking_done = true;
                self.streaming = false;
                self.stream_handle = None;
                self.status = Status::Failed(message);
            }
        }
    }

    pub(crate) fn flush_thinking(&mut self) {
        if !self.thinking_buffer.is_empty() {
            self.thinking = std::mem::take(&mut self.thinking_buffer);
        }
    }
}
