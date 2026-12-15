//! Starting a zap command on the Unix socket. The result comes back through
//! `poll()`.
//!
//! zapgui's socket runs one chain at a time, so a chain from a second tab
//! waits in `zap_queue` until the first one reports. Reads run inside the
//! harness and never touch the socket, so they never wait.

use super::controller_state::Controller;
use crate::zap_client::ChainKind;

impl Controller {
    pub(crate) fn start_zap(&mut self, chat_id: &str, block: String) {
        if first_word(&block) == "rg" {
            if self.socket_chain.is_some() {
                self.queue_zap(chat_id, block);
                return;
            }
            self.start_rg(chat_id, block);
            return;
        }
        let route = route_for(&block);
        // A read is handled here, not by zapgui, so nothing about the socket
        // applies to it.
        if matches!(route, Route::Read) {
            self.spawn_zap(chat_id, route, block);
            return;
        }
        if self.socket_chain.is_some() {
            self.queue_zap(chat_id, block);
            return;
        }
        self.socket_chain = Some(chat_id.to_string());
        self.spawn_zap(chat_id, route, block);
    }

    /// Parks a block until the socket frees up. The tab it belongs to shows
    /// "zap running" while it waits, which is honest: the block is going out.
    fn queue_zap(&mut self, chat_id: &str, block: String) {
        self.with_session(chat_id, |session| {
            session.zap_running = true;
            session.zap_result = None;
        });
        self.zap_queue.push((chat_id.to_string(), block));
    }

    /// Starts the next queued block, if any. Called once the socket is free.
    pub(crate) fn start_queued_zap_if_any(&mut self) {
        while !self.zap_queue.is_empty() {
            let (chat_id, block) = self.zap_queue.remove(0);
            // The tab may have been closed while its block waited.
            if self.session(&chat_id).is_none() {
                continue;
            }
            self.start_zap(&chat_id, block);
            return;
        }
    }

    fn spawn_zap(&mut self, chat_id: &str, route: Route, block: String) {
        let Some(epoch) = self.with_session(chat_id, |session| {
            session.zap_running = true;
            session.zap_result = None;
            session.zap_epoch
        }) else {
            if self.socket_chain.as_deref() == Some(chat_id) {
                self.socket_chain = None;
                self.start_queued_zap_if_any();
            }
            return;
        };
        let id = chat_id.to_string();
        let tx = self.zap_tx.clone();
        let repaint = self.repaint.clone();
        crate::log::note(
            "start_zap",
            &format!(
                "chat={id} epoch={epoch} route={} block={:?}",
                route.name(),
                first_word(&block)
            ),
        );
        self.runtime.spawn_blocking(move || {
            let route_name = route.name();
            let res = match route {
                Route::Request => crate::zap_client::send_request(&block),
                Route::Read => crate::zap_read_copied_from_zapcli::run_block(&block)
                    .map(|text| (ChainKind::Ok, text)),
                Route::Chain => crate::zap_client::run_chain(&block),
            };
            match &res {
                Ok((kind, text)) => crate::log::note(
                    "zap_client returned",
                    &format!("route={route_name} kind={kind:?} len={}", text.len()),
                ),
                Err(e) => crate::log::note(
                    "zap_client returned",
                    &format!("route={route_name} error={e}"),
                ),
            }
            if let Err(e) = tx.send((id, epoch, res)) {
                crate::log::note(
                    "start_zap",
                    &format!("could not hand back epoch={epoch}: {e}"),
                );
            }
            (*repaint)();
        });
    }

    /// rg needs its own frame kind and a cwd of its own. That cwd is pulled
    /// from the first absolute path in the block.
    fn start_rg(&mut self, chat_id: &str, block: String) {
        let args = rg_args(&block);
        let Some(epoch) = self.with_session(chat_id, |session| {
            session.zap_running = true;
            session.zap_result = None;
            session.zap_epoch
        }) else {
            return;
        };
        let id = chat_id.to_string();
        match resolve_rg_cwd_and_args(&args) {
            Ok((cwd, final_args)) => {
                self.socket_chain = Some(id.clone());
                let tx = self.zap_tx.clone();
                let repaint = self.repaint.clone();
                self.runtime.spawn_blocking(move || {
                    let res = crate::zap_client::send_rg_run(&cwd, &final_args);
                    let _ = tx.send((id, epoch, res));
                    (*repaint)();
                });
            }
            Err(e) => {
                // Nothing reached the socket, so nothing has to be freed.
                let _ = self.zap_tx.send((id, epoch, Err(e)));
            }
        }
    }
}

pub(super) fn first_word(block: &str) -> &str {
    block
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or("")
}

/// Where a block goes.
impl Route {
    fn name(&self) -> &'static str {
        match self {
            Route::Request => "request",
            Route::Read => "read",
            Route::Chain => "chain",
        }
    }
}

pub(super) enum Route {
    /// A plain text Request. `retry` and `last` have handlers on zapgui's
    /// text side that its chain parser doesn't know about.
    Request,
    /// Handled here, in zap_read_copied_from_zapcli. zap's wire has no
    /// read verbs, so a read sent to zapgui comes back as "zapgui: got ...".
    Read,
    /// Run by zapgui as a chain.
    Chain,
}

/// Decided from every non-blank line, not the first word, so a block mixing
/// verbs never has half of it run. A mixed block is neither a read nor a
/// text request, so it goes to zapgui as a chain, which rejects it.
pub(super) fn route_for(block: &str) -> Route {
    let verbs: Vec<&str> = block
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| l.split_whitespace().next().unwrap_or(""))
        .collect();
    if verbs.is_empty() {
        return Route::Chain;
    }
    if verbs
        .iter()
        .all(|v| crate::zap_read_copied_from_zapcli::VERBS.contains(v))
    {
        return Route::Read;
    }
    // retry and last go to zapgui's text handler, which knows them and their
    // arguments. A retry can carry replacement bodies, so this looks at the
    // first word only: "retry 2 5 <body>" is still one text request, and
    // sending it down the chain path would reach a parser with no retry verb.
    if matches!(verbs[0], "retry" | "last") {
        return Route::Request;
    }
    Route::Chain
}

/// Resolves the cwd for an rg call and checks any other absolute path sits
/// inside it. First absolute path wins; if it's a file, its parent becomes
/// the cwd. Any later absolute path outside that folder is refused, because
/// one rg call searches one folder tree.
fn resolve_rg_cwd_and_args(args: &[String]) -> Result<(String, Vec<String>), String> {
    let abs_indices: Vec<usize> = args
        .iter()
        .enumerate()
        .filter(|(_, t)| t.starts_with('/') || t.starts_with("~/"))
        .map(|(i, _)| i)
        .collect();
    let first_idx = *abs_indices.first().ok_or_else(|| {
        "rg: no absolute path. Every rg block needs one absolute path so the harness can set the folder it searches from.".to_string()
    })?;
    let first = expand_tilde(&args[first_idx])?;
    let first_path = std::path::Path::new(&first);
    let cwd = if first_path.is_file() {
        first_path
            .parent()
            .map(|p| p.display().to_string())
            .ok_or_else(|| format!("rg: can't find a parent folder of {first}"))?
    } else {
        first
    };
    for &idx in abs_indices.iter().skip(1) {
        let other = expand_tilde(&args[idx])?;
        if !std::path::Path::new(&other).starts_with(&cwd) {
            return Err(format!(
                "rg: named path {other} is outside {cwd}. One rg call searches one folder tree; send separate rg blocks for different trees."
            ));
        }
    }
    Ok((cwd, args.to_vec()))
}

fn expand_tilde(path: &str) -> Result<String, String> {
    if let Some(suffix) = path.strip_prefix("~/") {
        let home = std::env::var("HOME")
            .map_err(|_| "rg: HOME is not set, can't expand ~/".to_string())?;
        Ok(format!("{home}/{suffix}"))
    } else {
        Ok(path.to_string())
    }
}

fn rg_args(block: &str) -> Vec<String> {
    let first_line = block
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let rest = first_line
        .strip_prefix("rg")
        .unwrap_or(first_line)
        .trim_start();
    tokenize(rest)
}

/// Splits on whitespace; one matching pair of quotes around a token is
/// stripped. No escapes, no expansions — the harness is not a shell.
fn tokenize(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for ch in line.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            None => current.push(ch),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}