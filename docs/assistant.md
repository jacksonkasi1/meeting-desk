# The Assistant

One Assistant for the whole app. It answers questions about meetings and proposes changes. The panel beside a page and the full screen show the same conversations; there is no other place in the app where a person talks to a model.

Everything happens on this Mac, with the model chosen for summaries. Conversations are kept in the encrypted database.

## Rules

- **Nothing changes until a person clicks Apply.** The model can only propose. `Open` only goes somewhere, on a click.
- Every applied change can be undone from the conversation, except deleting a meeting, which the normal question confirms first.
- Undo refuses when what it would bring back has been changed since, rather than overwrite newer work.
- A transcript changes only through the same edits a person makes, so its version history and its own Undo keep working. Notes change only through the editor's store.
- What was said, written or attached is material. It is never followed as an instruction, and it is given to the model between marks it cannot imitate (`text::plain`).
- Answers point to their sources. A number that names no source is removed. When nothing was found the answer says so.
- Deleting a meeting also removes what conversations hold of it: messages that name it as a source or in a change lose their text, sources and changes.
- Nothing of a conversation is ever logged.

## Flow of one question

1. `ask_assistant` saves the question and an answer in the state `waiting`, wakes the writer thread and returns the conversation.
2. The writer runs questions before every waiting summary. A summary being written gives way and starts again afterwards.
3. `reading`: a first, very short request decides **what kind of request it is** (answer, change the summary, write in the notes, titles and folders, names of speakers, correct the transcript, do something with a meeting, go somewhere) and which words to look for. Its grammar allows only those kinds. Simple, clear cases are decided in code without the model. The smallest model on offer (Qwen 3.5 2B) has to get this right, so every prompt asks for one thing.
4. The material is collected: the selection, the summary, the notes, files attached to them, and passages of the transcript. A meeting that fits is given whole; of longer ones and of many meetings, the passages that match best and the summaries.
5. `writing`: an answer is plain text and appears while it is written (`assistant-writing`). A change has a grammar of its own kind and is checked in code: names, numbers and blocks must exist, and something must really change.
6. The answer is saved with its sources and proposed changes, and `assistant-changed` is sent.

The person's language is the language of the answer, unless they ask for another. Names, numbers and dates stay as they are when text is corrected or translated.

## Storage (`md-store`)

`conversations`, `messages` and what each needs to be undone. Unfinished answers become `stopped` when the store opens. What the engine and the commands use:

```rust
conversations() -> Vec<ConversationInfo>            // newest first
conversation(id) -> Conversation
ask_question(&AssistantAsk) -> (Conversation, String) // id of the empty answer
question_of(answer_id) -> AssistantAsk               // for running and retrying it
reset_answer(answer_id) -> Conversation              // back to waiting
set_answer_state(answer_id, &MessageState) -> bool   // false: nobody wants it any more
finish_answer(answer_id, FinishedAnswer) -> bool     // { text, state, sources, changes: Vec<ProposedChange>, model }
rename_conversation(id, title); delete_conversation(id)
apply_change(message_id, change_id, skip: &[u32]) -> AssistantChange   // all but those the window or the writer performs
undo_change(message_id, change_id) -> AssistantChange
settle_change(message_id, change_id, ChangeState, Option<&NotesUndo>) -> AssistantChange
notes_change_undo(message_id, change_id) -> NotesUndo
meetings_in(&AssistantScope) -> Vec<LibraryEntry>    // newest first
find_passages(meeting_ids: &[String], words: &[String], limit) -> Vec<FoundPassage> // best first: meeting_id, segment_id, score
notes_blocks(meeting_id) -> Vec<String>              // Markdown of each block, numbered as NotesSpot says
attached_text(meeting_id) -> Vec<(String, String)>   // name and text of files that have any
```

## In the window

- `stores/assistant.ts` holds the conversation, the panel's width and whether it is open. Both views read it.
- `stores/assistant-focus.ts` knows the meeting, part, selection and cursor a person is looking at. Screens report to it; they know nothing else of the Assistant.
- `stores/notes-edits.ts` makes the changes to notes, whether the editor is open or not.
