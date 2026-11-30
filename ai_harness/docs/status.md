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
  route as plain text Request frames and read stream-framed replies like a chain does.
  Both ask for approval first; they are sent straight through only when they follow a
  zap error report.
- cat, head, tail, wc, ls and t run inside the harness (zap_read_copied_from_zapcli),
  copied from zapcli. zap's wire has no read verbs, so zapgui never sees them.
- Copy reply button in the main pane and the history view. Shift+Enter, and Ctrl+Shift+Enter
  with it, inserts a linebreak in the chatbox; plain Enter sends. Ctrl+Space sends typed text
  (or "continue" when the chatbox is empty).
- Enter while the app is busy holds the text as the chat's approval note and clears the
  chatbox; the note is appended to whatever the app sends to the model next, automatic or
  manual.
Known gaps:
- Pasting into the chatbox doesn't move the cursor to the end (a big paste becomes a chip
  and does place the caret; a small one may not).
- A restored zap block is sent to zapgui as a fresh chain, so `retry` has nothing to
  retry from after a restart. Accepted.
- zap_integration.md documents `0x14` stream clear, and neither client path reads it.
  It doesn't occur for chains or retries today.
## Log
### 2026-11-30: Regenerate redoes the last reply
- Done: a Regenerate button in the main pane's top row asks the model for the last reply
  again. The last turn stays and keeps its user message; its reply is cleared and streams
  in again, so the history sent is the same up to that point and the turn count does not
  grow. The request building moved into `start_stream`, shared with `send_internal`.
- Done: disabled while the app is busy and when there are no turns. A held note is left
  alone, since nothing is sent that it could ride along with.
- Done: ui.md, turn_flow.md (a Regenerate section) and decisions.md updated. Tested in the
  running app: the button redoes the last reply in place.
- Left: none.
### 2026-11-30: Typing while busy rides along
- Done: Enter while the app was busy was ignored, so text typed during a stream had no way
  out except Ctrl+S. Enter in the chatbox now reports one of three answers: nothing, send,
  or hold. While busy it holds: the text goes into the chat's approval note and the chatbox
  empties, with the stream left running and no request started.
- Done: the appending lives in one place, `send_internal`, after the no-API-key and no-chat
  checks, so a send that doesn't happen keeps the text. Every send goes through it: zap
  report, zap error report, held zap report, shell auto-send, Send to model, format
  correction, reasoning-forward, read result, and manual sends. The zap result handler no
  longer appends its own, and the approve paths no longer append around send, so the note
  can't be added twice.
- Done: `set_approval_note` became `hold_approval_note`, which adds to whatever is already
  held, so Enter twice before a result keeps both. Approving a block still takes the typed
  text as the note.
- Done: a dismissed shell output and a Stop no longer wipe the note; neither is a send. A
  manual send while a note is held carries it.
- Done: decisions.md's "Enter is ignored while busy" entry now describes the new behaviour;
  turn_flow.md gained a Held note section and a note on Stop, and ui.md the chatbox line, a
  Held note section and the Enter row in the keyboard table.
- Done: tested in the running app: typing during a stream, Enter holding it, and the text
  riding along with the next send.
- Left: none.
### 2026-11-30: The last four list items
- Done: Ctrl+Shift+Space approves the pending block and, for a shell, turns on
  shell_auto_send so the output goes to the model when the process exits. New
  approve_pending_with_auto_send wraps approve_pending and only flips the flag when a
  shell actually started. Checked before plain Ctrl+Space, since consume_key matches
  through an extra Shift. The Ctrl+Space chain was moved into an else branch of the same
  if, so the two can't both fire on one press.
- Done: each fenced code block in a reply has a small button labelled copy that puts its
  body on the clipboard.
- Done: prose is drawn through draw_inline_prose, which reads each backtick pair as an
  inline monospace span on a tinted background and drops the ticks. An unmatched tick
  stays literal. A reply with no ticks takes the old single-label path.
- Done: rg's body writes each file's path once, ending in a colon, then that file's
  matches as line:text and context lines as line-text. Counts mode and files mode keep
  their old shapes. body_counts learned the new shape so the no-stats summary still
  counts matches. Done in zapgui, not here: rg_run.rs, its tests, and the two zap docs
  that described the old output.
- Done: tested in the running app: an auto-run read, a shell approved with
  Ctrl+Shift+Space whose output sent itself, a code block's copy button, and inline
  backticks drawing as a tinted span. Todo list empty.
- Left: none.
### 2026-11-30: The waiting popup fires
- Done: app_core/src/popup.rs spawns ~/.local/bin/ai_harness_popup with one line of text,
  detached, logging a spawn failure instead of returning it. Text says which kind of block
  is waiting.
- Done: Controller keeps app_focused, set from egui's focused flag every frame, so
  app_core can know without importing egui. put_pending calls notify_if_unfocused after
  the save, so a pending block arriving while the window is unfocused pops; a focused
  window doesn't. A held zap denial or cancellation pops too, since that one waits on
  the user typing a reason.
- Done: a block restored from disk pops nothing. Only put_pending and the held report
  fire, and restore writes neither.
- Done: architecture.md, turn_flow.md and ui.md updated; todo item ticked.
- Left: only zap, shell and pre-approval arrivals and the held zap report pop. The
  reasoning-forwarded and format-correction sends and the read cap don't, since none of
  them put a block in front of the user.
### 2026-11-30: A popup binary the app can spawn
- Done: copied video_library/app/src/bin/fading_popup.rs into app/src/bin with
  its font at app/src/fonts/Ubuntu-Light.ttf, added x11rb and fontdue to the
  app crate, and set default-run = "app" so `cargo run` still starts the app.
  It's the wrapping version: size comes from the text, linger 4s. Copied, not
  a path dependency, so ai_harness builds on its own.
- Done: local_cargo.sh's b branch builds the bin when it is out of date
  (binary missing, or older than its source, font or manifests) and installs
  it to ~/.local/bin/ai_harness_popup, before handing off to
  build_and_install.sh so a popup build failure leaves the running app alone.
  Tested: `c b` installed and restarted; the binary draws.
- Done: an egui-modal copy of reusable_components/popup was made first and
  then deleted — a Modal can't appear over a window that has focus, which is
  what an unfocused-waiting popup needs. popup.md at the egui/ root lists
  every popup variant there and which one is current.
- Left: nothing spawns the popup yet. The todo item stays open until a pending
  block triggers it.
### 2026-11-30: A retry block reaches zapgui
- Done: a zap block whose first word was `retry` was rejected as unreadable before
  zapgui saw it, with "unknown command" and the harness's "could not parse this block"
  note. The dispatch step asked the chain parser for a verdict on every zap block, and
  that parser has no retry word (nor `last`), so a retry could never be sent. The route
  decision now runs first: a text-request block goes into the pending slot, and on
  approve it leaves as a plain Request frame that zapgui's text handler answers. Right
  after a zap error report it still goes straight out, through the same after-error
  check.
- Done: the route enum and the function that picks it are visible outside their
  module, so the dispatch step uses the rule instead of a copy of it.
- Left: none.
### 2026-11-30: Deny and cancel wait for a reason
- Done: a zap result that came back denied or cancelled went to the model at once, so a
  block the user stopped in zapgui's review window was answered without them getting to
  say why. Denied, cancelled and timed out results are now held with their label, and the
  bottom panel shows them with a one-line Reason (optional) field. Enter, Ctrl+Space or
  Send sends the report with the reason after it; Dismiss or Esc sends it bare.
- Done: the held report lives in Controller next to zap_result, cleared on send, New
  chat, chat select and deleting the current chat, so it can't outlive its chat. It is
  memory only, like shell output.
- Done: a cancelled or denied result is not a zap error and never was, so the zap error
  cap is untouched. Noted in turn_flow.md where the deny path is described.
- Done: Ctrl+W sends rephrase, defined in the system prompt. It is ignored while busy or
  while a block is waiting, since neither has a reply to redo.
- Left: none.
### 2026-11-30: Ctrl+W asks for the reply again, plainer
- Done: Ctrl+W sends the single word rephrase as a message, which the system prompt
  defines as an instruction to restate the last reply with nothing extra and nothing
  hard to parse. The shortcut sends nothing while busy or while a block is waiting,
  since neither has a reply to redo.
- Left: none.
### 2026-11-30: The model's reply draws larger
- Done: the reply drew at the same size as the rest of the UI. Prose now draws a
  fifteenth larger and code blocks scale with it, both read from the current style so
  they follow the font size setting. The scale is one constant. The history view uses
  the same drawing, so it gets the larger text too.
- Done: the reply-size note landed in the middle of the bottom panel heading in ui.md,
  because that heading shared a line with the paragraph after it. Restored.
- Done: a long line in a fenced code block ran off the right edge and the block
  scrolled sideways, so it could only be read by dragging. Code now wraps like prose.
  The box and monospace font stay. The horizontal scroll area's index had no other
  use, so the loop no longer enumerates.
- Left: none.
### 2026-11-30: The app reopens the chat you were in
- Done: startup always opened the newest saved chat. The id of the open chat is now
  written to last_chat in the config folder, next to the other settings, whenever a
  chat is selected or saved to disk, and cleared on New chat and when the current chat
  is deleted. Startup reopens that id when the chat list still has it and falls back to
  the newest chat otherwise, so a first run, or an id whose file was deleted outside
  the app, still opens something.
- Done: a failure to write or clear the file goes to storage_error, the same as the
  other settings failures.
- Left: none.
### 2026-11-30: A bigger chatbox
- Done: the chatbox was drawn at the same size as everything else and capped at
  150 pt. Its text now draws a tenth larger than the UI font size, read from the
  current style so it follows the font size setting. The box starts eight rows tall
  and the cap is 450 pt. The bottom panel it sits in was capped at 300 pt and now
  allows 600.
- Left: none.
### 2026-11-30: Pastes lose their trailing blank lines
- Done: a paste kept whatever trailing blank lines it arrived with, so the composer
  filled with empty lines and the caret sat at the bottom of them. The paste is cut at
  its last visible character before the chip length check, and one line break is put
  back when it goes into the text, so the caret sits on a fresh line. A chip is cut the
  same way, since the same blank lines were riding along to the model. A paste with
  nothing visible in it is ignored.
- Left: none.
### 2026-11-30: Shift+Enter breaks the line, delete is instant
- Done: Shift+Enter sent the message. The chatbox consumed Enter with
  Modifiers::NONE, and egui's consume_key matches through matches_logically,
  which ignores an extra Shift. The check now looks at the event's own
  modifiers and takes bare Enter only, so Shift+Enter reaches the TextEdit and
  its return_key inserts the line break.
- Done: Ctrl+Shift+Enter did nothing. The send check looks at Ctrl so it
  refused it, and the TextEdit's return_key check looks at Ctrl too, so neither
  claimed the key. Events carrying Shift+Enter with Ctrl or Cmd now have those
  two flags cleared before the TextEdit draws, which leaves a Shift+Enter the
  box already knows how to break.
- Done: deleting a chat asked Delete? Yes/No in the sidebar row. The
  confirmation is gone: Rename and Delete in the row menu act at once.
  pending_delete is removed from HomePageState along with the row that drew it.
  Delete-current is still blocked while busy, through the same disabled menu
  entry as before.
- Left: none.
### 2026-11-29: A pending block survives a restart
- Done: `pending` lived only in Controller, so closing the app while a block waited for
  Approve/Deny threw the decision away, and with a zap block it also abandoned the chain
  zapgui was holding. The pending reply now lives on the Chat with its header, footer and
  the held chatbox text in `approval_note`, all `#[serde(default)]`, so old chat files
  still load. `Reply` derives Serialize/Deserialize and every variant round-trips.
  No load-on-start code was needed: chats already load, and the block goes back in front
  of the user as if the model had just sent it. Restoring runs nothing.
- Done: the controller stopped keeping copies of those four fields. Two helpers replace
  the direct writes — `put_pending` stores a block with its notes and saves,
  `clear_pending` clears and saves — and every call site now goes through them or through
  `set_approval_note` / `clear_approval_note`, so the on-disk state can't drift from what
  is on screen.
- Done: approving a restored zap block sends the chain to zapgui fresh. You approved this
  trade: `retry` after a restart has no zapgui-side chain to retry from.
- Done: an unparseable chain no longer goes to the user as an approval request.
  `chain_auto_runs` returned a bool, and a block the harness's parser couldn't read
  collapsed into "not auto-runnable", which means "ask". That parser is deliberately
  narrower than zapgui's, so the two can disagree, and the user was being asked to approve
  something only the model can fix. It is now `chain_verdict`, three-way: AutoRun, Ask, or
  Unparseable with the parser's message. Unparseable goes back to the model as a zap error
  report, so it hits the same label and the same 3-in-a-row cap, and never reaches the
  screen as a pending block.
- Left: none.
### 2026-11-29: The harness log rotates too
- Done: the harness log grew for the life of the install. `log::rotate_at_startup` moves
  it to `ai_harness.log.1` when it passes 512 KB, replacing any older one, and is called
  once from the app's startup before anything can append. Same shape and cap as zapgui's.
- Left: none.
### 2026-11-29: Retry reaches the screen, zapgui gets a log
- Done: the retry fix from the entry below was right on zap's side but still hung the
  app. `send_request` — the plain-Request path retry and last go out on — only stopped
  reading on a plain Reply frame or a `0x20`-`0x29` classified one. zapgui answers a retry
  report with stream frames (`0x13` data, `0x17` done-classified), which `run_chain` already
  handled and `send_request` did not, so it looped until EOF. EOF never came: zapgui's
  cancel watcher holds a clone of the socket. `send_request` now reads the same frame set
  as `run_chain`.
- Done: zapgui kept no log at all, so a request that stalled left nothing behind. Added
  app_core/src/log.rs there (same shape as the harness's), rotating once at startup past
  512 KB into zapgui.log.1, written to the zap config folder. Instrumented the listener
  (accept, frame kind, retry entry and return), the retry handler (args, build, step
  count), the stash-and-report tail (stashing, waiting, outcome) and the UI's pending-changed
  branch. `log.rs` is called from app/src/egui_main.rs and drawing_requirements.rs.
- Done: the todo item saying a retry after a zap error asks for approval is a false
  report. Tested twice: the retry auto-runs, no popup. The error-report turn exists before
  the model can answer it, so the after-error check reads true. Item removed.
- Done: `c b` in the harness folder now installs and restarts, the same as `c b r`; the
  release flag is no longer required. `c b` used to run a plain dev cargo build.
- Done: a shell block chained with `&&` draws one step per line in the approval box. The
  split is display only and skips `&&` inside quotes; the block that runs is unchanged.
- Done: a shell run no longer appends `exit 0` to its output. A non-zero code is still
  appended, since the model needs to know a block failed.
- Left: the harness log still has no size cap.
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