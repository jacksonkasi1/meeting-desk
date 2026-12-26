# Interface design

For people who want to record a meeting and read it, and who know nothing about AI. Every screen must explain itself.

## Look

- The window is flat: a sidebar in neutral grey that ends in a thin line, and the page beside it. The top bar has no line below it: its start belongs to the sidebar, the rest to the page. Nothing floats on a coloured surround.
- Inside a page things are separated by **fill and space**. Lines belong to the frame, the days in the list of meetings and the tabs. Never put a card inside a card. The tags under the title of a meeting (date, people, folder) are bordered; a dashed one means nothing is chosen yet.
- One primary (purple) button per screen. Purple also marks the open tab and what is in use, nothing else. Red only for recording and for deleting.
- Everything is the system font. The title of a page is `text-title`, that of a meeting `text-display`.
- A folder has an icon and a colour of its own (`FolderGlyph`). It looks the same wherever it is named.
- What is read (a meeting: words, thoughts, summary) uses the 720 px `READING` column, other screens `COLUMN`. Bubbles, headings and bars all start at its left edge.
- The time of a passage stands beside the name of the speaker, quietly.
- Where a meeting still has its audio, a round bar lies over the lower edge of the transcript (`features/playback`): Play, the place, the speed, and a menu that deletes the audio. The list keeps room for it below its last passage. The passage being heard has the fill of the accent, the word in it a slightly stronger one. The list follows until a person scrolls the passage out of sight; one small button leads back. Without audio there is no bar and nothing offers sound.
- A page ends in one strip (`AskBar`), as high as the foot of the sidebar: where everything is kept, and the button Ask. It stands below what scrolls and never covers it.
- Text sizes by role: `text-title` page title, `text-heading` section or dialog title, `text-body` default, `text-reading` transcripts, `text-label` supporting text, `text-caption` times and counts.

## No fixed styles

Every colour, size, radius and shadow comes from `src/styles/tokens.css` or Tailwind's own scale (`p-4`, `size-4.5`). Values such as `w-[340px]`, `#0d9488` or `style={{...}}` are not allowed. The exception is a value computed from data, such as a progress width. `tests/ui/styles.test.ts` checks this. A new size needed by two screens becomes a token.

## Small actions

- A secondary action is a familiar icon: `IconButton` with a `label`, and a `shortcut` if it has one. The tooltip shows both. Keep the words where an icon would be guessed wrong (Finish Review), and on an empty screen.
- What can be done with a thing is defined once, as `MenuGroups` in a plain function (`meetingActions`, `folderActions`, `segmentActions`). `ActionMenu` (the "…") and `ContextMenu` (right-click) both show it. A row's own buttons appear when it is pointed at or has the keyboard.
- Names are changed where they stand (`InlineName`, `EditableTitle`), not in a dialog. A dialog asks only for a name that does not exist yet.
- An active filter shows as a chip that removes it.
- Several meetings are chosen as in Finder (`useSelection`, `useListKeys`), and `SelectionBar` holds what can be done with them. One question before deleting, however many there are. Moving several can be undone.
- Buttons, fields and menus are 32 px high, menu rows and buttons inside a row 28 px. Only the recording buttons are larger.

## Movement and width

- Movement takes 100 to 200 ms and uses the `animate-…` tokens, which share one curve (`--ease-calm`), as every `transition` does. Menus, popovers and dialogs also leave with one (`animate-pop-out`, `animate-dialog-out`). With reduced motion there is none.
- The two panel buttons are a pair (`PanelIcon`): the sidebar's right after the buttons of the window, that of the panel at the right at the very end of the top bar (`PanelHead`). The part of the picture that stands for the panel is filled while it shows. Both stay where they are, open or closed.
- Every screen is a `@container` and works from 420 px, because the Assistant can stand beside it. The Assistant never lies over the page: in a small window the sidebar shrinks to icons to make room (`panelSpace`). Use container queries (`@xl:`), never those of the window.
- A panel beside a page is a `SidePanel` (`components/side-panel.tsx`) with a `PanelHeader`: the Assistant, and the earlier versions of a text. It slides in, the page makes room, and what is inside keeps its width meanwhile. Only in a small window of its own (`@container/desk`) it lies over the page.
- There is one side panel at a time (`stores/side-panel.ts`): opening one closes the other. A feature draws its panel into the `SidePanelSlot` of the window. The panel takes the keyboard when it opens; Escape or its button closes it and gives the keyboard back to the button that opened it.
- Its width comes from `useResizable` with `ResizeHandle`: pointer, arrows, double-click to reset, remembered. With the side `top` the same two change the height of what stands at the foot of a page, and the edge shows a short grip. The preview of the meetings can be hidden, and gives way to the Assistant.
- What slides away stays drawn for as long as that takes (`useStaying`, `Kept`), but can no longer be reached.

- The window itself never scrolls; only the lists inside the page and the Assistant do. The header of a meeting stays. `overflow-y-auto` also holds the `sr-only` parts inside it (`index.css`). `screenshots.mjs` fails when something makes the frame taller.
- Scroll bars are one rule for all, `scroll-bars.css`: nothing at rest, a thin thumb while the pointer is over the list or it moves. Use `overflow-y-auto`, and `gutter` where a header has to line up with a list.

## Small answers

- What can be seen to have worked needs no words. What cannot, such as copying, says so with `notifyDone`: one small word at the bottom for 1.5 seconds. The next takes its place.
- A button that copies is a `CopyButton`; its icon turns into a check for a moment. A menu item or shortcut uses `copyText`.
- `notify` is for a sentence or a button such as Undo, `notifyHint` for what to do instead, `notifyError` for trouble. A bar at the bottom of a screen carries `data-bottom-bar`, and messages stay above it.
- Whatever cannot be undone is asked with `Confirm`: a short question, one line on what is lost, Cancel first, and a red button that names the action ("Delete Forever"). Deleting a meeting asks too, says that it goes to the Trash for 30 days, and offers Undo afterwards.
- "Loading" uses `animate-late-in`, so that it does not flash.

## Screens

- A new person is taken through a guided setup first (`features/setup`): welcome, what macOS has to allow, who writes down the words, the Assistant, one dictation, and how things stand. It takes the whole window. Every step can be skipped and gone back to, the step is remembered on this Mac (`stores/setup.ts`), and Settings, General opens it again. Whoever already has a meeting, a model or a connection never sees it by itself. It asks macOS for nothing and downloads nothing until a button is pressed, and it uses the rows and questions of AI Models and Settings, not copies of them. A download goes on while the person does: one line at the bottom says so, and what it brings is used when it ends, also after the setup has closed. Afterwards one slim line under the app names what recording or dictation still lacks, until it is there or the line is put away for good; people who used the app before the setup existed never see it.
- The top bar holds the sidebar button, Back and Forward (`stores/nav.ts` remembers the way), and at its end the actions of the page, put there with `PageTools`, then Record. The page itself says what it is called.
- The top bar starts as one row: the buttons of the window, the sidebar button, Back and Forward, all on the middle line of the bar and as far from each other as the last three are wide (`--spacing-titlebar`). `trafficLightPosition` in `tauri.conf.json` places the buttons of the window; `--spacing-lights` is the room they take, and the two change together. The three buttons stay where they are when the sidebar shrinks to icons (`--spacing-bar-start`). A window that fills the screen has no buttons of its own (`stores/full-screen.ts`), and the row moves to the edge, above the icons of the sidebar.
- Record is a `SplitButton` on every page: the main part, and a small arrow with the other ways to start. A page can change what the main part does (`stores/record-offer.ts`). While something is recorded, one control takes its place (`features/recording/recorder.tsx`): sound and time, which lead to the recording, what is recorded and in which language, the microphone on or muted, Pause or Resume, Stop, and the list of microphones. A muted microphone has the colours of a warning there, and the recording says in one line what is still recorded, with **Unmute** (`use-mute.ts`). The Notetaker has the same button beside Pause. Only its bars and its time read what changes ten times a second. There is no second Pause or Stop anywhere in the main window.
- Beside the meetings stands the calendar (`features/calendar`), when it is asked for: month and year, one week of days, and the meetings of the chosen day. A day with meetings has a small mark. The chevrons go a week back and forth; in the week the arrow keys go by a day or a week, Home and End to its ends, Page Up and Page Down a month. Under the meetings of the day it lists the events of the Calendar of this Mac, once a person asked for them (`mac-events.tsx`, [calendar](calendar.md)); until then one quiet line offers that. A row of an event shows its button, which records under its name, when it is pointed at or has the keyboard. Open or closed is remembered; in a small window the sidebar shrinks to icons for it, and it gives way to the preview and to the Assistant.
- Dictations (`features/dictations`) lists what was dictated into other apps like the meetings: under day headings, each row with its time, and Copy and Delete when it is pointed at or has the keyboard. Above the list it says which shortcut pastes the last one again. Empty, it says how to dictate with the shortcut that works now; where nothing is kept, it offers that with one button.
- The sidebar holds Search (⌘K, `features/search`), the few places there are, the folders under a heading that folds them away, and at the bottom Trash, AI Models and Settings. Only the folders scroll. A hidden sidebar shrinks to icons.
- Meetings are grouped under day headings: the day, its date quietly beside it, and a line. A row starts with its time, which turns into a box to tick when it is pointed at (`SelectTile`).
- A list that can get long is drawn in steps (`useSteps`): the first rows at once, the next when its end comes near. What is done with the list, such as selecting everything or going to its end, counts every row and not only those drawn.
- Settings have their sections down the side (`TabRail`).
- Settings, Storage shows what takes space: the total, one bar, and a list that is its legend. Each kind has its colour (`--storage-…`) in both, always beside its name, and its size in words. Whatever can be cleaned has its button in that list and asks first: what goes, what stays, whether it can be undone. Models are removed one by one, with the question of AI Models (`RemoveModel`).
- A meeting has three views: Summary, My notes and Transcript. While it is recorded they stand as My notes, Transcript and Summary, with the language at the end of their line. It opens on the summary if there is one. Searching in it always goes to the transcript; a search of all meetings that only matches the notes opens the notes.
- The buttons in a meeting's header are those of the view that is showing. Copy is one menu for the three texts (`CopyMenu`).
- A new folder is asked for in one dialog: its picture and name in one field, the pictures, the colours in a row, and two buttons as wide as the dialog (`LookFields`).

## Summaries and models

- A summary reads like a note: the overview, then Key points, Decisions and To-dos. Leave out a section with nothing in it. No cards, no counts.
- Text from a meeting or a model is shown as plain text only. It is never written to the console or to storage.
- Nobody has to have a model for summaries. Mention a missing one only where a person asked for a summary, never as a general notice.
- Show the download size and the memory of a summary model. Do not rate what has not been measured.
- Older meetings without a summary are offered in one slim row above all meetings, which can be hidden for good; the same button stays in Settings. This row is the one place that offers summaries unasked. While they are written it says how many are left.
- The model for summaries also runs the Assistant. AI Models says so once, says that small models make more mistakes, and marks the one to choose.

## Adding files

- Nothing asks before it starts. Dropped or chosen files are added at once, with the language from Settings.
- They show as light rows above the meetings (`ImportGroup`), and each becomes a normal meeting. A few rows are enough; the rest opens in place.
- What can be changed (language, channels, stop, remove) is there, but quiet, and applies to files that have not started.
- `DropCover` only tints the window. Files dropped while a person records, reads a meeting or has a dialog open are added without taking them away; a notice says so.

## Notes

- My notes is a blank page: one line of placeholder, no Save button, and no toolbar: a few round buttons float at its lower edge. The summary is written in the same way. It never takes the keyboard by itself.
- What changes the words with AI is a bar docked at the lower edge (`Dock`), as wide as the text and directly above the line at the foot of the page. The round buttons glide away while it is open and come back with Escape. A suggested change is decided in the same place. `--dock` is the room that is always free below the last line, so the text never moves and its end can be read.
- An earlier version is read before it is brought back (`VersionPage`): it stands in place of the text, with one line above it that says from when it is, **Bring back** and a way back. Changed lines have the colours of a suggested change; when hardly anything is the same, or a picture or file differs, it is shown plain. The round buttons are away meanwhile, nothing can be typed, and nothing is saved. Where the list covers the page, it is read inside the list.
- The words on the screen are always the newest. A save, a slow answer or a change event never replaces them. A failed save is one quiet line, and is tried again.
- `stores/notes.ts` is the only place that saves. Notes that are not saved yet stay there after the page closes.
- Web addresses open through `openLink`; they are never real links in the page.
- The recording screen shows the same notes beside the live words.

- A long screen with a few kinds of things, such as AI Models, has a `SectionNav` under its title. It stays in place, goes to a part, and marks the part in view.

## Structure

| Folder | Holds |
|---|---|
| `components/ui` | Controls without knowledge of meetings: `Button`, `IconButton`, `ActionMenu`, `ContextMenu`, `ResizeHandle`, `Card`, `RowGroup` and `Row`, `Tabs`, `Popover`, `DraftInput`, `SearchInput`, `Select`, `Switch`, `Dialog`, `Sheet`, `Menu`, `Note`, `Disclosure` |
| `components` | Parts used by several features: `Page`, `StatusLabel`, `EmptyState`, `SidePanel`, `StageProgress` (what is being done, how far) |
| `features/<name>` | One screen or flow. Imports from another feature only if there is no sensible shared home |
| `hooks`, `stores`, `lib`, `services` | Logic without markup |

- Use what exists before making something. Anything used by two features moves to `components`.
- A component shows things. Logic beyond a line or two lives in a hook (`use-….ts`) or a plain function beside it.
- One main component per file, under about 120 lines. Delete what is no longer used.

## Words

- Say what a person gets, not how it works. No "engine", "inference", "diarization", "GPU", "queue", "segment", "unload".
- A title that says enough needs no description. Otherwise one short sentence.
- Say a thing once per screen. Never explain a control that is obvious.
- Rare or technical controls go in one closed `Disclosure` called **Advanced** at the end.
