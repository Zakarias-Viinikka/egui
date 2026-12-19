//! Append-only log of every model-output failure, one JSON object per
//! line in `<config>/failures.jsonl`. Written for later analysis of which
//! slips are worth auto-fixing; a write error is logged and never surfaces
//! in the chat.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

const FAILURES_FILE: &str = "failures.jsonl";

/// The model-output failures that get logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    FormatError,
    FailedOutput,
    EmptyReply,
    UnreadableBlock,
}

impl FailureKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            FailureKind::FormatError => "format_error",
            FailureKind::FailedOutput => "failed_output",
            FailureKind::EmptyReply => "empty_reply",
            FailureKind::UnreadableBlock => "unreadable_block",
        }
    }
}

/// One line of the failure log.
#[derive(Debug, Clone, Serialize)]
pub struct FailureRecord {
    /// Seconds since the Unix epoch.
    pub timestamp: u64,
    pub chat_id: String,
    /// Index into `chat.turns` of the turn the failed reply answered.
    pub turn_index: usize,
    pub kind: FailureKind,
    pub raw_reply: String,
    pub error_message: String,
    /// Time from the request starting to the Done event, in milliseconds.
    pub elapsed_ms: Option<u64>,
    /// Whether the reply was auto-regenerated instead of taking today's
    /// correction path.
    pub regenerated: bool,
}

impl FailureRecord {
    pub fn new(
        chat_id: &str,
        turn_index: usize,
        kind: FailureKind,
        raw_reply: &str,
        error_message: &str,
        elapsed: Option<Duration>,
        regenerated: bool,
    ) -> Self {
        Self {
            timestamp: epoch_secs(),
            chat_id: chat_id.to_string(),
            turn_index,
            kind,
            raw_reply: raw_reply.to_string(),
            error_message: error_message.to_string(),
            elapsed_ms: elapsed.map(|d| d.as_millis() as u64),
            regenerated,
        }
    }
}

fn epoch_secs() -> u64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_secs(),
        Err(e) => {
            crate::log::note(
                "failure_log::epoch_secs",
                &format!("the clock is before the unix epoch: {e}"),
            );
            0
        }
    }
}

pub fn failures_path() -> Option<PathBuf> {
    crate::settings::config_dir().map(|dir| dir.join(FAILURES_FILE))
}

/// Appends one record to the log in the config folder. Any error is
/// logged only; the failure log never surfaces in the chat.
pub fn append(record: &FailureRecord) {
    let Some(path) = failures_path() else {
        crate::log::note(
            "failure_log::append",
            "not logged: no config folder (HOME is not set)",
        );
        return;
    };
    append_to(&path, record);
}

/// Appends one record to `path`, creating the folder and file if needed.
/// Never rewrites what is already there.
pub fn append_to(path: &Path, record: &FailureRecord) {
    if let Some(dir) = path.parent() {
        if let Err(e) = fs::create_dir_all(dir) {
            crate::log::note(
                "failure_log::append",
                &format!("could not create {}: {e}", dir.display()),
            );
            return;
        }
    }
    let mut line = match serde_json::to_string(record) {
        Ok(line) => line,
        Err(e) => {
            crate::log::note(
                "failure_log::append",
                &format!("could not encode record: {e}"),
            );
            return;
        }
    };
    line.push('\n');
    let result = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(line.as_bytes()));
    if let Err(e) = result {
        crate::log::note(
            "failure_log::append",
            &format!("could not write {}: {e}", path.display()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_failures_append_two_lines() {
        let dir = std::env::temp_dir().join(format!(
            "ai_harness_failure_log_test_{}",
            std::process::id()
        ));
        let path = dir.join("failures.jsonl");
        if let Err(e) = fs::remove_dir_all(&dir) {
            if e.kind() != std::io::ErrorKind::NotFound {
                crate::log::note(
                    "failure_log::tests",
                    &format!("could not clear {}: {e}", dir.display()),
                );
            }
        }
        let first = FailureRecord::new(
            "chat-a",
            0,
            FailureKind::FormatError,
            "raw one",
            "the block never closed",
            Some(Duration::from_millis(1200)),
            true,
        );
        let second = FailureRecord::new(
            "chat-b",
            3,
            FailureKind::FailedOutput,
            "raw two",
            "reply contained the model's tool-call token",
            Some(Duration::from_secs(45)),
            false,
        );
        append_to(&path, &first);
        append_to(&path, &second);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) => panic!("could not read {}: {e}", path.display()),
        };
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "expected one line per failure");
        let one = match serde_json::from_str::<serde_json::Value>(lines[0]) {
            Ok(v) => v,
            Err(e) => panic!("bad first line: {e}"),
        };
        assert_eq!(one["chat_id"], "chat-a");
        assert_eq!(one["turn_index"], 0);
        assert_eq!(one["kind"], "format_error");
        assert_eq!(one["raw_reply"], "raw one");
        assert_eq!(one["error_message"], "the block never closed");
        assert_eq!(one["elapsed_ms"], 1200);
        assert_eq!(one["regenerated"], true);
        assert!(one["timestamp"].as_u64().is_some());
        let two = match serde_json::from_str::<serde_json::Value>(lines[1]) {
            Ok(v) => v,
            Err(e) => panic!("bad second line: {e}"),
        };
        assert_eq!(two["chat_id"], "chat-b");
        assert_eq!(two["turn_index"], 3);
        assert_eq!(two["kind"], "failed_output");
        assert_eq!(two["elapsed_ms"], 45000);
        assert_eq!(two["regenerated"], false);
        if let Err(e) = fs::remove_dir_all(&dir) {
            crate::log::note(
                "failure_log::tests",
                &format!("could not remove {}: {e}", dir.display()),
            );
        }
    }
}