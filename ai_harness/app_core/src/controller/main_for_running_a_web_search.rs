//! Running a websearch block: the prompt goes to Tavily, and the answer comes
//! back as a plain user message.
//!
//! The search is its own channel, not the stream one. A stream event carries
//! a reply that fills a tab's reply buffer; this carries an answer that
//! becomes a user turn, so it must not land in the middle of a stream.

use super::controller_state::Controller;
use super::types::Status;

impl Controller {
    /// Starts the search for a block the user approved. The prompt is logged,
    /// never kept: it is already in the turn the model wrote it on.
    pub(crate) fn start_web_search(&mut self, chat_id: &str, prompt: String) {
        let Some(api_key) = self.tavily_api_key.clone() else {
            let message =
                "No Tavily API key set. Open settings (the cogwheel) and enter it."
                    .to_string();
            self.with_session(chat_id, |session| {
                session.status = Status::Failed(message);
            });
            return;
        };
        let epoch = match self.with_session(chat_id, |session| {
            session.search_running = true;
            session.search_epoch += 1;
            session.search_epoch
        }) {
            Some(epoch) => epoch,
            None => return,
        };
        crate::log::note(
            "start_web_search",
            &format!("chat={chat_id} epoch={epoch} prompt_len={}", prompt.len()),
        );
        let tx = self.search_tx.clone();
        let gate = self.tavily_gate.clone();
        let repaint = self.repaint.clone();
        let id = chat_id.to_string();
        let handle = self.runtime.spawn(async move {
            let result = crate::tavily::search(api_key, prompt, gate).await;
            let _ = tx.send((id, epoch, result));
            (*repaint)();
        });
        self.with_session(chat_id, |session| session.search_handle = Some(handle));
    }

    /// Handles one finished search. `epoch` must match the chat's current
    /// one: a search that was stopped, or replaced by a newer one, has
    /// already bumped it and its answer is dropped here.
    pub(crate) fn handle_web_search_result(
        &mut self,
        chat_id: &str,
        epoch: u64,
        result: Result<String, String>,
    ) {
        // `with_session` hands back None when the tab is gone, and the
        // closure hands back None when the epoch is stale, so the two are
        // flattened before either can count as current.
        let current = self
            .with_session(chat_id, |session| {
                if session.search_epoch != epoch {
                    return None;
                }
                session.search_running = false;
                session.search_handle = None;
                Some(())
            })
            .flatten()
            .is_some();
        if !current {
            crate::log::note(
                "handle_web_search_result",
                &format!("dropped: chat={chat_id} epoch={epoch} is stale"),
            );
            return;
        }
        match result {
            Ok(answer) => {
                self.send_internal(chat_id, answer, Some("web search".to_string()), Vec::new());
            }
            Err(e) => {
                let message = format!("web search failed: {e}");
                self.bump_error(crate::error_stats::WEB_SEARCH_FAILED);
                crate::log::note("handle_web_search_result", &message);
                self.with_session(chat_id, |session| {
                    session.status = Status::Failed(message);
                });
            }
        }
    }

    /// Drops a search in flight on this chat. Its answer, when it arrives,
    /// is thrown away by the epoch check.
    pub(crate) fn stop_web_search_of(&mut self, chat_id: &str) {
        self.with_session(chat_id, |session| {
            if !session.search_running {
                return;
            }
            if let Some(handle) = session.search_handle.take() {
                handle.abort();
            }
            session.search_running = false;
            session.search_epoch += 1;
        });
    }
}
