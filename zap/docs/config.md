# config
Last updated: 2026-11-28

User configuration lives in ~/.config/zap. Honours XDG_CONFIG_HOME; if
set, the folder is $XDG_CONFIG_HOME/zap instead, and the old
~/.config/zap settings file is not migrated. All files are editable
from zapgui's whitelist menu (whitelist in zapcli) and by hand.

## whitelist.txt
One absolute path per line. A regular file matches only that file; a
folder (or a path that does not exist yet) matches by whole path
components, not by string prefix.

A chain whose every step is inside the whitelist and touches no
special verb auto-applies, with no review window. A single-file entry
pointing at a regular file whitelists exactly that file.

Force review even inside the whitelist: delete, zapmv, chmod, rename,
astgrep, cargo, run. Unapproved .sh and .toml writes (see
docs/file_trust.md). Anything protected (see docs/protected_files.md).
Anything hidden (refused, not reviewed).

The menu section reads "Whitelisted folders".

## hidden.txt
Hides paths from the AI entirely. A line starting with a slash or a
tilde-slash hides that path and everything below it. A bare name with
no slash hides every path with that name as a component at any depth.

Matching is by whole path components, never by string prefix. Hidden
wins over the whitelist, protected, everything. All read built-ins
(cat, head, tail, read, wc, ls, cd, last), run, cargo and every
chain step refuse a hidden path with "deliberately hidden by the
user: <path>".

rg is handled differently because it is a subprocess, not a read of a
single file. The hidden check on the RgRun's cwd runs first, so an
RgRun whose cwd resolves under a hidden path is refused before
anything else. Every path argument must be at or below that cwd, so
all reachable paths are inside one tree; that is what lets the
exclusion globs cover them. Path entries under cwd become !<rel> and
!<rel>/**; bare names become !**/<name> and !**/<name>/**. These
are passed to rg as --glob exclusions after every user -g, which is
what stops `-g '*'` or `-g <hidden name>` from re-including a hidden
file. A format-aware belt-and-suspenders filter on the --null output
drops any line whose leading path is still hidden (a symlink into a
hidden folder, for example).

The menu section reads "Hidden files".

## extensions.txt
Optional extension allowlist. Empty or missing allows everything.
When set, create, replace, overwrite and append only write a path
whose final component's extension is listed. Extensionless paths
(Makefile, .gitignore, foo.) are refused unless the token noext is in
the file.

A token is 1 to 16 letters, digits, underscore, dash or plus; a
leading dot is stripped and the rest lowercased. The special token
noext allows extensionless paths. A file with tokens but no valid one
fails closed: every checked verb is refused.

The menu section reads "Allowed extensions".

## protected.txt
Files the AI may edit only when reviewed. See docs/protected_files.md.

The menu section reads "Protected files".

## settings file
Key=value, one per line, in the same folder. Writes go through a temp
file and a rename so unknown lines survive. Known keys: theme (the
syntax colour theme, see docs/diff_viewer.md) and default_folder (the
folder zapcli starts in).

## file_trust/
One JSON file per approved .sh or .toml path, keyed by a hash of the
path. Contents: path, sha, at_secs. See docs/file_trust.md.

## run_trust/
Same shape as file_trust/, for run-file approvals. Separate namespace;
a file approved for editing is not approved for running, and vice
versa.

## surface
The execution-surface record: a project's file list, build scripts,
Cargo.toml. Stored per project root; the surface review fires when
this changes. Not user-edited.

## Where the reader lives
zap_wire::config holds the folder and readers. zapgui reads the files
at the start of each chain, so a change in the menu applies to the
next chain without restarting zapgui.
