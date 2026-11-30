//! Starting a zap command on the Unix socket. The result comes back through
//! `poll()`.

use super::core::Controller;
use crate::zap_client::ChainKind;

impl Controller {
    pub(crate) fn start_zap(&mut self, block: String) {
        if self.zap_running {
            return;
        }
        if first_word(&block) == "rg" {
            self.start_rg(block);
            return;
        }
        self.zap_running = true;
        self.zap_result = None;
        let epoch = self.zap_epoch;
        let tx = self.zap_tx.clone();
        let repaint = self.repaint.clone();
        let route = route_for(&block);
        crate::log::note(
            "start_zap",
            &format!("epoch={epoch} route={} block={:?}", route.name(), first_word(&block)),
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
            if let Err(e) = tx.send((epoch, res)) {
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
    fn start_rg(&mut self, block: String) {
        let args = rg_args(&block);
        match resolve_rg_cwd_and_args(&args) {
            Ok((cwd, final_args)) => {
                self.zap_running = true;
                self.zap_result = None;
                let epoch = self.zap_epoch;
                let tx = self.zap_tx.clone();
                let repaint = self.repaint.clone();
                self.runtime.spawn_blocking(move || {
                    let res = crate::zap_client::send_rg_run(&cwd, &final_args);
                    let _ = tx.send((epoch, res));
                    (*repaint)();
                });
            }
            Err(e) => {
                self.zap_running = true;
                self.zap_result = None;
                let epoch = self.zap_epoch;
                let _ = self.zap_tx.send((epoch, Err(e)));
            }
        }
    }
}

fn first_word(block: &str) -> &str {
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