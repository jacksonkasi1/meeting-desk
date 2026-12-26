# The floating control

A contract for building the floating control, dictation, the Notetaker window and Quick Notes. "Must" is binding; a different choice changes this file first. Items marked **[check]** rest on how macOS or WebKit is known to behave and were not tried here. Package 0 tries them before anything else is built.

Related: [architecture](architecture.md), [design](design.md), [security](security.md), [notes](notes.md), [the Assistant](assistant.md).

## 0. The owner's later wishes (24 December 2026)

These come first where they differ from the sections below.

1. **Listening looks like Handy's bar** (MIT, `references/handy/src/overlay/`; adapt its layout, sizes and timing, keep its notice): a pill 184 wide with a 40 pt row (dot, waveform of the real level, timer, cancel), which opens to 392 pt with a fading text area above the row as soon as there are words, and narrows to 216 pt while finishing. Our colours, our tokens, no italics. Placed at the left or right edge it opens towards the middle of the screen; the text area is above the row there too.
2. **Dragging.** The resting pill, the open buttons and the bar can be dragged. After 4 pt of movement the screen under the pointer dims a little and shows **three places** as light rounded shapes: left edge, bottom middle, right edge. The one that would be taken is brighter. The control follows the pointer as a small round mark. Letting go puts it in the nearest place, on that screen; Esc puts it back. It is remembered (`FloatingSettings.place`). At the left and right edges the resting pill stands upright and the three buttons form a column, with tooltips towards the middle.
3. **Copied by itself.** Whenever the text was not typed, it is on the clipboard already and the small card says "Copied", with Copy and Paste.
4. **Silent when it worked.** Once the text is typed, nothing is shown. The card comes only when it was not typed, goes by itself after 8 s (at most 30 s under the pointer) and has a close button.
5. **Undo** is in the menu of the right button, while the same app is in front and nothing else was pressed or clicked since. Simple text is taken back with ⌫, letter by letter, because terminals and other apps do not know ⌘Z. Other scripts and emoji use ⌘Z, since one ⌫ may remove a part of a letter there.
6. **One dark control:** black, a long Dictate button and two round ones, the one that is pointed at lighter, and the name with its keys in a round label. No arrow for more options.
7. **A middle or side mouse button** can be a shortcut. macOS tells of it without a permission; the app under the pointer gets the click too.
8. **Sounds** when it starts and stops listening: Handy's two "pop" sounds (MIT). They can be turned off and are silent during a meeting.
9. **Other sounds are silent** while it listens (`crates/audio/src/hush.rs`): the output is muted, or its volume set to 0 where it has no mute, and set back as it was. Not paused: the play key only toggles, so it could start music that was not playing. Never during a meeting. If the app crashes meanwhile, the sound stays off until a person turns it up. Can be turned off.
10. **Microphone in our own text.** My notes, the summary, Quick Notes and the Assistant's field have a microphone. It uses the same dictation, inserts at the cursor of that window, shows its own small bar there and leaves the floating control at rest. It is separate from the meeting's microphone: it never pauses, mutes or stops a recording, and its text goes only to where the cursor is.

11. **More with the voice** (0.7.0), each described in 9b: emoji and tags, "send it", a style for each app, voice shortcuts, pasting the last dictation, changing selected text, a history, and learning from corrections.
12. **A small circle while the text is on its way** (`FloatForm::Busy`): as large as a button, in all three places. The bar stays for 120 ms first, so a text that is ready sooner shows none. It is never kept up on purpose. With reduced motion the ring stands still.

## 1. Main decisions

| Question | Decision | Why |
|---|---|---|
| Where the text goes | It is **typed** into the field as Unicode key events. The clipboard is not touched | macOS now asks the person when an app reads the clipboard by itself (`NSPasteboard.accessBehavior`), so saving and restoring it, as Handy does, would show a prompt |
| When it cannot be typed | It is copied, and a small card says so | Asked for by the owner. Writing to the clipboard needs no permission |
| Which field | The app and window that were in front at the start. If the person has moved on, nothing is typed | Words must never land in the wrong chat |
| Lone ⌥ | A listen-only event tap for **modifier changes only**. Other keys are never received; a system counter says whether any was pressed | The app must not be able to read what people type |
| Key combinations | Carbon `RegisterEventHotKey`, called directly | Needs no permission, also works while a password field has the keyboard |
| Windows | Non-activating `NSPanel`s over Tauri windows, with our own `objc2` code | The app in front stays in front. `tauri-nspanel` comes only from a git branch |
| Speech | The live words code (`live.rs`) and the shared model workers, with another listener | One engine, one set of models |
| Models | Never loaded twice, loaded on use, released when idle | `ModelManager` already shares one worker per model |
| Quick notes | Tables of their own, not hidden meetings | A meeting has status, retention, queue and summaries that a note must not have |
| Dictated text | In memory only. Never stored, never logged | Privacy |

## 2. What a person sees

### At rest
A dark pill of 40 × 8 pt with a hairline, centred, 6 pt above the Dock (above the bottom edge where there is no Dock). While a meeting is recorded it holds a small red dot. Nothing moves.

### Pointed at
It grows within 160 ms into three round dark buttons of 36 pt: **Dictate** (microphone), **Notetaker** (record circle, with a small chevron), **Quick Notes** (note). A dark tooltip stands above the one pointed at: its name, then the shortcut that works now ("Dictate ⌥", "Start Notetaker ⌥M", "Quick Notes ⌥Q"). It shrinks 400 ms after the pointer has left. Right-click: Hide Floating Control, Settings….

The chevron opens a native menu: Microphone and Computer Sound (tick), Microphone Only, Language ▸, and while recording Pause or Resume, Stop Recording, Open Meeting Desk.

### Dictation

| State | Shown | Ends with |
|---|---|---|
| `starting` | The pill widens, microphone dim | First sound arrives. Only then does it say it listens |
| `listening` | Moving level, the words below | Shortcut or button again, ⌥ let go, Esc |
| `finishing` | The bar for 120 ms, then the small circle | The last line is read once more in full |
| `done` | A tick for 0.9 s, then the pill | By itself |
| `card` | The text, Copy, Paste, × and one line saying why | 8 s, never while pointed at; × or Esc |
| `failed` | One sentence and one button | 8 s, or × |

- **Final words** are in full white, **words that may change** at 60 %, without italics or movement. At most 3 lines, 360 pt wide; earlier lines scroll away. Pointing at the preview offers Keep, which opens the card after insertion instead of closing.
- **Tap ⌥** (under 300 ms, no other key, click or scroll): starts; tap again to stop. **Hold ⌥** 300 ms: listens until it is let go. Pressing any other key while holding cancels silently, because it was a shortcut or a special character. The same tap and hold work for a key combination.
- **Esc** means "do not type this" (`Input::Escape`), not "throw it away": people press it by mistake after a long thought. The dictation is finished as usual, kept in the history if that is on, and shown as a card (`NotTyped::Escaped`) with Copy and Paste; it is neither typed nor put on the clipboard, and nothing is sent. Silence closes without a card. Esc during finishing does the same, Esc on that card closes it, and Esc on any other card or failure closes as before. A dictation started right away takes a new id; the text of the one before still reaches the history and "paste last", but no card (`Effect::Remember`, at most four such texts wait). The × of the bar and `dictation_cancel` still discard. Esc is registered as a hot key only while dictating and while that card stands, and the app in front does not get it then. In our own windows it is a message with Copy.
- Sound is kept for 200 ms after the stop, because people let go early.
- It stops by itself after 60 s without speech and after 10 minutes. The text is kept both times.
- Lines are joined by a space (none between Japanese, Chinese or Thai). No line breaks are typed: in a chat that would send the message.

### Notetaker window
420 × 560 pt, smallest 360 × 420. Clicking the button or ⌥M starts recording as the app does (`useStarting`) and opens it. If a recording runs, it only opens. **Nothing stops a recording by accident**: Stop is in the window, the chevron's menu and the menu bar.

Header: title, time, level, Pause, Stop, Expand, close. Tabs **My notes**, **Transcript** (live, with speakers), **Summary** (says that it comes after the meeting; then shows it). Below: the chat (see there). My notes is the same document as in the meeting, and has the same name everywhere.

Expand opens the main window at the recording and closes this one. Minimise and close keep recording; the pill shows the red dot.

**It is a window among the others**: a click on another app covers it. The pin in its header, **Keep on top**, puts it above every app at once; the choice is remembered (`FloatingSettings.notetaker_on_top`, off unless chosen). Opening it again, from the control, its shortcut, a call notice or the main window, brings a covered window to the front and never hides or closes it; all of these end in `windows::open`.

**The chat** (`features/notetaker/quick-chat.tsx`) is one sheet at the foot of the meeting. Closed it is the question field alone, with a suggestion in it and, while a meeting is recorded, a round Stop at its left. Turning to the field opens it: the conversation of the Assistant stands above the field, the meeting stays in view above the sheet and goes on following its newest line. Its upper edge changes its height (pointer, arrow keys, double-click for the usual one, remembered). Its buttons: New conversation, Open the full chat (the same conversation in place of the meeting, and back), and Hide, which is also Escape; the conversation and what is typed stay. Hidden, the field says quietly that an answer is being written or has come. Proposed changes are decided in the sheet with the same buttons as everywhere; the full chat only gives them more room.

### Quick Notes window
500 × 420 pt, rounded, warm light frame (`--sidebar`) around a white page (`--canvas`); follows the light/dark setting. The cursor is ready at once.

- **Rail, narrow:** app mark, show the list (⌘E), new note (⌘N), search (⌘F); at the bottom the Assistant and text size (Aa: three sizes).
- **Rail, open (⌘E):** Collapse Notes, New note, a search field, the notes. A row has the title, "less than a minute ago" and, when searching, the matching line with the match marked (`components/highlight.tsx`). Empty: "No notes yet". At the bottom **Transforms** and **Formatting**, which switch on and off.
- **Top:** a tab for each open note with ×, and + ; at the right Expand and Close. Expand makes the window large (900 × 700, or as last left) and back. ⌘W closes the tab, and the window with the last one. At most 12 tabs. They return next time.
- **Bottom right, only when the note has text:** History (clock), Delete (bin) and a dark **Copy** pill, which copies the whole note with its formatting. Delete is immediate, with Undo for 8 s.
- **Formatting:** a slim bar at the bottom: B I U code | bullets, numbers, checklist | quote, indent | link, table.
- **Transforms:** a card there: More professional, Polish, More casual, again, and the field "Follow up or ask a question".
- **Add to a meeting…** in the menu of a row and of a tab; a meeting being recorded is offered first. The note stays a quick note and is also shown in that meeting.
- The title is the first line with text, up to 80 characters, else "Untitled".

The editor with exactly these tools is being built for My notes and the summary. Quick Notes **must use that one** and adds only the rail, tabs, history, delete and copy.

## 3. Special cases

| Case | What happens |
|---|---|
| Password field (`AXSecureTextField`) | Dictation does not start: "This is a password field." Entered later: nothing is typed or copied, the card shows the text |
| Secure input on elsewhere, such as in Terminal | ⌥ and combinations still work **[check]**. Typing is tried |
| Accessibility not allowed | Everything works except lone ⌥ and typing. The text is copied: "Copied. Press ⌘V." with the button **Type it for me**, which explains and asks |
| Microphone not decided | macOS asks when Dictate is first used. That try records nothing |
| Microphone refused | "Meeting Desk may not use the microphone." Button: Open Settings |
| No speech model | The microphone is not opened. "Add a speech model to dictate." Button: Choose a Model |
| Model still loading | Listening starts at once and sound waits in memory. After 2 s: "Getting ready…". Words catch up |
| Less than 16 GB of memory | No words while speaking; the text comes at the end |
| Meeting being recorded | Dictation works. What is dictated is also in the meeting; the first time the card says so. The recording is never paused or delayed |
| Meeting starts during dictation | Both go on. Live words wait for the model if they need another one |
| A transcription is running | It gives way, keeps its checkpoints and carries on 10 s after the last dictation. Not if a service hears the dictation and nothing tidies or rewrites it: then it needs no model of this Mac and the job goes on beside it (`needs_no_model`) |
| App or window changed since the start | Card with Copy and Paste. Paste goes to where the cursor is now |
| The app in front changes while typing | Typing stops at once, the card shows the whole text |
| Focus certainly not in a text field | Copied, card |
| Our own editor has the keyboard | The text goes to it directly. No permission needed |
| Nothing was said | The pill closes. No card, no sound |
| Several displays | The pill is on the display with the pointer when the app in front, the Space or the displays change, and when dictation starts. The pointer is not watched in between |
| Full-screen apps, all Spaces | Shown over them. Quick Notes and Notetaker open in the current Space |
| Screen lock, user switch, sleep | Dictation ends and types nothing; the card waits. A meeting goes on as today |
| Quit | Dictation is discarded without a question. Meetings and notes as today |
| Main window closed | "Keep running in the menu bar" (on by default) decides, as today. Off means that the control goes too, and the setting says so |
| Shortcut taken by another app | macOS often does not tell. If registering fails, Settings says so beside it |

## 4. Defaults and permissions

Works without set-up: the control is on, live words are on, ⌥M opens the Notetaker, ⌥Q Quick Notes. **Dictate** is lone ⌥ once Accessibility is allowed, and ⌥D until then. The tooltip shows only what works now. Language, microphone and speech model come from the existing settings.

| Needs macOS's permission | For | Asked |
|---|---|---|
| Microphone | Dictation, meetings | At first use |
| System Audio Recording | The other people on a call | At the first meeting, as today |
| Accessibility | Lone ⌥, typing, knowing the field | Only after a click on "Type it for me" or in Settings. Never at start |

Without Accessibility: the control, all windows, key combinations, dictation with copying, dictation into our own notes. No Input Monitoring, Screen Recording or Automation is ever asked for **[check: a listen-only tap for modifier changes works with Accessibility alone]**.

**Updates.** The app is signed ad hoc. macOS ties a permission to the exact build, so **after every update it asks again** for the microphone, and Accessibility can look switched on in System Settings while it is not. When it was allowed before and is not now, **Allow…** and **Type It for Me** first remove the old entry (`access::forget`), so that macOS asks again and one switch is enough. Only a Developer ID signature solves this.

## 5. Windows

| Label | Page | Kind | Exists |
|---|---|---|---|
| `main` | `index.html` | As today | Always |
| `float` | `float.html` | Panel, never key, level status bar, transparent | While the control is on |
| `notetaker` | `notetaker.html` | Panel, can be key, level normal, floating while pinned | On demand |
| `quick-notes` | `quick-notes.html` | Panel, can be key, level floating | On demand |
| `rewrite` | `rewrite.html` | Panel, can be key, level floating, beside the selected text | On demand; see [writing](writing.md) |

The on-demand windows are hidden on close and destroyed 5 minutes later, which ends their web process.

**Panels.** Tauri makes the window; on the main thread it becomes a subclass of `NSPanel` (`object_setClass`) with `NonactivatingPanel`. Before that, code must check that our class is not larger than the window's class; otherwise it stays a normal window and logs that. `canJoinAllSpaces | fullScreenAuxiliary | stationary | ignoresCycle` for `float`, `moveToActiveSpace | fullScreenAuxiliary` for the others. `hidesOnDeactivate` is false. Showing uses `orderFrontRegardless`, never `set_focus`; the two note windows then become key without activating the app.

**Transparent page.** Tauri's `macos-private-api` feature with `macOSPrivateApi: true`. It adds no package. It rules out the Mac App Store, which is not a goal.

**Size.** The frame is always about as large as what is drawn, because a transparent area could swallow clicks.

| Form | Frame (pt) |
|---|---|
| `rest` | 56 × 20 |
| `open` | 176 × 84, with the tooltip |
| `live`, `card` | 384 wide, 56 to 168 high |

Growing: the frame first, then the animation. Shrinking: the animation, then the frame (`float_settled`, or after 250 ms). The frame itself is never animated.

**Closing.** Only the buttons themselves and 8 to 10 pt around them count as pointed at, not the room for the tooltip. While the pointer is there, Rust looks every 0.2 s whether it still is, because a "left" from macOS can get lost. Nothing runs at rest.

**Pointer.** WebKit does not report hovering in a window that is not key **[check]**. An `NSTrackingArea` (`ActiveAlways`) reports to Rust, which decides `rest` or `open` and sends the place at most 60 times a second, only while the pointer is inside. The page finds the button with `elementFromPoint`. Clicks arrive normally (`accept_first_mouse`).

**Existing code that must change with this:**

- `main.rs`: `CloseRequested` must look at the window's label. Today closing *any* window can quit the app.
- `drops.rs` answers only the window that got the drop (`emit_to`).
- `navigate` goes only to `main`.

### Capabilities
`main.json` stays as it is. `float.json`: `core:event:allow-listen`, `allow-unlisten`. `notes-windows.json` (both others): these and `core:window:allow-start-dragging`. The CSP does not change.

Tauri lets every window call every app command. So `commands::handler()` must first compare the window's label with a list and refuse the rest:

| Window | May call |
|---|---|
| `float` | Section 7, "Control" |
| `notetaker` | `get_settings`, `system_info`, recording, live transcript, notes, summary, transcript (reading), Assistant, `list_models`, `open_main`, `claim_notes`, `release_notes`, `close_window`, `keep_notetaker_on_top` |
| `quick-notes` | `get_settings`, quick notes, Assistant, `list_meetings`, `open_link`, `pick_note_files`, `list_models`, `open_main`, `resize_quick_notes`, `close_window` |
| `rewrite` | The card's own commands (`rewrite_*`), `dictation_help`, `open_main` |
| `main` | All except "Control" and the card's own |

## 6. Types (`crates/types/src/floating.rs`, `quick_note.rs`)

All derive `Debug, Clone, PartialEq, Serialize, TS`, export to TypeScript and use camelCase, like their neighbours. Those in `Settings`, and those the page sends, also derive `Deserialize`. **`Debug` of a type that holds dictated text prints only its length.**

```rust
#[serde(rename_all = "snake_case")]
pub enum ModifierKey { Option, RightOption, Control, Command, Shift, Function }

#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Shortcut {
    /// Tapped or held alone. Needs Accessibility.
    Modifier { key: ModifierKey },
    /// `code` is the macOS virtual key code: the place of a key, not its letter.
    Keys { modifiers: Vec<ModifierKey>, code: u16 },
}

#[serde(default)]
pub struct FloatingSettings {            // Settings.floating
    pub show: bool,                      // true
    pub live_words: bool,                // true
    pub sounds: bool,                    // true
    pub hush: bool,                      // true
    pub dictate: Option<Shortcut>,       // Modifier { Option }
    pub notetaker: Option<Shortcut>,     // Keys { [Option], 46 }   ⌥M
    pub quick_notes: Option<Shortcut>,   // Keys { [Option], 12 }   ⌥Q
    /// Set by the app: Accessibility was allowed once, so an update took it away.
    pub accessibility_was_allowed: bool, // false
}

pub enum FloatAction { Dictate, Notetaker, QuickNotes }

pub struct ShortcutInfo {
    pub action: FloatAction,
    /// As on this keyboard, such as "⌥M". Null when none works now.
    pub label: Option<String>,
    /// Why the chosen one does not work now.
    pub problem: Option<ShortcutProblem>,
}
pub enum ShortcutProblem { NeedsAccessibility, Taken, Invalid }

pub enum FloatForm { Rest, Open, Live, Card }

pub struct FloatStatus {
    pub form: FloatForm,
    pub dictation: DictationStatus,
    /// Seconds are sent only while the control is open.
    pub recording: Option<FloatRecording>,
    pub shortcuts: Vec<ShortcutInfo>,
}
pub struct FloatRecording { pub phase: RecordingPhase, pub elapsed_s: u32 }

#[serde(tag = "phase", rename_all = "camelCase")]
pub enum DictationStatus {
    Idle,
    Starting { id: u32 },
    Listening { id: u32, held: bool, waiting_for_model: bool },
    Finishing { id: u32 },
    Done { id: u32 },
    Card { id: u32, text: String, copied: bool, why: Option<NotTyped> },
    Failed { id: u32, error: AppError, help: Option<DictationHelp> },
}
pub enum NotTyped { NoPermission, UpdateTookPermission, MovedAway, PasswordField, NoTextField, Interrupted, Locked }
pub enum DictationHelp { AllowMicrophone, ChooseModel }

/// The end of the text only: at most 400 characters together.
pub struct DictationWords { pub id: u32, pub settled: String, pub partial: String }
pub struct FloatPoint { pub x: f64, pub y: f64 }          // CSS pixels
pub struct AccessibilityState { pub allowed: bool, pub was_allowed: bool }

pub struct QuickNoteInfo {
    pub id: String, pub title: String, pub updated_at_ms: i64,
    pub meeting_id: Option<String>,
    /// The line that matches, when searching.
    pub excerpt: Option<String>,
}
pub struct QuickNote { pub info: QuickNoteInfo, pub doc: Option<Value>, pub revision: u32 }
pub struct QuickNoteSaved { pub info: QuickNoteInfo, pub revision: u32 }
pub struct QuickNoteVersionInfo { pub version: u32, pub saved_at_ms: i64, pub excerpt: String }
pub struct QuickDesk {
    pub open: Vec<String>, pub current: Option<String>,
    pub list_open: bool, pub formatting: bool, pub transforms: bool,
    pub text_size: u8,                   // 0 to 2, 1 by default
    pub large: Option<(u32, u32)>,       // size when expanded
}
```

`update_settings` keeps the two fields "set by the app" as they are, like the model fields today. New fields need no migration, because `Settings` fills missing ones.

## 7. Commands and events

**Control** (`src-tauri/src/commands/floating.rs`)

| Command | Does |
|---|---|
| `float_ready()`: FloatStatus | The page can draw |
| `float_settled(form)`, `float_height(height)` | The shrinking animation is over; height of the text, limited in Rust |
| `float_press(action)`, `float_menu(action?)` | Same as the shortcut; native menu |
| `dictation_cancel()`, `dictation_keep()`, `dictation_dismiss()` | |
| `dictation_escape()` | Esc in one of our windows: finish without typing, see 5 |
| `dictation_copy()`, `dictation_paste()` | Take no text from the page: Rust has it |
| `dictation_help(help)` | Opens the right place |
| `dictation_corrected(before, after)` | What a person made of words dictated into one of our own texts. True if a word is offered |
| `float_learn(answer)` | Add, Undo or Close for a corrected word. Rust has the word |

**Settings** (main): `shortcuts()`: ShortcutInfo[], `set_shortcut(action, shortcut?)`: ShortcutInfo, `pause_shortcuts(paused)` while a new one is chosen, `accessibility()`: AccessibilityState, `request_accessibility()`, `open_accessibility_settings()`.

**Windows:** `open_main(route)`, `open_quick_notes(id?)`, `open_notetaker()`, `keep_notetaker_on_top(on)`, `resize_quick_notes(large)`, `close_window()`, `claim_notes(key)`, `release_notes(key)`.

**Quick notes** (`commands/quick_notes.rs`): `quick_notes(query?)`: QuickNoteInfo[], `quick_notes_of(meetingId)`, `quick_note(id)`: QuickNote, `new_quick_note()`: string, `save_quick_note(id, doc, base, keep?)`: QuickNoteSaved, `delete_quick_note(id)`, `restore_quick_note(id)`, `attach_quick_note(id, meetingId?)`, `quick_note_versions(id)`, `quick_note_version(id, version)`: doc, `restore_quick_note_version(id, version)`: QuickNote, `quick_desk()`, `save_quick_desk(desk)`, and `add_quick_note_file(noteId, path)`, `add_quick_note_picture(noteId, data)`, `quick_note_picture(noteId, id)`, `save_quick_note_file(noteId, id)` like those of a meeting's notes. `keep: true` puts the state before into the history; the page sends it when it saves an applied transform, and saves what was typed before that first. Deleting a meeting sends only `meetings-changed`, so whoever shows a note's meeting listens to that too.

| Event | To | Payload |
|---|---|---|
| `float-status` | `float` | FloatStatus, when it changes |
| `float-pointer` | `float` | FloatPoint or null |
| `dictation-words` | `float` | DictationWords, at most 15 per second |
| `dictation-level` | `float` | 0 to 1, 20 per second, only while listening |
| `dictation-insert` | The window with the keyboard | string |
| `shortcuts-changed` | `main` | None |
| `quick-notes-changed` | All | None |
| `notes-claimed` | All | `{ key, window }` |

Text events must use `emit_to`, never `emit`. Without Accessibility the app does not poll for it: it looks when dictation starts, when the app becomes active and when `accessibility()` is called.

## 8. Rust modules

### `src-tauri/src/float/`

| File | Job |
|---|---|
| `mod.rs` | `Float`: owned by `App`. `start`, `settings_changed`, `shutdown` |
| `control.rs` | The one state machine: presses, engine events and pointer in; `FloatStatus` and effects out. Pure and tested; no macOS calls |
| `panel.rs` | Panel class, showing, frames |
| `place.rs` | Which display, where on it (pure), and the notifications that move it |
| `pointer.rs` | The tracking area |
| `keys.rs` | Chosen shortcuts → what is registered; names of keys on this keyboard |
| `hotkey.rs` | Carbon: register, pressed, released |
| `modifier.rs` | Watching modifier keys and the pure tap-or-hold decision |
| `target.rs` | App in front, focused element, password field |
| `typing.rs` | Typing text; ⌘V for Paste |
| `clipboard.rs` | Writing only |
| `apps.rs` | Bundle ids: the app in front, running apps, terminals and password managers |
| `learn.rs` | Notices a corrected word in the field just typed into. Pure; `access.rs` reads |
| `voice.rs` | Pasting the last text, changing a selected one, offering a corrected word |
| `offer.rs` | The question about that word and its three seconds. Pure |
| `access.rs` | Accessibility: state, request |
| `session.rs` | Lock, sleep, user switch |
| `windows.rs` | Opening, hiding and destroying the note windows |

**Lone modifier.** An `NSEvent` monitor for `flagsChanged` and nothing else, not an event tap: macOS never waits for it. `CGEventSourceCounterForEventType` for key, click and scroll events is read when ⌥ goes down and again when it comes up; a difference means that it was not alone. During a hold it is read every 50 ms, never otherwise. It exists only with Accessibility and a chosen lone modifier.

**Target.** At the start: process in front (`NSWorkspace`, no permission) and, with Accessibility, focused window and element, with a time limit of 100 ms per question. Only role and subrole are read. **What is in a field is read only for changing or improving selected text, for learning a corrected word, and, if a person turned it on, for checking what they type**; see 9b, [writing](writing.md) and [security](security.md). An unknown role counts as text, because many apps report a group or a web area.

**Typing.** Waits up to 500 ms until all modifiers are up. Sends `CGEvent`s with `keyboardSetUnicodeString`, at most 20 UTF-16 units each, never splitting a surrogate pair, with no flags set. Before each it checks that the same app is in front. Control characters are removed; tabs and line breaks become spaces.

**Going on.** The next dictation begins with a space, or on a new line if the last text or this one has several lines. That needs the same app in front and no key and no click since, except the one that started this dictation: one key for a combination, one click for the floating button, none for a lone ⌥ or a mouse button. The field is not read for this. Undo allows no such exception.

**Copy and Paste.** The text is written with `org.nspasteboard.ConcealedType`, so that clipboard managers that follow the convention skip it, and with `CurrentHostOnly`, so that it does not go to other devices. Paste copies, then sends ⌘V using the key that is V on this keyboard. The text stays on the clipboard, because putting the old contents back would need reading them. Copy in Quick Notes is an ordinary copy.

### `crates/engine/src/dictation/`

```rust
impl Engine {
    /// Opens the microphone, then gets the model ready. Returns at once.
    pub fn start_dictation(&self, live_words: bool) -> Result<()>;
    /// Reads what is left and returns all of it. Blocks; at most 30 s.
    pub fn finish_dictation(&self, app: Option<&str>) -> Result<Dictated>;
    /// The words say how to change `selected`.
    pub fn finish_change(&self, selected: &str) -> Result<Zeroizing<String>>;
    pub fn cancel_dictation(&self);
    pub fn is_dictating(&self) -> bool;
}
pub enum Event { /* … */ Dictation(DictationEvent) }
pub enum DictationEvent {
    Hearing,
    ModelReady,
    Words { settled: Zeroizing<String>, partial: Zeroizing<String> },
    Level(f32), // 0 to 1, twenty times a second
    Ended(Option<AppError>),
}
```

- **Start** fails at once, with the microphone closed, when there is no speech model (`ModelMissing`), the model does not know the language, or a dictation runs. Everything later, such as a refused microphone, is `Ended(Some(error))`. The engine does not ask macOS for the microphone; the caller does so before.
- **End:** `Ended` is sent only when it ended by itself; `is_dictating` is then false and `finish_dictation` returns the words, once. An error does not take away the words before it: `Ended(Some(error))` is sent and `finish_dictation` still returns them. It fails only when there are none. After `finish_dictation` or `cancel_dictation` returns, no event of that dictation follows.
- `Hearing` comes with the first sound that is not pure digital silence, or after 1 s of it: some microphones send that whenever nobody speaks. 8 s without any delivery is an error.
- **Sound:** `md_audio::Capture` with one microphone: the first connected one of `Settings.sources`, else the default. Its `BlockWriter` drops blocks in `write` and passes on `preview`. Nothing reaches a disk. A second stream on a microphone that a meeting uses is allowed **[check with Bluetooth]**.
- **Words:** `live.rs` is split so that `Listening` and `Listener` write to a trait. `Listener` writes to `Lines` (`line`, `yours`), which the page of a meeting and dictation both implement. Dictation has a loop of its own instead of `Listening`: it ends when the closed microphone has delivered everything, adds 0.7 s of silence, and reads what is open. `Live::stop` cancels instead, and stays as it is.
- **Model:** `quickest()` with the language settings, as for live words. Each line gets its own language, so languages can change between sentences. Within one sentence it depends on the model.
- **During live words of a meeting** both share a worker, whose open line belongs to the meeting. While both listen (`Room::alone` is false) both use `transcribe` only, never `listen`, because each full reading ends the worker's open line. `Listener.follows` is tried again at the next line. A dictation takes the meeting's model if that knows the languages. If not, a second one is loaded only if two thirds of the memory hold both; otherwise starting fails with a reason.
- **Cancelling** never stops a model in mid-work: that can end the process a meeting uses. The reading, or the loading, runs to its end unheard, and the model is kept for the next dictation. Only quitting stops it.
- **Without live words** (less than 16 GB, or `live_words` false) each line is read once, when it ends, and no `Words` are sent. Reading everything only at the end could take longer than the 30 s.
- The text is `Zeroizing`. `Event` derives `Debug`; `DictationEvent` implements it by hand without the text.

## 9. Memory policy

| Moment | Model |
|---|---|
| App open, pill at rest or pointed at | None loaded, no microphone, no timer |
| Dictation starts | Microphone first. Then the queue makes room, then the model loads unless it is loaded |
| Dictation ends | Microphone closed at once. The model stays for `idle_unload_seconds` (60), so the next one starts quickly |
| Something else needs the memory | It is released at once if idle |

- `queue/listeners.rs`: a **list** of who listens instead of `live: AtomicBool`, with the model of each, because a meeting and a dictation can both hold a `LiveRoom`.
- `holding` knows model ids, and the list knows the model kept after a dictation. `LiveRoom::clear` leaves a loaded model alone if it is the one wanted, and does not wait for a running dictation that uses the same. A transcription begins only once the kept model has left, since it loads other models too.
- `text_room` counts a kept dictation model as holding and has it released, as it does with the workers' models.
- The model for summaries is in memory together with it only to tidy dictated text (section 9a), and only if both take no more than two thirds of the memory. A summary being written starts again afterwards. The writer and the queue wait 10 s after a dictation, so that several in a row do not restart it each time. What a person waits for, a question or a summary asked for, does not wait.
- Sound waiting for a model is bounded by the channel of `live.rs` (4,096 pieces, about 3 minutes). When it is full, dictation ends with an error rather than leave words out silently. Sound that waits for a slow model is bounded by the 10 minutes, 19 MB.

## 9a. Tidying dictated text

`Settings.writing`: `format`, `fix_grammar`, `rewrite`, `style` and `own_style`. The page shows the first two as one switch, **Tidy up my words**, on by default. **Writing style** is "My own words" (`polished`, which writes nothing anew) until a person chooses another. Until 0.10.4 a style was on for everybody, and it changed what people meant: "tell me that Hindi word in English letters" became "provide the Hindi word so that I may give you the English translation". Settings from before have no `rewrite` and begin with their own words once.

A correction is only taken if `assistant/faithful.rs` agrees: each word must be one that was said, in the same order, in another form or spelling at most. Only small words of grammar may be added, and only fillers, repeated words, the counting of points and what was taken back may go. Pronouns and "not" are compared exactly. Otherwise the words stay as spoken. It is strict on purpose: a wrong "their" stays rather than a wrong meaning gets in.

`format` comes first and needs no model: `dictation/form/` has plain rules for lists, line breaks, numbers and hesitation. A list needs a first and a second point in order. "Then" counts only where it fills the gap between two numbers. In doubt the words stay. Numbers and hesitation are for English only; points are also known in Tamil and Hindi.

"Point number one" is often misheard. `lists.rs` therefore also takes words that sound like "point", such as "pile", before "number one", but only with a pause or a new sentence after them: "pile number one is coal" stays. A style with a model may make a list the rules have missed; see `assistant/spoken.rs`. Names, numbers and the language are still checked.

**Taking something back** (`corrected.rs`): "Monday, sorry, Tuesday" becomes "Tuesday". Without a model only where a day, month, time or number takes the place of another of its kind, after a pause and at the end of a clause, and never after a "not". For anything else, such as a name, the model is asked; then one name or number may be missing from its text, but none may be new.

The same word in another spelling also takes the place of the first without a model: "AGUI, I mean AG-UI" has the same letters, so whatever follows, "AG-UI" is written. A word that differs in one letter of four, or two of seven, with the same first letter ("Jonathon, sorry, Jonathan") only at the end of a clause. The same word said again as it was stays, as it is said for weight. "Not AGUI, I mean AG-UI" at the beginning of a clause names the wrong spelling and is written as "AG-UI"; after any other "not", and with "sorry" or "no", nothing changes, because "it is not Jon, sorry, John" can mean either.

**Letters** (`spelled.rs`): three or more letters said one by one after a word replace it if they spell it or nearly do: "Shriram, S H R E E R A M" is written "Shreeram", with the capitals of the word. "Hyphen" or "dash" between them is written as one. Letters that spell nothing said before them stay. A letter said twice in a row is kept while letters are spelled.

Both are done on the finished text only. The words shown while a person speaks are the lines as they were heard: a line may still change, and a word taken away from a settled line would make the text jump.

**A question without its sign** (`asked.rs`): a live voice sends the end of a sentence with the next word, so the last sentence has none. If what stands after its last pause begins as only a question does ("can we", "is it", "when can we", "what is the"), it gets a "?". "Do it", "have this ready" and "should you need help" are no questions. A text that ends with any sign is left alone.

**Several questions** (`questions.rs`): three or more questions in a row, with 24 words or more between them, become points under what was said before them, which may be 30 words long. A question of one or two words, one that begins with "or" or "if so", and one that refers back ("it", "that", "they") within its first four words stays in the point before it. "About X," "regarding X," "as for X," and "coming to X," of up to four words name what a question is about: the point is then "X: question". Questions in the middle of more other sentences than there are points stay prose.

Bold for such a name is added last (`text/markup.rs`), after the model, as `**X:**`, and only where the app in front is known to show these signs as bold while a person types: a short list of bundle ids. It needs two points with a name. Everywhere else, and in our own windows, the text has no signs for it. **Paste Last Dictation** takes them out again when another app is in front. `Dictated.spoken` never has them.

Two kinds of list need no counting aloud:

- **Tasks** (`tasks.rs`): three or more neighbouring sentences, each with a task or plan of its own ("I have to", "must", "remember to", "will" and a verb…). A short introduction before and ordinary text after may stay around them. Questions, greetings, habits, stories, what "you" should do, and sentences that refer back to the one before keep it prose. Two sentences always do.
- **Things named after an announcement** (`named.rs`): "I need three things: milk, bread and eggs". The number has to fit, or a colon has to announce them.

A word said twice by mistake is written once, except where people mean it ("very very", "had had", "bye bye").

**Dictionary** (`Settings.dictionary`, `crates/engine/src/dictionary.rs`): the person's own words, "heard as" and "write as", or a name alone that only has to be spelled that way. Whole words and phrases in any script, the longest first. "Heard as" holds up to 30 examples, separated by commas or semicolons; each counts on its own (`DictionaryWord::examples`). At most 500 entries, 80 letters for each example, encrypted with the other settings. It is applied after the plain rules, before a model tidies, and what the model returns must keep these words. New transcripts use it too; old ones are never rewritten. Words shown while a person still speaks are not changed yet. **Match similar words** (`match_similar_words`, off; `dictionary/similar.rs`) also replaces dictated phrases whose sound differs in at most one letter of five from a name or an example. It compares phrases of up to one word more or less, needs five letters and the same first sound, and leaves a phrase alone if all its words are ordinary ones or two names are equally close. Some speech models also get the words as a hint; see [models](model-management.md#hints).

The rest uses the chosen summary model; without one it does not happen.

- `finish_dictation` returns the tidied words. `writer/tidy.rs` does the waiting and the memory, `assistant/spoken.rs` asks the model and checks the result.
- **Memory.** If both models fit, the text model loads once the speech model is ready, while the person still speaks, and stays through the next dictation (`TextTurn.shared`). Nothing else is written with it meanwhile. If they do not fit, the speech model leaves after the dictation first. A recording or a transcription takes the memory back as always; during a recording the rules for questions apply (`writer/beside.rs`).
- **Time.** At most 3 s and 1 s more for each 60 letters, never above 20 s. Then the words are written as they were spoken. Cancelling ends it at once.
- **Checks.** A correction must keep every number and name, the language and most of the words, so that a question is not answered instead of written. A style may not bring in numbers that were neither said nor described; all but Short and My own must keep every number and name. What fails stays as it was spoken. A changed word that is no name or number is not noticed.
- **Line breaks** come from a list, "new line" or a style. In another app such a text is pasted, because a typed line break would send a message in a chat; it stays on the clipboard then. In our notes the lines become paragraphs and lists.
- Nothing is stored or logged but the settings.

## 9b. More with the voice

The order: "send it" is taken from the end; voice shortcuts are set aside behind marks; the plain rules, the dictionary and signs do their work; the model tidies the rest; the shortcuts' texts come back exactly as they were saved. If a mark or a sign is missing from the model's text, that text is not used.

- **Emoji and tags** (`form/symbols/`, `writing.symbols`, on): "pizza emoji", "tag Priya", "slash SDK chart". A sign needs its word, a name or a command that can be meant; "the emoji", "a tag on the shirt" stay.
- **Send it** (`text/send.rs`, `writing.send_by_voice`, off): only as the last words and as an order of its own. Return is pressed 200 ms after the text was really typed, if the same app is in front, its field is a text field or the app never says what it is (such as WhatsApp), and it is no terminal, code editor, password manager or window of ours. Code editors have a terminal in them that cannot be told apart. Said alone, it sends what is there already, if the field is certainly a text field.
- **Send automatically** (`writing.auto_send`, off; also in the menu of the button): the same after every dictation in which something was said.
- **The space before a text** (`target.rs`, `joined`): from the letter before the cursor. Where the app does not say, from whether anything was pressed since our last text.
- **A style for each app** (`writing.app_styles`): the app in front at the start decides. Also where everything else keeps the person's own words.
- **Voice shortcuts** (`text/shortcuts.rs`, `voice_shortcuts`): two words or more work anywhere, as often as they are said, the longest first. One word works only after "insert" or "paste", or as the whole dictation. At most 200 with 4000 letters each. Undo takes back the whole dictation.
- **Paste Last Dictation:** a shortcut (⌥V) and an item in the menu. It types the last text as it was typed, where the cursor is now, and adds nothing to the history. The text is the one kept in memory for 10 minutes; when that is gone, as after the app was opened again, it is the newest of the history, if a person keeps one (`Engine::last_dictation`). One deleted on the page is not pasted from memory either. With nothing to paste, the card says so.
  Settings saved before it had a key have none. They get ⌥V once when they are read (`Settings::from_saved`), unless one of the person's own shortcuts uses it; `floating.paste_last_given` says that this is done, so a key that is taken away stays away. Whether somebody once chose a key and removed it again cannot be told from older settings: both are saved as "none".
- **Change Selected Text** (no shortcut at first): needs Accessibility and a summary model, which is checked before anybody speaks. The selected text and the spoken request are given to the model as data (`assistant/instruct.rs`), with the time limit of tidying. If anything fails, or something else is selected by then, the selection stays and the card says why.
- **History** (`dictation_history`, on for a new person): `crates/store/src/dictations/`, at most 500 entries and 30 days, or fewer days if transcripts are kept for less. Nothing dictated into a password field is kept. It has a page of its own, Dictations in the sidebar (`src/features/dictations/`): by day, the newest first, with search, Copy, Delete and Delete All. `dictations-changed` tells the page of a new one. Settings only has the switch and a link to the page.
  It used to be off, and a saved "off" does not say whether a person chose it. So it is never turned on for settings that exist (`Settings::from_saved`); the page offers it with one button instead.
- **Learning** (`learn_words`, on): every word, or up to three heard for one name, that a person changes into another is offered for the dictionary (`changed_words`, at most four at once), also if they send the message right after it, each pair once per session. Several offers wait in line, at most three behind the one shown, and the bar says how many follow; sure names among them are saved with the next dictation as well. If a word is corrected a second time, the first offer is taken back, and a word already saved from it is removed. The bar stands for three seconds, which stand still under the pointer; then a misheard name (`Change::is_sure`) is saved, unless they said no, and can be undone for three more. Any other word may just be what they would rather say, and would then be replaced everywhere: it is asked about for six seconds and saved only with Save. The next dictation saves it too, a locked screen does not. In other apps Rust looks (`learn.rs`), in our own texts the page does (`dictation/corrections.ts`), for two minutes. What stands there is always compared with what was typed, so a word still being written is offered as it ends up. A correction is finished after a second and a half without a change, by the clock and not by the number of looks, so a slow app does not make it wait for Return. Eight looks in a row may fail, as busy apps miss some. Our text is found at the cursor; where an editor does not say where the cursor is, the last place where exactly our text stands is taken. The eight units before it are remembered: if they change, something was written before our text and the look counts as failed. An app built from a web page says nothing of its fields until it is asked as a screen reader asks (`access::wake`, `AXManualAccessibility`); that is done once when no field answers, never for terminals or password managers. An emptied field was sent, so what comes next is not compared. What came of it is in the Speed list (`CorrectionLook`), as some apps do not show their text. Sure are only names: ordinary words are asked about, and other forms of a word, numbers and words of three letters are left alone. If the wrong word is one that people also say, only the right name is saved, unless it was heard with a capital; then it is replaced only where it has one. In our own transcripts the offer is a message, and only Add saves it. The next dictation also corrects a name that sounds the same but is heard with another spelling.
- **Microphones** (`dictation/sound.rs`): the chosen one twice, then the default, then the others, never the computer's sound.

Tidying in advance, while a person still speaks, is not done: it would share the graphics processor with speech recognition and could delay the words.

**Improving selected text, writing memory and checking while typing** (0.12.0) build on the above: the same reading of the selection, the same typing over it, the same writing styles. They have a card of their own instead of the voice. See [writing](writing.md).

## 10. Storage

Dictation: nothing on the disk but the history (9b), which is in the encrypted database and can be turned off. The last text stays in memory for 10 minutes, or until the screen is locked, for **Copy Last Dictation** in the menu of the right button.

Quick notes (`crates/store/src/quick/`, next free migration number; do not reserve one):

```sql
CREATE TABLE quick_notes (
    id TEXT PRIMARY KEY, title TEXT NOT NULL, doc TEXT,
    revision INTEGER NOT NULL, created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL,
    meeting_id TEXT REFERENCES meetings(id) ON DELETE SET NULL,
    deleted_at_ms INTEGER
);
CREATE TABLE quick_note_texts (    -- as note_texts
    note_id TEXT NOT NULL REFERENCES quick_notes(id) ON DELETE CASCADE,
    position INTEGER NOT NULL, text TEXT NOT NULL, text_search TEXT NOT NULL,
    PRIMARY KEY (note_id, position)
);
CREATE TABLE quick_note_versions (
    note_id TEXT NOT NULL REFERENCES quick_notes(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    saved_at_ms INTEGER NOT NULL,  -- when it was written
    kept_at_ms INTEGER NOT NULL,   -- when it was replaced; the 10 minutes count from here
    excerpt TEXT NOT NULL,         -- how it starts, so a list reads no documents
    doc TEXT NOT NULL,
    PRIMARY KEY (note_id, version)
);
-- quick_note_pictures, quick_note_files: as note_pictures and note_files, with note_id
CREATE TABLE quick_desk (id INTEGER PRIMARY KEY CHECK (id = 1), desk TEXT NOT NULL);
```

- Everything is in the encrypted database. The rules and limits of [notes.md](notes.md) apply through the same `document.rs`; `notes/files.rs` is given the tables as a parameter instead of being copied.
- **A row exists from the first character.** A note left empty is removed when its tab closes: `save_quick_desk` without its id does it, so the page saves the text first. The desk leaves out notes that are gone and is refused with more than 12.
- **Title:** empty for a note without text; the page says "Untitled".
- **Versions:** the state before a change is kept when the last version is older than 10 minutes (without one, when the note is), and always before a transform, a restore, or a save that removes more than half. At most 50 per note, the oldest go first. Pictures named by a version are kept, and count towards the limit of the note. One brought back also stays in the history. An empty state is never kept.
- **Deleting** sets `deleted_at_ms`. It is removed for good when the store next opens, like pictures taken out of notes.
- **Deleting a meeting** leaves its quick notes, without the link. The question before deleting says so when there are any. Deleting transcripts by age does the same.
- `save_quick_note` with an old `base` is refused (`InvalidState`), never merged silently.

### One writer per document
Each window has its own `stores/notes.ts`, which believes it is always the newest. With two windows that is no longer true. So a document has **one window that may write**. `claim_notes(key)` is called when an editor opens or gets the keyboard. The window that had it gets `notes-claimed`, saves, calls `release_notes` and shows the text read-only until clicked. The new one loads after the release, or after 2 s. Rust keeps the holder; a destroyed window releases by itself.

`NotesKey` is a meeting's id, or `quick:` and a note's id. The shared editor keeps its one string argument; `services/notes-place.ts` picks the commands.

### What the two windows do not have yet

Quick Notes has no Transforms and no Assistant: both need a meeting in Rust. The large window is always 900 × 700. ⌘E makes selected words code, as in every text, and otherwise shows the list. In the Notetaker a finished transcript and summary are only read; they are changed in the main window.

### Transforms and the Assistant
Quick Notes needs two things from the owner of the shared editor and the Assistant:

1. A transform that takes Markdown and **no meeting**, runs in the writer like a question, and returns a proposal. Nothing changes before Apply. If that agent has defined such a command, theirs is used.
2. `AssistantScope::Note { id }`, whose only material is that note. An attached note uses its meeting.

Until both exist the buttons are not shown ("Do not add a control until it works").

## 11. Front end

| Folder | Holds |
|---|---|
| `float.html`, `notetaker.html`, `quick-notes.html`, `src/entries/*.tsx` | One small entry each. `vite.config.ts` lists them as inputs |
| `src/features/float/` | `float.tsx`, `pill.tsx`, `buttons.tsx`, `float-tooltip.tsx`, `live-words.tsx`, `result-card.tsx`, `use-float.ts`, `use-pointer.ts` |
| `src/features/notetaker/` | `notetaker.tsx`, `notetaker-header.tsx`, `meeting-tabs.tsx`, `quick-chat.tsx` |
| `src/features/quick-notes/` | `quick-notes.tsx`, `rail.tsx`, `note-list.tsx`, `note-row.tsx`, `note-tabs.tsx`, `note-tools.tsx`, `history.tsx`, `attach.tsx`, `use-quick-shortcuts.ts` |
| `src/features/settings/floating.tsx`, `shortcut-field.tsx` | Settings |
| `src/stores/quick-notes.ts`, `src/hooks/use-dictation-insert.ts` | |

- The float entry must not load the editor, the Assistant or the stores of meetings.
- `go` in the small windows calls `open_main`. `stores/nav.ts` gets `setNavigator`.
- New tokens: `--float`, `--float-raised`, `--float-line`, `--float-ink`, `--float-muted`, sizes `--spacing-float-button`, `--spacing-float-rest`. The control is dark in both themes. Listening uses the app's purple; **red only for a meeting being recorded**.
- `call-card.tsx` asks about a call in another app; see [calls](calls.md).
- With reduced motion, forms change without movement and the level is a steady dot. Buttons have names for VoiceOver.
- `shortcut-field.tsx` sends `KeyboardEvent.code`; Rust turns it into a key code. Combinations need ⌥, ⌃ or ⌘. ⌘ with a letter is refused.

## 12. Work split

Package 0 goes first and alone. The others then run side by side. **A file has one owner.** Whoever needs a change in someone else's file asks for it.

| Package | Owns |
|---|---|
| **0 Frame** (types are done) | The checks in section 13. `crates/types/src/{floating,quick_note,settings,lib}.rs` and generated types; `Cargo.toml`s; `tauri.conf.json`; `capabilities/*`; `src-tauri/src/{main,state,drops,tray}.rs`; `commands/{mod,floating,windows}.rs`; empty `float/mod.rs`; `vite.config.ts`; the three pages and entries; `services/{api,notes-place}.ts`; `stores/nav.ts`; `tokens.css`; mocks. Commands answer "not ready" until their owner fills them |
| **A Panels** | `float/{panel,place,pointer,windows,session}.rs` |
| **B Keys and typing** | `float/{keys,hotkey,modifier,target,typing,clipboard,access}.rs` |
| **C Dictation** | `crates/engine/src/dictation/*`, `live.rs`, `queue.rs`, `turns.rs`, `engine.rs`; their tests; `worker-gguf` only if the shared line needs it |
| **D Control** | `float/{mod,control}.rs`; `src/features/float/*` |
| **E Quick notes store** | `crates/store/src/quick/*`, `schema.rs`, `notes/files.rs`, `commands/quick_notes.rs`, `crates/store/tests/quick_notes.rs` |
| **F Quick Notes window** | `src/features/quick-notes/*`, `stores/quick-notes.ts`, `hooks/use-dictation-insert.ts`, `stores/notes.ts` (claims) |
| **G Notetaker window** | `src/features/notetaker/*` |
| **H Settings and words** | `src/features/settings/*`, `docs/{architecture,security,design,notes,testing}.md`, `THIRD_PARTY_NOTICES.md`, `tests/e2e/floating.py` |

C and E must start only when the agents now editing `live.rs`, `queue.rs`, `schema.rs` and the notes have finished. The shared editor stays with its present owner.

Order that is useful early: 0 → A, B, C, D (dictation) and E, F (Quick Notes) → G → H.

### Packages and licences
Nothing new is downloaded. Already in `Cargo.lock`, to be made direct dependencies with only the features needed: `objc2-app-kit`, `objc2-core-graphics` (Zlib, Apache-2.0 or MIT), `core-foundation` (MIT or Apache-2.0). The Accessibility and Carbon functions, about 15, are declared by hand.

| Not used | Why |
|---|---|
| `tauri-nspanel` | Git branch only; not tried with this Tauri version |
| `handy-keys`, `rdev` | Receive every key |
| `global-hotkey`, `tauri-plugin-global-shortcut` | New packages for about 100 lines |
| `enigo`, clipboard plugin | More than is needed |

**Handy** (MIT) may be adapted: finding the V key (`input.rs`), the tap-or-hold rules (`transcription_coordinator.rs`), "hide only if nothing newer is shown" (`overlay.rs`). The notices file now says that none of its code is included; that sentence must change and its licence be added. **FluidVoice** (GPL-3) was read for its behaviour only: check the target before inserting, never report a doubtful insertion as failed, show only the end of long text. No agent may open it while writing these modules.

## 13. Checks before building (package 0)

A throwaway test program on this Mac (macOS 27.2) and, if there is one, on 14.2. If a check fails, use the way out and correct this file.

| Check | Way out |
|---|---|
| The changed window class survives show, hide, resize, close | A panel of our own that takes over the content view |
| Clicks and typing in a panel leave the other app active; ⌘C, ⌘V, ⌘Z and input methods work in it | Activate the app for note windows only |
| Hover reaches Rust in a window that is not key | – |
| Over a full-screen app, on every Space, beside a hidden Dock | Level above the status bar |
| The modifier tap works with Accessibility alone, and during secure input | `NSEvent` global monitor for modifier changes |
| The event counters change without a permission | Lone ⌥ only as an option, off by default |
| ⌥ alone with a letter can be a hot key | ⌃⌥ as default |
| Typing into Notes, Mail, Safari, Chrome, Slack, WhatsApp, VS Code, Terminal, Word; Tamil and Hindi text; with a Tamil or Japanese input method chosen | For those apps or input methods: copy and card |
| Opening the microphone: time to the first sound, built-in and Bluetooth | Show "starting" longer |
| Memory of the float page at rest | Draw the resting pill with AppKit and load the page when pointed at |

## 14. Tests

**Rust, without macOS:** `control.rs` (every state with every input, presses in quick succession, a late answer from an earlier dictation), tap or hold, places (Dock at each side, several displays, negative positions), splitting text for typing (emoji, Tamil), which window may call what (each command listed once), settings from an older version.

**Engine, with the fake providers:** first words are not lost while a model loads; `finish` returns the last line; cancel returns nothing; a meeting starts and ends during dictation, and the other way round; the queue starts only when both are over; one worker per model; idle release; a job gives way and carries on; the meeting's live words go on after a dictation.

**Store:** kinds refused as for notes, versions and their limit, delete and restore, meeting deleted, old `base`, search, `no_file_holds_plaintext` with a quick note.

**Privacy:** a dictated marker phrase is in no file, log line or `Debug` text. The tap's mask is exactly one bit.

**Interface (vitest):** partial and final words, cards for each reason, tooltip shows a shortcut only if it works, tabs, list, search, tools only with text, one writer with two windows. `styles.test.ts` covers the new folders.

**By hand, reported as pending until done:** the table in section 13 in the finished app; two displays; full screen; lock; Bluetooth; update from an earlier build with Accessibility allowed; an hour at rest with no measurable processor use.

**Goals, not measured yet:** shown within 100 ms of the press; listening within 300 ms with the built-in microphone; text typed within 1 s of the stop when the model is loaded.

## 15. Risks

1. **Permissions after each update** (section 4). The largest burden for people. Needs a Developer ID.
2. **Typing is not confirmed by the other app.** Remote desktops, virtual machines and some input methods may ignore it. The card cannot always know. Copy is one click away in "Keep".
3. **Changing the window class** relies on details of Tauri and AppKit. The size check and the way out limit the damage. Test after each Tauri update.
4. **Lone ⌥** can start by accident. It is visible, Esc ends it, and it stops after 60 s without speech. If people complain, right ⌥ becomes the default.
5. **⌥M, ⌥Q and ⌥D** type characters on some keyboards (µ, œ, ∂). They can be changed or removed.
6. **Dictating often delays summaries**, since a summary starts from the beginning each time.
7. **What is dictated can be seen** in screen sharing, and what is copied is on the clipboard. The marks for clipboard managers are a convention, not protection.
8. **A Bluetooth headset** changes to call quality while its microphone is open.
9. **Two windows, one document:** the claim rule is new and touches the place that guards notes against loss.
10. **Accessibility is a strong permission.** With it the app could read and control other apps. It uses role, focus and typing only; `security.md` must say so.
