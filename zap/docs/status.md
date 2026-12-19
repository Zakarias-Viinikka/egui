# status
Last updated: 2026-12-19

## Current state
zap's main shape is built. Chains parse and play forward in memory,
write all-or-nothing, and go to review unless whitelisted. Runs
stream their output. Retry rebuilds from the last review. Whitelist,
hidden, extensions and protected files are all live and editable from
the menu. zapgui classifies every reply so a client can act on the
outcome without parsing English. rg searches from zapcli with a
whitelisted flag set and a fixed command order. read reads line
ranges out of text files. t prints a filtered tree. astgrep renames
Rust, JavaScript, TypeScript, HTML tag names, and CSS class names.
The 18-step implementation plan
(artifacts/implementation_plan_2026-10-16.md) and the two later
batches (31, 32) are complete.

## What still needs building
See docs/todo.md. Two open items: retry should say "retry by
running retry ID" so retries are not gated to the last review; and
CSS class rename via astgrep does not reach HTML class attributes.

## Log

### 2026-12-19 - no clipboard copy for non-zapcli clients
zapgui now asks the kernel who connected: SO_PEERCRED on the
accepted socket gives the pid, /proc/<pid>/exe names the binary.
If the peer is not zapcli, the connection thread is marked, and
clipboard::write returns Ok without calling xclip. That covers every
error sentence, whitelisted report, retry message and run summary
written on the handler thread. The three copies in the review
window's confirm, deny and failure paths happen later on the UI
thread, so Chain carries a no_clipboard flag set from the mark when
it is stashed and kept across an edit-title replan; those sites skip
the copy when it is set. The retry-failure popup drops its copied
suffix when the thread is marked, so it does not claim a copy that
did not happen. A peer check failure counts as not zapcli.

### 2026-11-30 - the note field moves into the button row
The review window's note field had a strip of its own between the diff
and the buttons, which shortened the diff by its height and read as a
bar across the window. It now sits in the button row, to the left of
the buttons, and the diff runs down to the row as it did before the
field existed. The buttons stay centred on the viewer, so the field
takes whatever room is left of them, less two gaps; under 160 pt it is
left out instead of drawing as a sliver. It also sets its own background
and text colour, since the theme's TextEdit fill is nearly black and the
old field stood out as a light bar. See docs/review_ui.md.

### 2026-11-29 - zapgui keeps a log
zapgui had no logging at all, so a request that stalled left nothing
behind: the caller saw a hanging stream and there was no way to tell
which step it had reached. app_core/src/log.rs now appends
`[spot] message` lines with a millisecond timestamp to
`<config>/zapgui.log` (the zap config folder, so
`~/.config/zap/zapgui.log`), falling back to stderr if the folder can't
be written. Rotation happens once at startup, before the listener is
spawned: a log past 512 KB is renamed to `zapgui.log.1`, replacing any
older one. Nothing truncates mid-run, so rotation can't race a write.

Instrumented: the listener (connection accepted, frame kind, retry
entry and return), the retry handler (parsed args, build failure, step
count), `stash_and_report` (stashing, waiting, the outcome), and the
UI's pending-changed branch including the ask for visible and focus.

This is what found the retry hang. The zap side was right — the handler
returned at once — but the client sat waiting, because it only knew
how to read reply frames and a retry report arrives as stream frames.

### 2026-11-29 - retry holds its socket open
A retry now keeps its connection open through the review window and
writes the outcome when the reviewer decides, the way a chain does. It
used to queue the chain and answer "queued" immediately, which left the
chain in the pending slot with no notify channel: approving or denying
did nothing, and the client got an empty successful reply instead of a
report. The queue-wait-report tail moved out of `handle_chain` into
`stash_and_report`, used by both. `listener` sends a `retry` request to
`handle_retry_stream` before it reaches `route`, and `route` refuses a
retry outright so the old path can't come back. The text-side retry
functions are deleted. See docs/retry.md.

`c b` and `c b r` in the zap root now run `build_both.sh`; `c t` and
`c c` still cover the three workspaces. See FIRST_FILE_TO_READ.md.

### 2026-11-15 - reply classification
Every zapgui reply now carries a category on the wire alongside the
body. Chain outcomes: Applied, Partial, Whitelisted, Denied, Failed,
ParseError, Cancelled, Timedout. Single-shot replies: Ok, Error. The
body is byte-identical to what it was before; the category is a byte
on the frame, not a prefix in the text. zapcli keeps the category and
picks a terminal colour from it. The clipboard is untouched. A match
on ReplyKind with no wildcard forces each new category to be handled
at every reply site. See docs/reply_format.md.

### 2026-11-15 - docs reorganisation
zap's docs are now in the same shape as ai_harness: one
FIRST_FILE_TO_READ.md at the root, everything else under docs/ with
one file per topic. The old root-level README, cheat sheet, review
UI, retry, file trust, protected files, contact and notes files are
gone; their content is in docs/.

### 2026-11-28 - rg, read, t
rg is flag-aware with a whitelist, multi-path, at-or-below-cwd
paths, and a bracketed trailer. The RgRun payload is the raw
post-split tokens; both zapcli and zapgui run the shared planner in
zap_wire::rg_args. Forced command order: --no-config, forced flags,
whitelist flags, hidden-set globs after every user -g, then
--regexp per pattern, --, and the cwd-relative paths. Format-aware
post-filter on --null output. Users must name an absolute path (or
one below cwd); outside-cwd and symlink-in-the-way are refused with
their own messages.
read <path>... [A:B] reads line ranges with a numbered gutter. The
range token may appear anywhere among the arguments; one range only;
1-based inclusive; A:B, A:, :B and A:A valid. Streaming single pass
per file; lines past the end clamped; start past the end is an
error. Binary refused, same as head. Peek-and-copy.
t [<path>] prints a filtered tree, skipping the same folder names
the user's shell t skips plus anything hidden.
Hidden path entries under cwd are passed to rg as --glob exclusions
before it runs. Belt-and-suspenders filter is now format-aware
(drops --null-formatted entries whose leading path is still hidden).

### Earlier sessions
See docs/status_archive.md.
