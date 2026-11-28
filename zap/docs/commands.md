# commands
Last updated: 2026-11-15

Everything zapcli accepts. Dispatch lives in
zapcli/app_core/src/command_router/mod.rs; one file per built-in verb
under core_commands/.

## Reading
cat <path> [<path>...] reads files and copies them to the clipboard as
one blob, with a path header line before each file. Quotes cover
spaces. A missing file gets an error plus a listing of the nearest
existing parent folder.

head [-n N] <path> [<path>...] shows the first N lines (default 10).
Output is peek: it renders violet and copy skips it; the same text goes
on the clipboard.

tail [-n N] <path> [<path>...] shows the last N lines. Same peek-and-copy
behaviour as head.

wc <path> [<path>...] shows byte, word and line counts. Peek only, no
copy.

ls [<path>] lists a folder, 1000-entry cap. Copies the listing to the
clipboard; the scrollback shows it in violet and marks it skip_copy so
a later copy does not repeat it.

cd <folder> changes the working folder. Absolute or tilde-slash.
Anything containing &&, ; or | is refused with: cd: shell operators are
not supported; give cd one folder.

## Memory and scrollback
last [<path>] shows the last change zapgui made to that file (or the
most recent), as a unified diff plus the current contents. Peek and
copy.

error asks zapgui to retry the last failed clipboard copy.

retry [<n>...] rebuilds the last review's unapplied steps as a new
pending chain. See docs/retry.md.

copy copies the scrollback, skipping peek lines. copy all includes
them.

## App
s or settings opens the settings file.

whitelist opens zapgui's menu: whitelisted folders, hidden files,
allowed extensions, protected files.

help prints the built-in command list.

cl, cls, clear empty the scrollback.

exit or quit closes zapcli.

## Sending to zapgui
zap <text> forwards a raw request. Used for request shapes the named
commands don't cover.

A paste whose first word is a chain verb goes through the parser first,
then to zapgui on success. See docs/chain_grammar.md.

## Searching
rg <pattern> [<path>] runs ripgrep in the current folder (or the
given path), returning matches. Output is a plain blob of
path:line:text lines, and the same blob is copied to the clipboard.
No review: it is read-only. Hidden paths in hidden.txt are passed to
rg as --glob exclusions, so rg does not open them. A result on a
hidden path could only arrive through a symlink, and a belt-and-
suspenders filter drops those too.

Entered as one command with one or two arguments. No shell operators,
no flags. If you need flags, ask for them to be added.

## Running
cargo <args> runs cargo in the current folder, streaming output into
the bottom pane. The allow-list is zap_wire::cargo_gate: build, check,
run, test, bench, clippy, doc, clean, tree, version, plus short forms
b, c, d, r, t. fmt only with --check. Refused: install, publish and
other write verbs; --config, --manifest-path, --target-dir, -Z...;
toolchains other than stable, beta, nightly.

run <file> [<args>...] runs a single file. Only as a chain's last step
or as a standalone command gated by run-trust. The file is
canonicalized and its content hash matched against the last approval
for (path, args). A first-time invocation shows the surface review.

## Chain verbs
Handled by the chain parser, not the standalone dispatch: create,
replace, overwrite, append, delete, zapmv, mkdir, rmdir, chmod, rename,
astgrep rename. Inside a chain, cd and cargo or run are allowed as a
directive and a terminal effect respectively. See docs/chain_grammar.md.

## Repair
A chain that fails to parse may come back with a proposed fix. Typing
y on its own re-sends the corrected chain. Any other non-empty input
drops the offer.

## Refusals
rm prints: use delete. mv prints: use zapmv. Any unknown first word
prints: unknown command: <verb>.

## Adding a command
Create zapcli/app_core/src/command_router/core_commands/<name>.rs.
Write pub fn run(args: &[&str], session: &Session) -> Outcome. Add it
to core_commands/mod.rs and a match arm in command_router/mod.rs.
Return Vec<Line> in Outcome::Print with a LineStyle per line.
