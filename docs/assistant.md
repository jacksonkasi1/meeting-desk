# The Assistant

One Assistant for the whole app. It answers questions about meetings, talks about anything else like any other chat, and proposes changes. The panel beside a page and the full screen show the same conversations; there is no other place in the app where a person talks to a model.

Everything happens on this Mac, with the model chosen for summaries. Conversations are kept in the encrypted database.

## Rules

- **Nothing changes until a person clicks Apply.** The model can only propose. `Open` only goes somewhere, on a click.
- **General chat is kept apart from the meetings** (`general.rs`). A question that is not about them is answered from what the model knows, with the chat so far and nothing of any meeting, so it can neither mix the two up nor wait for meetings to be read. Clear words decide first ("decided", "in the meeting", "in general", "Translate this: ..."); otherwise a very short request asks the model, which sees only the message, the one before it, whether a meeting is open and whether the last answer came from meetings. In doubt it is about the meetings. The answer has no sources, and the model is told to say when it is not sure and that it has no internet.
- **Small talk needs no model.** "hi", "thanks" and "what can you do?" get a fixed short answer (`small_talk.rs`). A change is proposed only when the message has a word that asks for one (`kind::may_change`), whatever the model says.
- **It never goes round in circles.** `repeats.rs` watches the text while it is written, stops the model at sentences that repeat or begin alike, and keeps what came before. With nothing left it asks what was meant.
- **A change is shown once.** While the open page shows it in its text, with Reject and Apply below, the conversation has one line for it (`stores/proposals.ts`). Otherwise the conversation shows all of it.
- Every applied change can be undone from the conversation, except deleting a meeting. The normal question confirms that first, and the meeting goes to the Trash, where it can be restored.
- Undo refuses when what it would bring back has been changed since, rather than overwrite newer work.
- A transcript changes only through the same edits a person makes, so its version history and its own Undo keep working. Notes change only through the editor's store.
- What was said, written or attached is material. It is never followed as an instruction, and it is given to the model between marks it cannot imitate (`text::plain`).
- Answers point to their sources. A number that names no source is removed. When nothing was found the answer says so.
- A meeting in the Trash is not read, and what conversations hold of it is hidden. Deleting it for good also removes that: messages that name it as a source or in a change lose their text, sources and changes.
- Nothing of a conversation is ever logged.

- **A model's "null" is nothing.** Small models write the word although the form has a real null. `text::from_json` is the only way for a model's JSON into the app and turns such words into nothing. A title or a folder must also say something: "Untitled", "Miscellaneous", "Wednesday meeting" and the example of the instructions are refused.
- **"Once again" is the request before** (`repeat.rs`). It is run as it was the first time, without a model deciding what "again" means. "Yes" after proposed changes only points to the button: nothing is ever applied by a message.
- **A time is a limit.** "Last 3 days", "2 weeks ago" or "since Monday" (`scope/period.rs`) reach every meeting of that time and no others. If there are none the answer says so; it never takes all meetings instead.
- **Own notes are fetched without a model** (`fetch.rs`): "get my notes about the rent from last week" shows notes of meetings and Quick Notes word for word. Other questions read the notes of meetings, but not Quick Notes. What was fetched stays in the conversation when a Quick Note that belongs to no meeting is deleted.

## Flow of one question

1. `ask_assistant` saves the question and an answer in the state `waiting`, wakes the writer thread and returns the conversation.
2. The writer runs questions before every waiting summary. A summary being written gives way and starts again afterwards.
3. `reading`: a first, very short request decides **what kind of request it is** (answer, which general chat is a part of until the next step, change the summary, write in the notes, titles and folders, names of speakers, correct the transcript, do something with a meeting, go somewhere) and which words to look for. Its grammar allows only those kinds. Simple, clear cases are decided in code without the model. The smallest model on offer (Qwen 3.5 2B) has to get this right, so every prompt asks for one thing.
4. The material is collected: the selection, the summary, the notes, files attached to them, and passages of the transcript. A meeting that fits is given whole; of longer ones and of many meetings, the passages that match best by words and by meaning (see below) and the summaries.
5. `writing`: an answer is plain text and appears while it is written (`assistant-writing`). A change has a grammar of its own kind and is checked in code: names, numbers and blocks must exist, and something must really change.
6. The answer is saved with its sources and proposed changes, and `assistant-changed` is sent.

The person's language is the language of the answer, unless they ask for another. Names, numbers and dates stay as they are when text is corrected or translated.

The changes offered beside a text (polish, a more professional or casual tone, shorter) are asked one line at a time (`assistant/restyle.rs`). Marks at the beginning of a line stay out of it. A result without a name, a number or a link the line had is refused, and the line stays as it was.

Every meeting whose words the model was given is kept with the answer (`FinishedAnswer.read`, column `messages.about`). Deleting that meeting clears the answer, even when it names no source.

## Pictures in the notes

A model that can see gets the pictures in the notes along with the material (`assistant/pictures.rs`, `pictures.rs`). Today that is only Codex, when the person allows it ([online models](online-models.md)).

- Each picture is a numbered source, such as `[4] Picture 1 in the notes, after the words: ...`, so an answer can cite it. The source leads to the notes.
- They go along when up to three meetings are read. Of more meetings, only when the question is clearly about a picture: those of the open meeting, or else those whose notes nearby share a word with the question. Changes to titles, folders, notes, summaries and transcripts get none.
- At most 6, and no more than half of what the model can read. First comes the one named by its number, then the one at the cursor, then those with words of the question beside them.
- When the model cannot see, or may not, a question that is clearly about a picture gets an answer without a model: it says so and what to choose. Other questions are answered as always.
- New summaries of a meeting are written with its pictures too (`text/seen.rs`), under the same conditions. In a long meeting only the last step gets them.

## Names spelled differently

`alike.rs` compares a name in the question that no meeting has with the names that were said, by their letters and by their sound (`learn/sound.rs`). Up to three close ones are looked for in its place, and the answer says so. "Check similar names" or "a spelling mistake" after an answer looks for the question before once more, without its limit in time if the person says "everything". Names are not compared across scripts, such as Tamil and Latin.

## Searching by meaning

"What is the price?" should also find "the yearly charge is 1,200 rupees", and what was said about it in Tamil. For that a small search model (`Settings.search_model`, about 0.6 GB) turns texts into vectors whose closeness says how close their meanings are.

- **What is read.** Every meeting outside the Trash is cut into pieces of about 300 words (`crates/store/src/meaning/`): the transcript between passages, and between speakers where that is possible, with the names; the summary under its title; the notes between blocks. Files attached to notes and Quick Notes are not read and are found by words only.
- **When.** `writer/index.rs` reads eight pieces at a time, the newest meeting first, and only when nothing is recorded, transcribed, dictated, asked or written. All of these interrupt it. It starts by itself, goes on after a restart, and reads again only the pieces that changed, 20 seconds after the last change. Without the model, or with `search_by_meaning` off, it does nothing and says nothing. After an error it pauses like summaries do.
- **A question** gets a vector of its own, together with the question before when it cannot stand alone. Meetings and passages found by words and by meaning are brought together by their ranks (`assistant/ranking.rs`), and passages of a person who is named count for more. So an old meeting that holds the answer comes before newer ones that do not. The time asked about and the meetings chosen for the conversation narrow everything first.
- "Find my notes about ..." and "open the part where ..." search by meaning only when no words match, and only take what is clearly close (`CLEAR`). Such notes are shown as "may be about it".
- **It never makes a question fail.** The search model is loaded beside the text model only if both, and a speech model that is there, take at most two thirds of the memory. If it is missing, fails or takes longer than six seconds, the answer is made from what words find. The same holds for meetings that are not read yet.

`LEAST` and `CLEAR` in `assistant/ranking.rs` are the closeness below which nothing counts as found. They depend on the model.

## During a recording

Questions are answered while a meeting is recorded, about it and about any other. Its words are the live transcript, read from memory (`assistant/running.rs`): a draft, with "You", "Others" and "Speaker n" as guesses, which the model is told. A source then has a time and a speaker, but names no passage (`segmentId` is null).

- "What did I miss?" reads the last five minutes, or as many as the person says; "so far" reads all of it. Of a long recording the model gets what fits the question, then the end.
- Notes can be written meanwhile. The summary, transcript and speakers of the running meeting cannot be changed yet, and the answer says so. Without live words there is nothing to read, and the answer says that too.
- **The recording and the live words come first.** The text model is loaded only after the speech model, and only if both together take at most two thirds of the memory and enough is free. Otherwise the question fails at once and names what helps: a smaller summary model. A question reads at most 6000 tokens, because both models share the graphics chip. A summary model of more than 6 GB is kept brief (`Mind::has_to_be_brief`): 2500 tokens to read, 600 to write, and at most ten passages translated.
- Live words can still come late while an answer is written. Measured on a Mac with 24 GB before large models were kept brief: with Whisper Large v3, two to six seconds beside Qwen 3.5 2B and three to thirteen beside Gemma 4 12B. The recording itself is not touched, and the words catch up.
- The model stays for two minutes after an answer, or 20 seconds when macOS is asking for memory. It leaves at once in distress, when the live words load another model, and when the recording ends. An answer cut off by the start of a recording begins again beside it; one cut off by its end, after the transcription.
- Summaries wait until the recording has ended and is transcribed.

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
next_unread(model, most, quiet, except) -> Option<UnreadMeeting>  // texts the search index does not have yet
save_meanings(&UnreadMeeting, vectors) -> bool       // false, and nothing kept, when the meeting changed or the index is not wanted
nearest_pieces(model, vector, meeting_ids, part, limit) -> Vec<NearPiece> // closest first: meeting_id, part, passages, score
has_meanings(model, meeting_ids) -> bool
notes_blocks(meeting_id) -> Vec<String>              // Markdown of each block, numbered as NotesSpot says
attached_text(meeting_id) -> Vec<(String, String)>   // name and text of files that have any
```

## In the window

- `stores/assistant.ts` holds the conversation, the panel's width and whether it is open. Both views read it.
- The Notetaker shows the same conversation in a sheet above its question field (`stores/quick-chat.ts`, [floating](floating.md)). `askInPlace` asks without opening anything else.
- `stores/assistant-focus.ts` knows the meeting, part, selection and cursor a person is looking at. Screens report to it; they know nothing else of the Assistant.
- `stores/notes-edits.ts` makes the changes to notes, whether the editor is open or not.
