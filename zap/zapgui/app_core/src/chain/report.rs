
use super::play::{AppliedStep, Chain};
use super::step::Verb;

/// Total size of the clipboard sentence, in bytes. Very long chains make
/// very long sentences; past this the per-step enumeration is cut short
/// and ends with a tail naming what was left out.
///
/// Derived from a realistic 40-step chain (see the forty_step_sizes
/// test): typical ~5.4 KB, worst case ~7.5 KB, so the cap is the next
/// 1000 above the worst case. About 2k tokens in a chat.
const REPORT_MAX_BYTES: usize = 8000;
/// Bytes set aside for the "(+ N applied step(s) not listed)" tail.
const TAIL_RESERVE: usize = 40;
/// The step section always gets at least this much room, even when the
/// header alone is bigger than the cap, so a huge failure reason can't
/// starve the per-step clauses entirely.
const MIN_STEP_BUDGET: usize = 1500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepStatus {
    Applied,
    Denied,
    Failed,
    Pending,
    Marked,
}

pub fn build(chain: &Chain, statuses: &[StepStatus], failure: Option<&str>) -> String {
    build_capped(chain, statuses, failure, REPORT_MAX_BYTES)
}

/// The full build with the cap as a parameter, so tests can use small
/// caps without touching the real one.
///
/// The header (verdict plus failure reason) is written in full. The
/// step section then gets `cap - header - TAIL_RESERVE`, or
/// `MIN_STEP_BUDGET` when that would be smaller, so a huge header can't
/// starve it.
///
/// Clauses are chosen in two classes. Class one is Denied and Marked;
/// class two is Applied. Within a class, clauses are taken in step order
/// and added whole while they fit; the first that does not fit stops
/// that class, so there are no gaps. Class one is filled before class
/// two. The chosen clauses are then written in step order, so the
/// sentence reads step 1 to step n. The tail names exactly what was
/// left out, per class.
fn build_capped(
    chain: &Chain,
    statuses: &[StepStatus],
    failure: Option<&str>,
    cap: usize,
) -> String {
    build_inner(chain, statuses, failure, cap, true)
}

/// The report without the retry explainer. The review window's red
/// line uses this so it stays short; the clipboard copy has the hint.
pub fn build_without_hint(
    chain: &Chain,
    statuses: &[StepStatus],
    failure: Option<&str>,
) -> String {
    build_inner(chain, statuses, failure, REPORT_MAX_BYTES, false)
}

/// Chains with this many steps or fewer get no retry explainer.
const HINT_MIN_STEPS: usize = 3;

/// For a failure sentence that names specific steps ("step 2 of 8 (...)")
/// in a chain of more than three steps, the paragraph that explains what
/// `retry` does, with the failed step numbers filled in. None otherwise,
/// so a parse error or a short chain gets nothing extra.
pub fn retry_hint(sentence: &str) -> Option<String> {
    let mut failed: Vec<usize> = Vec::new();
    let mut total = 0usize;
    let mut rest = sentence;
    while let Some(p) = rest.find("step ") {
        rest = &rest[p + 5..];
        let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if n.is_empty() {
            continue;
        }
        let Some(after) = rest[n.len()..].strip_prefix(" of ") else {
            continue;
        };
        let m: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if m.is_empty() || !after[m.len()..].starts_with(" (") {
            continue;
        }
        if let (Ok(n), Ok(m)) = (n.parse::<usize>(), m.parse::<usize>()) {
            failed.push(n);
            total = total.max(m);
        }
    }
    if total <= HINT_MIN_STEPS || failed.is_empty() {
        return None;
    }
    failed.sort_unstable();
    failed.dedup();
    let nums: Vec<String> = failed.iter().map(|n| n.to_string()).collect();
    Some(format!(
        "To fix: send `retry {}` followed by one corrected step body per number, in that order, written like a normal chain step. retry re-runs the ENTIRE chain from step 1, not just the failed steps: the numbered slots use your new bodies and every other step runs again with its original body, so do not resend the steps that were fine. If a step is already done elsewhere and must not run again, `retry -N` re-runs the entire chain and skips only step N (no body, and several allowed: `retry -2 -5`).",
        nums.join(" ")
    ))
}

/// `sentence` with the retry explainer appended when it applies.
pub fn with_retry_hint(sentence: String) -> String {
    match retry_hint(&sentence) {
        Some(h) => format!("{sentence} {h}"),
        None => sentence,
    }
}

/// `report` with the `zap-retry:<id>` trailer on its own last line, so a
/// client can name this retry record when it sends the retry back. The
/// trailer goes after the retry hint. A fix-offer line appended after it
/// ends up last, and `zap_wire::retry_id::split_report` still finds the
/// trailer on the line before that.
pub fn with_retry_trailer(report: String, id: &zap_wire::retry_id::RetryId) -> String {
    format!("{report}\n{}", zap_wire::retry_id::trailer(id))
}

fn build_inner(
    chain: &Chain,
    statuses: &[StepStatus],
    failure: Option<&str>,
    cap: usize,
    hint: bool,
) -> String {
    let total = chain.steps.len();
    let applied = statuses.iter().filter(|s| **s == StepStatus::Applied).count();
    let denied = statuses.iter().filter(|s| **s == StepStatus::Denied).count();
    let marked = statuses.iter().filter(|s| **s == StepStatus::Marked).count();

    let mut out = String::from("zap: ");
    if let Some(f) = failure {
        out.push_str(&format!("nothing was written. {}.", f));
        if hint {
            if let Some(h) = retry_hint(f) {
                out.push(' ');
                out.push_str(&h);
            }
        }
    } else if total > 0 && applied == total {
        out.push_str(&format!("applied {} step(s).", total));
    } else if total > 0 && denied == total {
        out.push_str(&format!("denied all {} step(s). retry is possible.", total));
    } else {
        out.push_str(&format!(
            "applied {} of {} step(s), denied {}, marked {} for retry.",
            applied, total, denied, marked
        ));
    }

    let header_bytes = out.len();
    let step_budget = cap
        .saturating_sub(header_bytes)
        .saturating_sub(TAIL_RESERVE)
        .max(MIN_STEP_BUDGET);

    // Collect candidates per class.
    let mut class_one: Vec<(usize, String)> = Vec::new();
    let mut class_two: Vec<(usize, String)> = Vec::new();
    for (i, applied_step) in chain.steps.iter().enumerate() {
        let status = statuses.get(i).copied().unwrap_or(StepStatus::Pending);
        let clause = match status {
            StepStatus::Applied => Some(describe(applied_step, false)),
            StepStatus::Denied => Some(describe(applied_step, true)),
            StepStatus::Marked => Some(format!(
                "step {} of {} ({} {}) marked for retry",
                i + 1,
                total,
                verb_of(applied_step),
                applied_step.path.display()
            )),
            _ => None,
        };
        let Some(clause) = clause else { continue };
        match status {
            StepStatus::Applied => class_two.push((i, clause)),
            StepStatus::Denied | StepStatus::Marked => class_one.push((i, clause)),
            _ => {}
        }
    }

    // Pick clauses from class one first, then class two. No gaps in a
    // class: the first clause that does not fit stops that class.
    let mut chosen: Vec<(usize, String)> = Vec::new();
    let mut used = 0usize;

    let mut class_one_cut = 0usize;
    for (i, clause) in &class_one {
        let cost = clause.len() + 2;
        if used + cost > step_budget {
            class_one_cut = class_one.len() - chosen.len();
            break;
        }
        used += cost;
        chosen.push((*i, clause.clone()));
    }

    let class_two_start = chosen.len();
    for (i, clause) in &class_two {
        let cost = clause.len() + 2;
        if used + cost > step_budget {
            break;
        }
        used += cost;
        chosen.push((*i, clause.clone()));
    }
    let class_two_cut = class_two.len() - (chosen.len() - class_two_start);

    chosen.sort_by_key(|(i, _)| *i);
    let any_emitted = !chosen.is_empty();
    for (_, clause) in &chosen {
        out.push(' ');
        out.push_str(clause);
        out.push('.');
    }

    // Overrides (step 12) are uncounted; a chain rarely has more than one
    // and the text is short.
    for o in &chain.overrides {
        if statuses.get(o.step).copied() != Some(StepStatus::Applied) {
            continue;
        }
        out.push(' ');
        out.push_str(&format!(
            "step {} of {}: the reviewer changed the target from {} to {}, and {} later step(s) were updated to match.",
            o.step + 1,
            total,
            o.from,
            o.to,
            o.followers
        ));
    }

    if class_one_cut > 0 || class_two_cut > 0 {
        let mut parts: Vec<String> = Vec::new();
        if class_one_cut > 0 {
            parts.push(format!(
                "+ {class_one_cut} denied/marked step(s) not listed"
            ));
        }
        if class_two_cut > 0 {
            parts.push(format!("+ {class_two_cut} applied step(s) not listed"));
        }
        if any_emitted {
            out.push(' ');
        }
        out.push('(');
        out.push_str(&parts.join(", "));
        out.push(')');
    }

    out
}

fn filename(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}
fn describe(applied: &AppliedStep, would_have: bool) -> String {
    let prefix = if would_have { "would have " } else { "" };
    let name = filename(&applied.path);
    if applied.no_op {
        return format!("{}skipped {} (no change)", prefix, name);
    }
    match applied.step.verb {
        Verb::Create => format!("{}created {}", prefix, name),
        Verb::Overwrite => format!("{}overwrote {}", prefix, name),
        Verb::Append => format!("{}appended to {}", prefix, name),
        Verb::Replace => format!("{}replaced in {}", prefix, name),
        Verb::Remove => format!("{}deleted {}", prefix, name),
        Verb::Move => {
            let dest = applied
                .dest
                .as_ref()
                .map(|d| filename(d))
                .unwrap_or_default();
            format!("{}moved {} to {}", prefix, name, dest)
        }
        Verb::Rename => {
            let dest = applied
                .dest
                .as_ref()
                .map(|d| filename(d))
                .unwrap_or_default();
            format!("{}renamed {} to {}", prefix, name, dest)
        }
        Verb::AstGrep => {
            let n = applied.files.len();
            let occurrences: usize = applied.files.iter().map(|f| f.occurrences).sum();
            format!(
                "{}renamed `{}` to `{}` ({} occurrences in {} files)",
                prefix,
                applied.step.old_text,
                applied.step.new_text,
                occurrences,
                n
            )
        }
        Verb::Mkdir => format!("{}created folder {}", prefix, name),
        Verb::RemoveDir => format!("{}removed folder {}", prefix, name),
        Verb::Cargo => {
            let args = applied.step.args.join(" ");
            let cwd = applied.step.cwd.as_deref().unwrap_or("");
            if would_have {
                format!("would have run cargo {} in {}", args, cwd)
            } else {
                format!("will run cargo {} in {}", args, cwd)
            }
        }
        Verb::Run => {
            let file = applied.step.args.first().cloned().unwrap_or_default();
            let cwd = applied.step.cwd.as_deref().unwrap_or("");
            if would_have {
                format!("would have run {} in {}", file, cwd)
            } else {
                format!("will run {} in {}", file, cwd)
            }
        }
        Verb::Chmod => {
            if would_have {
                format!("would have made {} executable", name)
            } else {
                format!("made {} executable", name)
            }
        }
    }
}

fn verb_of(applied: &AppliedStep) -> &'static str {
    match applied.step.verb {
        Verb::Create => "create",
        Verb::Replace => "replace",
        Verb::Overwrite => "overwrite",
        Verb::Append => "append",
        Verb::Remove => "delete",
        Verb::Move => "zapmv",
        Verb::Mkdir => "mkdir",
        Verb::RemoveDir => "rmdir",
        Verb::Cargo => "cargo",
        Verb::Run => "run",
        Verb::Chmod => "chmod",
        Verb::Rename => "rename",
        Verb::AstGrep => "astgrep",
    }
}

/// `text` with the reviewer's note after it as its own paragraph. An empty
/// note leaves the text alone, so a report reads the same as before when
/// nobody typed anything.
pub fn with_note(text: String, note: &str) -> String {
    let note = note.trim();
    if note.is_empty() {
        return text;
    }
    format!("{text}\n\n{note}")
}

pub fn truncate(s: &str, max: usize) -> String {
    let first_line = s.lines().next().unwrap_or("");
    if first_line.chars().count() <= max {
        first_line.to_string()
    } else {
        let mut out: String = first_line.chars().take(max).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::play::play_forward;
    use crate::chain::step::{Step, Verb};
    use std::fs;
    use std::path::{Path, PathBuf};

    fn tmp() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let mut p = std::env::temp_dir();
        p.push(format!("zap_report_test_{}_{}", std::process::id(), nanos));
        fs::create_dir_all(&p).expect("mkdir");
        p
    }

    fn replace_step(path: &Path, new: &str) -> Step {
        Step {
            verb: Verb::Replace,
            path: path.display().to_string(),
            dest: None,
            old_text: "old".to_string(),
            new_text: new.to_string(),
            count: None,
            no_newline: false,
            args: Vec::new(),
            cwd: None,
        }
    }

    fn small_chain(n: usize) -> (PathBuf, Chain) {
        let dir = tmp();
        let mut steps = Vec::new();
        for i in 0..n {
            let p = dir.join(format!("f{i:02}.rs"));
            fs::write(&p, "old\n").expect("write");
            steps.push(replace_step(&p, "new"));
        }
        let chain = play_forward(steps, &dir).expect("play");
        (dir, chain)
    }

    #[test]
    fn retry_hint_names_the_failed_steps_in_a_long_chain() {
        let s = "step 2 of 8 (replace /a) failed: x; step 5 of 8 (replace /b) failed: y; step 6 of 8 (create /c) failed: z";
        let h = retry_hint(s).expect("hint");
        assert!(h.contains("`retry 2 5 6`"), "got: {h}");
        assert!(h.contains("ENTIRE chain"), "got: {h}");
        assert!(h.contains("`retry -N`"), "got: {h}");
        assert!(!h.contains('\n'));
    }

    #[test]
    fn retry_hint_skips_short_chains_and_parse_errors() {
        assert!(retry_hint("step 2 of 3 (replace /a) failed: x").is_none());
        assert!(retry_hint("use delete at line 2; missing @end at line 9").is_none());
        assert!(retry_hint("").is_none());
    }

    #[test]
    fn with_retry_hint_appends_only_when_it_applies() {
        let plain = "zap: nothing was written. use delete at line 1.".to_string();
        assert_eq!(with_retry_hint(plain.clone()), plain);
        let long = "zap: nothing was written. step 4 of 9 (replace /a) failed: x.".to_string();
        let out = with_retry_hint(long.clone());
        assert!(out.starts_with(&long));
        assert!(out.contains("`retry 4`"), "got: {out}");
    }

    #[test]
    fn with_retry_trailer_appends_the_id_on_its_own_line() {
        let id = zap_wire::retry_id::RetryId::next();
        let out = with_retry_trailer("zap: nothing was written.".to_string(), &id);
        let (body, got) = zap_wire::retry_id::split_report(&out);
        assert_eq!(got, Some(id));
        assert_eq!(body, "zap: nothing was written.");
    }

    #[test]
    fn failure_report_carries_the_hint_unless_asked_not_to() {
        let (dir, chain) = small_chain(5);
        let failure = "step 2 of 5 (replace /a) failed: x";
        let with = build(&chain, &[StepStatus::Pending; 5], Some(failure));
        assert!(with.contains("To fix:"), "got: {with}");
        let without = build_without_hint(&chain, &[StepStatus::Pending; 5], Some(failure));
        assert!(!without.contains("To fix:"), "got: {without}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn under_cap_all_clauses_present_and_no_tail() {
        let (dir, chain) = small_chain(3);
        let out = build(&chain, &[StepStatus::Applied; 3], None);
        assert!(!out.contains("not listed"), "got: {out}");
        for i in 0..3 {
            assert!(out.contains(&format!("step {} of 3", i + 1)), "got: {out}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn over_cap_lists_a_prefix_and_ends_with_a_tail() {
        let (dir, chain) = small_chain(20);
        let statuses = vec![StepStatus::Applied; 20];
        let out = build_capped(&chain, &statuses, None, 3000);
        assert!(out.len() <= 3000, "got {} bytes: {out}", out.len());
        assert!(out.contains("applied step(s) not listed"), "got: {out}");
        // First clause present.
        assert!(out.contains("step 1 of 20"), "got: {out}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn marked_and_denied_are_listed_even_when_applied_are_cut() {
        let (dir, chain) = small_chain(40);
        let mut statuses = vec![StepStatus::Applied; 40];
        statuses[32] = StepStatus::Marked; // step 33
        statuses[37] = StepStatus::Marked; // step 38
        statuses[39] = StepStatus::Marked; // step 40
        let out = build_capped(&chain, &statuses, None, 3000);
        assert!(out.contains("step 33 of 40"), "got: {out}");
        assert!(out.contains("step 38 of 40"), "got: {out}");
        assert!(out.contains("step 40 of 40"), "got: {out}");
        assert!(out.contains("applied step(s) not listed"), "got: {out}");
        assert!(!out.contains("denied/marked step(s) not listed"), "got: {out}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn swedish_paths_are_capped_in_bytes() {
        let dir = tmp();
        let mut steps = Vec::new();
        for i in 0..20 {
            let p = dir.join(format!("å_ä_ö_räksmörgås_på_en_ö_{i:02}.rs"));
            fs::write(&p, "old\n").expect("write");
            steps.push(replace_step(&p, "new"));
        }
        let chain = play_forward(steps, &dir).expect("play");
        let statuses = vec![StepStatus::Applied; 20];
        let out = build_capped(&chain, &statuses, None, 3000);
        assert!(out.len() <= 3000, "got {} bytes: {out}", out.len());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn huge_failure_reason_keeps_header_and_gives_steps_room() {
        let (dir, chain) = small_chain(5);
        let reason = "x".repeat(10_000);
        let out = build(&chain, &[StepStatus::Applied; 5], Some(&reason));
        assert!(out.contains(&reason), "header must be intact");
        assert!(out.contains("step 1 of 5"), "got: {out}");
        // The header alone (10 KB) plus the min step budget.
        assert!(out.len() >= 10_000 + 1_500, "got {} bytes", out.len());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn forty_step_sizes() {
        // A realistic 40-step chain: 15 replace, 12 create, 6 overwrite,
        // 3 move, 2 rmdir, 2 append. Prints three sizes so the plan's
        // arithmetic can be checked; see the REPORT_MAX_BYTES comment.
        let dir = tmp();
        for sub in ["src", "components", "widgets"] {
            fs::create_dir_all(dir.join(sub)).expect("mkdir");
        }
        let rel = |name: &str| -> PathBuf {
            dir.join("src").join("components").join("widgets").join(name)
        };
        let mut steps = Vec::new();
        for i in 0..15 {
            let p = rel(&format!("replace_target_{i:02}.rs"));
            fs::write(&p, "fn target() {}\n").expect("write");
            steps.push(Step {
                verb: Verb::Replace,
                path: p.display().to_string(),
                dest: None,
                old_text: "fn target() {}".to_string(),
                new_text: "fn target() { }".to_string(),
                count: None,
                no_newline: false,
                args: Vec::new(),
                cwd: None,
            });
        }
        for i in 0..12 {
            let p = rel(&format!("new_file_{i:02}.rs"));
            steps.push(Step {
                verb: Verb::Create,
                path: p.display().to_string(),
                dest: None,
                old_text: String::new(),
                new_text: format!("// created {i}\nfn x() {{}}\n"),
                count: None,
                no_newline: false,
                args: Vec::new(),
                cwd: None,
            });
        }
        for i in 0..6 {
            let p = rel(&format!("overwrite_{i:02}.rs"));
            fs::write(&p, "old\n").expect("write");
            steps.push(Step {
                verb: Verb::Overwrite,
                path: p.display().to_string(),
                dest: None,
                old_text: String::new(),
                new_text: format!("// overwritten {i}\n"),
                count: None,
                no_newline: false,
                args: Vec::new(),
                cwd: None,
            });
        }
        for i in 0..3 {
            let from = rel(&format!("move_from_{i:02}.rs"));
            let to = rel(&format!("move_to_{i:02}.rs"));
            fs::write(&from, "content\n").expect("write");
            steps.push(Step {
                verb: Verb::Move,
                path: from.display().to_string(),
                dest: Some(to.display().to_string()),
                old_text: String::new(),
                new_text: String::new(),
                count: None,
                no_newline: false,
                args: Vec::new(),
                cwd: None,
            });
        }
        for i in 0..2 {
            let p = dir.join(format!("empty_dir_{i:02}"));
            fs::create_dir_all(&p).expect("mkdir");
            steps.push(Step {
                verb: Verb::RemoveDir,
                path: p.display().to_string(),
                dest: None,
                old_text: String::new(),
                new_text: String::new(),
                count: None,
                no_newline: false,
                args: Vec::new(),
                cwd: None,
            });
        }
        for i in 0..2 {
            let p = rel(&format!("append_{i:02}.rs"));
            fs::write(&p, "start\n").expect("write");
            steps.push(Step {
                verb: Verb::Append,
                path: p.display().to_string(),
                dest: None,
                old_text: String::new(),
                new_text: "// appended\n".to_string(),
                count: None,
                no_newline: false,
                args: Vec::new(),
                cwd: None,
            });
        }
        let chain = play_forward(steps, &dir).expect("play");
        assert_eq!(chain.steps.len(), 40);

        let typical = build(&chain, &vec![StepStatus::Applied; 40], None);
        let denied = build(&chain, &vec![StepStatus::Denied; 40], None);

        eprintln!("typical 40-step report: {} bytes", typical.len());
        eprintln!("all-denied 40-step report: {} bytes", denied.len());
        eprintln!("cap: {} bytes", REPORT_MAX_BYTES);

        assert!(
            typical.len() <= REPORT_MAX_BYTES,
            "typical {} exceeds cap {}",
            typical.len(),
            REPORT_MAX_BYTES
        );
        assert!(
            denied.len() <= REPORT_MAX_BYTES,
            "denied {} exceeds cap {}",
            denied.len(),
            REPORT_MAX_BYTES
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
