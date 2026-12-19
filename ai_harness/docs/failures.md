# Model-output failures
Built and tested (2026-12-19).
Every failure caused by the model's output is logged to an append-only JSONL file, and a
fast one is re-streamed instead of corrected.
---
## What counts
- format error: Reply::FormatError from the parser.
- failed output: the reply carried the model's tool-call token (FAILED_OUTPUT_TOKEN).
- unreadable block: ChainVerdict::Unparseable from the harness's zap chain parser.
- empty reply: reasoning only, no text. Logged only; it never regenerates and always
  takes the reasoning-forward path.
Not logged: zap runtime errors, shell spawn errors, web search failures, missing
subagent, read chain cap, retry gate refusal.
---
## The log
Path: config_dir()/failures.jsonl (settings.rs). One JSON record per line, never
rewritten. Fields: timestamp (epoch seconds), chat_id, turn_index, kind (format_error,
failed_output, empty_reply, unreadable_block), raw_reply, error_message, elapsed_ms,
regenerated. Written by failure_log.rs. Any write error goes to the app log only and
never reaches the chat.
---
## Auto-regenerate
A counted failure re-streams the reply instead of sending today's correction when the
reply took under 10 seconds (AUTO_REGEN_UNDER) and this turn has not been auto-regenerated
yet. The turn stays, its reply is cleared, no new turn is added, no correction goes out,
and the per-turn cap counters are not bumped; error_stats still counts the slip. A second
failure on the same turn, a reply taking 10 seconds or more, or a regen that can't start
falls back to today's correction and its cap.
The once-per-turn flag is Session.auto_regen_turn (the turn index). A fresh send clears it
by index, and the manual Regenerate button resets it, which re-arms the budget.
An unreadable block whose reply already delivered deliberate replies to a parent is
logged but not regenerated, so the parent does not get them twice. The regen path bumps
UNREADABLE_BLOCK itself, because handle_zap_result_inner is skipped.
Clock: Session.request_started_at is set in start_stream; Done takes it into
Session.last_reply_elapsed before dispatch; Failed and stop clear it. A Restart event
inside a stream does not reset it.
---
## Entry points
Controller::on_model_failure in controller/main_for_handling_a_model_failure.rs does the
log and the regen decision. auto_regenerate_last_reply in
controller/main_for_sending_a_message_to_the_model.rs does the re-stream. The four callers
are the FormatError arm, the Unparseable arm, the empty-reply arm (allow_regen false) and
handle_failed_output.
---
## Files
source: app_core/src/failure_log.rs, controller/main_for_handling_a_model_failure.rs,
controller/session.rs, controller/main_for_sending_a_message_to_the_model.rs,
controller/poll/main_for_handling_a_streamed_reply.rs,
controller/poll/main_for_dispatching_a_parsed_reply.rs,
controller/main_for_stopping_current_work.rs
related: turn_flow.md, controller_files.md, architecture.md
not relevant: reply.rs parser rules, error_stats.rs except the one UNREADABLE_BLOCK bump
