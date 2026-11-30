//! The big match: what to do with each parsed reply shape.

use super::super::core::{Controller, Status};
use crate::reply::{self, ParsedReply, Reply};

const FORMAT_ERROR_CAP: u32 = 3;
const READ_CHAIN_CAP: u32 = 20;
const EMPTY_REPLY_CAP: u32 = 2;

impl Controller {
    pub(crate) fn dispatch_parsed_reply(&mut self, parsed: ParsedReply) {
        let header = parsed.header;
        let footer = parsed.footer;
        let reply = parsed.reply;
        let is_reasoning_only = if let Reply::Text(_) = &reply {
            self.reply.trim().is_empty() && !self.thinking_full.trim().is_empty()
        } else {
            false
        };
        if !is_reasoning_only {
            self.empty_reply_count = 0;
        }
        match reply {
            Reply::Zap(block) if reply::is_read(&block) => {
                self.clear_pending();
                self.format_error_count = 0;
                if self.read_count < READ_CHAIN_CAP {
                    self.read_count += 1;
                    if let Some(current) = &mut self.current {
                        if let Some(turn) = current.turns.last_mut() {
                            turn.auto = true;
                        }
                    }
                    self.save_current();
                    self.start_zap(block);
                } else {
                    self.status = Status::Failed(format!(
                        "{READ_CHAIN_CAP} reads in a row. Waiting for you; Continue lets it go on."
                    ));
                }
            }
            Reply::Zap(block) => {
                self.format_error_count = 0;
                self.read_count = 0;
                let after_error = self
                    .current
                    .as_ref()
                    .and_then(|c| c.turns.last())
                    .and_then(|t| t.auto_sent.as_deref())
                    == Some("zap error report");
                // Zapgui applies chains inside a whitelisted folder with no
                // review window of its own, so asking here as well meant
                // clicking twice for work it already trusts.
                if after_error {
                    self.clear_pending();
                    self.start_zap(block);
                    return;
                }
                // `retry` and `last` are plain text requests, not chains:
                // zapgui's text side handles them, and its chain parser has
                // no such word, so a chain verdict would come back
                // Unparseable before a request that zapgui could answer
                // ever got out of here. They open a review window on
                // zapgui's side, so this asks for approval here first, the
                // same as a chain that needs it.
                use super::super::main_for_running_a_zap_chain::{route_for, Route};
                if matches!(route_for(&block), Route::Request) {
                    self.put_pending(Reply::Zap(block), header, footer);
                    return;
                }
                use crate::zap_whitelist_copied_from_zapgui::ChainVerdict;
                match crate::zap_whitelist_copied_from_zapgui::chain_verdict(&block) {
                    ChainVerdict::AutoRun => {
                        self.clear_pending();
                        self.start_zap(block);
                    }
                    ChainVerdict::Ask => {
                        self.put_pending(Reply::Zap(block), header, footer);
                    }
                    ChainVerdict::Unparseable(e) => {
                        self.clear_pending();
                        // Sending the block anyway would reach zapgui's own
                        // parser, which is the one that actually decides.
                        // But the user shouldn't be asked to approve a block
                        // the harness could not read, so this goes back to
                        // the model the same way a socket error does: same
                        // label, same cap.
                        self.handle_zap_socket_result(
                            self.zap_epoch,
                            Err(format!(
                                "{e} (the harness could not parse this block, so it was not sent to zapgui)"
                            )),
                        );
                    }
                }
            }
            Reply::Shell(block) => {
                self.format_error_count = 0;
                self.read_count = 0;
                let trimmed = block.trim();
                let matched = self
                    .current
                    .as_ref()
                    .is_some_and(|c| c.pre_approved.iter().any(|cmd| cmd == trimmed));
                if matched && !self.shell_running {
                    self.clear_pending();
                    match crate::shell::spawn_block(&block, self.repaint.clone()) {
                        Ok(run) => {
                            self.shell_running = true;
                            self.shell_output = Some(String::new());
                            self.shell_auto_send = true;
                            self.shell_run = Some(run);
                        }
                        Err(e) => {
                            self.shell_auto_send = false;
                            self.send_internal(
                                format!("shell error: {e}"),
                                Some("shell output".to_string()),
                                Vec::new(),
                            );
                        }
                    }
                } else {
                    self.put_pending(Reply::Shell(block), header, footer);
                }
            }
            Reply::Text(_) => {
                self.clear_pending();
                self.format_error_count = 0;
                self.read_count = 0;
                if is_reasoning_only {
                    self.empty_reply_count += 1;
                    if self.empty_reply_count < EMPTY_REPLY_CAP {
                        let reasoning = self.thinking_full.clone();
                        self.thinking.clear();
                        self.thinking_buffer.clear();
                        self.thinking_full.clear();
                        self.thinking_done = false;
                        self.thinking_tick = std::time::Instant::now();
                        let msg = format!(
                            "Your last message had no text, only reasoning. This message is automatically forwarded so that reasoning isn't lost — you can't see your own reasoning in the conversation, only the text you sent. Do not respond to it directly. Your reasoning: [{reasoning}]"
                        );
                        self.send_internal(
                            msg,
                            Some("reasoning forwarded".to_string()),
                            Vec::new(),
                        );
                    } else {
                        self.status = Status::Failed(format!(
                            "{EMPTY_REPLY_CAP} empty replies in a row. Waiting for you."
                        ));
                    }
                }
            }
            Reply::FormatError(e) => {
                self.clear_pending();
                self.format_error_count += 1;
                if self.format_error_count < FORMAT_ERROR_CAP {
                    let correction = format!(
                        "Format error: {e}. One block per message, or a header followed by exactly one block. No text after the block. Do not resend. Reply with text only — explain what you were trying to do — and wait for me to respond."
                    );
                    self.send_internal(
                        correction,
                        Some("format correction".to_string()),
                        Vec::new(),
                    );
                } else {
                    self.status = Status::Failed(format!(
                        "{FORMAT_ERROR_CAP} format errors in a row. Waiting for you."
                    ));
                }
            }
            Reply::ProposePreApprove(command) => {
                self.put_pending(Reply::ProposePreApprove(command), header, footer);
                self.format_error_count = 0;
                self.read_count = 0;
            }
            Reply::ListPreApprovals => {
                self.clear_pending();
                self.format_error_count = 0;
                self.read_count = 0;
                let list = self
                    .current
                    .as_ref()
                    .map(|c| c.pre_approved.clone())
                    .unwrap_or_default();
                let text = if list.is_empty() {
                    "none".to_string()
                } else {
                    list.join("\n")
                };
                self.send_internal(
                    text,
                    Some("pre-approval list".to_string()),
                    Vec::new(),
                );
            }
        }
    }
}