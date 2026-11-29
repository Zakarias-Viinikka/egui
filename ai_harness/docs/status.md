# Status
AI-maintained. Newest log entry on top, kept short. When the log passes about 12 entries,
move the oldest to status_archive.md.
## Current state
Everything here is assumed compiled and working: the user reports problems, not successes.
The read verbs copied from zapcli have tests under
app_core/src/zap_read_copied_from_zapcli/tests/, one file per verb plus the block runner.
The last full cargo test --workspace run was before those landed and its count has not
been refreshed since. The controller, caps and UI have no tests.
Works:
- Three-column UI, chats on disk, sidebar (new, select, rename, delete), settings window.
- Real DeepSeek streaming (deepseek-flash, reasoning_content flowing into the thinking
  display).
- Parser with header and footer around a block; pending block fills the central pane
  with the header above the command, the footer below, buttons pinned at the bottom.
- Approve/deny, zap through zapgui, shell flow (live output, Esc/Ctrl+S interrupts).
- Caps: 3 format errors, 20 auto-reads, 3 zap errors, 2 empty replies. Stop saves the
  partial reply (turn marked interrupted), focuses the chatbox. Full history sent each
  request. Auto-sent labels: zap report, zap error report, zap denied, zap cancelled,
  pre-approval list, shell output, reasoning forwarded, format correction.
- Pre-approved shell commands: propose block, list block, per-chat list, Commands window.
- rg routes as Frame::RgRun with the model's first absolute path as cwd. retry and last
  route as plain text Request frames so zapgui's text handler picks them up. Both auto-run.
- cat, head, tail, wc, ls and t run inside the harness (zap_read_copied_from_zapcli),
  copied from zapcli. zap's wire has no read verbs, so zapgui never sees them.
- Copy reply button in the main pane and the history view. Ctrl+Shift inserts a linebreak
  in the chatbox; plain Enter sends. Ctrl+Space sends typed text (or "continue" when the
  chatbox is empty).
Known gaps:
- Pasting into the chatbox doesn't move the cursor to the end.
- A retry block after a zap error asks for approval when it should auto-run.
- After zapgui's review window returns (approve or deny), the harness drops the result
  instead of forwarding it. Needs zap-side work to hold the socket open through the
  review.
## Log
### 2026-11-29: A log file, and why retry was silent
- Done: app_core had no logging at all, so a problem that only shows up in the running app
  left no trace. app_core/src/log.rs appends `[spot] message` lines with a millisecond
  timestamp to `<config>/ai_harness/ai_harness.log`, falling back to stderr if the config
  folder can't be found or written. Instrumented: start_zap (epoch, route, verb), the zap
  client returning (kind and length, or the error), poll draining a zap result,
  handle_zap_socket_result (arrival, stale-epoch drop, held report, sending), and
  send_internal dropping because a reply was still streaming.
- Done: the todo said a zap result never came back after zapgui's review window. For a
  chain it does — the log shows `route=chain kind=Applied`, then the drain, then a report.
  The broken path is retry. `handle_retry` queued the chain with `stash_pending_chain` and
  returned "queued" at once; only `handle_chain` set `chain.notify`, so the queued retry
  had no sender, `Chain::finish` did nothing, and the socket was already closed. Fixed on
  zap's side: retry now holds its socket open through the review and reports the outcome,
  sharing one queue-wait-report tail with chains. The harness needed no change.
- Left: the log has no size cap and nothing rotates it, so a long session appends forever.
### 2026-11-29: Reads run in the harness
- Done: found why zap reads echoed back. zap's wire has no read verbs, and zapgui's text
  side only handles last, retry, copy-error, surfacereview and overwrite, so the harness's
  send_request got the command back as "zapgui: got ...". cat, head, tail, wc, ls and t
  are now copied into app_core/src/zap_read_copied_from_zapcli/ from zapcli's
  core_commands and path_parsing, keeping messages, limits and hidden.txt checks and
  dropping Line styling and the clipboard. app_core depends on zap_wire for HiddenSet.
  The controller routes Request (retry, last), Read (the six verbs) and Chain, decided
  from every line of the block so a mixed block never half-runs. zap_integration.md,
  turn_flow.md, reply_format.md updated. Tested against the running app.
- Left: their tests are ported from the zapcli originals but nothing has run them yet.
### 2026-11-29: Header, footer, pending fills the pane
- Done: text before and after a block is legal. Header sits above the opening marker,
  footer below the closing marker, both captured on ParsedReply. Pending block moved
  out of the bottom panel into the central pane and fills it: header scrolls above
  the command, footer below, Approve/Deny row pinned at the bottom. Ctrl+Shift inserts
  a linebreak. Copy reply button in the main pane and the history view. reply_format.md
  updated.
- Left: none.
### 2026-11-29: Real API, rg routing, retry routing
- Done: USE_FAKE_RESPONSES is false. deepseek-flash plus reasoning_content confirmed
  against the docs. rg blocks go out as Frame::RgRun with the model's first absolute
  path as cwd. retry and last go out as plain text Request frames so zapgui's text
  handler picks them up. zap_client gained ChainKind and handles 0x17 plus 0x20-0x29.
  architecture.md updated.
- Left: cat/ls/head/tail/wc/t are still rejected by zapgui's chain parser. (Later fixed:
  the read verbs never go over the socket any more, see "Reads run in the harness".)
### 2026-11-29: Pre-approved blocks, empty-reply cap
- Done: propose and list blocks. Per-chat pre-approved list. Byte-exact shell
  auto-run. reasononly path auto-forwards the reasoning trace when a reply had
  reasoning but no text, capped at 2 in a row. testing.md updated.
- Left: none.
### 2026-11-28: Zap-error auto-run and controller split
- Done: after a zap error report goes back, the model's next zap block auto-runs
  without harness approval, so the user only clicks the first block. The 3-in-a-row
  zap error cap still applies. The controller was split across 13 files under
  controller/ following the naming conventions: core.rs, main_for_*.rs,
  actions_on_*.rs, poll/. architecture.md updated to point at the folder. The fake
  baderr and errfix triggers now auto-run to the cap / to the correction;
  testing.md updated.
- Left: none.