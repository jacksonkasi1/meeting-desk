# My notes

One rich text per meeting, edited with Tiptap and saved as its JSON document. The store checks every document against this list and refuses anything else, so a document can never hold script, styles or remote content.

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

Limits: 200,000 characters, 5,000 nodes, 32 levels, 50 pictures of 10 MB and 20 files of 25 MB per meeting.

Files that can be attached: PDF, Word (`docx`), PowerPoint (`pptx`), Excel (`xlsx`), `rtf`, `txt`, `md`, `csv`. The Assistant can read those that text can be taken from.

## Dropped things

macOS hands every drop to the backend first, which sorts it and sends `files-dropped` with the place. The window decides:

| Dropped | On the notes | Elsewhere in a meeting | Elsewhere |
|---|---|---|---|
| Sound or video | import | import | import |
| Picture, document | at that place | at the end of its notes, and shows them | says to open a meeting first |
| Link | at that place | at the end of its notes | says to open a meeting first |
| Anything else | says what can be used | same | same |
