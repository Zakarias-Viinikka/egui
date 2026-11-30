# commands
Last updated: 2026-11-28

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

read <path> [<path>...] [A:B] reads lines from one or more files with
a numbered gutter. The range token may be first, middle or last; it is
1-based and inclusive, and A:B, A:, :B and A:A are all valid. Exactly
one range is allowed. No range means the whole file. Lines beyond the
end are clamped; a start past the end is an error. Body lines are
`N: text` with N right-aligned to the width of the largest line number
shown for that file. Headers name the range and the file's total.
Lines longer than 4000 chars are truncated. Capped at 2000 output
lines per call; the truncation note names any files that were not
read. Binary files are refused, same as head. Output is peek-and-copy
like head. For context around a pattern, use `rg -C N`.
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
rg [<flags>] <pattern> <path> [<path>...] runs ripgrep and returns
matches. Read-only, no review.

Flags are whitelisted: -i/-s/-S/-w/-x/-F/-v/-U, --hidden, --no-ignore,
-l/-c (mutually exclusive), -e (repeatable), -A/-B/-C/-m (numbers),
-t/-T (type names), -g (globs, repeatable, order preserved). -r/-R
and -E are refused with their own hints. Anything else is refused
with the supported list. -n/-H/--no-heading are accepted and ignored
because they are forced anyway.

If -e is given, every positional is a path. Otherwise the first
positional is the pattern and the remaining ones are read from the
end backwards, collecting path-ish tokens (hidden, or contains "/",
or exists relative to cwd). Everything before that boundary joins
into the pattern with single spaces, plus a note. So `rg TODO src
tests` is pattern TODO with two paths; `rg fn main src` is pattern
"fn main" with path src. A slash-token that does not exist is an
error, not a pattern word.

At least one pattern and at least one path are required. Paths must
be at or below cwd; absolute paths inside are converted to relative.
Hidden, missing, outside-cwd and symlink-in-the-way paths are refused
with their own messages.

Output writes each file's path once, ending in a colon, then its matches as
line:text and context lines as line-text. That used to be path:line:text
for matches and path:line-text for context, one
path per line for -l, path:count for -c. The body is capped at 1000
lines. Every reply ends with bracketed [rg: ...] trailer lines
(counts, cap notice, plan notes, stderr warnings).

rg runs with --no-config and RIPGREP_CONFIG_PATH removed. Hidden
paths are passed as --glob exclusions after every user -g, so
`-g '*'` cannot re-include them; a format-aware post-filter drops
anything still leaking through.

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
