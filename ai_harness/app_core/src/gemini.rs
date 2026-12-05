//! Gemini (Google AI Studio) chat client. Mirrors `deepseek::stream_chat`'s
//! signature and event channel so the controller can route to either backend
//! without caring which one answered.
//!
//! Retries live here, inside the task. The controller sees `Done`, `Failed`
//! or `Restart`, and a `Failed` means every attempt has been spent. A retry
//! after text has already reached the UI sends `Restart` first, so the
//! partial reply is discarded and the new attempt starts from nothing.
//! Aborting the task's handle cancels a request that is waiting to retry,
//! which is what Stop does.

use std::sync::{mpsc::Sender, Arc};
use std::time::Duration;

use futures_util::StreamExt;
use serde::Serialize;
use serde_json::Value;

use crate::deepseek::{ApiMessage, StreamEvent};

/// Hardcoded on purpose: changing models means changing code.
pub const MODEL: &str = "gemini-3.5-flash-lite";

/// Waits between tries, in order. The first try happens immediately, so
/// there is one more try than there are waits.
const RETRY_DELAYS_SECS: [u64; 5] = [2, 10, 30, 60, 300];
/// Total tries for one request, first try included.
const MAX_ATTEMPTS: u32 = RETRY_DELAYS_SECS.len() as u32 + 1;
/// Ceiling for a delay the server asks for, so a bad header can't park the
/// request for hours.
const MAX_SERVER_DELAY_SECS: u64 = 300;
/// How far apart two requests are spaced. The point is that a chain which
/// keeps asking for more runs in the background at a pace the user can
/// ignore, rather than in a burst they have to wait on.
const MIN_GAP_SECS: u64 = 15;

/// When the last request went out. The lock is held only long enough to read
/// or write an Instant; the waiting happens after it has been dropped.
static LAST_REQUEST: std::sync::Mutex<Option<std::time::Instant>> =
    std::sync::Mutex::new(None);

/// Waits until MIN_GAP_SECS have passed since the last request, then records
/// this one. The gate means one request is in flight at a time, so this is a
/// gap between requests rather than a queue of them. Aborting the task during
/// the wait drops the future, which is what Stop does.
async fn pace() {
    let gap = Duration::from_secs(MIN_GAP_SECS);
    let wait = match LAST_REQUEST.lock() {
        Ok(last) => match *last {
            Some(at) => gap.checked_sub(at.elapsed()).unwrap_or_default(),
            None => Duration::ZERO,
        },
        Err(e) => {
            crate::log::note(
                "gemini::pace",
                &format!("could not read the last request time: {e}"),
            );
            Duration::ZERO
        }
    };
    if !wait.is_zero() {
        tokio::time::sleep(wait).await;
    }
    match LAST_REQUEST.lock() {
        Ok(mut last) => *last = Some(std::time::Instant::now()),
        Err(e) => crate::log::note(
            "gemini::pace",
            &format!("could not record this request: {e}"),
        ),
    }
}

/// Why the model stopped. Only STOP means the reply is complete; anything
/// else is the API saying it would not finish, and its own message is what
/// the user needs to read.
struct Finish {
    reason: String,
    message: Option<String>,
}
/// The thinking level asked of the model. See ThinkingConfig.
const THINKING_LEVEL: &str = "HIGH";

fn url() -> String {
    format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{MODEL}:streamGenerateContent?alt=sse"
    )
}

#[derive(Serialize)]
struct Part<'a> {
    text: &'a str,
}

#[derive(Serialize)]
struct Content<'a> {
    role: &'a str,
    parts: Vec<Part<'a>>,
}

#[derive(Serialize)]
struct SystemInstruction<'a> {
    parts: Vec<Part<'a>>,
}

#[derive(Serialize)]
struct ThinkingConfig {
    #[serde(rename = "includeThoughts")]
    include_thoughts: bool,
    /// How much effort the model spends before answering. The default for
    /// this model is MINIMAL, which spends nothing and returns no summaries,
    /// so it is raised here: a thought summary only exists if there was some
    /// thinking to summarise.
    #[serde(rename = "thinkingLevel")]
    thinking_level: &'static str,
}

#[derive(Serialize)]
struct GenerationConfig {
    #[serde(rename = "thinkingConfig")]
    thinking_config: ThinkingConfig,
}

#[derive(Serialize)]
struct RequestBody<'a> {
    #[serde(
        rename = "systemInstruction",
        skip_serializing_if = "Option::is_none"
    )]
    system_instruction: Option<SystemInstruction<'a>>,
    contents: Vec<Content<'a>>,
    #[serde(rename = "generationConfig")]
    generation_config: GenerationConfig,
}

/// Builds the Gemini request body from the flat message list the controller
/// builds for every provider. The first message, when it is the system
/// prompt, becomes the top-level systemInstruction; the rest go into
/// contents with the assistant role renamed to model.
fn build_body(messages: &[ApiMessage]) -> RequestBody<'_> {
    let mut system: Option<&str> = None;
    let mut contents: Vec<Content<'_>> = Vec::with_capacity(messages.len());
    for (i, m) in messages.iter().enumerate() {
        if i == 0 && m.role == "system" {
            system = Some(m.content.as_str());
            continue;
        }
        let role = if m.role == "assistant" {
            "model"
        } else {
            m.role.as_str()
        };
        contents.push(Content {
            role,
            parts: vec![Part {
                text: m.content.as_str(),
            }],
        });
    }
    RequestBody {
        system_instruction: system.map(|text| SystemInstruction {
            parts: vec![Part { text }],
        }),
        contents,
        generation_config: GenerationConfig {
            thinking_config: ThinkingConfig {
                include_thoughts: true,
                thinking_level: THINKING_LEVEL,
            },
        },
    }
}

/// One failed attempt. `retryable` says whether trying again could work;
/// `retry_after` is a delay hint from the server, when it sent one.
struct Failure {
    message: String,
    retryable: bool,
    retry_after: Option<Duration>,
}

/// Runs one streamed Gemini request, retrying transient failures. Always
/// ends by sending `Done` or `Failed`, like `deepseek::stream_chat`, so the
/// controller's stream handler needs no per-provider branch.
pub async fn stream_chat(
    api_key: String,
    chat_id: String,
    epoch: u64,
    messages: Vec<ApiMessage>,
    tx: Sender<(String, u64, StreamEvent)>,
    repaint: Arc<dyn Fn() + Send + Sync>,
    gate: Arc<tokio::sync::Semaphore>,
) {
    let send = |event: StreamEvent| {
        let _ = tx.send((chat_id.clone(), epoch, event));
        (*repaint)();
    };
    // The gate is the request coordinator: one Gemini request runs at a
    // time across every tab, and the rest wait here in arrival order. It is
    // taken before the first attempt and held through retries, so a request
    // that is backing off still counts as the one in flight. Aborting the
    // task drops this future, which releases the gate and cancels the wait.
    let _permit = match gate.acquire_owned().await {
        Ok(permit) => permit,
        Err(_) => {
            send(StreamEvent::Failed(
                "Gemini request queue was closed".to_string(),
            ));
            return;
        }
    };
    match run(&api_key, &messages, &send).await {
        Ok(()) => send(StreamEvent::Done),
        Err(e) => send(StreamEvent::Failed(e)),
    }
}

async fn run(
    api_key: &str,
    messages: &[ApiMessage],
    send: &impl Fn(StreamEvent),
) -> Result<(), String> {
    let body = build_body(messages);
    // Logged once per task so a rejected field is traceable to what was
    // actually sent, not to what the code was meant to send.
    match serde_json::to_string(&body) {
        Ok(json) => crate::log::note("gemini::run", &format!("request body: {json}")),
        Err(e) => crate::log::note(
            "gemini::run",
            &format!("could not encode the request body for the log: {e}"),
        ),
    }
    // One client for every attempt, so the connection pool and the TLS
    // setup are reused instead of rebuilt per retry.
    let client = reqwest::Client::new();
    let mut attempt = 0u32;
    loop {
        let failure = match attempt_once(&client, api_key, &body, send).await {
            Ok(()) => return Ok(()),
            Err(failure) => failure,
        };
        if !failure.retryable {
            return Err(failure.message);
        }
        attempt += 1;
        if attempt >= MAX_ATTEMPTS {
            return Err(format!(
                "{} (gave up after {MAX_ATTEMPTS} tries)",
                failure.message
            ));
        }
        // Whatever this attempt streamed is dropped before the wait, so the
        // blank screen is the sign that the attempt died and another is
        // coming. The partial reply is not kept: the retry writes its own.
        send(StreamEvent::Restart);
        tokio::time::sleep(retry_delay(attempt, failure.retry_after)).await;
    }
}

async fn attempt_once(
    client: &reqwest::Client,
    api_key: &str,
    body: &RequestBody<'_>,
    send: &impl Fn(StreamEvent),
) -> Result<(), Failure> {
    // The wait comes first: the count is requests actually sent, and Stop
    // during the wait means nothing went out.
    pace().await;
    // Every attempt is a request against the daily quota, retries included,
    // so the count goes here rather than once per turn.
    crate::usage::record_one();
    let response = client
        .post(url())
        .header("x-goog-api-key", api_key)
        .json(body)
        .send()
        .await
        .map_err(|e| Failure {
            message: format!("Gemini request failed: {e}"),
            // A connection that never opened delivered nothing, so another
            // attempt is safe.
            retryable: true,
            retry_after: None,
        })?;

    let status = response.status();
    if !status.is_success() {
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(parse_retry_after);
        let text = response.text().await.unwrap_or_default();
        return Err(failure_from_body(status.as_u16(), &text, retry_after));
    }

    let mut stream = response.bytes_stream();
    // Bytes, not String: a chunk can end in the middle of a UTF-8 character.
    let mut buf: Vec<u8> = Vec::new();
    let mut finish: Option<Finish> = None;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| Failure {
            message: format!("Gemini stream error: {e}"),
            retryable: true,
            retry_after: None,
        })?;
        buf.extend_from_slice(&chunk);
        while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = buf.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line);
            let line = line.trim_end();
            let Some(rest) = line.strip_prefix("data:") else {
                continue;
            };
            let data = rest.trim();
            if data.is_empty() {
                continue;
            }
            match handle_data(data, send) {
                Ok(said_finished) => {
                    if said_finished.is_some() {
                        finish = said_finished;
                    }
                }
                Err(failure) => {
                    crate::log::note(
                        "gemini::handle_data",
                        &format!("data line failed: {}", failure.message),
                    );
                    return Err(failure);
                }
            }
        }
    }
    let Some(finish) = finish else {
        // The stream ended without the model saying it was done, so the
        // reply is cut off. Retrying is safe because the partial text is
        // discarded first.
        return Err(Failure {
            message: "Gemini stopped before the reply finished".to_string(),
            retryable: true,
            retry_after: None,
        });
    };
    if finish.reason != "STOP" {
        // A refusal arrives as an ordinary end of stream with no text, so
        // without this it shows as an empty reply. The reason and Google's
        // own finishMessage say what happened. A refusal would be refused
        // the same way again, so it is not retryable. MALFORMED_RESPONSE is
        // the model producing output the API can't parse, which is sampling
        // luck rather than a verdict on the request, so it gets retried. The
        // partial text is dropped by Restart before the next attempt.
        let retryable = finish.reason == "MALFORMED_RESPONSE";
        let mut message = format!("Gemini ended the reply early with {}.", finish.reason);
        if let Some(detail) = finish.message {
            message.push(' ');
            message.push_str(&detail);
        }
        crate::log::note("gemini::attempt_once", &message);
        return Err(Failure {
            message,
            retryable,
            retry_after: None,
        });
    }
    Ok(())
}

/// Handles one data line. Returns the completion reason when the line carried
/// one, which is the model-finished signal: the endpoint has no sentinel line,
/// and EOF only proves the transport ended.
fn handle_data(data: &str, send: &impl Fn(StreamEvent)) -> Result<Option<Finish>, Failure> {
    // Anything mentioning a thought or a token count is worth having in the
    // log: the thinking display is fed by those parts, and a reply that
    // arrived without them is otherwise indistinguishable from one whose
    // parts were parsed wrong.
    if data.contains("thought") || data.contains("usageMetadata") {
        crate::log::note("gemini::handle_data", &format!("chunk: {data}"));
    }
    let chunk: Value = serde_json::from_str(data).map_err(|e| Failure {
        message: format!("Gemini sent a chunk the app could not read ({e}): {data}"),
        retryable: false,
        retry_after: None,
    })?;
    if let Some(error) = chunk.get("error") {
        let message = error
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("(no message)");
        let code = error
            .get("code")
            .and_then(|v| v.as_u64())
            .map(|c| c as u16);
        return Err(failure_from_error(code, message, error, None));
    }
    let mut finish: Option<Finish> = None;
    let Some(candidates) = chunk.get("candidates").and_then(|v| v.as_array()) else {
        crate::log::note(
            "gemini::handle_data",
            &format!("chunk without candidates: {chunk}"),
        );
        return Ok(None);
    };
    for candidate in candidates {
        if let Some(reason) = candidate
            .get("finishReason")
            .and_then(|v| v.as_str())
            .filter(|reason| !reason.is_empty())
        {
            finish = Some(Finish {
                reason: reason.to_string(),
                message: candidate
                    .get("finishMessage")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
            });
        }
        let Some(parts) = candidate
            .get("content")
            .and_then(|c| c.get("parts"))
            .and_then(|v| v.as_array())
        else {
            continue;
        };
        for part in parts {
            let Some(text) = part.get("text").and_then(|v| v.as_str()) else {
                // A part with no text still carries useful shape (a thought
                // signature, a function call). Log it, so a missing thinking
                // display can be traced to what actually arrived.
                crate::log::note(
                    "gemini::handle_data",
                    &format!("part without text: {part}"),
                );
                continue;
            };
            if text.is_empty() {
                continue;
            }
            emit_part(part, text, send);
        }
    }
    Ok(finish)
}

/// A part marked `thought` is a thinking summary, which the app shows beside
/// the reasoning it displays for DeepSeek. Everything else is reply text.
fn emit_part(part: &Value, text: &str, send: &impl Fn(StreamEvent)) {
    let is_thought = part.get("thought").and_then(|v| v.as_bool()) == Some(true);
    if is_thought {
        send(StreamEvent::Reasoning(text.to_string()));
    } else {
        send(StreamEvent::Content(text.to_string()));
    }
}

// ---- failures ----

fn is_retryable_status(status: u16) -> bool {
    matches!(status, 408 | 429 | 500 | 502 | 503 | 504)
}

fn failure_from_body(status: u16, body: &str, retry_after: Option<Duration>) -> Failure {
    // The body is what says which limit was hit: quotaId and quotaMetric
    // separate a per-minute budget from a per-day one. With an API key there
    // is no other way to see it, so it goes in the log whole, capped so a
    // non-JSON error page can't flood the file.
    const LOG_CAP: usize = 2000;
    let logged = match body.char_indices().nth(LOG_CAP) {
        Some((cut, _)) => &body[..cut],
        None => body,
    };
    crate::log::note(
        "gemini::failure_from_body",
        &format!("status {status}: {logged}"),
    );
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    match parsed.as_ref().and_then(|v| v.get("error")) {
        Some(error) => {
            let message = error
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(body);
            failure_from_error(Some(status), message, error, retry_after)
        }
        None => Failure {
            message: format!("Gemini HTTP {status}: {body}"),
            retryable: is_retryable_status(status),
            retry_after,
        },
    }
}

/// Turns one error object into a failure the user can read and the retry
/// loop can classify. A bad key, a malformed request and a missing model are
/// all permanent: trying them again just burns time.
fn failure_from_error(
    code: Option<u16>,
    message: &str,
    error: &Value,
    retry_after: Option<Duration>,
) -> Failure {
    let retry_after = retry_after.or_else(|| retry_delay_from_details(error));
    if is_daily_quota(error) {
        return Failure {
            message: format!(
                "Gemini daily quota is used up for this model, so retrying won't help until it resets: {message}"
            ),
            retryable: false,
            retry_after: None,
        };
    }
    let status_word = error.get("status").and_then(|v| v.as_str()).unwrap_or("");
    let retryable = code.is_some_and(is_retryable_status)
        || matches!(
            status_word,
            "UNAVAILABLE" | "RESOURCE_EXHAUSTED" | "INTERNAL" | "DEADLINE_EXCEEDED"
        );
    let shown = match code {
        Some(c) => format!("Gemini error {c}: {message}"),
        None => format!("Gemini error: {message}"),
    };
    Failure {
        message: shown,
        retryable,
        retry_after,
    }
}

/// True when the error names a per-day quota, which no amount of retrying
/// fixes. The quota names and numbers are Google's and differ per project,
/// so this only looks at the identifiers and never assumes a limit.
fn is_daily_quota(error: &Value) -> bool {
    let Some(details) = error.get("details").and_then(|v| v.as_array()) else {
        return false;
    };
    for detail in details {
        let Some(violations) = detail.get("violations").and_then(|v| v.as_array()) else {
            continue;
        };
        for violation in violations {
            for key in ["quotaId", "quotaMetric"] {
                let Some(text) = violation.get(key).and_then(|v| v.as_str()) else {
                    continue;
                };
                if text.contains("PerDay") || text.contains("per_day") {
                    return true;
                }
            }
        }
    }
    false
}

/// The RetryInfo detail carries a duration such as "1s" or "3.5s".
fn retry_delay_from_details(error: &Value) -> Option<Duration> {
    let details = error.get("details")?.as_array()?;
    for detail in details {
        let Some(delay) = detail.get("retryDelay").and_then(|v| v.as_str()) else {
            continue;
        };
        let seconds: f64 = delay.trim_end_matches('s').parse().ok()?;
        if seconds.is_finite() && seconds >= 0.0 {
            return Some(Duration::from_secs_f64(seconds));
        }
    }
    None
}

fn parse_retry_after(text: &str) -> Option<Duration> {
    let seconds: f64 = text.trim().parse().ok()?;
    if seconds.is_finite() && seconds >= 0.0 {
        Some(Duration::from_secs_f64(seconds))
    } else {
        None
    }
}

/// The wait before the next try: the schedule's entry for this attempt,
/// unless the server named a delay, which is authoritative.
fn retry_delay(attempt: u32, hint: Option<Duration>) -> Duration {
    if let Some(hint) = hint {
        return hint.min(Duration::from_secs(MAX_SERVER_DELAY_SECS));
    }
    let index = (attempt.saturating_sub(1) as usize).min(RETRY_DELAYS_SECS.len() - 1);
    Duration::from_secs(RETRY_DELAYS_SECS[index])
}