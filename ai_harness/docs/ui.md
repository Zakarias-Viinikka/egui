# UI
## Layout
Full screen by default. On startup nothing is current; the main pane is empty and there is no chatbox until New chat + creates a chat or a saved chat is selected from the sidebar.
- **Left sidebar:** numbered-row list of chats. Select, delete, rename. New chat button.
  The current unsaved chat is pinned above the saved ones. Every row is the panel's width
  minus the icon/menu button space.
- **Main pane:** shows only the latest turn of the current chat (not the whole history).
  Below it, the chatbox. The pending command preview with Approve / Deny lives here.
  A small `context: N turns` label in the top-right corner names the whole chat so the
  user can tell the visible turn is one of the ones being sent.
- **Right column:** numbered rows, one per turn of the current chat. Clicking a row
  replaces the main pane with that turn read-only and a Go back button, plus the same
  `context: N turns` label. The live chatbox is hidden while an old turn is shown.
Auto-run turns (reads) get a visually distinct border (dashed or dimmer) so the user can
tell the app did it, not them. An auto turn can show a one-line summary such as
`read src/main.rs` instead of the full result.
## Chatbox
- Enter sends.
- Large pasted text becomes an attachment chip instead of being inserted inline, like the
  DeepSeek web chat. Threshold: about 1,000 characters *(default)*.
- The attachment content is sent to the model as part of the user message.
## Streaming and thinking display
- The model's reasoning stream is pushed into a buffer.
- The UI shows one snippet of thinking at a time, and each new snippet replaces the
  previous one. A new snippet appears about every 1.5 seconds *(default)*, regardless of how
  fast the network delivers tokens. The user can read bits of the reasoning without being
  flooded.
- The final answer is **not** acted on while streaming. Parse and act only after the stream
  finishes. Streaming is for the thinking display only.
## Pending block
When the model is asking for a zap or shell block, the main pane shows a small framed box:
a coloured title (`zap` in blue or `shell` in amber), a 1.5 px accent stroke in that
colour, a monospace wrapped body, and Deny / Approve buttons on the right. Bodies longer
than 12 lines go into a scroll area capped at 180 pt tall; shorter ones draw as a plain
label with no scrollbar.
## Shell output area
After a shell command runs, the main pane shows a `shell output` group with the exit code
and the captured stdout and stderr. Two buttons: Send to model (sends the whole block as
the next message) and Dismiss (drops it). Esc dismisses. Ctrl+Space sends it.
## Keyboard
- Enter sends in the chatbox.
- Ctrl+Space approves the pending block; if a shell output group is showing, sends it;
  otherwise sends "continue".
- Esc denies the pending block, or dismisses shell output, when either is showing.
- Ctrl+S stops a streaming reply.