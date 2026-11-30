# architecture
Last updated: 2026-11-29

## Top-level shape
Three cargo workspaces:
- zap_wire - shared: wire protocol, chain parser, config readers,
  cargo allow-list.
- zapgui - the review window. Hidden at startup; shows when something
  needs eyes.
- zapcli - the fake terminal.

Plus two helper workspaces:
- zapgui/fading_popup - a self-contained crate for the short-lived
  confirmed-copied window. Not part of the zapgui workspace; built
  separately.
- zap-settings - a GUI for the settings file.

egui-src/ holds a frozen, patched copy of egui 0.36.2 wired in via
[patch.crates-io]. Only one function is patched, in
egui-src/crates/eframe/src/native/epi_integration.rs. It removes the
force-show on first frame, because eframe otherwise ignores a hidden
startup (egui issue 3654). Don't touch other egui-src files. Don't
change the egui version.

## Where files go
zap_wire/src/:
- lib.rs - frames, MAX_FRAME_BYTES, argv splitter, Reply and
  ReplyKind.
- chain.rs - the chain parser: Verb, Step, ParseConfig, ParseError,
  ParseFailure.
- config.rs - config folder (honours XDG_CONFIG_HOME), line lists,
  key=value settings. Settings writes go through a temp file and a
  rename so unknown lines survive.
- cargo_gate.rs - cargo command allow-list.
- hidden.rs - HiddenSet matcher.
- extensions.rs - extension allowlist matcher.
- fix_offer.rs - the overwrite-to-create fix offer.
- repair.rs - the parser's repair proposal.
- rg_args/ - the ripgrep argument planner. See docs/commands.md §
  Searching.

zapgui/app_core/src/:
- chain/ - step and parser re-exports, play.rs (play forward, chain
  state, edit-title pen), writer.rs (the single write routine),
  report.rs, whitelist.rs, protected.rs, popup.rs, astgrep.rs,
  overlay.rs.
- terminal_router/ - mod.rs (the pending-chain slot, the UI wake
  flags), listener.rs, route_requests.rs (dispatch, whitelist
  auto-apply, handle_chain, handle_chain_run, thin rg wrapper),
  rg_run.rs (the rg handler), retry.rs, file_trust.rs,
  stream_run.rs, surface_review.rs, pending_overwrite.rs.
- text_diff/ - rows.rs, pair.rs, post_process.rs, similarity.rs,
  moves.rs, move_display.rs.
- last_change.rs, run_trust.rs, clipboard.rs, surface.rs, trust.rs,
  runner.rs.
- log.rs - the append-only log at <config>/zapgui.log. Rotated once at
  startup past 512 KB into zapgui.log.1. Never rotates mid-run, so a
  write can't race it. Called from the listener, the retry handler,
  the stash-and-report tail and the UI's pending-changed branch.

zapgui/every_page_ever/src/ReusableComponents/diff_viewer/:
- ui.rs - the three-pass renderer. Read the file top to bottom once
  if you touch it. See docs/diff_viewer.md.
- syntax.rs - syntax tables and theme. Rust and TOML. Reads theme
  from the settings file; change applies on next step shown.

zapgui/app/src/egui_setup/drawing_requirements.rs - the review window
and menu. See docs/review_ui.md.

zapcli/app_core/src/command_router/:
- mod.rs - dispatch, Line, LineStyle, Outcome.
- core_commands/<name>.rs - one file per built-in verb; chain.rs
  forwards a chain block; cargo and run live inline in mod.rs.

zapcli/app_core/src/general_util/:
- socket.rs - open, open_frame, open_cargo, open_run, open_chain_run,
  send, send_frame, send_rg, Session (writer clone, cancel flag,
  frame channel). open and send wrap the Frame-typed versions so a
  caller with a non-Request frame (RgRun) can send it.
- path_parsing.rs - resolve, split_quoted, home_dir.
- instance_guard.rs - flags a second launch writes to the running
  zapcli: cd, focus. The UI takes them once per frame.

zapcli/app/src/egui_setup/drawing_requirements.rs - the terminal UI,
raw_input_hook, the input line.

zapgui/fading_popup/src/main.rs - the popup binary.

## The wire protocol
Frames on the socket, defined in zap_wire/src/lib.rs:
[kind: u8][length: u32 LE][bytes: length UTF-8]

FrameKind is the byte. Request kinds (zapcli -> zapgui): Request,
Cancel, CargoRun, RunFile, ChainRun, RgRun. Response kinds (zapgui ->
zapcli): Reply (legacy, unclassified), Notice, StreamOpen,
StreamData, StreamClear, StreamClose, StreamDoneClassified, and one
per ReplyKind (ReplyOk through ReplyTimedout). The legacy StreamDone
still decodes. See docs/reply_format.md.

RgRun carries <cwd>\0<arg1>\0... on the same NUL-separated shape
CargoRun and RunFile use. The args are the raw tokens after
argv::split, flags included. Both zapcli and zapgui run the shared
planner in zap_wire::rg_args; errors come back as a teaching message
zapcli shows and copies, no round trip. zapgui forces a fixed command
order (forced flags, whitelist flags, hidden-set globs after every
user -g, then --regexp and the cwd-relative paths) and shapes the
reply: the path one per file (ending in a colon), its matches under it as
line:text and context lines as line-text, --stats block
peeled, hidden lines dropped, body capped, trailer appended. See
docs/commands.md § Searching.

One connection carries one request. A plain request is: zapcli sends
Request, zapgui replies with one Reply* frame, the connection closes.
Stream frames are carried on the same connection: StreamOpen, one or
more StreamData, then StreamDoneClassified.

Request payload shapes:
- Chain: <cwd>\n<chain block>. First line is zapcli's working
  directory; used to resolve relative paths inside the block.
- Overwrite (legacy): <abs path>\n<content>. Only reached by a client
  that bypasses zapcli's parser.
- Single-word requests: focus, menu, focus-if-busy, error, last,
  retry, surfacereview.
- Requests with args: retry <n>..., retry <n> <body...>, retry -<n>,
  last <path>, copy-error\n<text>.

## The chain parser
zap_wire::chain.
- parse(input) reads the real config (hidden set, extension
  allowlist, protected set).
- parse_with(input, &config) takes a ParseConfig.

zapcli parses first so a bad path or unknown verb never reaches the
socket. zapgui parses again; the double parse is intentional.

The Verb enum: Create, Replace, Overwrite, Append, Delete, Move,
Mkdir, Rmdir, Chmod, Run, Cargo, Rename, AstGrep. Verb::ALL is the
array of every variant; a table-driven test pins name round-trip,
is_special, always_reviewed and has_editable_target for each one.
Verb::from_word is the word-to-verb match.

The parser collects every error it can find into one ParseFailure,
sorted by line, deduped, at most 20 clauses then (+ N more).
ParseFailure.first() for tests.

parse_with_lines is like parse_with but each step carries its 1-based
header line. Used by fix_offer. Existing callers go through parse_with
unchanged.

## The write path
zapgui/app_core/src/chain/writer.rs.
- Each content step is written to a temp file and renamed. No partial
  file ever lands.
- Content steps are grouped by path and applied onto the snapshot's
  before text, then written once per path.
- A wanted step whose old text relies on a marked earlier step fails
  with: step N can't be applied without step M (same file, step M is
  marked): ...

## Streaming runs
handle_cargo_run and handle_run_file are direct handlers. They spawn
a subprocess and pipe its output back as StreamData, finishing with
StreamDoneClassified. Cancellation via Cancel; the run handlers poll
the cancel flag and send SIGINT.

A ChainRun frame carries a chain that ends in a run step. Same
connection, all the way through review, then the run's output.

## The single-slot reviewer
The pending chain lives in one static slot in terminal_router/mod.rs
as Arc<Chain>. A newer chain replaces it; the displaced waiter gets
ChainOutcome::Replaced, or ChainOutcome::Superseded when the
edit-title pen swapped it.

stash_pending_arc stashes and wakes the UI via a stored
eframe::egui::Context. A hidden window gets no egui ticks, so without
an explicit wake-up the UI thread never checks the slot.

replace_pending_if swaps only if the slot still holds the old Arc
(the pen path). clear_pending removes only if the outer Arc pointer
matches.

## The patch at egui-src
One function. Removes the force-show on first frame. Everything else
is stock.

## The Ctrl+C problem
egui-winit turns Ctrl+C into Event::Copy regardless of Shift (egui
issue 4065). zapcli's raw_input_hook strips both the Key(C) event
and any Event::Copy before egui sees them. Inside the diff viewer,
Ctrl+C on a selection goes through egui's own handling. Do not add a
shortcut that relies on Ctrl+C without reading this.

## Build
~/ProgStuff/egui/zap/build_both.sh builds and installs zapgui,
zapcli, zap-settings, the zap wrapper and fading_popup, restarts
zapgui hidden, then launches zapcli.

From the zap root, c t / c c / c b run tests / check / build across
all three workspaces. Inside a single workspace, c falls through to
plain cargo.

The RUSTFLAGS set by build_both.sh and local_cargo.sh override the
cranelift rustflags in ~/.cargo/config.toml. That is why fontdue
compiles. Don't remove them.

## Things that have bitten us
- wmctrl -a is the only thing that raises the window on XFCE.
  ViewportCommand::Focus only sets keyboard focus. On a hidden
  window wmctrl silently does nothing; make visible first.
- A hidden window gets no egui ticks. Call ctx.request_repaint()
  after stashing anything for the UI.
- ui.max_rect() is points, not pixels. HiDPI surprises.
- add_sized centres the widget. Use allocate_ui_with_layout and
  left_to_right for left alignment.
- TextWrapMode::Wrap on a Label allocates full width. Needed for
  whole-row selection.
- eframe unconditionally calls window.set_visible(true) after the
  first frame (egui issue 3654). Only patchable.
- mpsc::Sender is Send but not Sync. A Chain inside an Arc needs the
  Sender inside a Mutex.
- similar::TextDiffable is not public. pair_lines and pair_lines_full
  inline the pairing body.
- The theme key in the settings file is theme, not syntax_theme.
  config.rs get_key and syntax.rs configured_theme both read it.
- If XDG_CONFIG_HOME is set, config lives under $XDG_CONFIG_HOME/zap,
  not ~/.config/zap. The old settings file is not migrated; a fresh
  theme pick writes a new one in the XDG folder.

## Adding a command
Create zapcli/app_core/src/command_router/core_commands/<name>.rs.
Write pub fn run(args: &[&str], session: &Session) -> Outcome.
Add it to core_commands/mod.rs and a match arm in
command_router/mod.rs. Return Vec<Line> in Outcome::Print with a
LineStyle per line. See docs/commands.md.
