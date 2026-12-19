# review_ui
Last updated: 2026-12-19

The chain review window lives in
zapgui/app/src/egui_setup/drawing_requirements.rs. Every frame it reads
the pending Arc<Chain> from terminal_router. A chain can be a single
step or a paste of many.

## Layout
PageLayout computes rects each frame: banner (optional), caption
(grows to fit), viewer, block column, button row, close button, error
line, pill. All in points. Surface review uses the same layout with a
different caption and banner.

## Banner
Delete, rename, execute (chmod) and cargo-run each get a top-of-page
banner with its own colour and hint. BannerKind in surface_review.rs
picks which. The banner takes its height off the caption's top. A
merged delete-then-create pair hides delete's banner; the merge is its
own shape.

## Caption
Monospace 13. Reads "step n of m - verb path". Suffixes: " - marked
for retry" or " - verified". A boundary chip on the same row,
right-aligned next to the full-file pill: green normally, amber at two
path components or fewer, red-orange reading "edits span the whole
disk" for /. It shortens from the left with an ellipsis when it would
exceed 45% of the caption area. Accent bar at the caption's left in
the shown step's verb colour.

A delete-then-create pair (same path, no other step touching it)
reads "steps n and m of T - delete then create <path>". Accent and
glyph come from the edit verb.

Right-click the left half of the caption (from the left edge to the
caption's horizontal centre) to copy the shown step's path to the
clipboard. The pointer changes to a pointing hand on hover and a
tooltip reads "Right-click to copy path". The same rule applies to the
surface review's caption, which copies the file's path. Path copy goes
through chain::popup::notify_copied, so a fading popup reading "Path -
copied" (or "copy failed") appears.

## Viewer
every_page_ever::ReusableComponents::diff_viewer::ui. Three-pass
renderer, see docs/diff_viewer.md. Snippet view uses Dimmed move
display (source rows dim grey, no bar or strip). Full-file and surface
reviews use Classic. The full-file pill at the top right swaps between
the snippet and every line of the file.

## Note field
A single-line field in the button row, to the left of the buttons, reading
"optional note: goes to the model with the report". What is typed there
is the chain's reviewer_note (a Mutex<String> on Chain, set through
set_reviewer_note). It is appended to the report as its own paragraph
on every path: the report sent to the harness, and the clipboard copy
made by Confirm, Deny All and a failed write. An empty field adds
nothing, so a report reads as it did before when nobody types. The
field keeps what was typed across an edit-title replan, since the
replanned chain copies the draft onto the new Chain.

The field shares the row with the buttons, so it takes no height from the
diff. The buttons stay centred on the viewer, so the field fills whatever
room is left between the viewer's left edge and the leftmost button, less
two gaps; the viewer's bottom does not move for it. When that room is
under NOTE_MIN_W the field is left out rather than drawn as a sliver, and
the diff keeps the space. Its own fill is set explicitly, since the theme's
TextEdit background is nearly black on a window that is already dark.

## Buttons
Four controls in a fixed row centred on the viewer. Positions do not
shift when the shown step changes.

Verify is a steel circle. It toggles the per-step verified flag. No
current verb requires it; it stays as a visual marker.

Mark is an amber bookmark. It toggles the marked flag. Mark means skip
this step when I confirm; a marked step stays as the retry payload.
Confirm never writes a marked step.

The approve slot is 168 points wide. On an ordinary step it holds the
green Confirm check, which writes every unmarked step. On a cargo, run,
chmod or rename step it holds a wide two-line button with a small
SPECIAL REQUEST above ALLOW CARGO, ALLOW RUN, ALLOW EXEC or ALLOW,
bordered in the verb's accent. Clicking it sets the shown step's
allowed flag and then runs the same gate and write path as Confirm.

Deny All is the red X. It writes nothing, makes the whole chain the
retry payload, and keeps earlier Marks.

confirm_gate is the pure gate behind Confirm and the wide Allow
button. It stops on the first wanted step that fails its gate: cargo,
run, chmod and rename need allowed set (verify is optional); delete,
zapmv and rmdir need visited. Marked steps are not gated. A stopped
press jumps to that step with an error line naming the missing flag,
and scrolls the block into view. The same scroll fires when a confirm
fails and the window jumps to the failing step.

None of the buttons has a click delay. The gate stops accidental
approve on special steps until the reviewer has set allowed; the
three-line label and the distinct accent border make the wide button
visibly different from a plain Confirm.

Enter on the keyboard acts as a click of the approve slot: Confirm on
an ordinary step, Allow on a special one. A fresh press only; repeat
events are consumed and ignored. Skipped while the edit-title field
is open and on the first frame after a new chain arrives.

Up and Down cycle the shown block through the same folder-grouped
order the blocks column draws, wrapping at both ends. A selection by
arrow scrolls the block into view. While the note field has the caret
the arrows move the caret instead, and step selection is left alone.

## Right-click menu
Right-click inside either pane box opens a small popup: Copy line,
Copy left or right side, Copy both sides as text, plus a hint about
Ctrl+C. Entries grey when the clicked side is empty. It closes on pick,
Esc or a click outside. Copying calls
app_core::clipboard::copy_to_clipboard, then
chain::popup::notify_copied shows "Copied line - copied" (or "copy
failed").

## Popups
Every Confirm, Deny All, failure and whitelist auto-apply calls
chain::popup::notify_copied(headline, text), which writes the clipboard
first and then shows the fading_popup window. The popup is centred on
the monitor in use, sits at the top of the work area so a review can
stay open underneath, and lasts two seconds total (1.5 hold, 0.5 fade).
A newer popup replaces the previous one. Text ends with " - copied" or
" - copy failed".

## No clipboard for other clients
When the socket peer is not zapcli (for example ai_harness), zapgui
skips every clipboard write for that connection. The listener marks
the handler thread from SO_PEERCRED and /proc/<pid>/exe, and
clipboard::write becomes a no-op there; the review window's Confirm,
Deny All and failure copies run on the UI thread instead, so Chain
carries a no_clipboard flag set when the chain is stashed and kept
across a replan. In that case notify_copied shows the plain headline
with no " - copied" suffix, and the error and whitelist sentences
still go back over the socket and into the report.

## Edit-title pen
A 22 px pen sits just left of the full-file pill when the shown step's
verb has_editable_target (create, mkdir, zapmv, rename). Clicking it
opens a single-line TextEdit over the first caption line, filled with
target_draft from play.rs (the resolved full path, or the bare new
name for a rename). While the field is open, confirm, mark, verify and
deny ignore clicks, and the error line reads "Enter applies the new
name, Esc cancels".

Enter commits through replan_with_target: it clones the applied steps,
sets the edited one's target, remaps later steps whose path, dest,
run-file or (for a mkdir) cwd sits under the old target, and plays the
chain forward. The new chain replaces the old one in the pending slot
via replace_pending_if; the old chain's waiter gets
ChainOutcome::Superseded. Visited and verified are cleared for the
edited step and every remapped step. Escape, a second click on the pen,
loss of focus without Enter, a step change, a new chain or hiding the
window cancels.

## Block column
One block per step on the right, border tinted by verb. Marked is
amber, denied red, selected brighter. Click jumps to that step. Each
block shows the step's two-letter verb glyph in its accent: cr create,
ed replace or overwrite or append, dl delete, mv move, mk mkdir, rd
rmdir, cg cargo, rn run, cx chmod, nm rename, ag astgrep. Surface
reviews draw no glyph.

When a chain arrives, the top block of the column (the first block of
the first folder group) is selected and scrolled into view. That is
not always step 1, because the column is grouped by folder. A partial
review that hides step 1 still starts on the top visible block.

A merged delete-then-create pair draws as one block, keyed by the
delete's index and labelled ed. Mark toggles both members together,
so a marked pair is skipped entirely on Confirm. A failure on either
half reveals the merged block and jumps to its delete. An absorbed
create is never drawn on its own.

## Surface review
The other review window. Same layout. Shown when a cargo or run
invocation crosses a changed execution surface for the first time (a
project file list changed, a new build script, an edited
.cargo/config.toml). One block per file, Confirm and Deny only. No
Enter shortcut. No glyphs. BannerKind in surface_review.rs picks the
colour.

## State
Per-frame in NecessaryStructForEgui: shown, shown_step, marked,
visited, verified, allowed, full_file, scroll_to_change_pending,
revealed_all, title_edit, note_draft, note_has_focus. All reset on new
chain except the note field, which is owned by the chain. review_indices on
the Chain is the shown subset; revealed_all forces every step after a
hidden step failed at confirm. title_edit is (step_index, draft) while
the pen field is open. The pending chain itself lives in
terminal_router::PENDING_CHAIN; replace_pending_if swaps it only when
the slot still holds the old Arc.

## Partial review
steps_that_need_eyes in play.rs builds review_indices. An empty result
auto-applies. A full list falls back to showing every step. Anything
between narrows the shown set. A verb reason (always_reviewed) marks
that step only. A path reason (not matched by whitelist) marks every
step that touches that path. A .sh or .toml without an approval
records one too. Mark, Verify, Verify-done, the visited flag and the
failure index stay keyed by real step number, not the shown order.
