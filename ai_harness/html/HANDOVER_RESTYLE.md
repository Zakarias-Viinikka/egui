# Handover

This supersedes HANDOVER.md, which still holds the original brief and is worth
skimming for tone. This file is the live state.

## What work I want done
Restyle the real app's UI to match the terminal design in html/page3.

Behaviour stays exactly as it is today: this is how things look, not what they do. Nothing
in the html folder ships and none of its JavaScript goes into the app. If the design
implies an element the app does not have, ask before building it.

The look, in words: hard edges everywhere, no rounded corners anywhere. Monospace
throughout. Near-black background with a slightly lighter panel for the sidebar and the
bottom dock. Small uppercase letter-spaced labels for the structural bits, like the rail
header and the block titles. Blocks drawn as log cards: a head strip naming the type, a
body holding the command or prompt, a foot strip holding the buttons, all separated by
hairlines. One row per turn in a narrow fixed right rail, number padded to two digits,
newest at the bottom. The user's message drawn as a left-bordered quote rather than a
bubble, with a small uppercase label saying who wrote it. Muted colours: no glows, no
gradients, nothing pulsing or animating.

Colour that carries meaning stays legible: an error is red, the border marking a waiting
tab is red, a running shell should still read as running. Everything decorative goes
quiet.

Not restyled yet, in this order: history.rs, reply_text.rs, windows.rs, then
Modals/settings.rs. The settings window has to be done whole, not just the font size and
the key, because the real one holds two API keys, the system prompt and the default
pre-approved commands while the mock only showed two fields. The four windows (pasted
content, thinking snapshot, fake triggers, pre-approved commands) have no equivalent in
the mock at all, so they get the same blank, the same card head and foot, and nothing
invented.

Files already restyled this session, all under every_page_ever/src/MainPages/HomePage/:
view.rs, tabs.rs, sidebar.rs, turn_list.rs, reply_area.rs, bottom_panel.rs, chatbox.rs,
pending.rs, shell_panels.rs, held_note.rs.

## What is hard to learn by itself
There is a new module, every_page_ever/src/ReusableComponents/theme.rs, holding the
whole palette and the drawing helpers the region files now use. Every colour comes from
there. Do not write colour literals in a region file; if a colour is missing, add it to
theme.rs. The helpers are: apply, body_size, small_size, tiny_size, section, caption,
dot, card, card_head, card_head_with, link, dashed_rect.

theme::apply is called every frame from app/src/egui_setup/drawing_requirements.rs,
before apply_font_size. It puts every text style into the monospace family and blanks
egui's own colours, zeroes every corner radius, and turns off the shadows. apply_font_size
then only changes sizes, so the font size setting keeps working and the composer (1.1x)
and the reply (1.15x) keep their ratio to it.

The html folder is not the app and not a prototype of it. It is a model of the behaviour
plus three skins, written to answer one question: which look. Its core is a scripted fake
model and its replies mean nothing. The look lives almost entirely in
html/page3/style.css, which is the actual specification; page.js only decides the order
of the pieces and the words on the labels.

Two pieces of the mock are less detailed than the app they stand for, so their absence is
not a decision. The mock's pending block drops the header and footer text the real block
shows around the command, and drops the icon on the shell title; the real block keeps
both. The mock's settings window has two fields where the real one has five things.

The mock's spinner is a static square on purpose, because I asked for the motion taken
out. Use theme::dot rather than ui.spinner() where the mock shows a square, but a running
shell and a running zap have to still read as running, so keep the square and the word
together.

One leftover: held_note.rs still has a solid amber border and a no-op if that was meant
to become a dashed edge. Finish or revert it as you see fit; it is code from this
session, not mine.

Nothing has been compiled since the restyle started. cargo check has not been run once.
Expect to fix borrow and type errors in the files whose bodies were rewritten.

## Where to find things, and what to read directly
Project root is /home/zakke/ProgStuff/egui/ai_harness.

The design to copy, all under html/page3/: read style.css first, whole, about 350 lines.
Then page.js for the order of the pieces and the label wording. index.html is nothing.
Reading core/core.js is only worth it when you need to know why a piece is on screen.

The behaviour the design has to keep fitting, under docs/: ui.md for layout, tabs,
chatbox, pending block and shortcuts, and ui_files.md for which real file holds which
region.

The code to restyle, under every_page_ever/src: MainPages/HomePage/ for the regions, with
view.rs holding the order things are drawn in and state.rs the per-tab state, and
Modals/settings.rs for the settings window. ReusableComponents/theme.rs is the palette.
Under app/src/egui_setup/: drawing_requirements.rs is where the style is applied.

Project rules are in FIRST_FILE_TO_READ.md and they are not optional. Do not refactor my
code, do not add features I did not ask for, do not use unwrap. Errors carry three
things: the message, the method, and the file path. Record the session in docs/status.md,
newest entry on top. todo.md is my list; you may tick items done and nothing else. When
writing docs, avoid backticks and avoid the app's literal marker characters.

Every module under every_page_ever has allow(warnings), so an unused item will not warn.
Check by hand before deleting anything there.
