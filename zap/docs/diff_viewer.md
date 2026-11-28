# diff_viewer
Last updated: 2026-11-15

zapgui/every_page_ever/src/ReusableComponents/diff_viewer/. ui.rs is
the three-pass renderer. syntax.rs is the colour tables. Read ui.rs
top to bottom once if you touch it.

## Three-pass renderer
Pass 0 lays out each side's galley at the row's computed height with
break_anywhere on. Row height is max(ROW_MIN_H, taller galley + pad)
plus TAG_H if a move span starts on that line. Pass 1 allocates each
row at its height and paints bars, line numbers and any move strip.
The first row of any non-Equal block gets a thin rule above it. Pass 2
places the text as selectable Labels, per pane, after the row loop
(all left, then all right) so a drag stays inside one pane.

## Bar colours
Red left for Delete, green right for Insert, red left and green right
for Change, violet on both ends of a move span. Row 0 of a wrapped
line has no marker; continuation rows get an arrow and accent bar.

## Line pairing
zapgui/app_core/src/text_diff/pair.rs. When similar reports a run of
deleted and inserted lines, the pairer aligns old and new by token
similarity instead of by index. Tokens are runs of letters, digits and
underscore. The weighted longest common subsequence must cover at
least SIMILARITY_THRESHOLD (0.5) of both lines' token weight. Above
the threshold the pair is one row - Equal if identical, else Change.
Below, the run's unmatched deletes are emitted before the unmatched
inserts.

When a change block holds exactly one old line and exactly one new
line, they become one Change row regardless of similarity, so a short
line replaced by a longer one is one row.

Above ALIGNMENT_CELL_LIMIT (100,000 old-times-new) the DP is skipped
and lines are paired by index with the same threshold test.

## Edit-vs-replace thresholds
Two thresholds decide how a paired Change row is drawn. At or above
EDIT_THRESHOLD (0.6) the row is an edit and both bars are blue.
Between SIMILARITY_THRESHOLD and EDIT_THRESHOLD it is a paired
replacement, red on the left and green on the right. Change rows
carry edit (a bool for the bars) and changed on each side (byte ranges
for the spots).

## Collapsing delete-insert runs
pair_lines leaves unrelated lines as separate Delete rows followed by
separate Insert rows. Drawing them that way wastes half a row per
line on empty space on one side, because the deleted line has no
right side and the inserted line has no left side.

post_process::process collapses those runs before drawing.
collapse_delete_insert pairs the k-th Delete in a Delete-then-Insert
run with the k-th Insert positionally, producing a Change row with
edit false and empty changed ranges. Extra deletes or inserts on
either side (del_count != ins_count) stay as their own rows on the
side that has more. An Insert-then-Delete run (insert first) is not a
replacement and is left alone.

The pairing is visual, not semantic. The two texts may be completely
unrelated; the reader sees red-left/green-right on one row but no
byte-level spots, which is what tells them it is a collapsed pair and
not a real edit. This matches the CollapsedDeleteAndInsert
relationship from the web_diff_viewer project in ZakkeN.

The collapse runs on the display side of the pipeline. pair_lines
output feeds move detection; collapsing in pair_lines would blind
moves.rs to short moves that happen to look like positional pairs.
So pair_lines stays as it is, moves.rs still sees raw Delete/Insert
runs, and post_process collapses what the viewer draws.

Spots come from inline_spans. Each line is cut into tokens - runs of
letters, digits, underscore, runs of whitespace, single other
characters - and the two token lists are diffed with Myers. Every
delete or replace gives a range on the old side; insert or replace on
the new side. Replace ranges are shaved to their longest common
prefix and suffix at character level, so compute_total to
compute_totals marks only the s. Ranges merge when they touch.
inline_spans returns nothing when either line is over 2,000
characters, or when marked characters cover more than 70% of the
non-space characters of either line - a mostly rewritten edit shows
bars and no spots.

DiffRow, RowKind and Side are shared by the diff engine, viewer and
clipboard formatters. DiffRow has edit (true on a Change row at or
above EDIT_THRESHOLD; the viewer draws blue bars). Side has changed
(byte ranges from inline_spans that differ from the paired line).
Both are set only on Change rows. Use DiffRow::new and Side::new; the
constructors default the new fields and every construction site goes
through them. A new field needs a decision at each consumer:
text_diff::process, pair_lines_full, debug_format (the clipboard
diff), the viewer's layout and placement (especially
astgrep_pair_by_index in play.rs which builds rows directly), and the
right-click text builders (row_side_text, side_joined_text).

## Syntax coloring
Two-face's extra_newlines syntax set (Rust and TOML; syntect's bundled
set has no TOML) and two-face's themes. rs is Rust, toml and
Cargo.lock are TOML, anything else is an empty table and draws plain.
Texts over 400 KB, or with a single line over 5,000 bytes, also get
an empty table. A failed build prints
"zap: <method> <file>: <message>" and draws plain.

Themes: off, two-dark (default), dracula, nord, monokai,
solarized-dark, gruvbox-dark, one-half-dark, zenburn. The setting key
is theme in the settings file. Set it in zap-settings; a theme chosen
there applies to the next step shown, with no restart.

The viewer draws sparse rows, so a line can't be coloured from its own
text without losing state: a line in the middle of a multi-line string
would look like code. Each side's whole text is highlighted top to
bottom once into a table indexed by line number; a row looks up its
runs by the line number it already carries.

Pass 0 builds each row's LayoutJob from the pure function
segments_for_line(len, runs, highlights). Each segment is
start, end, color, italic. The segment carries no "highlighted" flag;
the caller tests whether a segment lies inside a range. Uncovered
bytes come back as TEXT upright. Copy and selection are unchanged
because the segments feed the same galley the labels place.

## Move detection
zapgui/app_core/src/text_diff/moves.rs. Runs once over every step of
a chain, so a cross-file move is caught.

Candidates are maximal runs of consecutive Delete-only rows and
Insert-only rows, at least three lines and 60 non-whitespace chars. A
Delete run and Insert run that touch directly are a replacement, not a
move. Cheap pre-check: Dice over tokens must reach DICE_FLOOR (0.6).
Then align; matched weight over the longer run must reach ALIGN_FLOOR
(0.7). If either run exceeds LONG_RUN (300 lines), skip alignment and
require DICE_FLOOR_LONG (0.8). Pairs are taken greedily by descending
score.

Each confirmed pair produces a MoveSpan on the From step and one on
the To step, carrying role, first_line, last_line, label, edited, pair
(a chain-unique id shared by the two spans), partner_step and
partner_first_line.

move_display::apply runs on a step's flat pair_lines rows before
process. For each To span whose partner is in the same step, it
collects the From span's old sides, pairs them with the To span's new
sides via pair_runs, and splices the result in as Change rows.

Display. Snippet view is Dimmed: From-side rows show as dim grey
ghosts with no bar or strip; To-side rows keep the violet bar and
strip. Full-file view and surface reviews are Classic (violet bar and
strip on both ends). The rule is set by MoveDisplay on
DiffViewerParams.

## Full-file pill and right-click
The full-file pill at the top right swaps between the snippet and
every line of the file, re-paired with pair_lines_full.

Right-click anywhere inside either pane box (including the gutter and
blank space below the last row) opens a small menu. The hit test is
done by hand: pointer position picks the pane (from which box contains
it), then the row (from the per-row rects pass 1 already allocates).
Entries: Copy line, Copy left or right side, Copy both sides as text.
Greyed when the clicked side is empty on that row or has no text at
all. A non-clickable hint at the bottom reads "Ctrl+C copies selected
text". The menu is a popup keyed off scroll_id; it closes on pick, Esc
or a click outside. Copying calls app_core::clipboard::copy_to_clipboard,
then chain::popup::notify_copied shows "Copied line - copied" (or
"copy failed").

## Similar is not public
similar::TextDiffable is not public. pair_lines and pair_lines_full
inline the pairing body. Keep that in mind if you refactor.
