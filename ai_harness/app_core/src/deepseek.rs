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
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".to_string(),
            content: content.into(),
        }
    }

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
    /// The request is being retried, so whatever it streamed so far is
    /// thrown away and the reply starts again from nothing.
    Restart,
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
    /// Set when a mid-stream failure arrives after a 200 OK header.
    #[serde(default)]
    error: Option<StreamError>,
}

#[derive(Deserialize)]
struct StreamError {
    #[serde(default)]
    message: String,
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
pub const USE_FAKE_RESPONSES: bool = false;
// No scripted-reply table: when the user hasn't typed a trigger, one is
// picked at random from FAKE_TRIGGERS so a plain conversation still exercises
// the app.
/// Triggers for the fake model: type one as the whole message to pick the reply.
/// (trigger, what it does). Drives the reply logic, the `help` reply and the UI menu.
pub const FAKE_TRIGGERS: &[(&str, &str)] = &[
    ("help", "list the triggers"),
    ("text", "plain text"),
    ("read", "one cat (auto-runs)"),
    ("readloop", "a cat every turn (read cap; Continue resets)"),
    ("edit", "one create (needs approval)"),
    ("long", "an edit with a 20-line body (scroll area)"),
    ("baderr", "a failing replace every time; auto-runs to the cap after the first"),
    ("errfix", "failing replace, then the corrected create auto-runs"),
    ("shell", "one shell block"),
    ("propose", "propose a command for approval"),
    ("run", "send a shell block with the propose command"),
    ("list", "list this chat's pre-approved commands"),
    ("broken", "a broken reply every time (format error cap)"),
    ("brokenonce", "broken once, fine after the correction"),
    ("slow", "long text, slow stream (test Stop)"),
    ("think", "reasoning then a text answer (one turn)"),
    ("reasononly", "reasoning only, no text (auto-forwards the reasoning)"),
    (
        "thinkloop",
        "reasoning for about a minute then a text answer, every turn",
    ),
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
fn fake_reply(messages: &[ApiMessage], counter: usize) -> (String, u64, u64) {
    let last = messages
        .last()
        .map(|m| m.content.trim().to_lowercase())
        .unwrap_or_default();
    if last.starts_with("denied") {
        return ("Understood, I won't run it.".to_string(), 0, 60);
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    // A typed trigger sticks to the chat; with none, pick one from the
    // help list at random so a plain conversation still exercises the fake.
    let picked_random = !messages.iter().any(|m| {
        m.role == "user"
            && FAKE_TRIGGERS
                .iter()
                .any(|(t, _)| t.eq_ignore_ascii_case(m.content.trim()))
    });
    let mode = if picked_random {
        let idx = (nanos as usize).wrapping_add(counter) % FAKE_TRIGGERS.len();
        FAKE_TRIGGERS[idx].0.to_string()
    } else {
        messages
            .iter()
            .rev()
            .filter(|m| m.role == "user")
            .map(|m| m.content.trim().to_lowercase())
            .find(|c| FAKE_TRIGGERS.iter().any(|(t, _)| *t == c.as_str()))
            .unwrap_or_else(|| FAKE_TRIGGERS[0].0.to_string())
    };
    // A random pick acts as a first turn so the trigger's real output fires.
    let first = picked_random || last == mode;
    let after_error =
        last.starts_with("zap: nothing was written") || last.starts_with("zap error:");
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
    let propose_cmd = "cd /tmp/ai_harness_scratch && echo from propose";
    let propose_block = format!("€€\n{propose_cmd}\n€€");
    let run_shell = format!("¥¥\n{propose_cmd}\n¥¥");
    let list_block = "§§\n§§".to_string();
    let (reply, thinking_ms) = match mode.as_str() {
        "help" => (fake_help(), 0),
        "text" => (
            "This is a plain text reply from the fake model.".to_string(),
            0,
        ),
        "read" if first => (read, 0),
        "readloop" => (read, 0),
        "edit" if first => (create("hello from zap"), 0),
        "long" if first => {
            let body: Vec<String> = (1..=20).map(|n| format!("line {n}")).collect();
            (create(&body.join("\n")), 0)
        }
        "baderr" => (bad, 0),
        "errfix" if first => (bad, 0),
        "errfix" if after_error => (create("fixed"), 0),
        "shell" if first => (
            "¥¥\ncd /tmp/ai_harness_scratch && echo hello from shell && pwd\n¥¥".to_string(),
            0,
        ),
        "propose" if first => (propose_block.clone(), 0),
        "run" if first => (run_shell.clone(), 0),
        "list" if first => (list_block.clone(), 0),
        "broken" => (broken, 0),
        "brokenonce" if first => (broken, 0),
        "slow" => (
            "This is a slow, long reply so you can test Stop. ".repeat(8),
            0,
        ),
        "think" if first => ("The answer is forty-two.".to_string(), 3_500),
        "reasononly" if first => (String::new(), 3_500),
        "thinkloop" => ("The answer is forty-two.".to_string(), 60_000),
        _ => ("Done. (fake model)".to_string(), 0),
    };
    let delay = if mode == "slow" { 200 } else { 60 };
    (reply, thinking_ms, delay)
}

/// Runs one streamed request. Always ends by sending `Done` or `Failed`.
/// Every event carries the chat it belongs to and the epoch of the request,
/// so `poll` can put it in the right tab and drop one from a task that was
/// cancelled. `repaint` is called after every event so the UI wakes up.
pub async fn stream_chat(
    api_key: String,
    chat_id: String,
    epoch: u64,
    messages: Vec<ApiMessage>,
    tx: Sender<(String, u64, StreamEvent)>,
    repaint: Arc<dyn Fn() + Send + Sync>,
) {
    let send = |event: StreamEvent| {
        let _ = tx.send((chat_id.clone(), epoch, event));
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
    let (pick, thinking_ms, delay_ms) = fake_reply(messages, i);
    // Every reply carries a memory section now, or the parser rejects it.
    // Appended here so each trigger keeps its own wording; a trigger with no
    // text (reasononly) stays empty, and a broken one stays broken.
    let pick = if pick.trim().is_empty() {
        pick
    } else {
        format!("{pick}\n<memory>\nfake model\n<memory>")
    };
    if thinking_ms > 0 {
        // Stream a reasoning trace before the answer for the requested
        // duration, cycling the snippets so the display keeps swapping.
        let snippets = [
            "Let me think about this. ",
            "The user asked a question. ",
            "The simplest answer is probably forty-two. ",
            "Nothing else comes to mind. ",
            "I will reply with that. ",
        ];
        let deadline = std::time::Instant::now() + Duration::from_millis(thinking_ms);
        let mut idx = 0;
        while std::time::Instant::now() < deadline {
            send(StreamEvent::Reasoning(
                snippets[idx % snippets.len()].to_string(),
            ));
            tokio::time::sleep(Duration::from_millis(700)).await;
            idx += 1;
        }
    }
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
    if let Some(error) = chunk.error {
        return Err(format!("stream error: {}", error.message));
    }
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
