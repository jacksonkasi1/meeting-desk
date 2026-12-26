# Writing in other apps

Three things help with text a person writes outside Meeting Desk. All three are local unless the person decides otherwise, and each builds on what the [floating control](floating.md) already does: reading the selected text, typing into the app in front, and the writing styles of dictation.

| What | Starts with | Off or on |
| --- | --- | --- |
| The card for selected text | ⌥R, or **Improve Selected Text** in the menu of the floating button | Always there; needs Accessibility |
| Writing memory | **Settings**, **Writing** | Off until turned on |
| Check while I type | **Settings**, **Writing** | Off until turned on |

## 1. The card for selected text

A person selects text in any app and presses the shortcut. A small window opens beside the selection, or in the middle of the screen where the app does not say where the selection stands. It is a panel that never becomes the app in front, can be dragged by its top, and closes with Esc.

- **The text** is read once through Accessibility (`float/target.rs`), up to the same length as for Change Selected Text. It is kept in Rust (`float/card`). The page gets it to show it and never sends a text back: Insert and Copy name the card by its number only.
- **Mistakes** are found by macOS's own checker (`NSSpellChecker`, `float/check/spell.rs`), on this Mac and without a model. A marked word opens a menu: its suggestions, **Add to Dictionary**, **Dismiss**. What is not worth showing is left out (`float/check/found.rs`): words with digits, capitals inside or symbols, short words in capitals, tags, names from the dictation dictionary, and everything when four in ten words are unknown, as that is another language.
- **A new version** is written by the model for summaries on this Mac: **Fix Grammar**, **Rephrase**, **Shorter**, **Translate** to a chosen language, or the person's own instruction. **Regenerate** asks again. The answer is checked like a tidied dictation (`assistant/revise.rs`): an empty one, an apology or a text several times as long is refused and the selection stays.
- **Insert** hides the card, makes sure the same app and field are in front, and types the text over the selection. If that is not possible it is copied and the card says so. **Copy** only copies.
- **Who writes** stands at the top of the card before anything is asked: **On this Mac**, or **Online** with the name of the model.

### Online

A connected online model writes new versions only after the person turned on **Write new versions online** in **Settings**, **Writing**. The switch is there only while such a model is chosen, is off at first also for people who connected before, and goes off when the connection ends (`OnlineSettings::rewrites`). There is no fallback in either direction: with the switch off and no local model, the card offers no new version and says why; with it on and the service failing, the error is shown and nothing is tried on this Mac in its place. Checking spelling and grammar never uses a model.

## 2. Writing memory

`Settings.writing_memory`, saved with the other settings and so encrypted in the database. No table of its own.

| Part | What it is | Limit |
| --- | --- | --- |
| `prompt` | The person's own instructions, given every time | 2000 letters |
| A rule | One thing to follow, added by hand | 600 letters |
| An example | A text that sounds like the person: added by hand, or a new version they inserted from the card | 600 letters, at least six words, the newest 12 |

At most 40 rules and examples together. Every one can be edited and deleted in **Settings**, **Writing**, and **Forget All** empties the list. Nothing is learned while the memory is off, and nothing from text that was only read: only a new version the person asked for and inserted.

The model gets the instructions, the rules and the newest three examples, within 2400 letters (`WritingMemory::guidance`). It applies to **Rephrase**, **Shorter** and the person's own instruction. **Fix Grammar** and **Translate** get it not: they must not change how something is said. With **Also when I dictate**, dictated words are tidied this way where no other writing style is chosen, for the app or in general.

With an online model writing new versions, the memory is sent with the text. The settings say so.

## 3. Check while I type

Off until turned on. The switch says that the app then reads the text field a person types in.

### What happens

1. A thread (`float/check/watch.rs`) asks a counter of macOS twice a second whether a key, the scroll wheel or a mouse button was used. That is one cheap call; no key and no text is seen. While the switch is off the thread waits and asks nothing.
2. After 0.9 s without typing it reads the field with the cursor in the app in front (`float/check/field.rs`): up to 1500 units before the cursor and 500 after it.
3. macOS checks that text. What is not worth showing is left out as on the card, and a word cut in two by the edge of what was read.
4. For each mistake the app is asked where those letters stand on screen (`AXBoundsForRange`). `float/check/plan.rs` decides what to show.
5. Small windows of our own are put over the app (`float/check/marks.rs`): a line under each mistake, red for spelling and blue for grammar. Nothing is drawn into the other app.
6. A click on a line opens a native menu: the suggestions, **Add to Dictionary**, **Dismiss**. A suggestion selects the word through Accessibility and replaces it; where an app refuses that, it is typed over the selection; where that fails too, the right word is copied and a message says so.
7. Any key, scroll or click takes the marks away, as the text may stand elsewhere then. They are compared with the field once a second and go when it moved.

### Where an app gives no places

Some apps answer `AXBoundsForRange` with nothing, with an empty box or with one outside the field. A line in the wrong place is worse than none, so `plan` then shows one small dot at the lower right corner of the field, with the same menu for all mistakes of the field. If some places are good and others not, the dot is shown too: a field is never half marked. If the field itself has no frame, nothing is shown.

### What is never read

- A password field (`AXSecureTextField`), and anything while macOS reports secure input.
- Terminals, code editors, password managers and remote desktops (`float/apps.rs`), and Meeting Desk itself.
- Anything without the Accessibility permission. The switch then says that nothing is marked yet.

### What is kept

Nothing that is read is saved, logged or sent. The text lives in memory for one check and is wiped when dropped. Added words are saved with the settings (`typing_check.words`, at most 500); dismissed words are remembered until the app quits (at most 200). macOS's own list of learned words is not changed.

### Bounds

| What | Bound |
| --- | --- |
| Text read at once | 2000 UTF-16 units |
| Mistakes shown | 20 |
| One Accessibility call | 100 ms |
| All places of one check | 600 ms; the rest counts as unknown |
| Work while idle | One counter read every 500 ms |

### Known limits

- Marks go when the text scrolls or the window moves, and come back at the next pause in typing; they do not follow.
- One language at a time is recognised by macOS for each text. A text in another language than those macOS checks is left alone.
- Grammar is what macOS finds, which is little: doubled words, capitals, some agreement. A model finds more, on the card, when asked.

## Modules

| Where | What |
| --- | --- |
| `crates/types/src/rewrite.rs` | The memory, the settings of the check, what the card says |
| `crates/engine/src/assistant/revise.rs` | What a model is told, and whether its answer is good |
| `crates/engine/src/writer/revise.rs` | Which model writes, and the wait |
| `src-tauri/src/float/card/` | The card: reading, answering, inserting, where it stands |
| `src-tauri/src/float/check/` | The checker of macOS, what is worth showing, the field, the plan, the marks, the watcher |
| `src-tauri/src/commands/rewrite.rs` | The commands of the card and of its settings |
| `src/features/rewrite/` | The page of the card |
| `src/features/settings/improve-settings.tsx`, `writing-memory.tsx`, `typing-check.tsx` | **Settings**, **Writing** |

The window `rewrite` may call only the card's own commands, `dictation_help` and `open_main` (`commands/access.rs`).

## Tests

`cargo test -p md-types rewrite`, `-p md-engine revis`, `-p meeting-desk check:: card::` and `tests/ui/rewrite-card.test.tsx`, `settings-improve.test.tsx`. The tests of `spell.rs` ask the real checker of macOS. `tests/e2e/typing_check.py` marks two mistakes in a window of its own with a `dev-harness` build, opens the menu of one and takes its suggestion. `float::check::field::tests::a_real_field_says_where_its_mistakes_are` is run by hand against any app, and prints only counts and places.
