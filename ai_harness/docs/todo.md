# TODO
AI is allowed to update progress of the todo (tick items done). The list itself is user-owned.
Done items stay ticked as a record.

## Done
- [x] Empty window with the three-column layout (sidebar, main pane, right column)
- [x] Send a message and show the streamed reply (fake responses until the key is wired; real SSE path exists)
- [x] Save chats to disk, and add the sidebar (new, select, rename, delete)
- [x] Detect the reply type: text, zap, shell, or format error
- [x] Zap flow: preview, approve or deny, run through zapgui, send the result back automatically
- [x] Stop and Continue
- [x] Right column with a numbered row per turn, click to view read-only, Go back button
- [x] Keyboard shortcuts: Enter sends, Ctrl+Space approves the pending action or sends continue, Ctrl+S stops

## Left
- [x] Show the thinking as one snippet at a time
- [x] Keep the full history and send it on every request
- [x] Auto-correct format errors (max 3 in a row)
- [x] Auto-run zap reads (max 10 in a row)
- [x] Auto-retry zap errors (max 3 in a row)
- [x] Shell flow: preview, approve or deny, run, show output, user decides whether to send it
- [x] Attachment chips for big pastes
- [x] Load the system prompt from the user's own location
- [x] Wire up the API key for real responses (USE_FAKE_RESPONSES is false)
- [x] Deny keyboard shortcut (Esc)
- [x] Ctrl+Shift makes a linebreak in the chatbox instead of sending (plain Enter sends).
- [x] Copy button on each reply, to copy the AI's text without selecting it.
- [ ] After pasting into the chatbox, the cursor stays where it was instead of ending up after the pasted text. Likely fix: after the paste handling in chatbox(), request focus and set the cursor to the end of state.input.
- [ ] Retry block after a zap error asks for approval when it should auto-run. Reproduce: send a zap block that fails, then immediately (no text between) send a retry block. Expect auto-run, observed approval popup. The after-error check in main_for_dispatching_a_parsed_reply.rs looks at turn.auto_sent == Some("zap error report") on the last turn. Confirm that's true at retry time. The retry block may still arrive at the pending path because dispatch runs before the error-report turn is added.
- [ ] After zapgui returns a result (approved or denied), the harness never forwards it — the whole action just ends with no turn added. Reproduce: send a zap block that reaches zapgui's review window, approve or deny in zapgui, watch the harness for a turn. Expect the harness to send "zap report" / "zap error report" / "zap denied" / "zap cancelled" as an auto-sent user message. Observed: nothing. The zap socket result handler (main_for_handling_a_zap_socket_result.rs) may not be receiving the result. Zapgui's review path is async — the initial reply says "queued" and the real result comes later. The one-shot request/reply pattern in zap_client.rs may be dropping the later frame, or it arrives on a closed socket. The retry path in particular: handle_retry returns Ok("queued") immediately, then zapgui opens the review window itself with no connection back. Real fix likely needs zapgui to hold the retry socket open through the review, which is zap-side work.
- [ ] Read verbs don't return file contents through the harness. Send a zap block with a single `cat` on a file: the reply is `zapgui: got "cat /path"` — the command echoed back as text, no file contents. Observed 2026-11-29 while editing these docs; `rg` on the same file returned the contents fine. Suspected to be the same known-broken path as the cat/ls/head/tail/wc/t line above, but that one is described as a zapgui "unknown command" rejection, and this reply has a different shape. Investigate whether the read is being routed as a plain text Request frame (which zapgui's text handler answers by echoing) instead of a chain, and why rg routes differently.
- [ ] Skip the harness approval click for zap edits that land in a zapgui-whitelisted location. Today every zap write block opens the pending block and needs Approve before it reaches zapgui, even when the path is whitelisted there and zapgui won't show its own review window. The user ends up clicking twice for work zapgui already trusts. Needs the harness to know the whitelist (read it, or ask zapgui), then auto-run those blocks like the after-error path does, with the 10-read cap unaffected.
- [ ] Web search. The model needs some way to reach the live web — decide first whether that's a tool the model asks for through the block format, or a separate action the user triggers. If it's the model, it needs its own block kind, its own route out of the harness, and probably its own cap. Results come back as an auto-sent user message, same shape as a zap report.
- [ ] Make the header and footer around a pending command clearly visible so they can't be glossed over. Today the header sits above the command and the footer below in the same visual weight, so a block with a paragraph of reasoning in front of it reads as one wall of text and the user approves the command without reading the run-up. Needs to look like a distinct thing — different background, a rule, a label — so the eye lands on it before the command.
- [ ] Font size is too small. Needs to go up, and ideally be adjustable rather than a hardcoded constant.
- [ ] Code blocks in replies. Right now reply text is plain, so Rust examples from the model arrive as unformatted lines. Wants fenced code fences detected and rendered as a distinct block — monospaced, indented or boxed, with the language label shown and no wrapping that breaks alignment. Parser side needs to keep the fences rather than eat them, and the renderer needs to lay out per-line so line numbers or a copy button are possible later.
