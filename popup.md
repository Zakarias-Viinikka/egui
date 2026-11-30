# Popups in egui/

Where the popup things live, and which one to use.

## The one to use

ai_harness spawns ~/.local/bin/ai_harness_popup, a copy of
video_library/app/src/bin/fading_popup.rs (see below). That is the newest
version: it wraps text, sizes the box to the text, and lingers 4s.

## Two different kinds

In-process egui ones (a Modal drawn inside the calling app's window):

- reusable_components/popup — PopupParams + popup(), draws an egui::Modal
  with title, body closure, buttons, optional nav arrows and a copy button.
  Can't avoid taking focus on XFCE, so it can't appear over another window.
- reusable_components/textbox, close_button, glass_button, pulse,
  bounce_text, scrollable_text_input, debug_log — smaller widgets, not
  popups in the notify sense.

Standalone X11 override-redirect binaries (spawned as a process, appear
over everything, never steal focus, fade out and exit by themselves):

- video_library/app/src/bin/fading_popup.rs — the evolved one. Wraps text to
  620px, measures each line, sizes and pads the box, linger 4000ms, fade
  800ms, Ubuntu-Light 17px. Built inside video_library's app crate.
- reusable_components/fading_popup/src/main.rs — fixed 260x60, one centered
  line, linger 800ms. Its README explains why an in-process popup fails on
  XFCE (focus steal from WM_TAKE_FOCUS, no override_redirect in winit) and
  why cranelift can't build it (fontdue's glyph rasterizer hits
  llvm.x86.sse.cvtss2si). Build with local_cargo.sh.
- zutil/popup/src/main.rs — byte-identical to the reusable_components one.
- anti_freeze/fading_popup/src/main.rs — another copy.
- popup_thingy/popup_demo/app/src/main.rs — the early demo. Light theme,
  probes system font paths instead of embedding one, fixed 360x100.

## Usage

    fading_popup "text" x y

x and y are the top-left of the box in screen pixels. No input other than
click-to-dismiss. Colors, size, radius, linger and font size are constants
at the top of the file.

## Build caveat

The user's global cargo config forces the cranelift backend, which panics
on fontdue's text rendering. local_cargo.sh sets RUSTFLAGS to override it.
Any project embedding this binary must do the same.

## Copies in this repo

ai_harness has its own copy at app/src/bin/fading_popup.rs with the font at
app/src/fonts/Ubuntu-Light.ttf, built as release bin fading_popup and
installed to ~/.local/bin/ai_harness_popup by `c b` when it is stale.
