# UI

Which file holds which part of the UI is in ui_files.md; this page is behaviour and layout.
## Tabs
The top of the central pane is a row of tabs, one per open chat, with the tab in front
drawn as selected and a + at the end that opens a new chat in a new tab. Clicking a tab
brings it forward; switching does not stop anything, so a background tab keeps streaming,
keeps its shell running and can put a block in front of the user, which pops up; see
turn_flow.md. A tab that is working draws in italics and its x is disabled, since closing
it would orphan its stream, its shell process or a chain waiting in zapgui.
A subagent's tab draws its name in the colours its sidebar row uses: red
while one of its blocks waits for approval, amber while it is working,
blue-grey otherwise, and the foreground colour when it is the tab in front. A tab with
nothing running is waiting on the user and carries a 2 px red line under its name, as
wide as the name, sitting a few pixels above the tab's bottom line (which the tab in
front also draws), the tab in front and an empty new chat included; a working tab has no
mark. A subagent's tab takes no mark either once the subagent has sent its parent a
deliberate reply, or while its parent is waiting on it: it is waiting on the parent,
not the user, and the parent decides what to do next. A parent's tab takes no mark
while the parent is waiting on a subagent's reply either: a plain-text reply from it
is answered with a continue check first (see turn_flow.md), and a yes keeps it
waiting on the subagent. No waiting popup fires while it waits on the subagent. The x closes
the tab and leaves the chat saved; the sidebar still lists it.
A tab can be dragged left or right along the row to change its place: a press that
moves past a few pixels becomes a drag, a vertical line marks the slot under the
pointer, and letting go keeps that order until the app closes (tab order is not saved,
like which tabs are open). A drag does not also select or close the tab.
Each tab keeps its own chatbox text, chips, open history view, deny reason and preview
windows, so switching tabs never carries half-typed text into another chat. The sidebar's
New chat + opens a new tab, and selecting a chat from the sidebar brings up its tab, or
opens one when it has none.

## Layout
Full screen. On startup every tab that was open when the app last closed is reopened in
its order, with the one that was in front coming forward; ids whose chat no longer exists
are skipped, and with nothing left to reopen the newest saved chat opens instead. With
no saved chats the main pane is empty and there is no chatbox until New chat + or Ctrl+N.
- **Left sidebar:** saved chats, with the current unsaved chat pinned above them (a chat is
  saved on its first message). Header: New chat +, the gear Settings button, and a Fake
  button while the fake model is on (see testing.md). Click selects, opening the chat's
  tab when it isn't open. Double-click, right-click or the ... menu renames or deletes;
  delete acts at once, with no confirmation. New and select are never blocked; deleting
  is blocked for a chat that is still working, on any tab. A chat's subagents sit
  directly under it, indented and in the blue-grey, in the order they were started, and
  red while one of its blocks waits for approval, amber while that subagent is working
  (streaming, shell, zap or search), and
  clicking one opens it as its own tab like any chat. Dragging a row up or down reorders
  it: a line marks the slot it would take, drawn where the drop lands among the rows
  that share its parent, and letting go keeps that order. Subagents are reordered only
  among their own parent's subagents, never across parents, and a new chat lands on
  top. The order is saved with the chat (a `sort_order` on the chat file) and survives
  a restart.
- **Main pane:** shows only the latest turn. Top right: Copy reply, Regenerate, Context
  handover, then a weak label reading context: N turns with a record error link to its
  left, separated by a bar. Record error bumps the recorded by hand counter in the error
  stats, for a slip the app did not catch itself. Regenerate asks the model to redo its
  last reply: the turn stays and only its reply is streamed again. It is disabled while the
  app is busy and when there are no turns. Context handover asks the model for a handover
  and, when the plain-text reply comes back, opens a new chat named after this one with
  " - new" on the end and sends the handover there as its first message; it is disabled
  the same way. See turn_flow.md.
  The reply scroll area fills the space above the bottom panel. It follows the
  reply as it streams and keeps following until the user scrolls up; scrolling back
  down puts it back on as soon as the view is within a line of the end, rather than
  needing the exact end, which a growing reply keeps moving away. The wheel scrolls
  this area twice as far per notch as other areas, and a drag selection survives a
  scroll that takes its text out of view.
- **Right column:** one row per turn, scrolled to the newest. An interrupted turn shows a x
  after its number. Clicking a row shows that turn read-only with a Go back button and the
  same context label; the chatbox is hidden meanwhile. The top strip reads go back,
  regenerate, then reset convo to here, regenerate second as in the main pane's top row.
  The newest turn is the exception: clicking it leaves the history view, since the main
  pane already shows it.
### Main pane bottom panel
The panel re-runs the frame when the height it was given no longer matches the height it
drew at, so a change in its content never shows a stale size for a frame.
The two side columns fade into the page background: the left chats column runs from the
panel fill at the top to the page background at the bottom, the right turns column the
other way, from the page background at the top to the panel fill at the bottom.
The model's reply draws a fifteenth larger than the rest of the UI, prose and code
alike, read from the current style so it follows the font size setting. A fenced code
block keeps its own box and monospace font but wraps like prose, since a long line
could only be read by dragging the block sideways. A code block carries a small copy
button labelled copy at its right, above the code, which puts the block's body on the
clipboard. Inline code — a pair of backticks in prose — draws as its own span in the
monospace font on a tinted background, with the ticks removed; a single unmatched tick
draws as ordinary text. The reply's own fenced blocks are still drawn as blocks, so the
only ticks that ever reach the screen literally are unmatched ones.

A special block in the reply — the zap, shell, propose or list marker pair, a websearch
tag pair, a subagent start or talk block, or a deliberate reply block — draws the same
way as a code block, whether its markers sit bare in the reply or the model wrapped
them in a fence. Its head strip carries the kind's name instead of a language, and the
card is tinted a tenth of the kind's accent over the usual card fill, with the head
word in that accent: zap green, shell and propose amber, list in its blue-grey, web
search in its own grey, subagent blocks blue-grey. It carries the same copy button as
any code block.

An egui::Panel::bottom, so the reply area never draws under it. It carries a
minimum height equal to the chatbox's default height, because a panel reuses its
previous height and the scroll area inside it shrinks to whatever it is given, so
the two could settle at nothing. Sizing the floor to the box means the box always
fits and no gap is left under it. The panel's background is the page background, like
the reply area. Top to bottom: red status
line, storage error, shell output (or the running shell), pending block, zap-running
spinner, held note, Stop button (while busy), chatbox. The Stop button lines up with the
chatbox's left edge, a tenth of the dock in from each side.
## Waiting on a subagent
While the chat in front has sent a subagent a message and no deliberate reply has come
back yet, the bottom panel shows a running card reading waiting for subagent N, with
the moving dots, in the subagent blue-grey, beside the zap and search running cards.

## Error stats window
The settings window's error stats button opens a small window listing one row per kind
of model slip (format error, zap error, unreadable block, retry gate
refused, empty reply, failed output, read chain cap, shell error, web search failed,
missing subagent, recorded by hand), the count at the right of each row, highest first, with the total
and the file the counters are saved in under a hairline. Nothing shows until a slip
has been counted.

## Subagents
A subagent has an indented row under its parent in the sidebar; clicking it opens
it as a tab of its own, where you type to it like any chat, and closing that tab
puts it back in the background. Ctrl+S on the parent stops it too. Nothing extra
is drawn for a subagent under the live reply.

## Auto turns
- Reply that was an auto-run read: right-column row reads N (dot) read, dimmed, with a thin
  grey dashed border down its left edge, at a tenth of the faint colour's opacity; the
  history view heading is "Assistant (auto-run read, no approval)".
- User message written by the app: amber line "auto-sent by the app: label" above it in
  the main pane, N (dot) auto-sent in the right column, and in the history view a folded
  row reading "App, auto-sent (label) — click to show" that opens and folds the message on
  click. The reply under it always draws in full. The open state is per turn and lasts
  until the tab is switched away from.
- Auto-run turns have a dashed border.
## Chatbox
- Enter sends. While the app is busy it holds the text instead, in the chatbox's held
  note: the box empties and the text goes out with whatever the app sends to the model
  next. Shift+Enter breaks the line, and Ctrl+Shift+Enter does the same:
  its Ctrl is dropped so the box's own line-break handling sees Shift+Enter.
  The text draws a tenth larger than the UI font size, so it follows the font
  size setting.
  Capped at 450 pt, then scrolls. The box is four fifths of the dock's width, centred,
  filled with a left-to-right fade from the page background to a slightly darker shade,
  clipped to its rounded corners, with no border in any state.
  The button at the bottom-right of the field reads enter with the return arrow. A soft drop shadow behind the
  box, offset left and down, marks its edge at rest: it shows along the left and the
  bottom, and not on the right.
- A single paste of 1000 characters or more becomes a chip instead of going into the
  text. Chips sit at the top of the chatbox; the box grows to fit them.
  A paste is cut at its last visible character, so trailing blank lines are dropped
  before the length is checked, and a paste that goes into the text is followed by one
  line break. A paste with nothing visible in it is ignored.
  Each shows "pasted N chars" with a small x. Click a chip to preview the full text in a
  window; click x to remove it. Chips are cleared on send, New chat, select chat, and
  delete current chat.
- After a message with chips is sent, the chips display top-right above the typed
  message in the main pane and in the history view. Clicking one still opens the preview.
  The full chip bodies are prepended to the typed text when the request is built.
- Focus: Ctrl+F, and automatically after Approve, Deny (once the reason box has sent),
  Dismiss, Send to model, Stop, and Enter/Ctrl+Space in the reason box.
- Not built: large pastes becoming attachment chips (threshold in decisions.md).

## Held note
Text and pastes held to ride along with a result draw in the bottom panel above the Stop
button: a framed box with the caption "will be sent with the next result", the typed
text, one "pasted N chars" line per held chip, and a small x. Enter while the tab is busy
holds both, so a big paste made during a stream goes out with the same result as the text
typed beside it instead of waiting for the next message. The x puts the text and the chips
back in the composer and drops the note. It is visible the whole time it
is held, so it can't go somewhere the user didn't expect. Enter or the send button on an
empty chatbox while the app is idle and no result is waiting sends the held note and its
chips as the message itself; with a pending block, a finished shell output or a held zap
report on screen it does nothing, since those are results the note rides along with.
## Pending block
When a block arrives while the window doesn't have the focus, a popup box says the harness
is waiting; when exactly it fires is in turn_flow.md.

A pending block is saved with its chat the moment it arrives, so closing the app while one
is waiting does not lose it: on restart it draws again, header and footer included, as if
the model had just sent it. Nothing runs on restore — a shell block still waits for
Approve, and a zap block is only sent to zapgui when Approved.

A framed box with an opaque fill tinted to its accent: Zap blue, Shell amber, Web search
a paler blue. 1.5 px accent stroke. Title row is the spaced capitals every block head uses,
tinted to the accent. Zap reads larger than the rest (1.35 times the body size, the one
scale in pending.rs) since it names a block the user acts on. Shell draws the shell.png
terminal icon alone at 32 pt, with no word beside it. Body
is monospace, wrapped. Bodies over 12 lines scroll in an area capped at 180 pt; shorter
ones draw as a plain label. A shell block's body breaks a new line at each &&, ||
and | outside quotes, with the operator left at the end of the line it closes, so a
chained command reads one step per line; what runs is the body unchanged.
Below the body, a right-aligned row has Approve and Deny. Clicking Deny (or pressing Esc
on the pending block) swaps the buttons for an inline reason box: "Reason (optional):"
plus a single-line text field. Ctrl+Space or Enter sends denied, not run. reason: <reason>,
or bare denied, not run when the box is empty. Esc cancels back to Approve/Deny.
## Held zap report
A zap result that came back as denied, cancelled or timed out is not sent to the model
on arrival. It waits in a tinted box in the bottom panel, above the shell output, with
the report in monospace and a one-line Reason (optional) field under it. The field takes
the caret as the box appears. Enter, Ctrl+Space or Send sends the report with the reason
after it as a separate paragraph; Dismiss, or Esc, sends it with no reason. The typed note
is cleared either way. The box lives in memory only, like the shell output, and is cleared
on send, New chat, chat select and deleting the current chat.
## Web search
While a search is out, the bottom panel shows a spinner with "searching the web...". It
keeps the chat busy: the Stop button is there, and Stop drops the search. A failure draws
in the red status line above everything else and nothing is sent to the model.
## Shell output
Two states. Running: the group reads "shell running" with a spinner and "Esc to interrupt"
on the right, with live output streaming into a scroll area capped at 180 pt, stuck to the
bottom. Done: exit code, stdout and stderr in the same capped scroll area, plus Send to
model and Dismiss buttons.
## Thinking display
Reasoning chunks arrive on the stream before the answer. They collect in a buffer, and
the display shows one snippet at a time, replaced about every 1.5 s regardless of network
speed. Once the answer starts arriving, the buffer is flushed so the final snippet is
visible even if the timer had not fired. Cleared on every send, Stop, and chat change.
Shown above the reply, as a dashed box. It holds a spaced "thinking" label at the same
small size and faint grey as the clock beside it, and while reasoning is coming in the
current snippet sits under the label in dim italic. The label's letters light amber one at a time in turn while reasoning
is still arriving, so the word itself says the stream is alive; once reasoning is over
(content started, Stop, or a failed stream) the label is plain. Inside the box, beside
the label, a faint line shows how long it has been thinking, reading for 12s and
updated live (minutes and hours read 2m 05s, 1h 02m). The clock starts at the first
reasoning chunk. The whole box is one click area: clicking it opens
a window with a frozen snapshot of the full reasoning trace as it stood at the moment
of the click; the model keeps thinking in the background, the snapshot does not
update. On hover the label brightens and the cursor switches to a pointing hand. The
section clears on the next send or chat change.
## Keyboard
| Key | Action |
|---|---|
| Enter | Send (in the chatbox); while the app is busy, hold the text instead of sending it; on an empty chatbox while idle, send the held note, if any; also sends the deny reason when the reason box is open |
| Ctrl+Shift+Space | Approve the pending block and send a shell block's output to the model as soon as it finishes, with no Send to model click. Ignored while the deny reason box is open |
| Ctrl+Space | On a held zap report: send it with the reason. In the deny reason box: send the deny. Else approve the pending block; else send pending shell output; else send continue |
| Esc | In the deny reason box: cancel. On a held zap report: send it without a reason. Else a pending block: open the reason box. Else a running shell: interrupt. Else dismiss shell output |
| Ctrl+S | Stop (interrupts streaming, a running shell, or a running zap chain) |
| Ctrl+Alt+Space | Close the tab in front, the same as its x. A tab that is still working stays open |
| Ctrl+F | Focus the chatbox (leaves an old-turn view) |
| F2 | Rename the chat in front, in its sidebar row, the same field a double-click opens. Ignored while a rename is already open |
| Ctrl+W | Send [rephrase]: the model redoes its last reply in plainer words |
| Ctrl+E | Send [one thing at a time]: the model says one thing at a time from then on |
| Ctrl+R | Send [context]: tells the model the user doesn't have context for what it's talking about |
| Ctrl+N | New chat, on any tab and while it is busy |
| Ctrl+1 to Ctrl+5 | Bring the tab in that position forward, when there is one |
## Scroll areas
Every scroll area has an explicit id_salt (egui's debug-build ID-clash warning otherwise)
and a height cap, so a runaway piece of content is at worst slightly ugly, not a broken
layout. Caps: pending body 180 pt, shell output 180 pt, chatbox 450 pt, status line 80 pt.
bottom panel above the chatbox 600 pt, sidebar chat list 600 pt, settings window 500 pt,
Fake triggers list 400 pt. The turn list sticks to the bottom. New UI that can grow with
content gets a cap too.