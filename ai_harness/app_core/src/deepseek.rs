//! DeepSeek chat-completions client. Streams the reply as `StreamEvent`s.

use std::sync::{Arc, mpsc::Sender};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

/// Hardcoded on purpose: changing models means changing code.
pub const MODEL: &str = "deepseek-flash";
const URL: &str = "https://api.deepseek.com/chat/completions";

#[derive(Serialize, Clone, Debug)]
pub struct ApiMessage {
    pub role: String,
    pub content: String,
}

impl ApiMessage {
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".to_string(),
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: "assistant".to_string(),
            content: content.into(),
        }
    }
}

#[derive(Debug)]
pub enum StreamEvent {
    Reasoning(String),
    Content(String),
    Done,
    Failed(String),
}

#[derive(Serialize)]
struct Request<'a> {
    model: &'a str,
    messages: &'a [ApiMessage],
    stream: bool,
}

#[derive(Deserialize)]
struct Chunk {
    #[serde(default)]
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    #[serde(default)]
    delta: Delta,
}

#[derive(Deserialize, Default)]
struct Delta {
    content: Option<String>,
    reasoning_content: Option<String>,
}

/// Flip to false to talk to the real API again.
pub const USE_FAKE_RESPONSES: bool = true;
const FAKE_REPLIES: &[&str] = &[
    "This is a placeholder reply. The real model isn't wired up yet.",
    "©©\ncreate /tmp/ai_harness_scratch/fake.txt\n@new\nhello from zap\n@end\n©©",
    "¥¥\ncd /tmp/ai_harness_scratch && echo hello from shell && pwd\n¥¥",
    "Broken reply with a ©© that never closes",
];
/// Triggers for the fake model: type one as the whole message to pick the reply.
/// (trigger, what it does). Drives the reply logic, the `help` reply and the UI menu.
pub const FAKE_TRIGGERS: &[(&str, &str)] = &[
    ("help", "list the triggers"),
    ("text", "plain text"),
    ("read", "one cat (auto-runs)"),
    ("readloop", "a cat every turn (read cap; Continue resets)"),
    ("edit", "one create (needs approval)"),
    ("long", "an edit with a 20-line body (scroll area)"),
    ("baderr", "a failing replace every time (zap error cap)"),
    ("errfix", "failing replace, then a corrected create after the error report"),
    ("shell", "one shell block"),
    ("broken", "a broken reply every time (format error cap)"),
    ("brokenonce", "broken once, fine after the correction"),
    ("slow", "long text, slow stream (test Stop)"),
];

fn fake_help() -> String {
    let mut out = String::from("Fake model. Type one word as the whole message:\n");
    for (word, what) in FAKE_TRIGGERS {
        out.push_str(&format!("{word}: {what}\n"));
    }
    out.push_str("A new chat resets everything.");
    out
}
const FAKE_READ_PATH: &str = "/home/zakke/ProgStuff/egui/ai_harness/Cargo.toml";

/// Picks a fake reply from the last typed trigger and the latest message.
/// Returns the text and the delay between streamed chunks in ms.
fn fake_reply(messages: &[ApiMessage], counter: usize) -> (String, u64) {
    let last = messages
        .last()
        .map(|m| m.content.trim().to_lowercase())
        .unwrap_or_default();
    if last.starts_with("denied") {
        return ("Understood, I won't run it.".to_string(), 60);
    }
    let mode = messages
        .iter()
        .rev()
        .filter(|m| m.role == "user")
        .map(|m| m.content.trim().to_lowercase())
        .find(|c| FAKE_TRIGGERS.iter().any(|(t, _)| *t == c.as_str()));
    let Some(mode) = mode else {
        return (FAKE_REPLIES[counter % FAKE_REPLIES.len()].to_string(), 60);
    };
    // The latest message is the trigger itself (not a report or a correction).
    let first = last == mode;
    let after_error =
        last.starts_with("zap: nothing was written") || last.starts_with("zap error:");
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let zap = |body: String| format!("©©\n{body}\n©©");
    let create = |lines: &str| {
        zap(format!(
            "create /tmp/ai_harness_scratch/fake_{nanos}.txt\n@new\n{lines}\n@end"
        ))
    };
    let bad = zap(
        "replace /tmp/ai_harness_scratch/does_not_exist.txt\n@old\nzzzz\n@new\nyyyy\n@end"
            .to_string(),
    );
    let read = zap(format!("cat {FAKE_READ_PATH}"));
    let broken = "Broken reply with a ©© that never closes".to_string();
    let reply = match mode.as_str() {
        "help" => fake_help(),
        "text" => "This is a plain text reply from the fake model.".to_string(),
        "read" if first => read,
        "readloop" => read,
        "edit" if first => create("hello from zap"),
        "long" if first => {
            let body: Vec<String> = (1..=20).map(|n| format!("line {n}")).collect();
            create(&body.join("\n"))
        }
        "baderr" => bad,
        "errfix" if first => bad,
        "errfix" if after_error => create("fixed"),
        "shell" if first => {
            "¥¥\ncd /tmp/ai_harness_scratch && echo hello from shell && pwd\n¥¥".to_string()
        }
        "broken" => broken,
        "brokenonce" if first => broken,
        "slow" => "This is a slow, long reply so you can test Stop. ".repeat(8),
        _ => "Done. (fake model)".to_string(),
    };
    let delay = if mode == "slow" { 200 } else { 60 };
    (reply, delay)
}

/// Runs one streamed request. Always ends by sending `Done` or `Failed`.
/// `repaint` is called after every event so the UI wakes up.
pub async fn stream_chat(
    api_key: String,
    messages: Vec<ApiMessage>,
    tx: Sender<StreamEvent>,
    repaint: Arc<dyn Fn() + Send + Sync>,
) {
    let send = |event: StreamEvent| {
        let _ = tx.send(event);
        (*repaint)();
    };
    let outcome = if USE_FAKE_RESPONSES {
        run_fake(&messages, &send).await
    } else {
        run(&api_key, &messages, &send).await
    };
    match outcome {
        Ok(()) => send(StreamEvent::Done),
        Err(e) => send(StreamEvent::Failed(e)),
    }
}
async fn run_fake(messages: &[ApiMessage], send: &impl Fn(StreamEvent)) -> Result<(), String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let i = COUNTER.fetch_add(1, Ordering::Relaxed);
    let (pick, delay_ms) = fake_reply(messages, i);
    let pick = pick.as_str();
    // Stream it a word at a time so the UI exercises the same path as a real reply.
    let mut chunk = String::new();
    for word in pick.split_inclusive(' ') {
        chunk.push_str(word);
        if chunk.ends_with(' ') || word.chars().all(|c| c.is_ascii_punctuation()) {
            send(StreamEvent::Content(std::mem::take(&mut chunk)));
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
    }
    if !chunk.is_empty() {
        send(StreamEvent::Content(chunk));
    }
    Ok(())
}

async fn run(
    api_key: &str,
    messages: &[ApiMessage],
    send: &impl Fn(StreamEvent),
) -> Result<(), String> {
    let client = reqwest::Client::new();
    let response = client
        .post(URL)
        .bearer_auth(api_key)
        .json(&Request {
            model: MODEL,
            messages,
            stream: true,
        })
        .send()
        .await
        .map_err(|e| format!("request failed: {e}"))?;

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(format!("HTTP {status}: {body}"));
    }

    let mut stream = response.bytes_stream();
    // Bytes, not String: a chunk can end in the middle of a UTF-8 character.
    let mut buf: Vec<u8> = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("stream error: {e}"))?;
        buf.extend_from_slice(&chunk);
        while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = buf.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line);
            if handle_line(line.trim(), send)? {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// Returns Ok(true) when the stream is finished (`[DONE]`).
fn handle_line(line: &str, send: &impl Fn(StreamEvent)) -> Result<bool, String> {
    let Some(data) = line.strip_prefix("data:") else {
        // blank separators and ": keep-alive" comments
        return Ok(false);
    };
    let data = data.trim();
    if data == "[DONE]" {
        return Ok(true);
    }
    let chunk: Chunk =
        serde_json::from_str(data).map_err(|e| format!("bad chunk ({e}): {data}"))?;
    for choice in chunk.choices {
        if let Some(text) = choice.delta.reasoning_content {
            if !text.is_empty() {
                send(StreamEvent::Reasoning(text));
            }
        }
        if let Some(text) = choice.delta.content {
            if !text.is_empty() {
                send(StreamEvent::Content(text));
            }
        }
    }
    Ok(false)
}
