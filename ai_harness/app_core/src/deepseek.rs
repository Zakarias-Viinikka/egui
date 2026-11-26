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
        run_fake(&send).await
    } else {
        run(&api_key, &messages, &send).await
    };
    match outcome {
        Ok(()) => send(StreamEvent::Done),
        Err(e) => send(StreamEvent::Failed(e)),
    }
}
async fn run_fake(send: &impl Fn(StreamEvent)) -> Result<(), String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let i = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pick = FAKE_REPLIES[i % FAKE_REPLIES.len()];
    // Stream it a word at a time so the UI exercises the same path as a real reply.
    let mut chunk = String::new();
    for word in pick.split_inclusive(' ') {
        chunk.push_str(word);
        if chunk.ends_with(' ') || word.chars().all(|c| c.is_ascii_punctuation()) {
            send(StreamEvent::Content(std::mem::take(&mut chunk)));
            tokio::time::sleep(Duration::from_millis(60)).await;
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
