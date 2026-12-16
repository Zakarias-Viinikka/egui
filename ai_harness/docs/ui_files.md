# UI file map
Where to change what in every_page_ever. The crate is UI only: it draws and calls the
controller, and does no I/O of its own. Layout rules and behaviour are in ui.md; this page
is only about which file holds which code.

## MainPages/HomePage
The home page used to be one 1,900-line file. It is now one module per region, all under
every_page_ever/src/MainPages/HomePage/. Only view.rs is public, through the re-export of
HomePageState and draw; everything else is pub(super), so the split can be rearranged
without touching the app crate.

| File | Holds |
|---|---|
| mod.rs | The module list. Add a new region here. |
| view.rs | draw, the only entry point: the left panel, the right panel, the central pane, then the windows. Also draw_main, which picks between the history view, the pending block and the live reply. Start here to see the order things are drawn in. |
| state.rs | HomePageState, the field list, RenameState, and sync_active, which swaps the per-tab composer state. A new per-tab field goes here and into SavedTabUi. |
| tabs.rs | The tab row: one button per open chat, the x, the +. |
| sidebar.rs | The left column: New chat, one row per saved chat, the rename field, and the context menu. |
| turn_list.rs | The right column: one row per turn, the dashed border on auto turns, and the click that opens the history view. |
| shortcuts.rs | Every keyboard shortcut, split into the ones that work with no chat open (handle_global_keys: New chat, tab select, Stop) and the ones that need one (handle_chat_keys: Esc, Ctrl+F, Ctrl+W, Ctrl+Space, approve and deny). Order matters inside each and is commented. |
| reply_area.rs | draw_top_row (Commands, Copy reply, Regenerate, context label) and draw_reply (the live turn: chips, user message, thinking display, reply). |
| bottom_panel.rs | The panel under the reply: red status, held zap report, shell running or finished, the zap and search spinners, the held note, Stop, then the chatbox. Also draws the pending block when there is one, and re-runs the frame when the panel's height changed so no stale size is shown. |
| chatbox.rs | The composer: the chip row, the paste interception that turns a big paste into a chip, the Enter detection, and chatbox_min_height which sizes the bottom panel. |
| pending.rs | The pending block (Zap, Shell, Pre-approve, Web search) with Approve and Deny and the reason box, plus the held zap report box. |
| history.rs | One old turn, read-only: Go back, Reset convo to here, Copy reply, the folded app-written message, the reply. |
| windows.rs | The four windows drawn from the Context: pasted content, thinking snapshot, fake triggers, pre-approved commands. |
| reply_text.rs | draw_reply_text and draw_inline_prose: fenced code blocks and special blocks in their own box, inline backtick spans, the pinned copy button, draw_sent_chips, and draw_assistant_head (the assistant label). |
| shell_panels.rs | The shell block's two boxes: running with live output, finished with Send to model and Dismiss. |
| held_note.rs | draw_held_note and the two helpers that move text between the chatbox and the deny reason box. |
| shorten.rs | Cutting a chat name to the sidebar and tab width. |

## Other UI modules
| File | Holds |
|---|---|
| lib.rs | The three top-level modules. It has allow(warnings), so an unused item here does not warn; check by hand before deleting something. |
| Modals/settings.rs | The settings window: the two API keys, the system prompt, the font size, the pre-approved defaults. |
| ReusableComponents/ | Nothing yet. Cross-page widgets belong here rather than in a MainPages file. |
| MainPages/mod.rs | The page list. |

