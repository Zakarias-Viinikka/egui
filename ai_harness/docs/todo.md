# TODO
Updated 2026-11-26 by the AI at the user's request. Normally user-owned.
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
- [ ] Show the thinking as one snippet at a time
- [x] Keep the full history and send it on every request
- [x] Auto-correct format errors (max 3 in a row)
- [ ] Auto-run zap reads (max 10 in a row)
- [ ] Auto-retry zap errors (max 3 in a row)
- [x] Shell flow: preview, approve or deny, run, show output, user decides whether to send it
- [ ] Attachment chips for big pastes
- [ ] Load the system prompt from the user's own location
- [ ] Wire up the API key for real responses (remove the USE_FAKE_RESPONSES toggle in deepseek.rs when ready)
- [ ] Deny keyboard shortcut (only the button works today)