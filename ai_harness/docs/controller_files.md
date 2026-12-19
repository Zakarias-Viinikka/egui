# Controller file map
Where to change what in app_core/src/controller. Behaviour is in turn_flow.md and
architecture.md; this page is only about which file holds which code.

core.rs used to hold the struct, the session, every getter and the pending and held-note
code, 642 lines. It is now split as follows. A new job gets its own main_for_ or
actions_on_ file rather than growing an existing one.

| File | Holds |
|---|---|
| mod.rs | The module list and the public re-exports (Controller, Session, Status, SidebarEntry, TabEntry). A new controller file is added here. |
| controller_state.rs | The Controller struct, every field on it, the constructor, set_app_focused and notify_if_not_visible. A new channel or a new global setting goes here. |
| session.rs | One open tab: the Session struct with the chat and everything about its work in flight, plus the counter resets and the thinking buffer. A new piece of per-tab state goes here. |
| session_lookup.rs | Finding a tab and every getter the UI reads: status, reply, turns, thinking, pending, held report, busy flags, tabs, fake triggers, the counter resets that take a chat id. A new getter for the UI goes here. |
| types.rs | Status, SidebarEntry, TabEntry. |
| pending_block.rs | put_pending, clear_pending, send_held_zap_report. The pending block itself lives on the chat; this is only the putting and taking. |
| held_note.rs | Everything about text and chips held to ride along with a result: hold, take, clear, and append_approval_note which is the one place a send picks them up. |
| main_for_sending_a_message_to_the_model.rs | send, send_with_chips, send_internal, regenerate_last_reply, auto_regenerate_last_reply, start_stream, and build_api_messages. Every send goes through send_internal. |
| main_for_context_handover.rs | The context handover: request_context_handover sends the ask, start_handover_chat opens the new "<old> - new" chat, moves the old chat's subagents under it (adopt_subagents) and sends the handover as its first message. |
| main_for_handling_a_model_failure.rs | The one entry point for model-output failures: on_model_failure logs and, when allowed, re-streams the reply (see failures.md). |
| main_for_handling_pending_approvals.rs | approve_pending, approve_pending_with_auto_send, deny_pending_with_reason. |
| main_for_managing_chats.rs | new_chat, select_chat, close_tab, rename, delete, reset_chat_to_turn, the sidebar list and save_session. |
| main_for_running_a_zap_chain.rs | Routing a zap block to zapgui, starting a chain, the socket queue. |
| main_for_running_subagents.rs | Subagents: start, talk, the deliberate reply inbox, loading and unloading a parent's subagents, adopting them onto a new parent chat, stop, and the subagent cards' view. |
| main_for_running_a_web_search.rs | The websearch block: start_web_search, handle_web_search_result, stop_web_search_of. |
| main_for_stopping_current_work.rs | stop_streaming, stop_streaming_of, stop. |
| actions_on_settings.rs | Reading and saving the two API keys, the system prompt and the font size. |
| actions_on_error_stats.rs | bump_error, the error stats list and its file location. |
| actions_on_shell_output.rs | dismiss_shell_output, send_shell_output. |
| actions_on_pre_approved_commands.rs | The per-chat pre-approved command list and removing an entry. |
| poll/mod.rs | poll, which drains the three channels once per frame and then checks every tab's shell. |
| poll/main_for_handling_a_streamed_reply.rs | Chunks from the model's stream: content, reasoning, Done, Failed, Restart. |
| poll/main_for_dispatching_a_parsed_reply.rs | The big match on a parsed reply: read, zap, shell, text, format error, propose, list, websearch. Holds the format, read and empty-reply caps. |
| poll/main_for_handling_a_zap_socket_result.rs | What comes back from zapgui, and the zap error cap. |
| poll/main_for_handling_a_finished_shell_run.rs | Checks whether a running shell has exited and, when it was auto-approved, sends its output. |

## Other app_core modules
chat.rs (Chat, Turn), storage.rs (one JSON file per chat), reply.rs (the parser, the
markers, is_read), deepseek.rs (the streaming client and the fake model), tavily.rs (the
websearch client), shell.rs, zap_client.rs, zap_read_copied_from_zapcli/,
zap_whitelist_copied_from_zapgui/, settings.rs, log.rs, popup.rs,
code_blocks.rs, failure_log.rs (the append-only model-output failure log). The module
map is in architecture.md.
