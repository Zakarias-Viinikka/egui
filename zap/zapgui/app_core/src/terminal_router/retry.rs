//! Finished reviews, with per-step status, so a `retry` request can
//! rebuild a fresh chain from only the steps that didn't apply.
//!
//! Each record gets a `zap_wire::retry_id::RetryId` when it is saved. The
//! id rides at the end of the failure report (`zap-retry:<id>`) so a
//! client can name the record with `retry @<id> ...`. Several chains can
//! be unfinished at once, so records live in a small map keyed by id;
//! the newest few are kept.
//!
//! Written by the UI thread when a chain finishes (Confirm, Deny All, or
//! a writer failure) and by handle_chain for failures before review. Read
//! by `handle_retry_stream` in route_requests.rs.

use crate::chain::{Chain, Step, StepStatus};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use zap_wire::retry_id::RetryId;

pub struct RetryRecord {
    pub steps: Vec<Step>,
    pub statuses: Vec<StepStatus>,
}

/// One saved chain. The id is minted when the record is saved.
struct Entry {
    id: RetryId,
    record: Arc<RetryRecord>,
}

/// How many finished chains stay retryable. Enough for a few chains in
/// flight; old ones fall off the front.
const MAX_RECORDS: usize = 32;

static RECORDS: OnceLock<Mutex<Vec<Entry>>> = OnceLock::new();

fn cell() -> &'static Mutex<Vec<Entry>> {
    RECORDS.get_or_init(|| Mutex::new(Vec::new()))
}

/// Save a record from a finished chain and return the id it can be
/// retried by. None when the record couldn't be stored. The id is also
/// stamped on the chain, so the report that is sent for this chain can
/// carry the trailer.
pub fn save_from_chain(chain: &Chain, statuses: &[StepStatus]) -> Option<RetryId> {
    let steps: Vec<Step> = chain.steps.iter().map(|s| s.step.clone()).collect();
    let id = save_from_steps(steps, statuses.to_vec())?;
    chain.set_retry_id(&id);
    Some(id)
}

/// Save a record from raw steps and return its id. None when the record
/// couldn't be stored, so callers put no retry trailer on the report.
/// Used when a chain fails before a Chain exists: the parse succeeded
/// but play_forward refused it, so there's nothing to stash for review,
/// but a retry should still be possible.
pub fn save_from_steps(steps: Vec<Step>, statuses: Vec<StepStatus>) -> Option<RetryId> {
    let statuses = if statuses.len() == steps.len() {
        statuses
    } else {
        vec![StepStatus::Pending; steps.len()]
    };
    let id = RetryId::next();
    let entry = Entry { id: id.clone(), record: Arc::new(RetryRecord { steps, statuses }) };
    match cell().lock() {
        Ok(mut list) => {
            list.push(entry);
            if list.len() > MAX_RECORDS {
                let overflow = list.len() - MAX_RECORDS;
                list.drain(..overflow);
            }
            Some(id)
        }
        Err(e) => {
            crate::log::note(
                "retry::save",
                &format!("{e} [file: app_core/src/terminal_router/retry.rs]"),
            );
            None
        }
    }
}

/// Drop every stored record. Used by tests.
pub fn clear() {
    match cell().lock() {
        Ok(mut list) => list.clear(),
        Err(e) => crate::log::note(
            "retry::clear",
            &format!("{e} [file: app_core/src/terminal_router/retry.rs]"),
        ),
    }
}

/// Look up a record for a retry request. With an id, that exact record.
/// Without an id, the one record when exactly one exists — the old
/// single-record behaviour. Several records and no id is refused so a
/// retry can't land on the wrong chain; no records is "nothing to retry".
pub fn lookup(id: Option<&RetryId>) -> Result<Arc<RetryRecord>, String> {
    let list = match cell().lock() {
        Ok(l) => l,
        Err(e) => {
            let msg = format!("{e} [file: app_core/src/terminal_router/retry.rs]");
            crate::log::note("retry::lookup", &msg);
            return Err(format!("zapgui: retry records unavailable: {e}"));
        }
    };
    match id {
        Some(want) => list
            .iter()
            .rev()
            .find(|e| &e.id == want)
            .map(|e| e.record.clone())
            .ok_or_else(|| {
                format!(
                    "zapgui: no retry record with id {} (it may have been replaced by a newer chain)",
                    want.as_str()
                )
            }),
        None => match list.len() {
            0 => Err("zapgui: nothing to retry".to_string()),
            1 => Ok(list[0].record.clone()),
            n => {
                let ids: Vec<&str> = list.iter().rev().take(4).map(|e| e.id.as_str()).collect();
                Err(format!(
                    "zapgui: {} retry records exist; say which one with `retry @<id>` (newest ids: {})",
                    n,
                    ids.join(", ")
                ))
            }
        },
    }
}


/// Ids of every stored record, oldest first. Used by tests.
pub fn ids() -> Vec<RetryId> {
    match cell().lock() {
        Ok(list) => list.iter().map(|e| e.id.clone()).collect(),
        Err(e) => {
            crate::log::note(
                "retry::ids",
                &format!("{e} [file: app_core/src/terminal_router/retry.rs]"),
            );
            Vec::new()
        }
    }
}

/// Steps that didn't apply. If `only` is set, take exactly those indices
/// (0-based) from the original chain and ignore the status filter.
pub fn payload(rec: &RetryRecord, only: Option<&[usize]>) -> Vec<Step> {
    match only {
        Some(idx) => idx
            .iter()
            .filter_map(|i| rec.steps.get(*i).cloned())
            .collect(),
        None => rec
            .steps
            .iter()
            .enumerate()
            .filter(|(i, _)| rec.statuses.get(*i) != Some(&StepStatus::Applied))
            .map(|(_, s)| s.clone())
            .collect(),
    }
}

/// Every unapplied step except those in `exclude`. Out-of-range indices
/// in `exclude` match nothing and are ignored here; the caller checks
/// ranges before calling.
pub fn payload_dropping(rec: &RetryRecord, exclude: &[usize]) -> Vec<Step> {
    rec.steps
        .iter()
        .enumerate()
        .filter(|(i, _)| rec.statuses.get(*i) != Some(&StepStatus::Applied))
        .filter(|(i, _)| !exclude.contains(i))
        .map(|(_, s)| s.clone())
        .collect()
}

/// Build a fresh chain from the retry payload. Re-reads each file from
/// disk via `play_forward`, so the diff shown is against current state.
pub fn build_retry_chain(
    rec: &RetryRecord,
    only: Option<&[usize]>,
    exclude: Option<&[usize]>,
    replacements: Option<&[Step]>,
) -> Result<Chain, String> {
    if let (Some(inc), Some(exc)) = (only, exclude) {
        if let Some(i) = inc.iter().find(|i| exc.contains(i)) {
            return Err(format!(
                "retry: step {} can't be both included and dropped",
                i + 1
            ));
        }
    }
    if only.is_none() && exclude.is_some() && replacements.is_some() {
        return Err(
            "retry: retry -N doesn't take replacement bodies".to_string()
        );
    }
    let steps: Vec<Step> = match (only, replacements) {
        // Bare retry, or bare retry with explicit step numbers. The
        // listed steps are the ones resubmitted, unchanged.
        (None, None) if exclude.is_some() => {
            payload_dropping(rec, exclude.unwrap())
        }
        // Included and dropped numbers together, no bodies: the included
        // numbers change nothing, the dropped ones leave.
        (Some(_), None) if exclude.is_some() => {
            payload_dropping(rec, exclude.unwrap())
        }
        (None, None) | (Some(_), None) => payload(rec, only),
        (None, Some(_)) => {
            return Err(
                "retry: replacements need step numbers before them".to_string()
            );
        }
        // Retry with replacement bodies. Resend the full unapplied
        // payload with the named steps substituted, so the reviewer can
        // fix a broken step and get the whole chain back in one go.
        (Some(indices), Some(repl)) => {
            if repl.len() != indices.len() {
                return Err(format!(
                    "retry: {} step number(s) but {} replacement step(s)",
                    indices.len(),
                    repl.len()
                ));
            }
            let mut repl_by_index: std::collections::HashMap<usize, &Step> =
                std::collections::HashMap::new();
            for (i, step) in indices.iter().zip(repl.iter()) {
                if rec.statuses.get(*i) == Some(&StepStatus::Applied) {
                    return Err(format!(
                        "retry: step {} was already applied; can't replace it",
                        i + 1
                    ));
                }
                if repl_by_index.insert(*i, step).is_some() {
                    return Err(format!(
                        "retry: step {} is named twice",
                        i + 1
                    ));
                }
            }
            let mut out: Vec<Step> = Vec::new();
            for (i, step) in rec.steps.iter().enumerate() {
                if rec.statuses.get(i) == Some(&StepStatus::Applied) {
                    continue;
                }
                if exclude.map_or(false, |ex| ex.contains(&i)) {
                    continue;
                }
                match repl_by_index.remove(&i) {
                    Some(new_step) => out.push(new_step.clone()),
                    None => out.push(step.clone()),
                }
            }
            if !repl_by_index.is_empty() {
                let mut names: Vec<String> =
                    repl_by_index.keys().map(|i| (i + 1).to_string()).collect();
                names.sort();
                return Err(format!(
                    "retry: step(s) {} not in the retry payload",
                    names.join(", ")
                ));
            }
            out
        }
    };
    if steps.is_empty() {
        return Err("nothing to retry".to_string());
    }
    if steps.iter().any(|s| s.verb.is_run()) {
        return Err("retry of a run step isn't supported; resend it as a chain".to_string());
    }
    // All chain write paths are absolute or ~; cwd is unused by resolve().
    let cwd = PathBuf::from("/");
    crate::chain::play_forward(steps, &cwd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::Verb;
    use std::fs;

    /// Chain has no Debug (it holds a Sender), so tests unwrap by hand
    /// instead of expect/expect_err.
    fn built(res: Result<Chain, String>) -> Chain {
        match res {
            Ok(c) => c,
            Err(e) => panic!("build failed: {e}"),
        }
    }
    fn build_err(res: Result<Chain, String>) -> String {
        match res {
            Ok(_) => panic!("expected build error"),
            Err(e) => e,
        }
    }
    fn found(res: Result<Arc<RetryRecord>, String>) -> Arc<RetryRecord> {
        match res {
            Ok(r) => r,
            Err(e) => panic!("lookup failed: {e}"),
        }
    }
    fn lookup_err(res: Result<Arc<RetryRecord>, String>) -> String {
        match res {
            Ok(_) => panic!("expected lookup error"),
            Err(e) => e,
        }
    }
    fn saved(res: Option<RetryId>) -> RetryId {
        match res {
            Some(id) => id,
            None => panic!("record was not saved"),
        }
    }

    fn tmp() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let mut p = std::env::temp_dir();
        p.push(format!("zap_retry_test_{}_{}", std::process::id(), nanos));
        fs::create_dir_all(&p).expect("mkdir");
        p
    }

    fn make_step(verb: Verb, path: &str) -> Step {
        Step {
            verb,
            path: path.to_string(),
            dest: None,
            old_text: String::new(),
            new_text: String::new(),
            count: None,
            no_newline: false,
            args: Vec::new(),
            cwd: None,
        }
    }

    fn replace_step(path: &std::path::Path, old: &str, new: &str) -> Step {
        Step {
            verb: Verb::Replace,
            path: path.display().to_string(),
            dest: None,
            old_text: old.to_string(),
            new_text: new.to_string(),
            count: None,
            no_newline: false,
            args: Vec::new(),
            cwd: None,
        }
    }

    #[test]
    fn payload_dropping_skips_applied_and_excluded() {
        let rec = RetryRecord {
            steps: vec![
                make_step(Verb::Create, "/tmp/a"),
                make_step(Verb::Create, "/tmp/b"),
                make_step(Verb::Create, "/tmp/c"),
                make_step(Verb::Create, "/tmp/d"),
            ],
            statuses: vec![
                StepStatus::Applied,
                StepStatus::Failed,
                StepStatus::Failed,
                StepStatus::Marked,
            ],
        };
        let p = payload_dropping(&rec, &[1]);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].path, "/tmp/c");
        assert_eq!(p[1].path, "/tmp/d");
    }

    #[test]
    fn payload_dropping_ignores_out_of_range() {
        let rec = RetryRecord {
            steps: vec![make_step(Verb::Create, "/tmp/a")],
            statuses: vec![StepStatus::Failed],
        };
        let p = payload_dropping(&rec, &[99]);
        assert_eq!(p.len(), 1);
    }

    #[test]
    fn build_retry_chain_with_exclude_drops_steps() {
        let dir = tmp();
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        fs::write(&a, "one\n").expect("write");
        fs::write(&b, "two\n").expect("write");
        let rec = RetryRecord {
            steps: vec![
                replace_step(&a, "one", "ONE"),
                replace_step(&b, "two", "TWO"),
            ],
            statuses: vec![StepStatus::Failed, StepStatus::Failed],
        };
        let chain = built(build_retry_chain(&rec, None, Some(&[1]), None));
        assert_eq!(chain.steps.len(), 1);
        assert_eq!(chain.steps[0].after, "ONE\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_retry_chain_rejects_only_and_exclude() {
        let rec = RetryRecord {
            steps: vec![make_step(Verb::Create, "/tmp/a")],
            statuses: vec![StepStatus::Failed],
        };
        let err = build_err(build_retry_chain(&rec, Some(&[0]), Some(&[0]), None));
        assert!(err.contains("include") || err.contains("combine"), "got: {err}");
    }

    #[test]
    fn build_retry_chain_rejects_exclude_with_replacements() {
        let rec = RetryRecord {
            steps: vec![make_step(Verb::Create, "/tmp/a")],
            statuses: vec![StepStatus::Failed],
        };
        let err = build_err(build_retry_chain(
            &rec,
            None,
            Some(&[0]),
            Some(&[make_step(Verb::Create, "/tmp/a")]),
        ));
        assert!(err.contains("doesn't take replacement bodies"), "got: {err}");
    }

    #[test]
    fn build_retry_chain_mixes_replace_and_drop() {
        let dir = tmp();
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        let c = dir.join("c.txt");
        fs::write(&a, "one\n").expect("write");
        fs::write(&b, "two\n").expect("write");
        fs::write(&c, "three\n").expect("write");
        let rec = RetryRecord {
            steps: vec![
                replace_step(&a, "one", "ONE"),
                replace_step(&b, "wrong", "TWO"),
                replace_step(&c, "three", "THREE"),
            ],
            statuses: vec![
                StepStatus::Failed,
                StepStatus::Failed,
                StepStatus::Failed,
            ],
        };
        let fixed = replace_step(&b, "two", "TWO");
        let chain = built(build_retry_chain(&rec, Some(&[1]), Some(&[2]), Some(&[fixed])));
        assert_eq!(chain.steps.len(), 2);
        assert_eq!(chain.steps[0].after, "ONE\n");
        assert_eq!(chain.steps[1].after, "TWO\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn payload_skips_applied() {
        let rec = RetryRecord {
            steps: vec![
                make_step(Verb::Create, "/tmp/a"),
                make_step(Verb::Create, "/tmp/b"),
                make_step(Verb::Create, "/tmp/c"),
            ],
            statuses: vec![
                StepStatus::Applied,
                StepStatus::Failed,
                StepStatus::Marked,
            ],
        };
        let p = payload(&rec, None);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].path, "/tmp/b");
        assert_eq!(p[1].path, "/tmp/c");
    }

    #[test]
    fn payload_all_applied_is_empty() {
        let rec = RetryRecord {
            steps: vec![make_step(Verb::Create, "/tmp/a")],
            statuses: vec![StepStatus::Applied],
        };
        assert!(payload(&rec, None).is_empty());
    }

    #[test]
    fn payload_with_only_returns_exactly_those() {
        let rec = RetryRecord {
            steps: vec![
                make_step(Verb::Create, "/tmp/a"),
                make_step(Verb::Create, "/tmp/b"),
                make_step(Verb::Create, "/tmp/c"),
            ],
            statuses: vec![StepStatus::Applied; 3],
        };
        let p = payload(&rec, Some(&[0, 2]));
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].path, "/tmp/a");
        assert_eq!(p[1].path, "/tmp/c");
    }

    #[test]
    fn payload_with_out_of_range_only_skips_them() {
        let rec = RetryRecord {
            steps: vec![make_step(Verb::Create, "/tmp/a")],
            statuses: vec![StepStatus::Failed],
        };
        let p = payload(&rec, Some(&[0, 5]));
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].path, "/tmp/a");
    }

    #[test]
    fn build_retry_chain_errors_on_empty_payload() {
        let rec = RetryRecord {
            steps: vec![],
            statuses: vec![],
        };
        let e = build_err(build_retry_chain(&rec, None, None, None));
        assert!(e.contains("nothing to retry"), "got: {e}");
    }

    #[test]
    fn build_retry_chain_errors_on_all_applied() {
        let rec = RetryRecord {
            steps: vec![make_step(Verb::Create, "/tmp/a")],
            statuses: vec![StepStatus::Applied],
        };
        let e = build_err(build_retry_chain(&rec, None, None, None));
        assert!(e.contains("nothing to retry"), "got: {e}");
    }

    #[test]
    fn build_retry_chain_errors_on_run_step() {
        let mut cargo = make_step(Verb::Cargo, "/tmp/proj");
        cargo.args = vec!["test".to_string()];
        cargo.cwd = Some("/tmp/proj".to_string());
        let rec = RetryRecord {
            steps: vec![cargo],
            statuses: vec![StepStatus::Failed],
        };
        let e = build_err(build_retry_chain(&rec, None, None, None));
        assert!(e.contains("run"), "got: {e}");
    }

    #[test]
    fn build_retry_chain_rebuilds_from_payload() {
        let dir = tmp();
        let file = dir.join("a.txt");
        fs::write(&file, "hello\n").expect("write");
        let rec = RetryRecord {
            steps: vec![replace_step(&file, "hello", "world")],
            statuses: vec![StepStatus::Failed],
        };
        let chain = built(build_retry_chain(&rec, None, None, None));
        assert_eq!(chain.steps.len(), 1);
        assert_eq!(chain.steps[0].after, "world\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_retry_chain_only_selects_named_steps() {
        let dir = tmp();
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        fs::write(&a, "one\n").expect("write");
        fs::write(&b, "two\n").expect("write");
        let rec = RetryRecord {
            steps: vec![
                replace_step(&a, "one", "ONE"),
                replace_step(&b, "two", "TWO"),
            ],
            statuses: vec![StepStatus::Failed, StepStatus::Failed],
        };
        let chain = built(build_retry_chain(&rec, Some(&[1]), None, None));
        assert_eq!(chain.steps.len(), 1);
        assert_eq!(chain.steps[0].after, "TWO\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn records_saves_and_clears() {
        // Records are process-global, so this test only checks the shape
        // of the record it saves. Other tests may have saved records too,
        // so lookup goes by id.
        let id = saved(save_from_steps(
            vec![
                make_step(Verb::Create, "/tmp/a"),
                make_step(Verb::Create, "/tmp/b"),
            ],
            vec![StepStatus::Failed],
        ));
        let got = found(lookup(Some(&id)));
        assert_eq!(got.steps.len(), 2);
        assert_eq!(got.statuses.len(), 2);
        assert_eq!(got.statuses[0], StepStatus::Failed);
        assert_eq!(got.statuses[1], StepStatus::Pending);

        let id2 = saved(save_from_steps(
            vec![make_step(Verb::Create, "/tmp/a")],
            vec![StepStatus::Marked],
        ));
        let got = found(lookup(Some(&id2)));
        assert_eq!(got.statuses, vec![StepStatus::Marked]);
        assert_ne!(id, id2);

        clear();
        assert!(ids().is_empty());
    }

    #[test]
    fn lookup_without_id_needs_exactly_one_record() {
        clear();
        let err = lookup_err(lookup(None));
        assert!(err.contains("nothing to retry"), "got: {err}");

        let only = saved(save_from_steps(
            vec![make_step(Verb::Create, "/tmp/a")],
            vec![StepStatus::Failed],
        ));
        assert!(lookup(None).is_ok(), "one record should be picked");

        let _second = saved(save_from_steps(
            vec![make_step(Verb::Create, "/tmp/b")],
            vec![StepStatus::Failed],
        ));
        let err = lookup_err(lookup(None));
        assert!(err.contains("say which one"), "got: {err}");
        assert!(err.contains(only.as_str()), "error should name the ids: {err}");

        // Naming one still works with several saved.
        assert!(lookup(Some(&only)).is_ok());
        clear();
    }

    #[test]
    fn lookup_with_unknown_id_fails_clearly() {
        clear();
        let id = saved(save_from_steps(
            vec![make_step(Verb::Create, "/tmp/a")],
            vec![StepStatus::Failed],
        ));
        let other = zap_wire::retry_id::RetryId::next();
        let err = lookup_err(lookup(Some(&other)));
        assert!(err.contains("no retry record with id"), "got: {err}");
        assert!(lookup(Some(&id)).is_ok());
        clear();
    }

    #[test]
    fn registry_keeps_the_newest_records() {
        clear();
        let mut last = None;
        for i in 0..MAX_RECORDS + 5 {
            last = Some(saved(save_from_steps(
                vec![make_step(Verb::Create, &format!("/tmp/{i}"))],
                vec![StepStatus::Failed],
            )));
        }
        let all = ids();
        assert_eq!(all.len(), MAX_RECORDS);
        let newest = last.expect("saved");
        assert!(lookup(Some(&newest)).is_ok());
        assert!(all.contains(&newest));
        clear();
    }

    #[test]
    fn build_retry_chain_uses_replacements() {
        let dir = tmp();
        let file = dir.join("a.txt");
        fs::write(&file, "hello\n").expect("write");
        let rec = RetryRecord {
            steps: vec![replace_step(&file, "wrong", "wrong")],
            statuses: vec![StepStatus::Failed],
        };
        let new_step = replace_step(&file, "hello", "goodbye");
        let chain = built(build_retry_chain(&rec, Some(&[0]), None, Some(&[new_step])));
        assert_eq!(chain.steps.len(), 1);
        assert_eq!(chain.steps[0].after, "goodbye\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_retry_chain_rejects_mismatched_replacements() {
        let rec = RetryRecord {
            steps: vec![make_step(Verb::Create, "/tmp/a")],
            statuses: vec![StepStatus::Failed],
        };
        let err = build_err(build_retry_chain(
            &rec,
            Some(&[0]),
            None,
            Some(&[
                make_step(Verb::Create, "/tmp/a"),
                make_step(Verb::Create, "/tmp/b"),
            ]),
        ));
        assert!(err.contains("step number"), "got: {err}");
    }

    #[test]
    fn build_retry_chain_with_replacements_resends_the_whole_payload() {
        let dir = tmp();
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        let c = dir.join("c.txt");
        fs::write(&a, "one\n").expect("write");
        fs::write(&b, "two\n").expect("write");
        fs::write(&c, "three\n").expect("write");
        let rec = RetryRecord {
            steps: vec![
                replace_step(&a, "one", "ONE"),
                replace_step(&b, "two", "TWO"),
                replace_step(&c, "three", "THREE"),
            ],
            statuses: vec![
                StepStatus::Failed,
                StepStatus::Failed,
                StepStatus::Failed,
            ],
        };
        let fixed = replace_step(&b, "two\n", "two-fixed");
        let chain = built(build_retry_chain(&rec, Some(&[1]), None, Some(&[fixed])));
        assert_eq!(chain.steps.len(), 3, "all steps should be retried");
        assert_eq!(chain.steps[0].after, "ONE\n");
        assert_eq!(chain.steps[1].after, "two-fixed");
        assert_eq!(chain.steps[2].after, "THREE\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_retry_chain_with_replacements_skips_applied_steps() {
        let dir = tmp();
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        fs::write(&a, "one\n").expect("write");
        fs::write(&b, "two\n").expect("write");
        let rec = RetryRecord {
            steps: vec![
                replace_step(&a, "one", "ONE"),
                replace_step(&b, "two", "TWO"),
            ],
            statuses: vec![StepStatus::Applied, StepStatus::Failed],
        };
        let fixed = replace_step(&b, "two\n", "two-fixed");
        let chain = built(build_retry_chain(&rec, Some(&[1]), None, Some(&[fixed])));
        assert_eq!(chain.steps.len(), 1, "applied step is not resent");
        assert_eq!(chain.steps[0].after, "two-fixed");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_retry_chain_refuses_to_replace_an_applied_step() {
        let rec = RetryRecord {
            steps: vec![make_step(Verb::Create, "/tmp/a")],
            statuses: vec![StepStatus::Applied],
        };
        let err = build_err(build_retry_chain(
            &rec,
            Some(&[0]),
            None,
            Some(&[make_step(Verb::Create, "/tmp/a")]),
        ));
        assert!(err.contains("already applied"), "got: {err}");
    }
}