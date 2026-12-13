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
| Gemini API key | <config>/ai_harness/gemini_api_key (mode 0600). GEMINI_API_KEY is a fallback. |
| Websearch marker | The literal tag <websearch>, alone on its own line, both ends |
| Websearch approval | Always needs the user's approval, like a shell block |
| Websearch cap | None |
| Gemini retries | 6 tries, waits of 2s, 10s, 30s, 1 min, 5 min between them. A server-named delay wins over the schedule, capped at 5 min. |
| Gemini request spacing | 15 seconds between one request going out and the next, retries included and counted from the last request rather than from the reply. |
| Crate split | See architecture.md (proposal) |
| System prompt file | <config>/ai_harness/system_prompt.md, edited from the Settings text area |
| Default pre-approved commands | <config>/ai_harness/pre_approved_defaults.json, edited from the Settings window |
## Decided
- The DeepSeek system prompt is written and stored by the user, not in this project.
- Zap is a black box. Changes to zap are separate work.
- A turn is one user message plus its reply (a struct, not a flat list).
- At startup exactly one tab opens: the chat that was in front when the app last
  closed if it still exists, and the newest saved chat otherwise. The other chats that
  were open are not remembered. With no saved chats the main pane says no chat is open.
  After deleting the current chat the main pane is empty the same way. Ctrl+N opens a
  new chat.
- History is sent in full on every request. There is one model backend.
- Gemini is not a chat backend. It is reached only through the websearch block: the model
  writes a research prompt, the user approves it, Gemini searches the web and answers, and
  the answer goes back as a plain user message. No chat has a provider, and a saved chat
  carries no field for one, so an older chat file's provider key is simply unread.
- A websearch block's body is free text: the research prompt in the model's own words.
  The note that tells Gemini to search and answer, and to end with its URLs, is hardcoded
  in gemini.rs, the way the handover note used to be. It is the app's own bookkeeping, not
  a prompt the user writes.
- The answer keeps the pages the search grounded on, appended as a list of URLs under the
  text. Those are the pages Google actually used, which are worth more than any list the
  model writes itself.
- The websearch block runs on approve and is what spends a Gemini request. A chat counts
  as busy while one runs, so nothing else can be sent on it. Details in turn_flow.md.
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
- Gemini requests are spaced 15 seconds apart. The intent is that a chain which keeps
  asking for more searches runs in the background while the user does something else,
  rather than in a burst they sit and wait on. The wait is held inside the one-permit
  gate, so it delays the search that is asking and every search queued behind it, not only
  the request itself. Stop during the wait sends nothing and counts nothing.
- A Gemini answer that ends with a finishReason other than STOP is shown as a failure with
  that reason and Google's own finishMessage, never as an empty answer. A refusal arrives
  as an ordinary response with no text, so without this the app shows a blank answer and
  the user has no way to tell what happened. It is not retried: the same request is
  refused the same way. It also cannot say which words tripped the filter, because Google
  does not name them. The request is logged whole once per search, which is what a
  rejected field has to be traced from.
- Gemini quota usage is not read from Google. Reading how much is left needs OAuth, a
  Cloud project and an IAM role, which an API key alone doesn't give, and the numbers are
  per project and unpublished. A 429 naming a per-day quota is reported in the chat as
  used up; nothing is predicted from a remaining-quota figure.
- Instead the app counts its own Gemini requests and shows them against the free tier's
  500 per day, after the turn counter in the main pane's top row. The count is local
  only: every attempt is counted, retries included, so one turn can add several. It is
  one number for every chat, since the quota is per project. It resets on the computer's
  own day boundary, not Google's midnight Pacific, so the two drift when they disagree.
  It is a display: reaching 500 stops nothing, and the request that fails still fails.
  The file is <config>/ai_harness/gemini_usage, one line of date and count.
- A 429 body is logged whole in ai_harness.log, cut at 2000 characters. The quotaId and
  quotaMetric in it are the only way an API key can tell which limit was hit, so a
  per-minute and a per-day rejection can be told apart after the fact.
## Open (ask the user, don't guess)
None currently open.