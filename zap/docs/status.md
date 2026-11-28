# status
Last updated: 2026-11-15

## Current state
zap's main shape is built. Chains parse and play forward in memory,
write all-or-nothing, and go to review unless whitelisted. Runs
stream their output. Retry rebuilds from the last review. Whitelist,
hidden, extensions and protected files are all live and editable from
the menu. zapgui classifies every reply so a client can act on the
outcome without parsing English. The 18-step implementation plan
(artifacts/implementation_plan_2026-10-16.md) and the two later
batches (31, 32) are complete.

## What still needs building
See docs/todo.md. Highlights there: rg-style search from zapcli, git
read-only, fzf pickers, astgrep extended to non-Rust files, the
replace-line visual refactor, copy-path-in-viewer, a few retry and
preview improvements, overwrite-missing offering create on y.

## Log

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

### Earlier sessions
See docs/status_archive.md.
