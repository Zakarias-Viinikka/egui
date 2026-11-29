# Start here
Last updated: 2026-11-29

Read in this order: docs/spec.md, docs/architecture.md,
docs/reply_format.md, docs/chain_grammar.md, docs/commands.md,
docs/review_ui.md, docs/diff_viewer.md, docs/config.md,
docs/file_trust.md, docs/protected_files.md, docs/retry.md,
docs/status.md, docs/todo.md. Old sessions are in docs/status_archive.md;
that file is history, not current behaviour.

## What zap is
zapgui and zapcli. zapgui is a diff reviewer, hidden at startup until
something needs your eyes. zapcli is a fake terminal an AI talks to.
They talk over a Unix socket. Together they let an AI edit code and
run commands while you review every write before it lands. docs/spec.md
has the user-facing picture, docs/architecture.md the internals.

## Rules that bite
- Don't cargo update. Don't change the egui version; the one patch in
  egui-src depends on the pinned source of the exact version.
- Chain writes need an absolute path or ~/. Forgets are silent
  wrong-folder bugs when the AI has no reliable picture of the cwd.
- Don't skip the hidden check. Any verb whose path argument can be
  hidden must call config.hidden.refusal(path).
- Don't let a protected file auto-apply or ride along. A chain that
  touches one protected file and one other fails. See
  docs/protected_files.md.
- Read egui-src/crates/eframe/src/native/epi_integration.rs only if
  you are working on the flash-at-startup patch. There is one function
  patched there; everything else in egui-src is stock.
- The Ctrl+C section in docs/architecture.md is a landmine. Read it
  before touching a shortcut.
- Docs use backticks for inline code and chain markers. That is fine
  here because these docs are read by an AI, not pasted into a chain.
  When pasting a chain, marker lines that are content still need the
  extra at-sign (@@end for a literal @end).

## Diagnosing a hang
zapgui keeps a log at `~/.config/zap/zapgui.log` (or under
`XDG_CONFIG_HOME`). It rotates to `zapgui.log.1` once at startup when it
passes 512 KB. A request that never answers is usually visible there: the
listener logs the frame kind, the retry handler logs its parsed arguments
and the built step count, and `stash_and_report` logs the stashing, the
wait and the outcome. A handler that logged its outcome but whose client
never came back points at the client's frame loop, not at zapgui.

## How the docs stay current
Each session that changes behaviour updates docs/status.md with a
dated entry at the top. The status log keeps roughly the last 12
entries. When it grows past that, move the oldest to
docs/status_archive.md. A session that changes the shape of a
subsystem also updates the topical doc.

docs/ is per topic. If you cannot say which file a piece of new
information belongs to, do not create a new file; find the one it
edits.

## How work happens
- One step of the plan at a time. Talk the design through first. Write
  code only when told.
- A step in a zap chain is all-or-nothing. A chain that fails partway
  is not written at all.
- Tests go in the same chain as the edit when they exercise the same
  thing. A test that needs a built binary tests after.
- Build with ~/ProgStuff/egui/zap/build_both.sh. From the zap root,
  c b and c b r both run that script: it builds zapgui, zapcli and
  fading_popup in release, installs them, and restarts zapgui. c t and
  c c run tests and check across all three workspaces. local_cargo.sh
  recognizes the short forms; anything else is passed to cargo.
