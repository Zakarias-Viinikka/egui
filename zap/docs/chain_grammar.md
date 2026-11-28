# chain_grammar
Last updated: 2026-11-28

The grammar a chain paste has to follow. read by the shared parser in
zap_wire/src/chain.rs. A copy of this file has to name every Verb so
the drift-guard test in chain.rs can assert it; see the test
every_verb_name_appears_in_the_cheat_sheet.

## Paths
Chain writes need an absolute path or one starting with tilde-slash.
A bare relative path is rejected in zapcli before anything reaches
zapgui: the AI has no reliable picture of zapcli's current folder.
Reads stay relative-friendly.

No shell expansion.

Hidden paths in ~/.config/zap/hidden.txt are refused everywhere: any
chain step that touches one, cd into a hidden folder, run on a hidden
file, and every read built-in (cat, head, tail, read, wc, ls, cd,
last). rg is handled differently: the hidden set is passed to rg as
--glob exclusions, and the RgRun's cwd is refused first if hidden.
t filters hidden paths out of its tree. The refusal reads:
deliberately hidden by the user: <path>.

## Chains
A chain is one paste. One or more commands.

create, replace, overwrite, append carry content between markers.
The example below shows the shape; the marker names are at-sign
new, at-sign old, at-sign end on their own lines in column 0:

    create <path> [--no-newline]
    (marker) new
    <content>
    (marker) end

    replace <path> [xN]
    (marker) old
    <find>
    (marker) new
    <replace-with>
    (marker) end

    overwrite <path>
    (marker) new
    <full file>
    (marker) end

    append <path> [--no-newline]
    (marker) new
    <text>
    (marker) end

delete, zapmv, mkdir, rmdir, chmod are one line. chmod +x <path>...
makes one or more files executable (only +x, one step per path):

    delete <path> [<path>...]
    zapmv <from> <to>
    mkdir [-p] <path> [<path>...]
    rmdir <path> [<path>...]
    chmod +x <path> [<path>...]

rename moves a file inside its folder. The new name is a bare file
name, no slash, not . or .., and must differ from the old one. zapmv
is still the verb for a cross-folder move.

    rename <path> <new-name>

replace needs the old text to occur exactly once. xN means exactly N
times; all N are replaced. create fails if the file exists; overwrite
fails if it doesn't; append fails if it doesn't. create and append add
a trailing newline if missing; append also adds one before the
appended text if the file doesn't end with one. --no-newline turns
both off. Missing parent folders are made.

append refuses when the file already ends with the text the step would
add. The check is on the tail only: text that exists earlier in the
file but is not the last block is fine. This exists so a repeated
chain cannot DOUBLE the same paragraph by running twice.

delete works on text files only (undo copy kept); refuses directories.
zapmv never overwrites. mkdir accepts -p and always creates parents.
rmdir removes an empty folder only.

A chain's step checks look at the chain's own state, not at the disk.
Moving files out and then rmdir-ing the folder in the same paste
works. Same for zapmv then overwrite at the new path, and delete then
create at the same path. Reverse cases (create a file an earlier step
made, rmdir a folder that still holds an unmoved file, overwrite a
path an earlier step deleted) still fail.

A delete followed by a create on the same path, with no other step
touching that path, shows in the review window as one block: old
content on the left, new content on the right. Step numbering does not
change; both real steps stay in the chain and in the retry payload.

Quoted paths with spaces work for every chain verb and for a chain's
cd line. Wrap the path in one matching pair of " or '; that pair is
stripped and the rest is used verbatim. A quote that isn't a matching
outer pair is left alone and fails the absolute-path check. The read
built-ins (cat, head, tail, read, wc, ls) accept the same.

Nothing in a chain is interpreted. Backticks, dollar signs, quotes,
heredoc markers are literal.

## Markers and escapes
A marker is a whole line in column 0 that is exactly one of the three
marker words: new, old, end, each preceded by a single at-sign.
Trailing spaces ignored. The line break before a marker is not part of
the text.

A content line that looks like a marker gets one extra at-sign. Strip
one leading at-sign. Only lines that collide with a marker word need
this. A line that is a patch hunk header, or an attribute line that
starts with a single at-sign and a paren, passes through unchanged.

## Review
A chain with any delete, zapmv, chmod, cargo or run step always needs
review, even inside a whitelisted folder. Whitelisted folders
auto-apply only create, replace, overwrite, append and mkdir.
Unapproved .sh / .toml files also go to review - see
docs/file_trust.md.

## Running inside a chain
A chain may end with one run or cargo step, and it must be last. It
needs a cd <folder> line before it:

    cd /home/me/proj
    cargo test --release

    cd /home/me/proj
    run /home/me/proj/scripts/build.sh arg1 arg2

cd takes one folder and refuses anything with the shell operators
&&, ; or |. Nothing runs until the human confirms in zapgui.

## astgrep rename
astgrep rename <folder> <old> <new>

Renames an identifier named <old> to <new> in the files under <folder>
that ast-grep understands. One line, four tokens. <folder> is absolute
or starts with tilde-slash. <old> and <new> are plain ASCII strings
(letter or underscore first, then letters, digits, underscore or
hyphen), not a single underscore, and they must differ. Hyphens are
allowed so CSS class names work.

What counts as "renamed" depends on the language:
- .rs - a Rust identifier. Lifetimes and loop labels are never
  renamed.
- .js, .jsx, .mjs, .cjs - a JavaScript identifier, including property
  names and shorthand properties.
- .ts, .tsx - the JavaScript set plus type identifiers.
- .html, .htm - a tag name only. Class attribute values are not
  touched; see docs/todo.md.
- .css - a class name only (the `.foo` in a selector). id selectors
  are not touched.

A folder that has none of those extensions fails outright with "no .rs,
.js, .ts, .html or .css files under <folder>" rather than doing a scan
that finds nothing.

Files under target, .git and dot-folders are skipped at any depth.

Reserved-word check: the parser refuses Rust keywords (match, self,
fn, ...) on either side of the rename. That is correct for .rs files
but overly strict for CSS classes that happen to spell a Rust keyword
(renaming `match` in a stylesheet is blocked at parse time). It is a
known limitation; see docs/todo.md.

Always goes to review. At most one astgrep step per chain. A trailing
cd plus cargo is fine. Every other step in the chain must stay off any
of the supported files under the folder (before astgrep) and off the
files astgrep changed (after it), or the chain fails with "put it in a
separate paste". The extension allowlist does not apply. If ast-grep
is missing or too old, the step fails with a one-line reason. ast-grep
is found through ZAP_AST_GREP, PATH, ~/.cargo/bin, ~/.local/bin,
/usr/local/bin, /usr/bin.

## Related docs
- docs/retry.md - the retry shapes that rebuild a chain.
- docs/file_trust.md - the .sh and .toml approval rule.
- docs/protected_files.md - files that always go to review.
- docs/config.md - whitelist, hidden, extensions files.
