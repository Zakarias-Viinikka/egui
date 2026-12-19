//! Handles one streamed event from the model. On Done, parses the reply
//! and hands it to the dispatcher.

use super::super::controller_state::Controller;
use super::super::types::Status;
use crate::deepseek::StreamEvent;

impl Controller {
    pub(crate) fn handle_stream_event(
        &mut self,
        chat_id: &str,
        epoch: u64,
        event: StreamEvent,
    ) {
        // The event names its chat and the request that produced it. A stale
        // epoch means the task was cancelled or replaced, so the chunk is
        // from a reply that no longer exists.
        let current = match self.session(chat_id) {
            Some(session) => session.stream_epoch,
            None => return,
        };
        if epoch != current {
            return;
        }
        match event {
            StreamEvent::Reasoning(text) => {
                self.with_session(chat_id, |session| {
                    if session.thinking_started.is_none() {
                        session.thinking_started = Some(std::time::Instant::now());
                    }
                    session.thinking_buffer.push_str(&text);
                    session.thinking_full.push_str(&text);
                    if session.thinking_tick.elapsed()
                        >= std::time::Duration::from_millis(1500)
                    {
                        session.thinking = std::mem::take(&mut session.thinking_buffer);
                        session.thinking_tick = std::time::Instant::now();
                    }
                });
            }
            StreamEvent::Content(text) => {
                self.with_session(chat_id, |session| {
                    session.mark_thinking_done();
                    session.flush_thinking();
                    session.reply.push_str(&text);
                });
            }
            StreamEvent::Restart => {
                self.with_session(chat_id, |session| {
                    session.thinking_done = false;
                    session.thinking_started = None;
                    session.thinking_time = None;
                    session.thinking.clear();
                    session.thinking_buffer.clear();
                    session.thinking_full.clear();
                    session.thinking_tick = std::time::Instant::now();
                    session.reply.clear();
                });
            }
            StreamEvent::Done => {
                let reply = self
                    .with_session(chat_id, |session| {
                        session.mark_thinking_done();
                        session.flush_thinking();
                        session.streaming = false;
                        session.stream_handle = None;
                        session.last_reply_elapsed =
                            session.request_started_at.take().map(|t| t.elapsed());
                        let reply = session.reply.clone();
                        if let Some(turn) = session.chat.turns.last_mut() {
                            turn.reply = reply.clone();
                        }
                        session.status = Status::Idle;
                        reply
                    })
                    .unwrap_or_default();
                self.save_session(chat_id);
                // The model's tool-call token is not an answer and not this
                // app's business, so a reply carrying it is dropped before the
                // parser sees it. Only the reasoning it produced is kept.
                if reply.contains(crate::reply::FAILED_OUTPUT_TOKEN) {
                    self.handle_failed_output(chat_id);
                    return;
                }
                let parsed = crate::reply::parse_with_header(&reply);
                let is_final_text = matches!(&parsed.reply, crate::reply::Reply::Text(_));
                // A subagent's reply goes to the chat that started it: the
                // deliberate reply sections when it wrote any, otherwise its
                // plain text. Only from a reply that parsed: a format error
                // is asked to try again, and its text would otherwise arrive,
                // and arrive twice, once for the rejected reply and once for
                // the retry.
                if !matches!(parsed.reply, crate::reply::Reply::FormatError(_)) {
                    self.deliver_deliberate_replies(chat_id, is_final_text);
                }
                let handover_pending = self
                    .session(chat_id)
                    .is_some_and(|s| s.handover_pending);
                let rejected = matches!(parsed.reply, crate::reply::Reply::FormatError(_));
                self.dispatch_parsed_reply(chat_id, parsed);
                // A plain-text reply to the context handover ask opens a new
                // chat named after this one, with the handover sent there as
                // its first message.
                if handover_pending && !rejected {
                    self.with_session(chat_id, |session| {
                        session.handover_pending = false;
                    });
                    if is_final_text {
                        self.start_handover_chat(chat_id, reply);
                    }
                }
            }
            StreamEvent::Failed(message) => {
                self.with_session(chat_id, |session| {
                    session.mark_thinking_done();
                    session.streaming = false;
                    session.stream_handle = None;
                    session.request_started_at = None;
                    session.last_reply_elapsed = None;
                    session.status = Status::Failed(message);
                });
            }
        }
    }
}