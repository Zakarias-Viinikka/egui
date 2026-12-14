# Handover

## What work I want done
Restyle the real app's UI to match the terminal design in html/page3.

The html folder was a throwaway mock I asked for so I could look at a few designs and pick one. I picked page3. Behaviour stays exactly as it is today: this is a change to how things look, not what they do. Nothing in the html folder ships. Read docs/ui.md for the behaviour, docs/ui_files.md for which file draws what, then restyle those files.

The look, in words: hard edges everywhere, no rounded corners anywhere. Monospace throughout. Near-black background with a slightly lighter panel for the sidebar and the bottom dock. Small uppercase letter-spaced labels for the structural bits, like the turn rail header and the block titles. Blocks drawn as log cards, so a header strip naming the type, a body holding the command or prompt, and a footer strip holding the buttons, all separated by hairlines. One row per turn in a narrow fixed right rail, number padded to two digits, the newest at the bottom. The user's message drawn as a left-bordered quote rather than a bubble, with a small uppercase label saying who wrote it. Muted colours: no glows, no gradients, nothing pulsing or animating.

What is in the file matters here. I asked for the shiny stuff taken out of this page, so most accents on disk are close to grey and the blinking indicator is a static square. That is what I want in the app. The exception is colour that carries meaning: an error stays red, the border marking a waiting tab stays red, a running shell should still read as running. Keep those legible and let everything decorative go quiet.

Do not port the JavaScript into the app. Do not restyle anything I did not point at, and if the design implies an element the app does not have, ask me before building it.

## What is hard to learn by itself
The html folder is not the app and not a prototype of the app. It is a shared model of the behaviour plus three skins, written quickly to answer one question: which look do I want. Its model (html/core/core.js) is a summary of docs/turn_flow.md written from those docs, so where the two disagree the docs win. The replies it produces are scripted from an array of fake scripts and mean nothing.

Each page folder is only an index.html, a style.css and a page.js, and all three read the same core. That means the design lives almost entirely in page3/style.css: sizes, colours, borders, the layout of the three columns, and the shape of each card. page.js only decides the order the pieces appear in and the names on the labels. If the other two pages are in the way, ignore them, but do not delete them without asking.

Everything in the mock is deliberately driven by the core's state: tabs, the waiting border, working tabs, the pending block with its deny reason box, the held zap report, the held note, shell output in its two states, the thinking snippet, the turns rail, the read-only history view, the chip row for big pastes, the settings window. That shape should look familiar, because the real app already has all of it. The mapping between the two is close to one to one, which is why this is styling work rather than a redesign. docs/ui_files.md names the real file for every region.

Two pieces of the mock are less detailed than the app they stand for, so do not read their absence as a decision. The settings window in the mock has only a font size and a Tavily key, where the real one holds two API keys, the system prompt and the default pre-approved commands; restyle all of it, not just the two fields. The mock's pending block drops the header and footer text that the real block shows above and below the command, and drops the icon on the shell title; the real block keeps both.

Font size matters and is already in the app. The mock sets a single custom property from the settings window and multiplies it for the composer and the reply, so the two grow together. The real app reads its font size from the style, so keep that and keep the ratio.

The project rules are in FIRST_FILE_TO_READ.md and they are not optional. Do not refactor my code, do not add features I did not ask for, and do not use unwrap. Errors carry three things: the message, the method and the file path. Record the session in docs/status.md, newest entry on top. todo.md is my list; you may tick items done and nothing else. When writing docs, avoid backticks and avoid the app's literal marker characters.

## Where to find things, and what to read directly
Project root is /home/zakke/ProgStuff/egui/ai_harness.

The design to copy, all under html/page3/: index.html for the page shell, style.css for every visual decision, and page.js for the order of the pieces. Read style.css first and read it whole; it is about 350 lines and it is the actual specification. Read core/core.js only when you need to know why a piece is on screen; do not read it first.

The behaviour the design has to keep fitting, all under docs/: ui.md for layout, tabs, chatbox, pending block and shortcuts, and ui_files.md for which real file holds which region. Those two are the ones that matter. reply_format.md and turn_flow.md are only needed if you end up touching the block parser or the controller, which this work should not.

The code to restyle, all under every_page_ever/src/MainPages/HomePage/: view.rs for the order things are drawn in, then one file per region — sidebar.rs, tabs.rs, turn_list.rs, reply_area.rs, reply_text.rs, bottom_panel.rs, pending.rs, history.rs, chatbox.rs, shell_panels.rs, held_note.rs, windows.rs — with state.rs for per-tab state. Modals/settings.rs holds the settings window if the font size or the keys need to follow the new look.

FIRST_FILE_TO_READ.md is the entry point and lists the rest of the map.
