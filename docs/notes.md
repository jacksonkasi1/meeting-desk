# My notes and the summary

**My notes** is what people read; the code calls it notes. One rich text per meeting, edited with Tiptap and saved as its JSON document. The store checks every document against this list and refuses anything else, so a document can never hold script, styles or remote content.

| Node | Attributes |
|---|---|
| `doc`, `paragraph`, `blockquote`, `bulletList`, `listItem`, `taskList`, `horizontalRule`, `hardBreak`, `codeBlock` | none kept |
| `orderedList` | `start` |
| `heading` | `level` 1 to 3 |
| `taskItem` | `checked` |
| `picture` | `id`, `width`, `height` |
| `file` | `id`, `name`, `bytes` |
| `text` | with the marks below |

Marks: `bold`, `italic`, `underline`, `strike`, `code`, `link` (`href`, only `http:`, `https:` and `mailto:`).

`picture` and `file` are blocks of their own. What they show is kept in the database (`note_pictures`, `note_files`) and is encrypted with it. An attached file leaves the app only through **Save a Copy**.

A **block** in the sense of `NotesSpot` is a text block: `paragraph`, `heading` or `codeBlock`, counted from 0 in document order at any depth.

Limits: 200,000 characters, 5,000 nodes, 32 levels, 50 pictures of 10 MB and 20 files of 25 MB per meeting. The same holds for each [quick note](floating.md#10-storage), which has tables of its own (`crates/store/src/notes/place.rs`).

Files that can be attached: PDF, Word (`docx`), PowerPoint (`pptx`), Excel (`xlsx`), `rtf`, `txt`, `md`, `csv`. The Assistant can read those that text can be taken from.

## The summary

A summary is written by a model as `Summary` and shown as a document of the same kind, without `picture` and `file`: the overview, then `heading` 2 "Key points", "Decisions" and "To-dos" (a `taskList`, with the owner in brackets). Once a person edits it, the document is what counts, and `Summary` is worked out from it for titles, search, exports and the Assistant.

- `summaries.revision` goes up with every change. A save names the revision that was on the screen. If there is a newer one, the save becomes an earlier version and answers `replaced`; nothing is overwritten.
- `summary_versions` keeps the last 50: the summary as written before the first edit, and each one that was replaced. Bringing one back puts the present one there. `summary_version` returns one of them in full, to read it first; it changes nothing.
- A change by the Assistant touches only the lines that differ. Undo restores the exact document.

## Writing tools

`TextPage` (`features/notes/text-page.tsx`) shows any text of `stores/texts.ts` with its editor and its tools; Quick Notes uses it too, with a key of its own. The tools stand below the last line and float over the lower edge: Transforms, Formatting, history where there is one, Copy. Which bar is open is remembered on this Mac.

Transforms ask the one Assistant, in the same conversation. Its proposal is shown in the text as decorations, never as content, until a person chooses Apply. "As a checklist" is done by the editor itself. There are no tables, because the list above has none.

## Dropped things

macOS hands every drop to the backend first, which sorts it and sends `files-dropped` with the place. The window decides:

| Dropped | On the notes | Elsewhere in a meeting | Elsewhere |
|---|---|---|---|
| Sound or video | import | import | import |
| Picture, document | at that place | at the end of its notes, and shows them | says to open a meeting first |
| Link | at that place | at the end of its notes | says to open a meeting first |
| Anything else | says what can be used | same | same |
