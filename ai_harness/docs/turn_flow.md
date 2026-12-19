# Turn flow
The model does one thing at a time. Each turn is based on the actual result of the
previous one. Everything the app sends back (zap report, denial, shell output, correction,
"continue") is a plain user message in the next turn.
## Text-only reply
The chain stops and waits. The user types a reply or presses Continue (Ctrl+Space with
nothing pending), which sends "continue".
## Held note
Text typed while the app is busy goes into the chat's approval note instead of being
dropped: Enter in the chatbox holds it and clears the box, without stopping the stream and
without starting a request. A big paste waiting in the composer is held with it as a chip,
so the paste and the text go out together. The note is appended to whatever the app sends to the model
next, after the result itself. Every send goes through the one place that appends it, so
a zap report, a zap error report, a shell output, a format correction, a reasoning-forward,
a read result and a manual send all carry it, and none can add it twice.
## Held note as a message
Enter or the send button on an empty chatbox with the tab in front idle sends the held note
and its chips as the message itself (`Controller::send_held_note`), since nothing is
coming that they could ride along with. It refuses and leaves the note held while the chat
is busy or a pending block, a finished shell output or a held zap report is waiting: each
of those is a result the note rides along with. The send goes through `send_internal`
like any other, so taking the note happens after its checks and a send that never starts
leaves it held.

A manual send while a note is held carries it too, since that is whatever gets sent next.
Denying a block does not carry the note: typing in the reason box goes into the reason.

The note survives a stop, a dismissed shell output and a failed send, because none of them
is a send. When the model's turn ends with plain text and nothing goes out, the note stays
in the bottom panel with its x, which puts it back in the chatbox.

## Zap read
- Auto-runs with no approval. Read or edit is decided by reply.rs is_read.
- The read itself runs inside the harness, not in zapgui. See zap_integration.md.
- The report goes straight back and the next reply arrives automatically. The turn is
  marked auto.
- **Cap: 35 reads in a row** (requests, not files). The 36th is not run; a red message
  shows and the chain waits. Continue lets it go on.
- Resets on a non-read reply, any user message (including Continue and deny), and
  new/select/delete chat.
## Zap edit (not a read)
0. The block is checked before the user sees it. If the harness's chain parser can't read
   it, it isn't shown: it goes back to the model as a zap error report (counted by the
   same 3-in-a-row cap), because a block only the model can fix should not be a decision
   for the user. The harness's parser is narrower than zapgui's on purpose, so this is a
   three-way answer, not "invalid": auto-run, ask, or unparseable.
1. The app shows the pending block, and saves it with the chat. Closing the app here does
   not lose it; it draws again on the next start and runs nothing until Approved.
2. **Approve:** it runs through zapgui and the report (success or error) goes back
   automatically.
   - On a zap error the report is sent back automatically. The model's next zap block then
     auto-runs without harness approval, because zapgui still shows the diff, so the
     second review gate does the work. Only zap blocks get this; a shell block after a
     zap error still goes through normal approval.
   - **Cap: 3 zap errors in a row** *(default)*. The 3rd is not sent; a red message shows
     and the chain waits. Resets on a successful report and on any user message.
   - **Retry first.** Until the model answers an error report with a zap block that
     starts with retry, or with the text skipping retry deliberately above or below the
     block, any other zap edit is refused: it is not shown and goes straight back to the
     model as a zap error report (same cap) with a message naming both ways out and the
     retry shape. It is asked for only on an edit chain (create, replace, overwrite,
     append, delete, zapmv, mkdir, rmdir, chmod, rename, astgrep): retry can't rebuild
     a cd/cargo/run chain and last is not a chain at all, so those go through without
     the skip phrase. The flag itself is raised only when zapgui kept a retry record
     for the failed chain, a Failed report starting "zap: nothing was written."; after
     a parse error, an empty chain or a socket failure there is nothing to retry, so
     the model may resend the chain. It holds through a read in between, and clears
     when the model retries, skips, gets a non-error report, or the user sends a
     message.
   - **The retry hint.** When an error report names failed steps (step 2 of 4 (...)),
     zapgui appends a To fix paragraph spelling out the retry shape only for chains
     longer than three steps. The harness appends that same paragraph to any error
     report that names steps and lacks it, so a short chain's failure says how to
     retry too. When zapgui named the record (a zap-retry:<id> line, see
     zap_integration.md), the hint's example carries `retry @<id>`, and a bare retry
     the model writes gets that id inserted after the word retry.
3. **Deny:** opens an inline reason box in the pending block. Ctrl+Space or Enter sends
   denied, not run. reason: <reason> (or bare denied, not run if the box is empty).
   Esc cancels the box back to Approve/Deny.
4. Approved blocks also pass through zapgui's own review window. Closing that window
   comes back as cancelled (or timed out), and zapgui's own Deny comes back as denied.
   Both, like a harness Deny, are held instead of sent, so the user gets a reason box
   before the model hears about it. See the held zap report in ui.md. This is the only
   path where a zap error report is counted differently: denied, cancelled and timed out
   are decisions, not errors, so none of them touch the zap error cap.
The next reply may be another command. It still needs approval unless it is a read.
## Shell block
Pre-approved commands in the current chat skip the pending block and run immediately;
their output is auto-sent. Everything else follows the steps below.
1. The app shows the pending block, and saves it with the chat, so closing the app here
   doesn't lose it. Each block starts with its own cd and runs as a fresh process, so the
   preview shows where it runs.
2. **Approve:** it runs. Output streams live into the shell-output panel; the panel reads
   "shell running" with a spinner and "Esc to interrupt" until the process exits.
3. **Interrupt:** while running, Esc or Ctrl+S sends SIGINT to the shell's process group
   (what Ctrl+C does in a terminal). Output produced so far stays visible.
4. Once the process exits, the panel shows the exit code plus stdout and stderr, with
   Send to model and Dismiss buttons.
5. The model does **not** see the output automatically. The user sends it (Ctrl+Space or
   Send to model), dismisses it (Esc), or types their own message.
6. Never retried automatically.
7. **Deny:** same as zap.
8. No timeout, no output-size cap. A runaway command is interrupted by the user (Esc or
   Ctrl+S). Huge output stays in the panel until the user sends or dismisses it.

## Pre-approved commands
A chat can carry a list of exact shell commands the user has pre-approved. The list lives
on the Chat, persists with it across restarts, and is per-chat. It is never shared between
chats.

The model proposes one command at a time with a propose block; approving it adds the
command to the list. The user removes entries any time from a manage UI in the main pane.

Propose. The model sends one propose-pre-approval block per command. The block body is
the exact shell command to pre-approve. The app shows it in the same pending UI as zap and
shell: title "Pre-approve", body is the command, Approve and Deny with the usual reason
box. Approve adds the command to the current chat's list and sends the model the message
"pre-approved". If the command is already in the list, the app sends "already approved"
instead of adding it again. Deny sends "pre-approval denied" (with the reason when the
box was used).

List. The model sends one list-pre-approvals block. The app replies with the exact
commands currently on the chat, one per line, or "none".

Run. The model sends a normal shell block. The app trims outer whitespace from the command
and looks for a byte-exact match in the current chat's list (no substring, no case
folding). Match: the block runs and its output auto-sends as the next user message (the
shell output panel is skipped). No match: the block goes through normal shell approval.
No cap on how many auto-approved runs fire in a row.

## Websearch block
The body is a research prompt the model wrote. Tavily searches the web with it and
returns an answer; the answer comes back to the model as a plain user message, labelled
"web search" in the turn list.

1. The block waits like any other: the prompt is shown in the pending block under the
   title "Web search", with Approve and Deny and the usual reason box. Approving it is
   what spends a search.
2. **Approve:** the search starts. The chat counts as busy while it runs, so nothing
   else can be sent on it, and a spinner says "searching the web...".
3. On success the answer is auto-sent. The next reply arrives automatically.
4. On failure the reason is shown in red in the chat and nothing is sent. The retry
   schedule applies (see decisions.md), so one approval can cost more than one request.
5. **Stop** drops the search; its answer, if it still arrives, is thrown away.
6. No cap.
7. **Deny:** same as zap. A denied or failed search leaves the model waiting on the user.

The key is the Tavily one from the settings window. With no key set, approving shows
"no Tavily API key set" instead of searching.

## Subagents

A subagent is a chat the model starts and talks to, one of its own with fresh
history. Its system prompt gets an extra section, appended by the app (not in
the prompt file), saying that everything it receives comes from the orchestrator
and that its plain-text reply is what reaches the orchestrator. It shows as an indented row under its parent in the sidebar, and
clicking that row opens it as a tab where you type to it like any chat; closing
that tab returns it to the background. <subagent start N> with the task inside starts
it, under the chat that wrote the block; starting a number that already exists
sends it the task instead. <subagent talk N> sends it another message, and talking
to a number that doesn't exist sends the parent "no subagent N" back as an app
message. A subagent runs the same turn flow as any chat: blocks it writes wait
for the user's approval like any other, reads auto-run, and its replies are saved
on its own chat file. The parent model reaches it only with talk blocks, and the
user reaches it through its sidebar row; a subagent a parent starts can start
subagents of its own. After a start or talk block is sent the parent is told
as an app message (labelled "subagent N started" or "subagent N sent") that the
message went out, so its turn carries on automatically instead of ending on
the block and waiting for the user. A talk block that arrives while the subagent is mid-turn
waits in the controller queue and is sent when its turn ends. While a parent
is waiting on a subagent's reply (a start or a talk block puts it there),
the bottom panel shows a running "waiting for subagent N" card, which clears
when the subagent's reply reaches the parent, the subagent hits a cap, or the
subagent is stopped. When a parent that is still waiting on a subagent replies
with plain text, the app does not take it as the final answer: it auto-sends the
model the message "do you want to continue work? if yes continue otherwise just
answer no", followed by a blank line and the tag AUTOMATIC RESPONSE SO YOU CAN
CONTINUE WORK AFTER SUBAGENT TALKS TO YOU so the model knows the message is the
app's and not the user speaking (labelled "continue check" in the turn list). An
answer starting with no means the
text before the question is the answer: the question turn is dropped so the
earlier text stays on screen, the parent stops counting as waiting on the
subagent, and its tab waits on the user with the usual red mark and popup. Any
other answer means carry on: the question turn is dropped, the earlier text
stays as the displayed reply, and the parent keeps waiting on the subagent, with
no red mark and no popup. There is no cap on how many times this is asked,
because each reply gets at most one question and a yes leaves nothing more to
send. A chat waiting on a subagent is still working: the subagent's reply comes
back and starts the parent's next turn on its own.
A subagent awaited by its parent gets no waiting-on-the-user mark on its tab.
The same goes for a subagent that hits any cap (format errors,
empty replies, failed output, read chain, zap errors) and would otherwise say
it is waiting for the user: the parent is sent an app message naming the
reason and telling it to decide what to do, and the parent can send the
subagent another talk block or carry on without it. A subagent is never the
user's to unstick.

A subagent's finished reply reaches the parent as a user message labelled
"subagent N": the text of its deliberate reply sections when it wrote any
(see reply_format.md), otherwise its whole plain text with the markers
stripped. A reply that is a command block sends nothing, so the parent hears
from it only when it writes text. If the parent is still streaming, the message
waits in the controller's inbox and goes out as soon as its stream ends. Only a
reply that parsed is delivered: a format error is asked for again and nothing
is sent for it. If the user typed into the subagent's own tab, the next message
the subagent sends its parent starts with "user said: <what the user typed>"
and a --- line, once; messages after it are plain. Every message from a
subagent starts with a SUBAGENT N: header line so the parent can tell it from
its own user's message.

Ctrl+S stops the tab in front and every subagent under it, however deep. Closing
or deleting a chat that has a working subagent is refused, the same as a working
chat; deleting a chat deletes its subagent chats on disk too.

## Waiting popup
When a block becomes pending and the user can't already see it — the window does not have
the keyboard focus, or the chat it belongs to is not the tab in front — the
harness spawns ~/.local/bin/ai_harness_popup with one line: a zap block, a shell command
or a pre-approval, whichever is waiting. The same happens when a zap denial, cancellation
or timeout is held for a reason, since the user has to come back to type one, and when a
plain-text reply ends a turn, since that leaves the chat waiting on the user with nothing
on screen to say so. One popup per turn end. The focus is
read from egui each frame, so the check is against the window as it stood at that moment.
Nothing pops while the window is focused and that chat is the tab in front, where the
pending block is already on screen,
and nothing pops on a block restored from disk: only an arrival counts. The spawn is
detached and its failure is logged, never sent to the model.
## Format errors
Nothing runs. The app sends "Format error: <reason>. One block per message, and no text
alongside a block. Resend." **Cap: 3 in a row**, then a red message and the chain waits.
Resets on any valid reply and any user message.

## Model-output failures
Format errors, failed outputs and unparseable zap blocks are logged and, when the reply
took under 10 seconds, re-streamed instead of corrected. Empty replies are only logged
and still reasoning-forwarded. Details in failures.md.

## Memory file
Each chat tree has one markdown file, `<data>/ai_harness/memory/<root chat id>.md`, shared
by the chat and all its subagents. The app tells the model its path in an app-appended
section of the system prompt ("## Memory"): read it with a zap read block, write it with a
zap edit block. The file is created empty when a chat's first request is built. The memory
folder is whitelisted in code, in both the harness's chain verdict and zapgui, so writes to
it auto-run with no approval window. The model is expected to update it as it works;
nothing forces or checks that it does.

## Failed output
A reply that carries the opener of the model's tool-call syntax is not an answer. It is
the model's own plumbing leaking into the text, and nothing of it is kept: the reply is
cleared from the turn, the parser never sees it, and the chat does not stop there.

The app sends one message back in its place, holding the reasoning the model produced
before the garbage:

failed output was generated, so it was thrown away. here's what thought process of yours
was preserved: [reasoning]. Do not respond to this message directly; answer my previous
message again.

The message is auto-sent and labelled "failed output forwarded" in the turn list, so the
thought is not lost with the text it was attached to and the next reply is generated from
it. A failed output with no reasoning in it before it sends an empty pair of brackets.

**Cap: 2 in a row**, shared with the empty-reply counter, since both mean the reply
carried nothing usable. At the cap a red message names it and the chain waits. The counter
resets on a reply that carried text, the same as an empty reply does.

## Stop
Aborts the in-flight request, ignores the result of a running zap chain (the chain itself
still runs in zapgui), and sends SIGINT to any running shell (same as Ctrl+C). The partial
reply is saved on the turn (interrupted = true), so history carries exactly what the model
had produced when it was cut. The turn list shows a x after the turn number. The chatbox
focuses. A held note is left alone: stopping is not a send.
## Regenerate
The Regenerate button in the main pane asks for the last reply again. The last turn stays
where it is and keeps the user message it answered; its reply is cleared and streamed in
again, so the history the model is sent is the same up to that point and the turn count
does not grow. It does nothing while the app is busy. A held note is left alone: nothing is
being sent that it could ride along with.

## Context handover
The Context handover button in the main pane's top row sends one app-written user
message labelled "context handover request": it asks the model for a handover to paste
into a fresh chat — what work is left, what is hard to learn by itself, and which files
the fresh chat should read first. The ask is plain text only. The reply is saved as a
turn like any other. When a plain-text reply
comes back (not a format error), the app opens a new chat named after the
current one with " - new" on the end, in a tab of its own in front, and sends the
handover there as its first message, labelled "context handover". The old chat's
subagents move under the new chat, so the new chat keeps them: their parent is the new
chat's id, their sidebar rows sit under it and the model reaches them by their numbers
as before; a deliberate reply or a parent-awaiting mark still in flight for the old
chat goes to the new one. A message a subagent has already been sent and is working on
stays with that subagent. The ask's own turn
stays in the old chat. It does nothing while the
app is busy and when there are no turns. A held note, if any, rides along with the ask
like with any send.

## Continue
Sends "continue" and resets every counter.
## Counters
| Counter | Cap | Resets on |
|---|---|---|
| Reads in a row | 20 | non-read reply, any user message, chat change |
| Zap errors in a row | 3 *(default)* | successful report, any user message |
| Format errors in a row | 3 | any valid reply, any user message |

## Subagent chats on disk

A subagent's chat has the parent's id in parent and its own number in
subagent_id, and is saved like any chat. The sidebar shows it as an indented row
under its parent; opening a parent's tab loads its saved subagents into memory,
and deleting the parent deletes its subagents on disk and closes their tabs.