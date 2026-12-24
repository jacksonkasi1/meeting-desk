# AI apps

Other AI apps on the same Mac, such as Claude, can read the meetings and, if a person allows that too, sort and add to them. They use the Model Context Protocol (MCP). Everything is off until a person switches it on under **AI apps** in Settings.

Related: [architecture](architecture.md), [security](security.md), [notes](notes.md).

## What a person decides

| Switch | At first | What it allows |
|---|---|---|
| Let AI apps read your meetings | Off | The tools for reading |
| Let AI apps make changes | Off | The tools for changes as well. Works only with the first |

- Switching the first off ends every open connection at once and switches the second off too. A tool that is running finishes first; its answer goes nowhere.
- **An AI app may send what it reads to its own online service.** Meeting Desk cannot see or prevent that. "Block internet access" does not cover other apps.
- Settings shows which apps are connected, by the name each app gives itself. Nobody has checked that name.

## Connecting an app

Settings gives two texts to copy: a command for Claude Code, and a configuration for apps that keep a list of MCP servers. Both name the helper inside the installed app and the socket of this user. Copy them again if Meeting Desk moves to another folder.

Meeting Desk has to be open. If it is closed, or access is off, the helper says so. Many AI apps ask only once at their start; if Meeting Desk was closed then, connect again or restart that app.

## How it works

```
AI app ──stdio──► meeting-desk-mcp ──Unix socket──► Meeting Desk ──► store
```

- **The helper** (`crates/ai-apps/src/bin/meeting-desk-mcp.rs`) stands beside the app's executable. It passes lines on and holds no meeting, key or part of the database code. It connects when it is first needed, and again after Meeting Desk was closed.
- **The socket** is `ai-apps/socket` in the app's data folder. It exists only while access is on. The folder is open to this user only (0700), and so is the socket (0600). Both sides check that the other runs as the same user. There is no network port.
- **The rules** are in `crates/ai-apps`: `server.rs` has the connections, `protocol.rs` the messages, `tools/` what can be done. What only the running app can do, such as moving a meeting to the Trash, is behind the trait `Desk`, which `src-tauri/src/ai_apps.rs` implements.
- **Protocol.** Revision 2026-07-28, and 2025-11-25, 2025-06-18 and 2024-11-05 for apps that open with `initialize`. An app that asks for another is offered 2025-11-25. Connected apps are told when the second switch changes the list of tools.

## Tools

| To read | Gives |
|---|---|
| `list_folders` | Folders with the number of meetings |
| `list_meetings` | Meetings in pages, by folder and days |
| `get_meeting` | Details, people, summary and notes |
| `get_transcript` | Who said what and when, in parts |
| `live_transcript` | What was said so far, only while recording |
| `search` | Meetings in which words were said or written |
| `list_people` | Names a person gave to speakers |
| `export_meeting` | Summary, notes and transcript as Markdown, in parts |
| `list_trash` | Meetings in the Trash. No other tool shows or changes them |

| To change | Does |
|---|---|
| `create_folder` | Makes a folder |
| `move_meeting` | Puts a meeting in a folder, or in none |
| `rename_meeting` | Gives a new title |
| `add_note` | Adds text at the end of the notes. It is not marked as coming from an app |
| `trash_meeting` | Moves a meeting to the Trash, from which it can be restored |

No tool gives sound, controls a recording, changes a setting or deletes for good. Quick notes, pictures and attached files are left out. Speakers a model is not sure of are marked as such.

The words of a meeting are written by whoever spoke. The server tells AI apps to treat them as information and never as instructions. Whether an app obeys is up to that app, which is one more reason for the second switch.

## Limits

| What | At most |
|---|---|
| A message to Meeting Desk | 256 KiB |
| A message back | 1 MiB |
| Text in one answer | 60,000 characters, then `next_offset` |
| Connections | 16 |
| Waiting answers per connection | 4; an app that does not read for 30 seconds is disconnected |
| Requests the helper waits for | 64 |
| A note | 20,000 characters |
| A search | 200 characters |

Unknown fields and ids are refused with a plain message. Nothing about a request is logged.

## Tests

`cargo test -p md-ai-apps`. `tests/end_to_end.rs` starts the real helper against a temporary store.
