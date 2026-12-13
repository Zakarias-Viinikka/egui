//! Gemini (Google AI Studio) client for the websearch block. Not a chat
//! backend: one research prompt goes out with Google's search tool on, and
//! one answer comes back as text the controller sends to the model as a
//! plain user message.
//!
//! Retries, the request spacing, the daily counter and the finishReason
//! check all live here, inside the task. The controller sees one Result and
//! nothing else, so Stop simply drops the task.

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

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
/// How far apart two requests are spaced, counted from the last one going
/// out. Google's free tier is small and the pace is what keeps a run of
/// searches inside it.
const MIN_GAP_SECS: u64 = 15;

/// When the last request went out. The lock is held only long enough to read
/// or write an Instant; the waiting happens after it has been dropped.
static LAST_REQUEST: std::sync::Mutex<Option<std::time::Instant>> =
    std::sync::Mutex::new(None);

/// Goes in front of whatever the model wrote, so a research prompt composed
/// for DeepSeek arrives as work to do rather than as a conversation to
/// continue. Hardcoded, like the handover note used to be: it is the app's
/// own bookkeeping, not a prompt the user writes.
const SYSTEM_NOTE: &str = "You are answering a research request on behalf of another assistant. Search the web and answer the request below directly and concretely. End with every URL you relied on, one per line. If the search turns up nothing usable, say so plainly rather than guessing, and say what you did find.";

fn url() -> String {
    format!("https://generativelanguage.googleapis.com/v1beta/models/{MODEL}:generateContent")
}

/// Waits until MIN_GAP_SECS have passed since the last request, then records
/// this one. Aborting the task during the wait drops the future, which is
/// what Stop does.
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

#[derive(Serialize)]
struct Part {
    text: String,
}

#[derive(Serialize)]
struct Content {
    role: String,
    parts: Vec<Part>,
}

#[derive(Serialize)]
struct SystemInstruction {
    parts: Vec<Part>,
}

#[derive(Serialize)]
struct GoogleSearch {}

/// The search grounding tool. Without it Gemini answers from memory, which
/// makes the request pointless.
#[derive(Serialize)]
struct Tool {
    google_search: GoogleSearch,
}

#[derive(Serialize)]
struct RequestBody {
    #[serde(rename = "systemInstruction")]
    system_instruction: SystemInstruction,
    contents: Vec<Content>,
    tools: Vec<Tool>,
}

/// The whole request: the note as the system instruction, the model's
/// research prompt as the one user turn, and the search tool on.
fn build_body(prompt: &str) -> RequestBody {
    RequestBody {
        system_instruction: SystemInstruction {
            parts: vec![Part {
                text: SYSTEM_NOTE.to_string(),
            }],
        },
        contents: vec![Content {
            role: "user".to_string(),
            parts: vec![Part {
                text: prompt.to_string(),
            }],
        }],
        tools: vec![Tool {
            google_search: GoogleSearch {},
        }],
    }
}

/// One failed attempt. `retryable` says whether trying again could work;
/// `retry_after` is a delay hint from the server, when it sent one.
struct Failure {
    message: String,
    retryable: bool,
    retry_after: Option<Duration>,
}

/// Runs one web search for `prompt` and returns the answer, with the pages
/// the search grounded on appended. The gate is held for the whole task
/// including retries, so one search is in flight at a time across every tab.
/// Aborting the task releases it.
pub async fn search(
    api_key: String,
    prompt: String,
    gate: Arc<tokio::sync::Semaphore>,
) -> Result<String, String> {
    let _permit = match gate.acquire_owned().await {
        Ok(permit) => permit,
        Err(_) => return Err("Gemini request queue was closed".to_string()),
    };
    let body = build_body(&prompt);
    // Logged once per search so a rejected field is traceable to what was
    // actually sent, not to what the code was meant to send.
    match serde_json::to_string(&body) {
        Ok(json) => crate::log::note("gemini::search", &format!("request body: {json}")),
        Err(e) => crate::log::note(
            "gemini::search",
            &format!("could not encode the request body for the log: {e}"),
        ),
    }
    // One client for every attempt, so the connection pool and the TLS setup
    // are reused instead of rebuilt per retry.
    let client = reqwest::Client::new();
    let mut attempt = 0u32;
    loop {
        let failure = match attempt_once(&client, &api_key, &body).await {
            Ok(answer) => return Ok(answer),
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
        tokio::time::sleep(retry_delay(attempt, failure.retry_after)).await;
    }
}

async fn attempt_once(
    client: &reqwest::Client,
    api_key: &str,
    body: &RequestBody,
) -> Result<String, Failure> {
    // The wait comes first: the count is requests actually sent, and Stop
    // during the wait means nothing went out.
    pace().await;
    // Every attempt is a request against the daily quota, retries included,
    // so the count goes here rather than once per search.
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
    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(parse_retry_after);
    let text = match response.text().await {
        Ok(text) => text,
        Err(e) => {
            return Err(Failure {
                message: format!("could not read the Gemini reply ({status}): {e}"),
                retryable: true,
                retry_after,
            })
        }
    };
    if !status.is_success() {
        return Err(failure_from_body(status.as_u16(), &text, retry_after));
    }
    parse_answer(&text)
}

/// Pulls the answer out of one response body. The text parts that are not
/// thinking summaries are the answer; the grounding chunks are the pages the
/// search actually used, which are worth more than the model's own list.
fn parse_answer(text: &str) -> Result<String, Failure> {
    let value: Value = serde_json::from_str(text).map_err(|e| Failure {
        message: format!("Gemini sent a reply the app could not read ({e}): {text}"),
        retryable: false,
        retry_after: None,
    })?;
    if let Some(error) = value.get("error") {
        let message = error
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("(no message)");
        let code = error.get("code").and_then(|v| v.as_u64()).map(|c| c as u16);
        return Err(failure_from_error(code, message, error, None));
    }
    let Some(candidates) = value.get("candidates").and_then(|v| v.as_array()) else {
        return Err(Failure {
            message: format!("Gemini sent no answer: {text}"),
            retryable: true,
            retry_after: None,
        });
    };
    let mut answer = String::new();
    let mut sources: Vec<String> = Vec::new();
    let mut finish: Option<(String, Option<String>)> = None;
    for candidate in candidates {
        if let Some(reason) = candidate
            .get("finishReason")
            .and_then(|v| v.as_str())
            .filter(|reason| !reason.is_empty())
        {
            finish = Some((
                reason.to_string(),
                candidate
                    .get("finishMessage")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
            ));
        }
        if let Some(parts) = candidate
            .get("content")
            .and_then(|c| c.get("parts"))
            .and_then(|v| v.as_array())
        {
            for part in parts {
                let Some(part_text) = part.get("text").and_then(|v| v.as_str()) else {
                    // A part with no text still carries shape worth having
                    // in the log, so a missing answer is traceable to what
                    // actually arrived.
                    crate::log::note(
                        "gemini::parse_answer",
                        &format!("part without text: {part}"),
                    );
                    continue;
                };
                // A thought summary is not part of the answer.
                if part.get("thought").and_then(|v| v.as_bool()) == Some(true) {
                    continue;
                }
                answer.push_str(part_text);
            }
        }
        if let Some(chunks) = candidate
            .get("groundingMetadata")
            .and_then(|m| m.get("groundingChunks"))
            .and_then(|v| v.as_array())
        {
            for chunk in chunks {
                let Some(uri) = chunk
                    .get("web")
                    .and_then(|w| w.get("uri"))
                    .and_then(|v| v.as_str())
                else {
                    continue;
                };
                if !sources.iter().any(|seen| seen == uri) {
                    sources.push(uri.to_string());
                }
            }
        }
    }
    if let Some((reason, detail)) = finish {
        if reason != "STOP" {
            let mut message = format!("Gemini ended the search early with {reason}.");
            if let Some(detail) = detail {
                message.push(' ');
                message.push_str(&detail);
            }
            crate::log::note("gemini::parse_answer", &message);
            return Err(Failure {
                // MALFORMED_RESPONSE is runtime sampling luck rather than a
                // verdict on the request, so it gets one more try. A refusal
                // would be refused the same way again.
                retryable: reason == "MALFORMED_RESPONSE",
                message,
                retry_after: None,
            });
        }
    }
    let answer = answer.trim().to_string();
    if answer.is_empty() {
        return Err(Failure {
            message: "Gemini answered with no text".to_string(),
            retryable: false,
            retry_after: None,
        });
    }
    if sources.is_empty() {
        return Ok(answer);
    }
    let mut out = answer;
    out.push_str("\n\nSources from the search:");
    for uri in sources {
        out.push('\n');
        out.push_str(&uri);
    }
    Ok(out)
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
            let message = error.get("message").and_then(|v| v.as_str()).unwrap_or(body);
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