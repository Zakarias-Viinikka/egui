# Decisions
## Defaults (change freely, note it here)
| Item | Default |
|---|---|
| Zap / shell markers | The two-character markers defined in reply.rs (see reply_format.md) |
| Zap error retry cap | 3 in a row |
| Format error cap | 3 in a row (decided) |
| Read chain cap | 35 requests in a row (decided) |
| Empty denial | Sends "denied, not run" |
| Thinking snippet interval | About 1.5 seconds |
| Paste-as-attachment threshold | About 1,000 characters |
| Storage | One JSON file per chat in <XDG_DATA_HOME or ~/.local/share>/ai_harness/chats/<id>.json |
| API key | <config>/ai_harness/api_key (mode 0600). DEEPSEEK_API_KEY is a fallback. |
| Tavily API key | <config>/ai_harness/tavily_api_key (mode 0600). TAVILY_API_KEY is a fallback. |
| Websearch marker | The literal tag <websearch>, alone on its own line, both ends |
| Websearch approval | Always needs the user's approval, like a shell block |
| Websearch cap | None |
| Tavily retries | 6 tries, waits of 2s, 10s, 30s, 1 min, 5 min between them. A server-named delay wins over the schedule, capped at 5 min. |
| Tavily results per search | 5 |
| Crate split | See architecture.md (proposal) |
| System prompt file | <config>/ai_harness/system_prompt.md, edited from the Settings text area |
| Default pre-approved commands | <config>/ai_harness/pre_approved_defaults.json, edited from the Settings window |
## Decided
- The DeepSeek system prompt is written and stored by the user, not in this project.
- Zap is a black box. Changes to zap are separate work.
- A turn is one user message plus its reply (a struct, not a flat list).
- At startup every tab that was open when the app last closed reopens, in tab order,
  with the one that was in front coming forward; a chat deleted meanwhile is skipped,
  and the newest saved chat opens when nothing is left to reopen. The open list is
  written whenever a tab is opened, closed, reordered or brought forward. With no saved
  chats the main pane says no chat is open. After deleting the current chat the main
  pane is empty the same way. Ctrl+N opens a new chat.
- History is sent in full on every request. There is one model backend.
- Tavily is not a chat backend. It is reached only through the websearch block: the model
  writes a research prompt, the user approves it, Tavily searches the web and returns an
  answer, and the answer goes back as a plain user message. No chat has a provider, and
  a saved chat carries no field for one, so an older chat file's provider key is simply
  unread.
- A websearch block's body is free text: the research prompt in the model's own words.
- The answer goes back as Tavily wrote it. The result URLs are not appended: Tavily does
  the research and answers itself, so there is nothing for the app to add.
- The websearch block runs on approve and is what spends a search. A chat counts as busy
  while one runs, so nothing else can be sent on it. Details in turn_flow.md.
- The zap socket client inlines the frame format. The scratch working folder is
  /tmp/ai_harness_scratch. Details in zap_integration.md.
- Fake responses stay on until the API key is wired (USE_FAKE_RESPONSES in deepseek.rs).
  See testing.md.
- UI decisions (shortcuts, scroll caps, focus) are in ui.md.
- Deny opens an inline reason box in the pending block; Ctrl+Space or Enter sends the deny,
  Esc cancels the box. Details in ui.md and turn_flow.md.
- Interrupted replies are saved with interrupted = true; the partial text goes in
  reply. The turn list shows a x after the turn number. Details in ui.md and turn_flow.md.
- Esc or Ctrl+S interrupts a running shell block (SIGINT to its process group, like Ctrl+C).
  Details in turn_flow.md.
- No shell timeout and no output-size cap. Interrupting a runaway command is the user's
  job (Esc or Ctrl+S); deciding what output to forward to the model is the user's job.
  Details in turn_flow.md.
- Text typed while the app is busy is held, not dropped. Enter while streaming, a shell or
  a zap chain is running stores what is in the chatbox as the approval note, clears the
  chatbox, and leaves the run alone: the stream is not stopped and no request starts. The
  note is appended to whatever the app sends to the model next, and a manual send carries
  it too, since that is whatever goes next. If the turn ends with nothing sent, the note
  stays in the bottom panel with an x that puts it back in the chatbox. Ctrl+S still
  interrupts as it did. Details in turn_flow.md and ui.md.
- After a zap error report goes back, the model's next zap block auto-runs without harness
  approval. zapgui still shows the diff, so the second review gate does the work. The
  3-in-a-row zap error cap still applies. Details in turn_flow.md.
- No per-read summary in the turn list. The label stays N (dot) read; the file or chain is
  not named. The dim label and thin grey border stay.
- Pre-approved shell commands are a per-chat list of exact commands. The list persists with
  the chat and is not shared between chats. No cap on auto-approved runs. Created by
  AI proposal (one command per propose block). Removable via a manage UI in the main
  pane. A normal shell block whose
  command matches an entry (byte-exact after trimming outer whitespace) runs and its
  output auto-sends as the next user message. Details in turn_flow.md and reply_format.md.
- Text above a block is a header; text below the closing marker is a footer. Both are
  shown in the pending block above and below the command.
- The pending block fills the central pane while it exists. Sidebar, right column and
  chatbox stay.
- Copy reply button in the main pane and the history view.
- Clicking the latest turn in the right column leaves the history view rather than opening
  a read-only copy of what the main pane already shows. Clicking any other turn opens it.
- In the history view an app-written message draws folded to one row naming its label, and
  clicking that row opens or folds it. The reply under it always draws in full. The open
  state is per tab and per turn, and is dropped when the tab is switched away from.
- Ctrl+Shift inserts a linebreak in the chatbox. Plain Enter sends. Ctrl+Space with text
  in the chatbox sends the text; with an empty chatbox it sends "continue".
- Regenerate is a button in the main pane's top row, not a shortcut. It redoes the last
  reply in place: the turn and its user message stay, only the reply is streamed again.
  Details in turn_flow.md and ui.md.
- A failed search response is logged whole in ai_harness.log, cut at 2000 characters,
  since the body is the only place the reason for a rejection is named.
## Open (ask the user, don't guess)
None currently open.