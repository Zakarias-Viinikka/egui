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
- Tabs: one per open chat, a + for a new one, an x to close. Every tab keeps its own
  in-flight state, so a background tab keeps streaming. zapgui's socket runs one chain
  at a time, so a second tab's chain waits.
- Real DeepSeek streaming (deepseek-flash, reasoning_content flowing into the thinking
  display).
- Parser with header and footer around a block; pending block fills the central pane
  with the header above the command, the footer below, buttons pinned at the bottom.
- Approve/deny, zap through zapgui, shell flow (live output, Esc/Ctrl+S interrupts).
- Caps: 3 format errors, 35 auto-reads, 3 zap errors, 2 empty replies. Stop saves the
  partial reply (turn marked interrupted), focuses the chatbox. Full history sent each
  request. Auto-sent labels: zap report, zap error report, zap denied, zap cancelled,
  pre-approval list, shell output, reasoning forwarded, format correction.
- Pre-approved shell commands: propose block, list block, per-chat list, Commands window.
- Websearch block: the prompt waits for approval, then Tavily searches the web and the
  answer comes back as a plain user message. No fake trigger for it;
  it needs a real Tavily key.
- rg routes as Frame::RgRun with the model's first absolute path as cwd. retry and last
  route as plain text Request frames and read stream-framed replies like a chain does.
  Both ask for approval first; they are sent straight through only when they follow a
  zap error report.
- cat, head, tail, wc, ls and t run inside the harness (zap_read_copied_from_zapcli),
  copied from zapcli. zap's wire has no read verbs, so zapgui never sees them.
- Copy reply button in the main pane and the history view. Shift+Enter, and Ctrl+Shift+Enter
  with it, inserts a linebreak in the chatbox; plain Enter sends. Ctrl+Space sends typed text
  (or "continue" when the chatbox is empty).
- Enter while the tab in front is busy holds the text as that chat's approval note and
  clears the chatbox; the note is appended to whatever the app sends to the model next,
  automatic or manual.
- Regenerate redoes the last reply in place.
Known gaps:
- Pasting into the chatbox doesn't move the cursor to the end (a big paste becomes a chip
  and does place the caret; a small one may not).
- A restored zap block is sent to zapgui as a fresh chain, so `retry` has nothing to
  retry from after a restart. Accepted.
- zap_integration.md documents `0x14` stream clear, and neither client path reads it.
  It doesn't occur for chains or retries today.
- Tabs are memory only: which chats were open is not saved, so startup reopens just the
  chat that was in front. Closing a tab that is working is refused.
## Log

### 2027-01-06: Gemini swapped for Tavily
- Done: the websearch block's client is now `tavily.rs`, one POST to
  https://api.tavily.com/search with the key as a bearer token, asking for Tavily's
  generated answer and five results. The answer goes back as Tavily wrote it.
  `gemini.rs` is deleted.
- Done: `usage.rs` and the daily request counter are deleted, along with the 15 second
  request spacing and the finishReason handling, all of which were Google's. The retry
  schedule of six tries stays.
- Done: the key is `<config>/ai_harness/tavily_api_key` with `TAVILY_API_KEY` as
  fallback. Settings window, controller fields, the html mock pages and the docs all
  say Tavily now. The old `gemini_api_key` file can be deleted by hand.
- Left: not compiled or run. The system prompt in the config folder still describes the
  block as calling Gemini; that file is the user's.

### 2027-01-05: The shell head is its icon alone
- Done: the pending block's head strip drops the word Shell and draws the shell.png
  icon alone, at 32 pt. Zap keeps its larger caption. pending.rs.
- Done: hover_link in reply_area.rs now works. The earlier version wrote the widget
  states' fg_stroke colours, which a button never reads since theme::apply sets
  visuals.override_text_color. copy and regenerate are painted by hand instead: a
  galley laid out once, coloured FAINT when disabled and FG while hovered or held
  down, and painted through galley_with_override_text_color. theme::link is
  untouched, so go back, reset convo to here and the history copy reply still have
  no hover change.
- Left: not compiled or seen running.
### 2027-01-05: The turn list clicks on its text, and a bar in the history strip
- Done: clicking a row in the right column used to work only away from its
  text. egui's labels are selectable by default, so a label senses click and
  drag and the hit test hands it the click before the row's own area. The
  row's labels now draw with selectable(false), through a row_label closure
  in turn_list.rs.
- Done: a faint | sits between go back and reset convo to here in the history
  view's top strip, and is skipped on the last turn where reset is hidden.
- Left: not compiled or seen running. The label default is global, so the
  sidebar rows and the tabs may swallow clicks over their text the same way.
### 2027-01-05: Copy and regenerate brighten on hover
- Done: copy and regenerate in the main pane's top row go from dim to the foreground
  colour under the pointer. hover_link in reply_area.rs sets the inactive, hovered and
  active fg colours on a scoped style and keeps egui's own disabled gray for regenerate
  while the app is busy. theme::link itself is unchanged.
- Left: not compiled or seen running.
### 2027-01-05: A bar between copy and regenerate
- Done: a faint | sits between the copy and regenerate links in the main pane's top
  row, so the two read as separate controls. reply_area.rs.
- Left: not compiled or seen running.
### 2027-01-05: Zap and Shell heads read larger
- Done: the pending block's head strip draws Zap and Shell bigger than the other
  heads, 1.35 times the body size, and the shell.png icon beside them at 20 pt
  instead of 14. Pre-approve and Web search keep the tiny caption size.
- Done: theme::caption_at takes the size; caption is the same call at tiny_size, so
  nothing else changed.
- Left: not compiled or seen running. The numbers are HEAD_SCALE and HEAD_ICON in
  pending.rs.
### 2027-01-05: The reply glues back near the end, and the red tab mark is a line
- Done: a scroll-down that lands within 24 pt of the end puts the reply back
  on stick-to-bottom, which egui otherwise re-arms only at the exact end of
  a reply that keeps growing. draw_reply in reply_area.rs reads the wheel
  before the scroll area, reads the area's own state after it, and stores an
  offset past the end for egui to clamp back onto it; GLUE_SLACK is the one
  number to tune.
- Done: a resting tab's red mark is a 2 px line down its left edge instead
  of a box around the whole tab, so a row of resting tabs no longer reads as
  a row of red frames. tabs.rs; ui.md updated.
- Left: not compiled or seen running. The wheel reading is
  smooth_scroll_delta, so a kinetic or touch scroll that arrives without a
  wheel event does not glue back.
### 2027-01-05: F2 renames, and the running dots start from nothing
- Done: F2 opens the sidebar's rename field on the chat in front, the same
  field a double-click opens, so a name is only ever edited in one place. It
  is ignored while a rename is already open, since the field it would start
  would throw away what is being typed. handle_chat_keys in shortcuts.rs owns
  it; ui.md has the row in its key table.
- Done: running_dots cycles none, one, two, three dots instead of one, two,
  three, so each pass starts from a bare word. Every caller gets the change;
  card_head_running is the only one today.
- Done: the thinking display puts those dots after its label while the
  reasoning is still arriving, so it keeps moving between snippets too. Once
  the reasoning is over the label is plain.
- Left: F2 not compiled. The dots are written, not seen running.
### 2027-01-04: The UI restyled to the terminal mock
- Done: every region of the home page, the four windows and the settings dialog now
  draw from ReusableComponents/theme.rs, which holds the palette and the shared drawing
  helpers, so no region builds a colour of its own. theme::apply runs each frame and puts
  every text style in the monospace family, squares every corner and drops the shadows;
  the font size setting then only changes sizes, so the composer and the reply keep their
  ratio to it.
- Done: history, code blocks, the windows and settings were the last four, in the order
  the brief set. The history view is the mock's: one top strip with go back, the reset
  offer and context, a hairline under it, the stage inset of the live pane, one section
  label, the user message as a left-bordered quote, and the reply under it.
- Done: the pending block lost the nested panels that left its command at the top and
  its buttons at the bottom of the window with a wall of empty card between them, and
  every card now measures its width after its own inset rather than before it, which is
  what painted blocks over the turn rail.
- Done: the palette sits a step above the mock's near-black and the text below its
  near-white, because the mock is a picture and this is read for hours. The selected chat
  takes a brighter fill and a bar down its left edge.
- Done: copy buttons say copied for a moment on themselves, since the clipboard gives no
  other sign; a running shell, a running zap and a web search carry dots that move, and
  the thinking square blinks amber and grey while reasoning arrives.
- Left over: theme::body_size falls back to FONT_SIZE_DEFAULT when the style has no body
  entry. The style always has one, so the fallback is the right value and stays.
- Note: compiled clean with cargo check -p every_page_ever after the last change.
### 2026-12-19: A reply carrying the tool-call token is thrown away
- Done: a finished reply whose text carries the opener of the model's tool-call
  syntax is dropped before the parser sees it. The reply is cleared from the turn and
  the app auto-sends the reasoning it produced, labelled "failed output forwarded", so
  the thought survives the garbage and the next reply is generated from it.
- Done: the check lives in the Done event of poll/main_for_handling_a_streamed_reply.rs,
  the token in reply.rs, and the send in handle_failed_output in
  main_for_sending_a_message_to_the_model.rs.
- Done: it shares the empty-reply counter and its cap of 2, so a model that keeps
  emitting the token stops instead of looping.
- Done: turn_flow.md has a Failed output section.
- Left: not compiled or run. The token is matched anywhere in the reply, not only at
  its start.
### 2026-12-13: Two big files split, and the search counter leaves the top row
- Done: every_page_ever/HomePage/view.rs (1,941 lines) is one module per region under
  HomePage/: state, tabs, sidebar, turn_list, shortcuts, reply_area, bottom_panel,
  chatbox, pending, history, windows, reply_text, shell_panels, held_note, shorten. Only
  view.rs is public, and it is still just draw plus the re-export, so the app crate is
  untouched.
- Done: app_core/controller/core.rs (642 lines) became controller_state.rs (the struct
  and constructor), session.rs, session_lookup.rs (every getter), types.rs,
  pending_block.rs and held_note.rs.
- Done: docs/ui_files.md is new: which UI file holds what. FIRST_FILE_TO_READ.md and
  ui.md point at it.
- Done: the Gemini search count is no longer drawn. The counter is still kept and
  incremented; only the top-row label went.
- Left: cargo check --workspace is clean. Nothing exercised in the running app yet.
### 2026-12-13: The latest turn leaves the history view, app messages fold
- Done: clicking the newest turn in the right column closes the history view instead of
  opening a read-only copy of what the main pane is already showing, which also covers a
  reply that is still streaming. Clicking any older turn opens it as before.
- Done: in the history view an app-written message (its auto-sent label is set) draws
  folded to one row, "App, auto-sent (label) — click to show", which toggles. The reply
  under it always draws in full. The open set is per tab and per turn, kept with the rest
  of the composer state, so switching tabs drops it.
- Done: an open history turn that is no longer an old turn falls back to the live view.
- Left: not compiled or run yet.
### 2026-12-13: Gemini becomes a websearch block
- Done: the provider is gone. `Provider`, `Chat.provider`, `actions_on_provider.rs`, the
  chooser line above the chatbox and the provider branch in the send path are all
  removed; every request goes to DeepSeek. Chat files that still carry a provider key
  load fine, since nothing reads it.
- Done: `handover.rs`, `Chat.handover_at` and the handover paths in `build_api_messages`
  are removed with it. History is sent in full again.
- Done: a fifth block, `<websearch>`, alone on its own line at both ends. The body is a
  research prompt in the model's own words; an empty body is a format error.
- Done: it always waits for approval and has no cap. Approving starts `gemini::search`,
  which puts the prompt and Google's search tool in one generateContent call, and the
  answer comes back on its own channel as a plain user message labelled "web search",
  with the grounding URLs appended. A chat counts as busy while a search is out; Stop,
  a manual send and Regenerate all drop it through the epoch.
- Done: `gemini.rs` is no longer a streaming chat client. The retry schedule, the 15
  second spacing, the daily counter and the finishReason check stay, and the request
  body now carries `tools: [google_search]`. The note telling Gemini to search, answer
  and list its URLs is hardcoded there.
- Left: not compiled or run yet. The search tool's field name and the grounding chunk
  shape are written from the API docs, not from a live response.
### 2026-12-01: The reply no longer bounces when the pinned copy button shows
- Done: the pinned copy button over a code block taller than the reply area is drawn
  in a child ui on the button's own rect. It used to be drawn with ui.put, which moves
  the reply's layout cursor to the button, so everything after the code block was laid
  out on top of it and the content height changed every frame. With stick_to_bottom on
  the reply area, the new height pulled the offset to a new bottom each frame, which is
  the violent flicker seen while scrolling to the end of a page ending in a code block.
- Left: not compiled or run yet.
### 2026-12-01: Gemini requests spaced out, a refusal reported
- Done: every Gemini request waits until 15 seconds have passed since the last one went
  out, retries included. The wait sits inside the one-permit gate, so it paces the whole
  provider rather than one tab. Stop during the wait sends nothing, and the daily counter
  is only touched once a request actually goes out.
- Done: a reply whose finishReason is not STOP is reported as a failure carrying the
  reason and Google's finishMessage, instead of arriving as an empty reply. It is not
  retried. This is what a PROHIBITED_CONTENT refusal looks like in the log: a chunk with
  no text and a finishMessage, which used to end the turn silently.
- Note: two requests for the chat titled gemini were refused with PROHIBITED_CONTENT and
  regenerating worked. Which words tripped it is not knowable from the response, and the
  context at the time carried a long terminal dump in turn 0.
- Left: not compiled or run yet.
### 2026-12-01: Context handover for long Gemini chats
- Done: `app_core/handover.rs` holds the note a handed-over chat gets and the rule for
  when it fires. A Gemini chat that passes 50 turns since its last handover sets
  `handover_at` to the turn being answered, so its next request carries the note plus that
  one turn instead of the whole history.
- Done: `handover_at` is a saved index on Chat, 0 for a chat that never handed over, so
  older chat files load unchanged. The window starts there and the note is prepended to
  its first user message, ahead of any chips. DeepSeek chats never hand over.
- Done: the saved turns are untouched, so the right column, the history view and the
  context: N turns label still count every turn.
- Done: turn 0 rides along with every handed-over request, on its own ahead of the note and
  the window. It is the message that named the project root and the file layout, and the
  first version dropped it, which left the model asking for paths it had already been told.
- Done: each handover writes one line to ai_harness.log naming the chat, its turn count
  and the new handover_at, so a handover can be confirmed without opening the chat file.
- Note: the note is hardcoded in handover.rs rather than loaded from the settings folder,
  which is where every other prompt lives, because it is the app's own bookkeeping.
- Left: not compiled or run yet. The note's wording is untested against the real model.
### 2026-12-01: Gemini daily request counter, 429 bodies logged
- Done: `app_core/usage.rs` counts Gemini requests sent today and draws them in the main
  pane's top row as "M/500 requests today" after the provider label. Every attempt counts,
  retries included, and one number is shared by every chat. Saved to
  <config>/ai_harness/gemini_usage as one line of local date and count, reloaded at
  startup and re-checked once per frame so a day rollover while the app is open resets it.
  Display only: nothing is blocked at the cap.
- Done: a failed Gemini HTTP response now logs its whole body, cut at 2000 characters,
  before it is classified. The quotaId and quotaMetric in a 429 are the only way to tell
  a per-minute budget from a per-day one with an API key.
- Note: the counter resets on the computer's local day, Google's per-day quota resets at
  midnight Pacific. The two disagree for the hours between.
- Left: not compiled or run yet.
### 2026-12-01: Ctrl+1 to Ctrl+5 select a tab
- Done: Ctrl+1 to Ctrl+5 bring the tab in that position forward, in tab order. A slot
  with no tab behind it does nothing.
- Left: not compiled or run yet.
### 2026-12-01: Red waiting tabs, popup on a plain reply
- Done: a tab with nothing running is waiting on the user and draws inside a 1 px red
  border, the active tab and an empty new chat included. A working tab has no border.
- Done: a plain-text reply that ends a turn pops up "the model is waiting for your reply"
  when the window is unfocused or the chat isn't the tab in front, through the same
  notify_if_not_visible as a pending block.
- Left: not compiled or run yet.
### 2026-12-01: Gemini retry schedule, and retrying after text
- Done: Gemini waits are now a fixed schedule, 2s, 10s, 30s, 1 min, 5 min, six tries
  with the first one immediate. Exponential backoff with jitter is gone. A delay the
  server names still wins over the schedule, capped at 5 min so a bad header can't park
  the request.
- Done: a failure after text has reached the UI is retried now. The task sends a new
  StreamEvent::Restart, the controller clears the reply and the thinking display, and the
  attempt that follows streams into an empty pane. The partial reply of the dead attempt
  is not kept anywhere.
- Done: a stream that ends before the model says it is done is retryable for the same
  reason; that was the other case that used to give up mid-reply.
- Left: not compiled or run yet. Stop still aborts a task that is waiting to retry.
### 2026-12-01: No tab at startup; Gemini thoughts
- Done: startup reopens exactly one tab, the chat that was in front last time (newest
  saved chat when that id is gone), and never the other tabs that were open. The empty
  pane still draws "No chat open." when there are no saved chats.
- Found and fixed: a streamed Gemini reply that counted to 1,000 carried no thought
  parts at all. Every chunk was logged and none had `thought: true`; the last one had
  only `thoughtSignature`, which is metadata rather than summary text, and usageMetadata
  never mentioned thought tokens. The cause was the model's default thinking level,
  MINIMAL, which spends nothing. Setting thinkingLevel HIGH made thought parts arrive
  and the existing thinking display light up, so the part parser was right all along.
- Note: the Gemini client logs its request body once per task and any chunk mentioning
  thought or usageMetadata. That is how the above was seen and what to read first if a
  request is rejected field by field.
### 2026-12-01: Gemini provider, first pass
- Done: Chat has a `provider` field (DeepSeek or Gemini), defaulting to DeepSeek so
  older chat files load unchanged.
- Done: `gemini.rs` mirrors `deepseek::stream_chat`'s signature and events. The request
  body puts the system prompt in `systemInstruction`, renames the assistant role to
  model, and asks for thoughts; parts marked `thought` go to the thinking display.
  Key travels in the `x-goog-api-key` header.
- Done: second key in settings, at `<config>/ai_harness/gemini_api_key` with
  `GEMINI_API_KEY` as fallback, plus a field for it in the settings window.
- Done: a chat with no turns shows a line above the chatbox naming the backend it will
  use, with a button that switches it. After the first message the line is gone and the
  provider is fixed. The top row's turn counter shows · Gemini.
- Done: confirmed against the real API. System instruction, multi-turn history, plain
  text streaming, the completion reason and the in-band error envelope all arrive as the
  client expects.
- Done: one Gemini request in flight across all tabs, through a single-permit semaphore
  held for the whole task including retries. The rest queue in arrival order. Retries
  use exponential backoff with jitter, honour Retry-After and RetryInfo.retryDelay, retry
  on 408, 429, 500, 502, 503, 504 and on connection failures before any text, never
  retry 400, 401 or 403, never restart once text has reached the UI, and stop at five
  tries. A 429 whose details name a per-day quota is reported as used up rather than
  retried. Stop aborts the task, which releases the permit and cancels a wait or a
  backoff. The egui thread never waits: the task holds the permit, not the frame.
- Left: quotas are not shown. Reading remaining quota from Google needs OAuth, a Cloud
  project and an IAM role rather than an API key, so a free key has no way to ask. The
  numbers are per project and not published, so they are not hardcoded either. A 429
  naming a per-day quota is reported as used up in the chat and nothing more.
### 2026-11-30: Tabs, one per open chat
- Done: the central pane's top is a row of tabs with the tab in front selected, an x per
  tab and a + for a new chat. Clicking one brings it forward; a tab that is working draws
  italic and its x is disabled. Closing leaves the chat saved.
- Done: the Controller stopped having one current chat. `Session` in controller/core.rs
  holds the chat plus everything about the work in flight on it (reply, streaming flag
  and handle, stream epoch, status, thinking, held zap report, zap and shell state, the
  four counters), and the Controller holds a list of them plus `active`. The UI reads the
  tab in front through methods that take the active id.
- Done: stream events carry the chat id and a per-session epoch, so a chunk lands in the
  right tab and a straggler from a cancelled request is dropped. The old `if !streaming
  { continue }` guard in poll is gone; a closed tab is dropped by the id lookup instead.
- Done: zapgui's socket runs one chain at a time, so a chain from a tab that doesn't hold
  it waits in `zap_queue` and starts when the first reports. Reads never wait.
- Done: the waiting popup now also fires when a block arrives in a background tab, not
  only when the window is unfocused.
- Done: the UI keeps the composer state (text, chips, open history view, deny reason,
  previews) per tab, keyed by chat id, so switching never carries text between chats.
- Done: new_chat and select_chat no longer refuse while busy, since that would defeat
  the tabs. Delete and close still refuse for a chat that is working.
- Done: architecture.md, ui.md and turn_flow.md updated.
- Left: tested only by `cargo check --workspace` (clean); not yet exercised in the
  running app.
