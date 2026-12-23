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

## Structure

| Folder | Holds |
|---|---|
| `components/ui` | Controls without knowledge of meetings: `Button`, `Card`, `RowGroup` and `Row`, `Tabs`, `Popover`, `DraftInput`, `SearchInput`, `Select`, `Switch`, `Dialog`, `Sheet`, `Menu`, `Note`, `Disclosure` |
| `components` | Parts used by several features: `Page`, `StatusLabel`, `EmptyState` |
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
