# Interface design

For people who want to record a meeting and read it, and who know nothing about AI. Every screen must explain itself.

## Look

- The window has a quiet warm-grey surround. The page is one rounded panel on it.
- Things are separated by **fill and space**, not by lines or boxes. Never put a border around a control, a row or a card. Never put a card inside a card.
- One primary (teal) button per screen. Red only for recording and for deleting.
- Text sizes by role: `text-title` page title, `text-heading` section or dialog title, `text-body` default, `text-reading` transcripts, `text-label` supporting text, `text-caption` times and counts.

## No fixed styles

Every colour, size, radius and shadow comes from `src/styles/tokens.css` or Tailwind's own scale (`p-4`, `size-4.5`). Values such as `w-[340px]`, `#0d9488` or `style={{...}}` are not allowed. The exception is a value computed from data, such as a progress width. `tests/ui/styles.test.ts` checks this. A new size needed by two screens becomes a token.

- The top bar holds the sidebar button and the light/dark switch. A hidden sidebar shrinks to icons.
- Meetings are grouped under day headings. Their rows use `IconTile` and the shared styles in `lib/row-styles.ts`.
- A meeting has three views: Summary, Transcript and My notes. It opens on the summary if there is one. Searching in it always goes to the transcript; a search of all meetings that only matches the notes opens the notes.
- The buttons in a meeting's header are those of the view that is showing.

## Summaries and models

- A summary reads like a note: the overview, then Key points, Decisions and To-dos. Leave out a section with nothing in it. No cards, no counts.
- Text from a meeting or a model is shown as plain text only. It is never written to the console or to storage.
- Nobody has to have a model for summaries. Mention a missing one only where a person asked for a summary, never as a general notice.
- Show the download size and the memory of a summary model. Do not rate what has not been measured.
- Older meetings without a summary are offered in one slim row above all meetings, which can be hidden for good; the same button stays in Settings. This row is the one place that offers summaries unasked. While they are written it says how many are left.
- What a model suggests (Organise) is shown as a list to tick first. Nothing changes before Apply.

## Adding files

- Nothing asks before it starts. Dropped or chosen files are added at once, with the language from Settings.
- They show as light rows above the meetings (`ImportGroup`), and each becomes a normal meeting. A few rows are enough; the rest opens in place.
- What can be changed (language, channels, stop, remove) is there, but quiet, and applies to files that have not started.
- `DropCover` only tints the window. Files dropped while a person records, reads a meeting or has a dialog open are added without taking them away; a notice says so.

## Notes

- My notes is a blank page: one line of placeholder, no toolbar, no Save button. It never takes the keyboard by itself.
- The words on the screen are always the newest. A save, a slow answer or a change event never replaces them. A failed save is one quiet line, and is tried again.
- `stores/notes.ts` is the only place that saves. Notes that are not saved yet stay there after the page closes.
- Web addresses open through `openLink`; they are never real links in the page.
- The recording screen shows the same notes beside the live words.

- A long screen with a few kinds of things, such as AI Models, has a `SectionNav` under its title. It stays in place, goes to a part, and marks the part in view.

## Structure

| Folder | Holds |
|---|---|
| `components/ui` | Controls without knowledge of meetings: `Button`, `Card`, `RowGroup` and `Row`, `Tabs`, `Popover`, `DraftInput`, `SearchInput`, `Select`, `Switch`, `Dialog`, `Sheet`, `Menu`, `Note`, `Disclosure` |
| `components` | Parts used by several features: `Page`, `StatusLabel`, `EmptyState`, `StageProgress` (what is being done, how far) |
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
