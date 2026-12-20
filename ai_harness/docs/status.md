# Status
AI-maintained. Newest log entry on top, kept short. When the log passes about 12 entries,
move the oldest to status_archive.md.
### 2026-12-19: The continue check carries an AUTOMATIC RESPONSE tag
- Done: the continue check sent to a parent waiting on a subagent now ends with a
  blank line and the tag AUTOMATIC RESPONSE SO YOU CAN CONTINUE WORK AFTER SUBAGENT
  TALKS TO YOU, so the model can tell the message is the app's. The text lives in
  CONTINUE_CHECK in main_for_dispatching_a_parsed_reply.rs. turn_flow.md updated.
- Left: not compiled or run.
### 2026-12-19: Thinking display: amber letters, clock above, one click area
- Done: the thinking box lost the blinking square and the running dots. The label is
  laid out by hand (thinking_label_job in reply_area.rs) at the same size and faint grey
  as the clock, and while reasoning arrives one letter at a time is lit amber, walking
  along the word. The clock sits inside the box, to the right of the label, reading
  for 12s so the word thinking is not on screen twice.
- Done: the box has one click area. The inner Button is gone, so nothing races with
  the box's interact, and the label brightens under the pointer instead.
- Done: a subagent's tab draws its name in the colours its sidebar row uses: red
  while a block waits, amber while working, blue-grey otherwise. TabEntry carries
  is_subagent and pending.
- Done: theme::blink_on is removed, since nothing blinks any more.
- Left: not compiled.
### 2026-12-19: Subagent messages start with a SUBAGENT N header
- Done: deliver_deliberate_replies puts "SUBAGENT N:" above the text it sends
  the parent, so the parent can tell a subagent's message from its user's.
  turn_flow.md updated.
- Left: not compiled or run.
### 2026-12-19: A parent waiting on a subagent gets a continue check
- Done: when a chat that is still awaiting a subagent replies with plain text, the
  dispatcher auto-sends "do you want to continue work? if yes continue otherwise just
  answer no" labelled "continue check" instead of treating the text as final. The
  answer starting with no drops the question turn (the earlier text stays shown),
  drops the parent from subagent_awaiting, and fires the usual waiting popup; any
  other answer drops the question turn and keeps it awaiting the subagent with no
  red mark and no popup (tabs() checks is_awaiting_subagent). stop_chat drops
  subagent_awaiting entries for a stopped chat. drop_continue_check in
  main_for_dispatching_a_parsed_reply.rs. turn_flow.md, ui.md updated.
- Left: not compiled or run.
### 2026-12-19: Subagent text reaches the parent, pipes break lines, thinking time shows
- Done: a subagent's finished reply now always reaches its parent as the "subagent N"
  message: deliberate reply sections when it wrote any, else its whole plain text with
  the markers stripped; a command-block reply sends nothing. start_subagent now marks
  the parent awaiting like talk does. If the user typed into the subagent's own tab
  (send, send_with_chips, send_held_note), the next message it sends up starts
  "user said: <text>" and a --- line, once. The "orchestrator waiting" child nudge and
  the "subagent N idle" parent nudge are gone (after_subagent_turn_end removed, the
  nudged flag dropped from subagent_awaiting); subagent_awaiting still drives the
  waiting card and tab marks. SUBAGENT_PROMPT updated: plain text is forwarded.
  turn_flow.md, reply_format.md updated.
- Done: the pending shell body breaks lines at | and || as well as &&, outside quotes.
- Done: under the thinking display, a faint line shows how long it has been thinking,
  counting up live and settling when reasoning ends (Session.thinking_started and
  thinking_time, set in the Reasoning/Content/Done/Failed/Stop paths via
  mark_thinking_done; Controller::thinking_elapsed reads it). ui.md updated.
- Left: not compiled or run.
### 2026-12-19: Enter on an empty chatbox sends the held note
- Done: Enter or the send button on an empty chatbox while the tab in front is idle
  sends the held note and its chips as the message itself, through
  Controller::send_held_note. It refuses and keeps the note held while the chat is busy
  or a pending block, finished shell output or held zap report is waiting.
  append_approval_note no longer puts two line breaks in front of the note when the
  text is empty. Docs: ui.md, turn_flow.md.
- Done: the history view's top strip now reads go back | regenerate | reset convo to
  here, so regenerate is the second option as it is in the main pane's top row.
- Left: not compiled or run.
### 2026-12-19: Record error link in the main pane
- Done: a record error link sits left of context: N turns, separated by a bar. It
  bumps the new recorded by hand counter in error_stats.json, shown in the error
  stats window with the rest. ui.md updated.
- Left: not built here; the user checks it.
### 2026-12-19: Ctrl+Alt+Space closes the tab in front
- Done: shortcuts.rs closes the active tab through the same close_tab the tab's x
  uses, so a tab still working stays open. ui.md has the row.
- Left: not built here; the user checks it.
### 2026-12-19: Chatbox send button says enter, auto turn dashed edge much fainter
- Done: the chatbox button reads enter with the return arrow instead of send. The
  dashed edge down the left of an auto turn is theme::FAINT at 0.1, down from full
  opacity. ui.md updated for both.
- Left: not built here; the user checks it visually.
### 2026-12-19: Model-output failures are logged, and fast ones re-stream the reply
- Done: format errors, failed outputs and unparseable zap blocks append one line
  each to failures.jsonl in the config folder; under 10 s and first time on the
  turn, the reply is re-streamed instead of corrected. Empty reply is logged and
  still reasoning-forwarded. Details in failures.md.
- Done: Ctrl+R sends [context]; the prompt has a [context] section and ui.md has
  the row.
- Left: cargo test -p app_core passes (78 tests). No fake-model run of the regen
  paths yet.
### 2026-12-16: The chatbox fades left to right inside its rounded corners
- Done: the chatbox carries a subtle horizontal fade, theme::BG on the left to an
  opaque shade with each channel scaled by CHATBOX_FADE_END (0.8) on the right.
  It is a rounded RectShape filled from a 2x1 texture brush, painted into a slot
  reserved before the frame's children and written once frame.show returns the
  box's final rect, so it follows the 8px corners. The earlier square
  Shape::gradient_rect poked past them and its gamma_multiply end was translucent,
  leaving no visible fade. The focus border stays gone; the shadow was softened
  (alpha 64) and the frame keeps fill/stroke in theme::BG.
- Verified in epaint 0.36.2: the brush path in tessellator.rs fills the rounded
  path with uv mapped linearly across the rect; the sampler reads texel centres,
  so the uv is inset to 0.25..0.75.
- Left: not built or looked at yet; the user verifies visually.
### 2026-12-16: The bottom panel no longer blinks one frame on a send
- Cause: egui sizes from the previous frame, and it happens twice here. The
  ScrollArea "bottom_panel_scroll" (auto_shrink [false, true]) sizes its viewport
  from last frame's content, so when busy flips and the Stop button appears its
  viewport is still empty for one frame. Panel::bottom("main_bottom") is
  non-resizable and lays out into the rect it stored last frame, content
  top-anchored, so in the frame the scroll area grows the panel is still the old
  height: the composer is pushed down and clipped by the screen edge. Reverse
  when busy ends: a gap under the composer. Confirmed with the bottom_panel_frame
  log: given 223.0 / stored 243.0, overflow +20.0, then stable at 243.0/243.0.
- Fix: after Panel::bottom().show() returns, the height it was given is compared
  with resp.response.rect.height(); if they differ by more than 0.5 px and the
  chatbox returned ChatboxAction::None (so no side effect is repeated), it calls
  request_discard("bottom panel resized") and logs bottom_panel_resized. It only
  does so when pass + 1 < max_passes, and draw_bottom_panel raises max_passes to
  3 (default 2) so the two-step cascade can re-run. controller.poll is called at
  the top of the frame in app/src/egui_setup/drawing_requirements.rs and only
  drains channels, so a re-run is harmless.
- Files: every_page_ever/src/MainPages/HomePage/bottom_panel.rs, docs/status.md,
  docs/ui.md, docs/ui_files.md.
- Left: verification pending user build. Press Enter on short and long messages,
  a held Enter during busy, and a quick turn; the composer must not blink or jump.
### 2026-12-16: The composer blends into the page, the side columns fade
- Done: the bottom dock and the chatbox frame both fill with theme::BG, so the composer
  sits on the same colour the reply is drawn on. A soft shadow (offset left 8, down 4,
  blur 16, black at 96 alpha) shows along the box's left and bottom only. The Stop button
  is indented a tenth of the dock so it lines up with the chatbox's left edge. view.rs
  paints a vertical gradient behind each side panel: chats from PANEL at the top to BG at
  the bottom, turns from BG at the top to PANEL at the bottom. The turn rows' hover
  tooltip with the message text is gone. theme::ZAP is the light blue. install_fonts in
  app/src/egui_main.rs pushes system Noto fallback fonts. Code cards in reply_text.rs are
  four fifths of the pane wide. ui.md updated.
- Left: built by the user and looks right.
### 2026-12-16: The chatbox layout fixed
- Done: chatbox.rs lays the card out in its own top-down child ui four fifths of the
  dock wide and centred, so contents start top-left and the hint separator is
  horizontal; the text region is given CHATBOX_MAX_HEIGHT so the scroll area sees the
  room it needs (the field is 8 rows again, not 64 pt); the send button sits in a column
  beside the text at its bottom. The field fill is the only edge at rest, a 1 px LINE2
  edge shows while focused; the hand-drawn top/bottom hairlines are gone.
- Left: built by the user and looks right.
### 2026-12-16: Context handover carries the subagents over

- Done: start_handover_chat now takes the old chat's id and calls
  adopt_subagents in main_for_running_subagents.rs, which moves every
  subagent of the old chat under the new one: the open ones (in sessions or
  subagents, saved or not), the saved ones that are not open (their files
  rewritten), and the sidebar summaries. A deliberate reply parked in
  subagent_inbox and a parent-awaiting mark in subagent_awaiting for the old
  chat are re-addressed to the new one; a message queued for a subagent
  needs nothing since it names only the subagent. The new chat's sidebar
  shows the subagents and the model can talk to them by their numbers as
  before. turn_flow.md updated.
- Left: built by the user, all green. The memory file is per root chat, so
  the new chat starts with a fresh memory file and the subagents share that
  one from then on.
### 2026-12-16: The chatbox takes the look of mock page4 variant B
- Done: html/page4 is a new mock page built on page3 (links page3/style.css, adds its own
  style.css and page.js). It adds paste cards (a small two-line card, click to preview)
  in the transcript, composer and held note, and three switchable composer variants
  (A prompt line, B single field with inline cards, C split with a send column).
  Mock-only; nothing in the html folder ships.
- Done: chatbox.rs is restyled to variant B. Rounded frame (8 px, edge brightens on
  focus), pastes drawn as two-line cards (pasted / N chars) on one wrapping row with
  click-to-preview on the body and an x to remove, a send button inside the field at the
  right (same as Enter), and the hint under a hairline below with new wording.
- Left: not compiled or run. The hint wording and send-button label are my picks; the
  app has no file names for pastes, so a card's first line reads "pasted".
### 2026-12-16: The memory section is replaced by a per-chat memory markdown file

- Done: no reply has to carry <memory> any more. reply.rs lost
  MEMORY_MARKER, Reply::MemoryError, memory_error, memory_section and
  strip_memory and the parse check; the dispatcher lost the MemoryError arm
  and MEMORY_ERROR_CAP; session.rs lost memory_error_count; error_stats.rs
  lost MEMORY_ERROR; the streamed-reply handler, the subagent idle nudge
  and deepseek's fake model no longer strip or append a section.
- Done: each chat tree gets one file, <data>/ai_harness/memory/<root chat
  id>.md, shared with its subagents (storage::memory_dir/memory_path/
  ensure_memory_file, controller::root_chat_id). start_stream ensures the
  file exists and build_api_messages appends a "## Memory" section to the
  system prompt giving the path, read with a zap read block and written
  with a zap edit block. The memory folder is whitelisted in code in
  chain_verdict (harness) and in zapgui's route_requests.rs
  (whitelist::load_with_hardcoded), so writes there need no approval
  window. reply_format.md, turn_flow.md, testing.md, architecture.md
  updated.
- Left: not compiled or run. system_prompt.md still has the old "Summarize
  what you figured out" section.

### 2026-12-16: Memory-section UI removed

- Done: the UI no longer refers to the reply's memory section. reply_text.rs:
  draw_assistant_head is draw_assistant_head(ui, label) with the [memory]
  link, its bar and hover text gone; draw_reply_text no longer calls
  app_core::reply::memory_section or strip_memory and no longer draws the
  memory-only card (draw_memory_block deleted); history.rs and reply_area.rs
  call sites updated. state.rs: memory_popup removed from HomePageState,
  SavedTabUi and sync_active. windows.rs: draw_memory_popup deleted.
  view.rs: its import and call removed. theme.rs: MEMORY_BG dropped; MEMORY
  kept for the list special block's tint. ui.md (Memory link section
  removed, tint line reworded) and ui_files.md updated. app_core untouched,
  so the workspace does not compile until the app_core side lands.
- Left: not compiled or run.

### 2026-12-16: Special blocks draw as titled, tinted code cards; a subagent block lets the parent carry on

- Done: reply text now recognises special blocks in the reply (zap, shell,
  propose, list, websearch, subagent start/talk, deliberate reply), bare
  markers or fenced, as app_core::code_blocks::Segment::Special with a
  SpecialKind whose title() names the block; reply::subagent_tag is
  pub(crate). reply_text.rs draws them through draw_code_card with the
  kind's accent from theme (ZAP, SHELL, MEMORY, WEB, SUBAGENT) and
  theme::tint puts a tenth of it into the card fill; the head strip shares
  the tint via theme::card_head_with_fill. Plain fenced blocks use the same
  helper unchanged. After a subagent start or talk block the parent gets an
  app message (start_subagent/talk_to_subagent in main_for_running_subagents.rs)
  so it continues working automatically. ui.md, turn_flow.md updated.
- Left: not compiled or run.

### 2026-12-15: A subagent that hits a cap hands the decision to its parent

- Done: handle_subagent_stuck in main_for_running_subagents.rs sends the
  parent an app message (labelled "subagent N stuck") naming why the
  subagent stopped and asking the parent to decide: tell it what to do
  with a talk block or carry on without it. Sent straight away or parked in
  subagent_inbox if the parent streams. Called at every cap site: format,
  memory, empty reply, read chain (dispatcher), zap errors (socket result
  handler) and failed output (send file). subagent_waiting_on_parent is
  now true for every subagent chat, so no subagent tab shows the red
  waiting-on-the-user mark. turn_flow.md updated.
- Left: not compiled or run.

### 2026-12-15: A subagent waiting on approval is red in the sidebar

- Done: SidebarEntry gained a pending flag (true for an open session whose
  chat has a pending block). A subagent row draws its name in theme::RED
  while a block (zap, shell, websearch) waits on the user, ahead of the
  amber working colour. types.rs, main_for_managing_chats.rs, sidebar.rs,
  ui.md updated.
- Left: not compiled or run.

### 2026-12-15: A stuck subagent waits on its parent, not the user

- Done: when a subagent ends a second turn with plain text and no
  deliberate reply, the parent is automatically nudged with what the
  subagent replied (plain text, memory stripped, or an empty-response
  note), sent straight away or parked in the inbox if the parent is
  streaming. A subagent its parent is awaiting gets no red
  waiting-on-the-user mark on its tab (tabs() in session_lookup.rs).
  turn_flow.md, ui.md updated.
- Left: not compiled or run.

### 2026-12-15: The memory link and card head are dark blue-grey

- Done: theme::MEMORY (0x6f, 0x86, 0x96) colours the memory link beside
  the assistant label and the head word of the memory card; the card's
  fill stays MEMORY_BG and body stays FG. theme.rs, reply_text.rs, ui.md
  updated. Subagent 16's work.
- Left: not compiled or run.

### 2026-12-15: A working subagent row is amber in the sidebar

- Done: a subagent row whose chat is busy (streaming, shell, zap or search)
  draws its name in theme::AMBER instead of theme::SUBAGENT, so a working
  subagent stands out in the chat list. sidebar.rs, ui.md updated.
- Left: not compiled or run.

### 2026-12-15: All open tabs come back on restart

- Done: settings now keeps the open tab list (config/ai_harness/open_tabs,
  first line the active id, then every open id in tab order; an empty list
  removes the file) instead of one last_chat id. Controller::save_open_tabs
  writes it on new chat, select, close, reorder, handover chat; Controller::new
  reopens every listed chat that still exists and brings the saved active one
  forward, falling back to the newest chat when none do. ui.md, decisions.md
  updated.
- Left: not compiled or run.

### 2026-12-15: Tabs drag to reorder

- Done: open tabs in the top row can be dragged left or right to change their
  order. tabs.rs tracks the press in HomePageState.tab_press, starts a drag
  past 6 px (dragging_tab), draws a vertical line at the drop slot, and on
  release calls Controller::reorder_tabs (main_for_managing_chats.rs). The
  releasing click does not switch or close the tab. Order lives in memory
  only. ui.md updated.
- Left: not compiled or run.

### 2026-12-15: Retry wording fixed in the prompt and the hint

- Done: the prompt's Retry section and with_retry_hint_if_missing in
  main_for_handling_a_zap_socket_result.rs both said retry re-runs the
  entire chain from step 1. They now say steps that already applied never
  rerun, bare step numbers select a subset with no body needed, a body
  after the first newline supplies replacements one per number, and
  `retry -N` drops a step. The prompt also mentions `@<id>`, which the
  harness inserts. Found by subagent 15.
- Left: not compiled or run.

### 2026-12-15: Context handover button

- Done: a Context handover link sits after Regenerate in the main pane's
  top row. Clicking it sends one app-written user message labelled "context
  handover request" (main_for_context_handover.rs, request_context_handover)
  asking the model for a handover: work left, what is hard to learn, files
  to read first. The reply is saved as a turn; when it is plain text (not
  a memory or format error), Done calls start_handover_chat, which opens a
  new chat named "<old> - new" in front and sends the handover there as its
  first message, labelled "context handover", with the memory stripped.
  Disabled while busy or with no turns. Also this session: tabs drag to
  reorder (reorder_tabs, tabs.rs), the | between regenerate and look
  handover, and the retry wording fixed in the prompt and the hint.
  ui.md, turn_flow.md, controller_files.md updated.
- Also: the prompt in the config folder now says g means go/start/continue.
- Left: not compiled or run.

### 2026-12-15: Sidebar chat rows drag to reorder
- Done: a row can be dragged up or down in the sidebar to change its place, with a 2px
  line marking the slot under the pointer. Only rows under the same parent reorder, so a
  subagent stays under its parent and moves among its siblings. The order is kept in
  `Chat::sort_order` (`Option<f64>`, `#[serde(default)]`, also on `ChatSummary`), saved
  with the chat; a chat that was never dragged falls back to newest first for chats of
  its own and oldest first for subagents (chat::sort_key), so a new chat still lands on
  top. Sidebar, child_entries and storage sort by that key; reorder_chats in
  main_for_managing_chats.rs assigns 0..n to the sibling group and saves each chat
  (open saved via save_session, closed via storage::set_sort_order, unsaved in memory
  until first send). SidebarEntry gained `parent`; HomePageState.dragging_chat holds the
  row in flight; draw_chat_list rows use Sense::click_and_drag and handle_drag does the
  line and the drop. ui.md updated.
- Left: not compiled or run.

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
- Caps: 3 format errors, 35 auto-reads, 3 zap errors, 2 empty replies, 1 memory-error
  retry (2 memory errors in a row stop). Stop saves the partial reply (turn marked
  interrupted), focuses the chatbox. Full history sent each request. Auto-sent labels:
  zap report, zap error report, zap denied, zap cancelled, pre-approval list, shell
  output, reasoning forwarded, format correction, memory correction.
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
- Potential issue, not going to be fixed (2026-12-20): in a chat with an earlier big
  paste, a later big paste can go out as the earlier one. In chat 18f2ec05fb140368 the
  turn after "claude finished. thoughts?" stored the earlier task-prompt chip instead of
  the pasted report, and the same chip went out again with an empty text. The code path
  (pending_chips, send_with_chips, Turn.chips) looked straight; not diagnosed.
- Pasting into the chatbox doesn't move the cursor to the end (a big paste becomes a chip
  and does place the caret; a small one may not).
- A restored zap block is sent to zapgui as a fresh chain, so `retry` has nothing to
  retry from after a restart. Accepted.
- zap_integration.md documents `0x14` stream clear, and neither client path reads it.
  It doesn't occur for chains or retries today.
- Tabs are memory only: which chats were open is not saved, so startup reopens just the
  chat that was in front. Closing a tab that is working is refused.
## Log

### 2026-12-15: Retry ids on the harness side

- Done: zapgui now ends a failed report with a zap-retry:<id> line (the
  zap_wire::retry_id module). The socket result handler strips it with
  split_report, keeps the id on Session.retry_id, and with_retry_hint_if_missing
  writes `retry @<id> 2 5` in the To fix paragraph. A bare retry the model writes
  gets ` @<id>` inserted after the word retry in the dispatcher when the session
  has one (retry_names_id/insert_retry_id), and the gate refusal names the @<id>
  shape. docs/zap_integration.md, turn_flow.md updated.
- Left: not compiled or run until zapgui also sends the ids (subagent 1 is
  finishing the zapgui side: id-keyed record map, trailers on reports, request
  lookup).

### 2026-12-15: A subagent tab that just replied gets no wait mark

- Done: TabEntry.awaiting_user is false for a subagent whose last reply
  carried a deliberate reply, so its tab draws no red underline; it is
  waiting on the parent, not the user. session_lookup.rs (tabs and
  subagent_waiting_on_parent), types.rs, tabs.rs; ui.md updated.
- Left: not compiled or run.

### 2026-12-15: Subagents get a system prompt section on how to reply

- Done: build_api_messages in main_for_sending_a_message_to_the_model.rs
  appends SUBAGENT_PROMPT to the system prompt when the chat is a subagent:
  it says everything arrives from the orchestrator and only text inside a
  deliberate reply block reaches it. The prompt file is untouched.
  turn_flow.md updated.
- Left: not compiled or run.

### 2026-12-15: Waiting on a subagent shows, and a silent subagent is nudged

- Done: the parent records when it is waiting on a subagent; the bottom panel
  shows a "waiting for subagent N" running card (awaiting_subagent_label,
  bottom_panel.rs). Clearing happens when a deliberate reply arrives. If the
  subagent ends a turn with plain text and no deliberate reply while its parent
  waits, it is sent "orchestrator waiting" once; on the second time the parent
  is sent an app message "subagent N idle". after_subagent_turn_end in
  main_for_running_subagents.rs, called from the stream Done handler;
  subagent_awaiting on the Controller. turn_flow.md and ui.md updated.
- Left: not compiled or seen running.

### 2026-12-15: A message to a busy subagent waits instead of being dropped

- Done: send_to_subagent used to log and drop a talk block when the subagent
  was mid-turn; it now holds it in subagent_queue, and poll's
  flush_subagent_queue sends it once the subagent's stream is over, in order.
  controller_state.rs, main_for_running_subagents.rs, poll/mod.rs; turn_flow.md
  updated.
- Left: not compiled or run.

### 2026-12-15: The blue subagent cards under the reply are gone

- Done: draw_subagent_cards came out of reply_area.rs, subagents_of_active out of
  main_for_running_subagents.rs, SubagentView out of types.rs and mod.rs,
  SUBAGENT_BG and theme::subagent_card out of theme.rs. The SUBAGENT colour stays
  for the sidebar rows and the stats window. ui.md updated. A subagent is now
  reached only through its sidebar row and its parent's talk blocks.
- Left: not compiled or run.

### 2026-12-15: Subagents live in the sidebar as child chats

- Done: subagent chats list under their parent in the sidebar (SidebarEntry.depth,
  child_entries in main_for_managing_chats.rs, sidebar.rs indents and colours them
  blue-grey). Clicking one opens it as a normal tab: select_chat moves the Session
  from subagents into sessions, and closing that tab puts it back. Typing into it
  sends to its own chat.
- Done: storage::list includes subagent chats, Controller::new's fallback skips them,
  delete_chat removes the whole tree of summaries and tabs (descendants_of),
  close_tab refuses while a subagent under it works (chat_tree_busy), and
  stop_subagents_of, find_subagent, chat_tree_busy and subagents_of_active span
  tabs too. system_prompt.md, ui.md, turn_flow.md and architecture.md updated.
- Left: not compiled or run.

### 2026-12-15: Subagent deliberate replies wait for a reply that parsed

- Done: the stream Done handler delivers a subagent's deliberate replies only
  when the parsed reply is neither MemoryError nor FormatError, so a rejected
  reply's deliberate replies don't reach the parent as well as the retry's.
  main_for_handling_a_streamed_reply.rs; turn_flow.md updated.
- Left: not compiled or run.

### 2026-12-15: Error counters and a stats window in settings

- Done: app_core/src/error_stats.rs holds one counter per kind of model slip
  (format error, memory error, zap error, unreadable block, retry gate refused,
  empty reply, failed output, read chain cap, shell error, web search failed,
  missing subagent), saved as error_stats.json in the config folder. The
  Controller bumps the right one at each dispatch, socket result, failed output,
  shell spawn failure and search failure site; actions_on_error_stats.rs has the
  bump and the sorted list.
- Done: the settings window has an error stats button opening a window listing
  each kind with its count, highest first, and the total. Modals/settings.rs.
- Left: not compiled or seen running.

### 2026-12-15: Subagents

- Done: a model can start and message subagent chats. Reply::SubagentStart and
  Reply::SubagentTalk parse <subagent start N> / <subagent talk N> ... <subagent end N>
  blocks in reply.rs; a subagent writes <deliberate reply> ... <deliberate reply>
  sections, which are stripped before parsing and delivered to the parent as user
  messages labelled "subagent N" (or parked in subagent_inbox while the parent
  streams). Chats carry parent/subagent_id, subagents are hidden from the sidebar,
  loaded with the parent's tab and deleted with it. Ctrl+S stops a parent's
  subagents too. New controller/main_for_running_subagents.rs; reply_area.rs draws
  blue-grey SUBAGENT_BG/SUBAGENT cards under the reply (theme.rs). system_prompt.md,
  reply_format.md, turn_flow.md, architecture.md, controller_files.md and ui.md
  updated.
- Left: not compiled or run.

### 2026-12-15: Retry is asked for only on edit chains, with a hint for short ones

- Done: the retry gate applies only to an edit chain (create, replace, overwrite,
  append, delete, zapmv, mkdir, rmdir, chmod, rename, astgrep). A cd/cargo/run
  chain and a last request go through without the skip phrase, since retry cannot
  rebuild them. reply::is_edit_chain in reply.rs;
  main_for_dispatching_a_parsed_reply.rs.
- Done: Session.must_retry is raised only when zapgui kept a retry record, a Failed
  report starting "zap: nothing was written.". After a parse error, an empty chain
  or a socket failure the flag stays off and the model can resend the chain.
  main_for_handling_a_zap_socket_result.rs.
- Done: the harness appends zapgui's To fix paragraph (the retry shape, with the
  failed step numbers) to any error report naming steps that lacks it, so chains of
  three steps or fewer, which zapgui leaves hintless, are explained too.
- Done: the system prompt in the config folder has a retry example. turn_flow.md
  updated.
- Left: not compiled or run.

### 2026-12-15: Reply scroll is faster, and a selection survives a scroll

- Done: the reply scroll area in reply_area.rs runs wheel_scroll_multiplier
  vec2(1.0, 2.0).
- Done: reply prose, code blocks, the memory card and quoted user messages draw
  through selectable_label in reply_text.rs, which calls egui's
  LabelSelectionState::label_text_selection every frame, off screen included.
  Label::ui only does so when ui.is_rect_visible, and egui's selection state
  deselects when a pass doesn't see both ends of the selection, so dragging past
  the clip rect killed it. ui.md updated.
- Left: not compiled or seen running.

### 2026-12-15: The memory correction says what to fix
- Done: the auto-sent memory correction now reads "Format error: <reason>. Try again with
  the same reply, adding a valid memory section; you do not need to reuse the memory
  text from the rejected reply." main_for_dispatching_a_parsed_reply.rs; turn_flow.md
  and the earlier log entry updated. An earlier chain with this wording never applied.
- Left: not compiled or run.

### 2026-12-15: The resting tab's red mark sits under its name
- Done: the waiting tab's mark is a 2 px red line inside the tab, as wide as the name
  button's rect and 4 px above the tab's bottom edge so it clears the selected tab's
  bottom line, instead of a line down the tab's left edge. tabs.rs; ui.md updated.
- Left: not compiled or seen running.

### 2026-12-15: Ctrl+E asks for one thing at a time, rephrase is tagged

- Done: Ctrl+E sends [one thing at a time], and Ctrl+W now sends [rephrase]
  instead of the bare word. shortcuts.rs.
- Done: the prompt in the config folder has [rephrase] in place of rephrase and a
  [one thing at a time] section: several things at once are fine in the memory, but
  what reaches the user is one thing at a time.
- Left: not compiled or run.

### 2026-12-15: The system message carries the date and time

- Done: build_api_messages in main_for_sending_a_message_to_the_model.rs prefixes
  the system prompt with "today is: YYYY-MM-DD HH:MM", local time, read with
  libc::localtime_r in now_local. The prompt file in the config folder is untouched;
  only what is sent carries the line. Without the clock it goes out as before.
- Left: not compiled or run. The log dates below say 2027-01-06 and were written
  when the machine clock was off.

### 2027-01-06: After a zap error, a zap edit must retry or say it skips retry

- Done: Session.must_retry is set when a zap error report is sent. While set, the
  dispatcher refuses any zap edit that doesn't start with retry and doesn't carry the
  text skipping retry deliberately above or below the block. The refusal goes back as a
  zap error report (same 3-in-a-row cap) with a message naming retry's shape and the
  skip phrase. Reads, shell blocks and text are untouched.
- Done: the flag holds through a read in between and clears when the model retries,
  when it skips, on a non-error zap report, and in reset_chain_counters (any user
  message). first_word in main_for_running_a_zap_chain.rs is pub(super) so the
  dispatcher can check it.
- Left: not compiled or run.

### 2027-01-06: A memory error gets one retry instead of ending the turn

- Done: reply.rs has its own Reply::MemoryError variant; parse_with_header returns it
  when the memory check fails, so it no longer routes through the format correction,
  which asked for a text-only reply and threw the work away.
- Done: the dispatcher sends the reason as a plain user message labelled "memory
  correction": "Format error: <reason>. Try again with the same reply, adding a valid
  memory section; you do not need to reuse the memory text from the rejected reply."
  It counts on its own counter, memory_error_count, and
  MEMORY_ERROR_CAP is 2: one retry, then a red message and the chain waits.
- Done: reply.rs tests expect MemoryError for the memory failures, and two block-format
  tests carry a memory section so they still test the block. turn_flow.md and
  reply_format.md updated.
- Left: not compiled or run. No fake trigger for a missing memory section.

### 2027-01-06: A reply with no text shows its memory as a blue card

- Done: when the reply is nothing but its memory section, draw_reply_text draws the
  section as a card instead of hiding it: MEMORY_BG fill, the head word memory in the
  websearch blue, the text in monospace under it.

### 2027-01-06: The memory section is hidden, with a link to read it

- Done: draw_reply_text strips the memory section before drawing, in the main pane
  and the history view alike; the saved reply keeps the section, so the model still
  sees it next turn, and copy still copies it.
- Done: a memory link sits beside the assistant label when the reply has a section
  (draw_assistant_head in reply_text.rs), opening a window with the section as the
  model wrote it. memory_section in reply.rs pulls the text out; memory_popup lives
  in HomePageState per tab like the thinking popup.

### 2027-01-06: Every reply must carry a memory section, and regenerate on an old turn

- Done: reply.rs checks every reply for a memory section — the <memory> tag alone on its
  own line, non-empty text, the tag again — before anything else. Missing, unclosed,
  empty or doubled is a format error, so the existing format correction sends the model
  back in the same turn. The section is stripped before markers are looked for, but the
  saved reply keeps it, so it still reaches the model next turn.
- Done: run_fake in deepseek.rs appends one to every non-empty fake reply.
- Done: the system prompt in the config folder explains the section and shows its shape.
- Done: history.rs has a regenerate link beside reset convo to here: reset_chat_to_turn
  then regenerate_last_reply. Disabled while busy.
- Left: not compiled or run. The prompt in the config folder was updated by hand.

### 2027-01-06: The prompt asks for a summary of what was figured out

- Done: a new section in the system prompt, Summarize what you figured out, says that
  reasoning output is lost and that anything concluded has to be written in the reply
  before the next block or the end of the turn. Prompt file only, no code.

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
### 2026-12-19: Ctrl+N works while the tab in front is busy
- Done: the busy check on Ctrl+N is gone. new_chat never refused a busy tab (running
  work is what tabs are for) but the shortcut was consumed before new_chat was called,
  so the key looked dead whenever a stream or shell was running. shortcuts.rs; ui.md
  updated.
- Left: not compiled or seen running.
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
