//! Tavily search client for the websearch block. Not a chat backend: one
//! research prompt goes out, and one answer comes back as text the
//! controller sends to the model as a plain user message.
//!
//! Retries live here, inside the task. The controller sees one Result and
//! nothing else, so Stop simply drops the task.

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

const URL: &str = "https://api.tavily.com/search";

/// Waits between tries, in order. The first try happens immediately, so
/// there is one more try than there are waits.
const RETRY_DELAYS_SECS: [u64; 5] = [2, 10, 30, 60, 300];
/// Total tries for one request, first try included.
const MAX_ATTEMPTS: u32 = RETRY_DELAYS_SECS.len() as u32 + 1;
/// Ceiling for a delay the server asks for, so a bad header can't park the
/// request for hours.
const MAX_SERVER_DELAY_SECS: u64 = 300;
/// How many results one search asks for. Five is focused, which is about what
/// a research task needs as evidence for its answer.
const MAX_RESULTS: u32 = 5;

#[derive(Serialize)]
struct RequestBody<'a> {
    query: &'a str,
    /// "advanced" asks for the longer generated answer. Without it the reply
    /// is a bare list of links.
    include_answer: &'static str,
    max_results: u32,
}

fn build_body(prompt: &str) -> RequestBody<'_> {
    RequestBody {
        query: prompt,
        include_answer: "advanced",
        max_results: MAX_RESULTS,
    }
}

/// One failed attempt. `retryable` says whether trying again could work;
/// `retry_after` is a delay hint from the server, when it sent one.
struct Failure {
    message: String,
    retryable: bool,
    retry_after: Option<Duration>,
}

/// Runs one web search for `prompt` and returns the answer with the pages
/// it came from appended. The gate is held for the whole task including
/// retries, so one search is in flight at a time across every tab.
/// Aborting the task releases it.
pub async fn search(
    api_key: String,
    prompt: String,
    gate: Arc<tokio::sync::Semaphore>,
) -> Result<String, String> {
    let _permit = match gate.acquire_owned().await {
        Ok(permit) => permit,
        Err(_) => return Err("Tavily request queue was closed".to_string()),
    };
    let body = build_body(&prompt);
    // Logged once per search so a rejected field is traceable to what was
    // actually sent, not to what the code was meant to send.
    match serde_json::to_string(&body) {
        Ok(json) => crate::log::note("tavily::search", &format!("request body: {json}")),
        Err(e) => crate::log::note(
            "tavily::search",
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
    body: &RequestBody<'_>,
) -> Result<String, Failure> {
    let response = client
        .post(URL)
        .bearer_auth(api_key)
        .json(body)
        .send()
        .await
        .map_err(|e| Failure {
            message: format!("Tavily request failed: {e}"),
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
                message: format!("could not read the Tavily reply ({status}): {e}"),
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

/// Pulls the answer out of one response body. Tavily does the research and
/// writes the answer itself, so there is nothing to add to it.
fn parse_answer(text: &str) -> Result<String, Failure> {
    let value: Value = serde_json::from_str(text).map_err(|e| Failure {
        message: format!("Tavily sent a reply the app could not read ({e}): {text}"),
        retryable: false,
        retry_after: None,
    })?;
    let answer = value
        .get("answer")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if answer.is_empty() {
        crate::log::note(
            "tavily::parse_answer",
            &format!("no answer in the reply: {text}"),
        );
        return Err(Failure {
            message: "Tavily answered with no text".to_string(),
            retryable: false,
            retry_after: None,
        });
    }
    Ok(answer)
}

// ---- failures ----

fn is_retryable_status(status: u16) -> bool {
    matches!(status, 408 | 429 | 500 | 502 | 503 | 504)
}

fn failure_from_body(status: u16, body: &str, retry_after: Option<Duration>) -> Failure {
    // The body is what says which limit was hit, so it goes in the log
    // whole, capped so a non-JSON error page can't flood the file.
    const LOG_CAP: usize = 2000;
    let logged = match body.char_indices().nth(LOG_CAP) {
        Some((cut, _)) => &body[..cut],
        None => body,
    };
    crate::log::note(
        "tavily::failure_from_body",
        &format!("status {status}: {logged}"),
    );
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    let message = parsed
        .as_ref()
        .and_then(error_message)
        .unwrap_or_else(|| body.to_string());
    Failure {
        message: format!("Tavily HTTP {status}: {message}"),
        retryable: is_retryable_status(status),
        retry_after,
    }
}

/// Tavily's errors are {"detail": {"error": "..."}}, and a validation
/// failure is {"detail": [{"msg": "...", ...}]}. Both are flattened to one
/// line for the chat.
fn error_message(value: &Value) -> Option<String> {
    let detail = value.get("detail")?;
    if let Some(error) = detail.get("error").and_then(|v| v.as_str()) {
        return Some(error.to_string());
    }
    let items = detail.as_array()?;
    let mut parts: Vec<String> = Vec::new();
    for item in items {
        if let Some(msg) = item.get("msg").and_then(|v| v.as_str()) {
            parts.push(msg.to_string());
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("; "))
    }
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
