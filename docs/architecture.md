# Architecture

```
React UI  ──typed commands / events──  src-tauri (commands, menu bar, window)
                                          │
                                      md-engine   sessions, live preview, queue, pipeline, summaries, retention
                             ┌────────────┼─────────────┐
                         md-audio     md-store      md-inference ──stdio──► worker processes
                         capture,     keys, SQLCipher,  catalogue, download,   one model each,
                         decode       encrypted blocks  provider adapters      sandboxed, no network
                             └────────────┴─────────────┘
                                       md-types   domain types, provider traits
```

`md-types` is the contract. `md-audio`, `md-store` and `md-inference` do not depend on each other. `md-engine` joins them. `md-worker-core` holds what every worker process shares: the message protocol, the sandbox and the request loop.

Related: [audio pipeline](audio-pipeline.md), [models](model-management.md), [security and recovery](security.md), [the Calendar of this Mac](calendar.md), [testing](testing.md).

## From sound to transcript

1. **Capture.** `md-audio` records each microphone, and the sound the Mac plays, as its own track and hands it over in blocks. The store encrypts each block before writing it. An imported file is decoded into the same blocks by its job.
2. **Queue.** Stopping a recording or importing a file adds a job. The database holds the jobs, so they survive a restart.
3. **Prepare.** The job checks that the speech model knows the chosen language.
4. **Transcribe.** Speech detection finds the speech. The language step below decides the window borders. Each window is at most 28 seconds, is cut in silence, and is transcribed on its own.
5. **Identify speakers.** Speakers are separated in stretches of up to 10 minutes. Voice comparison then joins the stretches, so someone who returns after an hour keeps their label.
6. **Align.** Words are matched to speakers. The voice check and the duplicate check below run here.
7. **Save.** The transcript is written in one transaction and read back on a new connection. Only then does the job count as finished.

Finished windows, stretches and language answers are saved as checkpoints in the encrypted database. A retry or a restart continues from them. Checkpoints are deleted when the job completes. A job may give way to a dictation many times, so long steps are also saved in between, at most every five seconds: where speech is in each stretch (`speech-found`), the languages of the phrases recognised so far, who spoke when in a speaker stretch, and the voices of its sentences so far. These parts are blanked once the whole stretch is saved. Nothing more is held in memory for this. Reading in an imported file is not checkpointed and starts again.

Without an installed speaker model, or with one that goes missing while the job runs, steps 5 and the voice check are skipped and the meeting is still completed: the transcript has no speakers, except on a microphone the user assigned to a person and on a call, where the people in the room and the people on the call are two speakers, and the meeting's `speaker_model` stays empty. Transcribing again after installing the model adds the speakers.

The speech model is unloaded before the speaker model loads, unless the Mac has at least 48 GB of memory and idle unloading is not set to zero. When memory is short for the next model, idle ones are closed first (`make_room` in `crates/inference/src/host/mod.rs`).

### Languages (`languages.rs`)

A window that holds two languages can make a speech model translate one into the other. Each window therefore holds one language.

- Speech is split into phrases at pauses of 350 ms.
- The model names the language of each phrase of at least 800 ms, among the languages chosen in Settings.
- Whisper in GGUF format reads the phrase in each chosen language, up to three, and the reading it is surest of decides. With none chosen it guesses among all it knows.
- The languages really spoken are then settled (`spoken`): the main one, English and the Indian languages beside each other, and any other that fills 15 % of the speech or is beyond doubt once. A phrase that sounded like something else is asked again among these.
- An unsure answer is replaced by the language of the phrases around it.
- A change of language starts a new window.

Text in a script its language is never written in, broken characters and lines without a letter are removed (`legible.rs`). Whisper text the model itself holds for a guess is left out (`crates/worker-gguf/src/whisper.rs`).

This step is skipped when the user chose a language for the meeting. It has no effect with a model that cannot name a language on its own.

### Second opinion on speakers (`voices.rs`)

The speaker model can miss a quick reply. Each sentence of at least 1.2 seconds therefore has its voice compared with the voices already found in the meeting. The label changes only when another voice matches clearly better. A close result keeps the label and is flagged for review. Overlapping speech is left alone.

Voice data exists only in the job's checkpoints. It is never used to recognise a person across meetings.

### Duplicates (`duplicates.rs`)

Two microphones can record the same sentence. When the same words appear on both at the same time, the quieter copy is removed. A doubtful case is flagged for review.

### Calls (`echo.rs`, `speakers.rs`)

The "Computer sound" track holds the people on the other side of a call.

- **Loudspeakers.** The microphone hears them again, later and changed by the room. For each half minute the loudness of both tracks in eight bands is compared to find the delay and strength of that echo. Moments of the microphone that the echo explains are silenced, in memory and for the models only. The recording is not changed. Without an echo, as with headphones, nothing is removed.
- **Repeats.** If the same words still appear on both, the copy from the call is kept.
- **People.** Someone in the room and someone on the call are never joined, however alike they sound.

`python3 tests/fixtures/make.py <folder> calls` makes test calls, which the `speakers` example then counts.

## Live preview (`live.rs`, `live/`)

**Following speech.** Models that can stream (Nemotron, Parakeet Unified) get only the new sound, ten times a second, and answer with the line so far (`SpeechToTextProvider::listen`). They look 0.24 s ahead; without that wish they wait for about a second. At a pause the line is read once more for punctuation. Other models are given the unfinished sentence again each time.

**Who counts as a person.** Echo, noise and people talking at once make pieces of a known voice look like a new one. So a new speaker needs mostly clear speech (at least half of their time without another voice), in one sentence of 2.5 s or several adding up to 6 s. Other voices join the person they resemble (cosine similarity 0.45), or stay unnamed. If nobody qualifies, everyone heard is kept. See `crates/engine/src/speakers.rs`; `cargo run --release -p md-engine --example speakers` counts the people in test recordings.

**Passages.** Pauses divide the text, also when the same person goes on: 0.6 s as in the live words, or 0.3 s after a finished sentence. Some models, such as Parakeet, stretch a word until the next one and so hide the pause; the silences found by the voice detector give it back (`pauses.rs`). A passage of 8 s also ends with its sentence (`align.rs`).

**First start.** The app has its workers compile their GPU code when it opens (`ModelManager::warm_up`). macOS keeps the result.

The live preview shows words during a recording. It is a draft. The full pass after the recording replaces it.

- `BlockWriter::preview` receives a copy of the audio before it is stored. A small wrapper around the store's writer passes that copy to the preview through a bounded channel. If the channel is full, the copy is dropped. The recording never waits.
- All microphones are mixed on one timeline, so one voice does not appear twice.
- Its audio stays in memory and is never written to disk. Its lines are saved in the encrypted database (`live/saved.rs`, table `live_words`): what has changed every five seconds on the preview's own thread, and everything when the recording stops. So they outlast another recording, a restart, a crash and a transcription that fails or is cancelled. The transcript that is written deletes them in the same transaction; a job that completes deletes them in any case. They cannot be edited, so no change of a person is ever replaced. Searching meetings finds them.
- Who seems to speak is a guess, see below.
- One line at a time is unsettled and may still change. It settles after a pause of 600 ms, after 15 seconds, or when the other side of a call takes over.
- A line sent again with the same id replaces the old one. A line with empty text is removed.
- Both models are loaded before the state becomes `on`.
- The language is worked out once per line. An unclear line takes the language heard before it.
- Unfinished text uses a quicker pass (`TranscribeOptions::draft`): Whisper then encodes half of its usual 30 seconds. With less than that, short phrases came out wrong or repeated. A settled line always gets the full pass.
- `set_language` applies to the next line. `replace_tracks` moves the preview to other microphones.
- The chosen speech model is used if the catalogue marks it as quick enough (`live`). Otherwise an installed quick model is used if it knows every language that may be spoken: the meeting's language, or the languages you speak in Settings. In all other cases the chosen model is used.
- The preview reports `behind` when more than 30 seconds of audio wait. It ends itself after 90 seconds, with a message. The recording goes on.

It needs at least 16 GB of memory and can be switched off in Settings. After the recording stops, the text stays available until the final transcript exists: from memory while the last words still arrive, and from the database otherwise (`Engine::live_transcript`).

**Who speaks, while recording.** `LiveLine::speaker` is a guess, and the full pass decides.

- *Sides* (`live/sides.rs`). With the computer's sound recorded, the loudness of both sides is compared every 20 ms, with the echo measurement of `echo.rs` over the last half minute. What the loudspeakers explain is the other side. Until an echo could be measured (about a second of the other side), everything heard while the computer plays counts as the other side. No model is needed, and the label comes with the first words.
- *A change of side ends the line.* It takes 0.5 s of the other side alone, or a word of 0.24 s followed by silence. The cut is made at the quietest moment between the two. While both speak, and for a word thrown in, the line goes on. So a reply that lies completely under the other voice gets no line of its own.
- *You.* The computer's sound is also recorded in meetings where it plays nothing. So the microphones become "You" when the other side has said its first line; lines from before are then sent again. Everybody at the microphones of a call is "You".
- *Voices* (`live/speakers.rs`, `live/voices.rs`). Settled lines of the other side, or of a room, get a voice print from the speaker model and are numbered. A new number needs one sentence of 2.5 s or several lines adding up to 6 s that resemble nobody. Two voices that become alike are joined and their lines sent again. With less than 1 s of speech a line stays without a number, unless it goes on from the line before without a pause.
- *Several voices in one line* (`live/parts.rs`). People answer faster than the 600 ms that end a line. So a settled line is compared piece by piece between its short pauses, and divided where the voice changes, if the speech model gives word times. The words were shown before; the first part keeps the id, and the others get the free ids behind it, so ids stay in order. A line that cannot be divided is left without a number.
- *Never in the way.* This has its own thread and starts after the words were shown. At most three lines wait; more are left out, and none are handed over while more than 15 s of audio waits to be written. Voice prints are in the memory of that thread only. The model is released with the preview. Without it, sides still work.

**Queue and preview.** The two do not run together. While a live preview runs, no job starts, and a running job is put back in the queue with its checkpoints. `LiveRoom` in `queue.rs` stands for this: the queue carries on when it is dropped, which also happens when the preview stops by itself. A dictation that a service hears and nothing tidies is *light*: it needs no model of this Mac, so it neither stops a job nor keeps one from starting, and no rest follows it. A waiting job says what it waits for besides its turn (`Job.waits_for`: a dictation, or a recording), and the pages are told when that changes.

**Starting and stopping.** `Engine::changing` is held while a recording starts or stops, so that the two never overlap. Code on the main thread asks `is_recording`, which never waits.

## Summaries, titles and the Assistant

A model on this Mac writes them (`Settings.summary_model`). `crates/engine/src/writer.rs` decides when, `text/` what is asked and how the answer is read, `turns.rs` who may use the memory.

**When.** A finished transcript queues its summary if `auto_summary` is on and a summary model is installed. Without a model nothing happens, unless a person asked: then the error says what to do. The queue is the `summaries` table, so it survives a restart; `JobState` knows nothing of it. Summaries a person asked for come first. Those asked for all together (`summaries.backlog`) come last and are given up together; meetings with too little speech, or being transcribed, are left out. With only `auto_title` on, a meeting without a title from a person is queued just the same, but only the title is kept. The settings are read again when it is written and when it is saved.

**Trouble.** A model that cannot be loaded is no fault of the meeting: automatic summaries stay waiting, the memory is given back, one notice is sent, and it is tried again after 30 seconds, then after twice as long each time, up to 15 minutes (`writer/rest.rs`). Another model is tried at once. A summary a person asked for by itself fails with the reason; those asked for all together wait like automatic ones. When nothing can be saved, everything waits in the same way.

**Taking turns.** One text is written at a time. Summaries are never written during a recording, live words, or while a transcription waits or runs. The text model and a speech model are loaded together only to tidy dictated text (docs/floating.md, section 9a) and to answer a question during a recording (`room_beside`, `writer/beside.rs`). The writer holds a `TextRoom` for as long as its model may be loaded; `text_room` first has idle speech models unloaded. Whoever is more urgent calls `TextTurn::recall`: writing stops, the model is unloaded, and the summary starts again later from the beginning. So a bulk import is transcribed first and then summarised with the model loaded once. `text_room`, `set_recording`, `reserve_for_live` and `reserve_for_dictation` decide under the queue's `running` lock, so a recording either is seen or recalls the writer.

**Choosing a model.** Its files are checked, then it is loaded once on trial, in the writer's place: the summary being written starts again with the new model. During a recording or a transcription there is no trial, and the first summary finds out.

**What.** The material is one "Name: words" line per turn. When it does not fit the model's context, notes are made of each part and the summary is written from the notes, in several rounds if needed. The language is named in the instructions: the one most of the words are in, or English.

**Untrusted text.** What was said, titles and folder names reach the model only as material, without angle brackets, so they cannot imitate the marks that structure a prompt. A GBNF grammar fixes the form and length of every answer (`shape.rs`), and Rust checks it again: an action's owner must appear in the text, and a title needs 3 to 8 words. An unusable answer is asked for once more and then reported. A model has no way to act.

**Titles.** `meetings.title_source` says who gave a title: `default` (the app or a file name), `automatic` or `person`. Only `rename_meeting` and an applied proposal of the Assistant make it a person's, and no automatic title replaces that one.

**Outdated.** Database triggers mark a summary when the words, speakers or names of its transcript change. Undoing the change does not take the mark away.

**The Assistant.** [The Assistant](assistant.md) says what it can do and how it thinks (`crates/engine/src/assistant/`). Questions wait in memory (`writer/questions.rs`) and go ahead of all summaries: one being written is interrupted, keeps its place and starts again afterwards. A transcription only delays an answer. During a recording questions are answered beside the live words if the Mac has room for both models. `stop_assistant` keeps what was written so far. The text travels through `TextProvider::generate_live` while it is written, at most fifteen times a second. An answer is only ever text and proposals; `Engine::apply_assistant_change` is called for a person's click and by nothing else.

**The search index.** With it the Assistant finds what a question is about by its meaning ([details](assistant.md#searching-by-meaning)). Three tables hold it: `meaning_meetings` has one row for each meeting, with a revision that triggers raise whenever its words, names, title, summary or notes change; a meeting whose `indexed` revision or model is another one is still to be read. `meaning_pieces` says where each piece comes from, and `meaning_vectors` holds 256 numbers of one byte each and a scale, 260 bytes, so that a search reads little. A search compares all of them, which takes less than 0.1 s for 30,000 pieces, about a thousand hours of meetings. The writer builds the index when it has nothing else to do; its `Desk` may hold the search model beside the text model. `index_room` never asks an idle speech model to leave. `Engine::clear_search_index` deletes the index and turns the setting off in one transaction, and every batch checks the setting in its own, so nothing is written afterwards.

## Notes

What a person writes about a meeting: one rich text with links, pictures and attached files, kept as a document of the editor. [My notes](notes.md) lists what may be in it, and `save_notes_document` refuses anything else. Notes can be written at any time, also during the recording.

- **Lifetime.** Notes belong to the meeting, not to its audio or transcript. Finishing a review, removing audio and transcribing again leave them alone. They are deleted with the meeting. "Delete transcripts after" deletes whole meetings, so it deletes their notes too.
- **Pictures and files.** `add_note_file` and `add_note_picture` store one and return what the document needs to name it. It is part of the notes once they are saved with that name. What neither the notes nor the Undo of an Assistant's change name is removed when the store next opens, so that Undo in the editor always works.
- **Text of files** (`crates/store/src/attachment/`) is taken out when a file is added, for the Assistant: plain text, Word, PowerPoint and Excel in Rust, PDF and RTF through macOS. Time and size are bounded. A file that cannot be read is attached all the same.
- **Limits per meeting** are in [My notes](notes.md). A picture has at most 20,000 pixels a side and 50 megapixels.
- **Older notes** became documents in migration 009 (`crates/store/src/schema/note_blocks.rs`).
- **Search.** The meeting search counts matching lines with the matching passages. The excerpt comes from the transcript, or from the notes when only they match.
- **Models.** Notes and the text of attached files are given only to the Assistant, on this Mac. Summaries are made without them.

## Trash

`Engine::trash_meeting` stops the work on a meeting and sets `meetings.trashed_at_ms` and `trashed_count_ms`. The first is shown to people. The second is the Trash's own count of time (`trash_clock`, `crates/store/src/trash/clock.rs`), which decides the order and the end of the 30 days.

- `meetings::load` does not find a trashed meeting, so commands on one answer `not_found`. Queries that do not go through it leave out rows with `trashed_at_ms`. **A new query over meetings, transcripts, notes or jobs has to do the same.**
- A quick note keeps its link, but shows none until the meeting is restored. Messages about the meeting are blanked when they are read, not in the database.
- `Engine::restore_meeting` clears both columns. A folder that was deleted meanwhile is gone; cancelled work can be tried again.
- `Engine::delete_trashed` deletes for good, and only what is in the Trash. The retention thread does the same for what is due, at start and hourly. `binning` keeps a restore and a deletion apart.

What the Trash holds and until when is in [Security](security.md#trash).

## Worker processes

A model runs in a separate process, so a crash in native code cannot end a recording. The application starts its own executable again with `--inference-worker`. The worker enters a sandbox before it opens the model. The sandbox denies network, writing files, starting programs, and reading `/Users` and `/Volumes` apart from the model folder. If the sandbox cannot be proven, the model is not loaded. Speaker separation and voice comparison share one process.

Adding a runtime means adding a row to `RUNTIMES` in `crates/inference/src/worker/mod.rs`. Adding a model of a known runtime means adding data to `crates/inference/catalogue.json`.

**Second speech runtime.** `transcribe.cpp` runs speech models in GGUF format through the `transcribe-cpp` package. It has its own executable, `md-worker-gguf`, because it contains a different version of ggml than whisper.cpp and one program cannot hold both. `scripts/build-app.sh` puts it beside the app's executable, where `md-inference` expects it. It uses the same protocol and sandbox.

**Third runtime.** `md-worker-fluid` runs the formats of FluidVoice through the Swift package in `native/fluid`. `scripts/build-app.sh` builds both. A plain `cargo build` makes a worker that only says it cannot run these models, so Swift is not needed for other work. See [Model management](model-management.md).

## Other AI apps

`md-ai-apps` lets AI apps on this Mac read the meetings, if a person allows it. It holds the MCP server and the small program `meeting-desk-mcp` that AI apps start. `src-tauri/src/ai_apps.rs` joins it to the engine. See [AI apps](ai-apps.md).

## Crate APIs

These lists show the main calls, not every one.

### md-types

Provider traits: `SpeechToTextProvider`, `VoiceActivityProvider`, `SpeakerDiarizationProvider`, `SpeakerEmbeddingProvider` and `TextProvider`. The engine never names a model.

`ModelDescriptor` fields used to compare models:

| Field | Meaning |
|---|---|
| `maker` | Who made the model |
| `summary` | One sentence on when to choose it |
| `speed` | 0 to 100, empty when not measured |
| `accuracy` | Percent of words right per language in published tests |
| `live` | Quick enough to show words during a recording |
| `recommended`, `bundled` | Suggested first; ships inside the application |

### md-store

```rust
pub trait SecretStore: Send + Sync { fn get(&self, name:&str)->Result<Option<Zeroizing<Vec<u8>>>>; fn set(&self,name:&str,v:&[u8])->Result<()>; fn delete(&self,name:&str)->Result<()>; }
pub struct KeychainStore; pub struct MemorySecretStore;           // memory: tests and examples
pub struct Store;  // cheap to clone, Send + Sync
Store::open(data_dir:&Path, secrets:Arc<dyn SecretStore>) -> Result<Store>   // migrates, sets 0700 dirs, excludes from backup
// settings
settings()->Result<Settings>; save_settings(&Settings)
// meetings
create_meeting(NewMeeting{title,origin,source_name,language,expected_speakers}, RecoveryPolicy, &[NewTrack{label,participant}]) -> Result<(Meeting, Vec<Track>)>  // makes the audio key
meeting(id); tracks(meeting_id); list_meetings(&MeetingQuery)->Vec<MeetingListItem>; rename_meeting; set_meeting_status; set_meeting_duration; set_meeting_models; delete_meeting(id)   // key, files, rows
// trash
trash_meeting(id); restore_meeting(id)->Meeting; trash()->Vec<TrashedMeeting>; check_trashed(id); expired_trash(&Moment)->Vec<String>; trashed_meetings()
// audio
block_writer(meeting_id, track_id) -> Result<Box<dyn BlockWriter>>
blocks(meeting_id, track_index) -> Result<Vec<BlockInfo{seq,start_us,end_us,samples,gap_before}>>
read_block(meeting_id, track_index, seq) -> Result<Zeroizing<Vec<i16>>>      // verifies header, order and tag
finish_audio(meeting_id)            // records expected block counts; later reads detect missing tails
recover_audio(meeting_id) -> Result<RecoveredAudio{duration_ms, blocks, problems}>   // after a crash; adopts durable files without rows
check_encryption(meeting_id) -> Result<()>   // seal and open a random buffer in memory with the meeting key, before recording
reset_audio(meeting_id, RecoveryPolicy, &[NewTrack]) -> Result<Vec<Track>>   // restart an interrupted import: old key, files, tracks and blocks go; a NEW key is made
dispose_audio(meeting_id) -> Result<()>   // destroys keys, removes files, verifies, sets AudioState, writes audit event
audio_available(meeting_id) -> Result<bool>
// jobs
enqueue(meeting_id)->Job (idempotent while one is open); jobs(); job(id); requeue(id); claim_next()->Option<Job> (atomic); update_job(id, JobUpdate{state,progress,remaining_ms,error,add_elapsed_ms}); interrupted_on_startup()->usize
checkpoint(job_id, stage:&str, key:&str)->Option<Zeroizing<Vec<u8>>>; save_checkpoint(...); checkpoints(job_id, stage)->Vec<(String,Zeroizing<Vec<u8>>)>; clear_checkpoints(job_id)   // blobs live in the encrypted database
// transcript
replace_transcript(meeting_id, &[NewSpeaker{name}], &[NewSegment{track_index,start_ms,end_ms,speaker:Option<usize>,text,language,review}], &UsedModels)  // one transaction; the earlier one stays in the version history
transcript(meeting_id)->Transcript; segment(id); verify_transcript(meeting_id, expected_segments)->Result<()>  // reopens on a fresh connection
edit_segment(id,text); reassign_segment(id, Option<speaker_id>); reassign_to_new_speaker(id,name); set_flag(id,bool); rename_speaker; merge_speakers(from,into); undo(meeting_id)->bool
// summaries: one row per meeting, deleted with it
summary(meeting_id)->MeetingSummary; queue_summary(meeting_id, asked:bool); next_summary()->Option<WaitingSummary{meeting_id,asked,backlog}>; waiting_summary(meeting_id)->Option<WaitingSummary>; title_is_free(meeting_id)->bool; drop_summary_request(meeting_id); fail_summary(meeting_id, &AppError)
queue_backlog(letters:usize)->u32; drop_backlog(); summary_backlog(letters:usize)->SummaryBacklog
save_summary(read:&Transcript, &Summary, title:Option<&str>, automatic:bool)->SavedSummary   // nothing once it is no longer waiting; outdated when `read` is
// index for searching by meaning, deleted with the meeting. The Assistant's calls are in assistant.md
search_index(model)->SearchIndex{bytes,indexed,meetings,..}; clear_search_index()   // also turns the setting off
// notes: a document, pictures and files, deleted with the meeting. The Assistant's calls are in assistant.md
notes_document(meeting_id)->NotesDocument; save_notes_document(meeting_id, &Value)   // replaces all; refuses what notes.md does not list
add_note_picture(meeting_id, &[u8])->NoteFile; note_picture(meeting_id, id)->NotePicture{media_type,data}
add_note_file(meeting_id, name, Vec<u8>)->NoteFile   // a picture is known by its content
note_file(meeting_id, id)->SavedNoteFile{name,media_type,data}; note_file_name(meeting_id, id)
// many meetings at once
library_entries(limit)->Vec<LibraryEntry{meeting_id,title,folder,created_at_ms,about}>; trim_plan(LibraryPlan)->LibraryPlan; apply_library_plan(&LibraryPlan)   // one transaction
// maintenance
audit(kind:&str, meeting_id:Option<&str>, detail:&str); sizes()->Sizes{audio,database}; free_bytes(); storage_available(); audio_dir(); set_audio_dir(Option<&Path>)
```

### md-audio

```rust
input_devices()->Result<Vec<InputDevice>>; mic_permission()->MicPermission; request_mic_permission()->MicPermission
Capture::open(sources:&[TrackSource]) -> Result<Capture>          // opens every microphone; levels flow at once (also used for the microphone test)
Capture::open_with(sources, CaptureConfig{block, queue, stop_timeout})   // block duration and buffer bounds
capture.tracks()->Vec<CaptureTrack{label,participant}>            // one per device, or per channel when separate
capture.start(writers:Vec<Box<dyn BlockWriter>>)->Result<()>; pause(); resume(); stop()->Result<CaptureReport{duration_ms,dropped_frames,gaps,drift_ppm:Vec<f32>}>
capture.levels()->Vec<TrackLevel>; warnings()->Vec<String>; elapsed_ms(); blocks_written(); fault()->Option<AppError>   // fatal: a write failed
decode_file(path:&Path, separate_channels:bool, make_writers:FnMut(channels:u16)->Result<Vec<Box<dyn BlockWriter>>>, progress:FnMut(f32), &CancelToken)->Result<i64 /*duration ms*/>
microphone_users()->Result<Vec<String>>   // bundles of other processes with a microphone open; needs no permission
Player::new(); play(samples:Zeroizing<Vec<i16>>); stop(); is_playing()
```

### md-inference

```rust
ModelManager::new(models_dir:PathBuf, worker_exe:PathBuf) -> Result<ModelManager>   // Clone + Send + Sync
models(&Settings)->Vec<ModelInfo>; download(id, allow_network:bool, on_change:Arc<dyn Fn()+Send+Sync>); cancel_download(id); import(path)->Result<ModelInfo>; verify(id); disk_bytes()
unload(id)                               // frees memory unless the model is working
remove(id)                               // refuses only a model that is working right now
validate_activation(id)->Result<()>      // files, checksum, platform, free memory, and a real load in a worker
speech_to_text(id, gpu:bool)->Box<dyn SpeechToTextProvider>; diarizer(id)->Box<dyn SpeakerDiarizationProvider>; embedder(id)->Box<dyn SpeakerEmbeddingProvider>; vad()->Box<dyn VoiceActivityProvider>; text(id, gpu:bool)->Box<dyn TextProvider>
workers()->Vec<WorkerStats>              // running processes and their peak memory
pub fn worker_main() -> !                // the app relaunches itself with `--inference-worker`
```

## Tauri commands

Arguments are in camelCase. Every command can fail with an `AppError`, except `mic_permission`.

| Area | Commands |
|---|---|
| Meetings | `list_meetings(query)`: MeetingListItem[], `rename_meeting(id,title)`, `trash_meeting(id)`, `take_back_import(id)`: boolean (deletes a file that still waits, for good), `finish_review(id)`: Meeting, `meeting_overview(id)`: MeetingOverview, `reveal_meeting_audio(id)` (shows the encrypted audio in Finder; the path is built in Rust) |
| Trash | `list_trash()`: TrashedMeeting[] (last deleted first), `restore_meeting(id)`: Meeting, `delete_trashed(ids)` (for good; ids that are not in the Trash are passed over) |
| Folders | `list_folders()`: Folder[], `create_folder(name)`: Folder, `rename_folder(id,name)`, `set_folder_look(id,icon,color)`, `delete_folder(id)` (its meetings stay), `set_meeting_folder(meetingId,folderId)`: Meeting |
| Recording | `list_input_devices()`, `mic_permission()`, `request_mic_permission()`, `open_mic_settings()`, the same three for the sound of the Mac (`computer_sound_permission()`, `request_computer_sound_permission()`, `open_computer_sound_settings()`), `start_mic_test(sources)`, `mic_test_levels()`: TrackLevel[], `stop_mic_test()`, `start_recording(title,sources,language)`: RecordingStatus, `set_recording_language(language)`: RecordingStatus, `set_recording_sources(sources)`: RecordingStatus (the same recording goes on; each new microphone gets its own track), `pause_recording()`, `resume_recording()`, `set_recording_muted(muted)`: RecordingStatus (silence in place of the microphones; see [audio pipeline](audio-pipeline.md)), `stop_recording()`: Meeting, `recording_status()`: RecordingStatus or null, `live_transcript(meetingId)`: LiveTranscript or null, `early_notices()`: AppError[] from before the window was ready |
| Calendar of the Mac | `calendar_permission()`, `request_calendar_permission()`, `open_calendar_settings()`, `calendar_events(fromMs,toMs)`: CalendarEvent[] (one day; refused unless `Settings.mac_calendar` is on); see [calendar](calendar.md) |
| Window | `window_full_screen()`: boolean; the event `window-full-screen` follows a change |
| Calls | `call_notice()`: CallNotice or null, `answer_call_notice(id,yes)` (ignored once the question has gone); see [calls](calls.md) |
| Summaries | `get_summary(meetingId)`: MeetingSummary, `summarize_meeting(meetingId)` (queues it, also to write it again), `cancel_summary(meetingId)`, `summary_backlog()`: SummaryBacklog, `summarize_all()`, `cancel_summarize_all()` |
| Notes | `get_notes_document(meetingId)`: NotesDocument, `save_notes_document(meetingId,doc)`, `pick_note_files()`: string[], `add_note_file(meetingId,path)`: NoteFile (only a file that was picked or dropped), `add_note_picture(meetingId,data)`: NoteFile (data is base64, for pasted pictures), `note_picture(meetingId,id)`: string (a `data:` URL), `save_note_file(meetingId,id)` (asks where), `open_link(url)` (in the browser) |
| Assistant | `list_conversations()`: ConversationInfo[], `get_conversation(id)`, `ask_assistant(ask)` and `retry_assistant(messageId)`: Conversation (at once; the answer follows in events), `stop_assistant(conversationId)`, `rename_conversation(id,title)`, `delete_conversation(id)`, `apply_assistant_change(messageId,changeId,skip)`, `undo_assistant_change(messageId,changeId)`, `reject_assistant_change(messageId,changeId)` and `settle_assistant_change(messageId,changeId,state,notes)`: AssistantChange, `notes_change_undo(messageId,changeId)`: NotesUndo |
| Import | `pick_audio_files()`: string[], `import_audio(path,language,separateChannels)`: Meeting |
| Transcript | `get_transcript(meetingId)`, `edit_segment(id,text)`, `reassign_segment(id,speakerId)`, `reassign_to_new_speaker(id,name)`, `set_segment_flag(id,flagged)`, `rename_speaker(id,name)`, `merge_speakers(fromId,intoId)`, `undo_edit(meetingId)`; each edit returns the updated Transcript. |
| Listening again | `play_meeting(meetingId,fromMs,speed)`, `play_segment(id,speed?)`, `pause_playback()`, `set_playback_speed(speed)`, `playback_state()`, `stop_playback()`, `delete_meeting_audio(meetingId)`; the event `playback` carries a `Playback` or null. Main window only |
| Queue | `list_jobs()`: Job[] (with `waitsFor` on waiting ones), `cancel_job(id)`, `retry_job(id)`, `transcribe_again(meetingId)` |
| Models | `list_models()`: ModelInfo[], `download_model(id)`, `cancel_download(id)`, `import_model()`: ModelInfo or null, `local_models()`: LocalModels, `use_local_model(id)`: ModelInfo, `verify_model(id)`, `activate_model(id)`, `unload_model(id)`, `remove_model(id)` |
| Settings | `get_settings()`, `update_settings(settings)`: Settings, `system_info()`: SystemInfo, `choose_storage_folder()`: Settings or null |
| Voice to text | `voice_services()`: VoiceServiceInfo[] (whether each is ready, never a key), `choose_voice_service(service)`: Settings (null is this Mac), `save_voice_key(service,key)` (checks it first, does not switch the service on), `remove_voice_key(service)`: Settings. `update_settings` leaves the choice as it is; see [online models](online-models.md#voice-to-text) |
| AI apps | `ai_apps_info()`: AiAppsInfo, `set_ai_apps_access(access)`: Settings (`update_settings` leaves the access as it is) |

## Events

| Event | Payload |
|---|---|
| `meetings-changed`, `jobs-changed`, `models-changed`, `settings-changed` | None. Fetch again |
| `recording-status` | RecordingStatus or null, about 10 per second |
| `live-transcript` | LiveTranscript with only the lines that changed. Match them by `id`. `live_transcript` returns all lines |
| `summaries-changed` | None. A summary, its state or its progress changed, or it may be outdated |
| `search-index-changed` | None. The search index grew, was deleted or got other settings. At most every three seconds while it grows |
| `notes-changed` | None. Notes were saved |
| `assistant-changed` | The id of a conversation. Fetch it again |
| `assistant-writing` | AssistantWriting: the answer so far |
| `files-drag` | Dragged: the kinds of what is held over the window and where, about 30 per second. Null once it has left or was dropped |
| `files-dropped` | Dropped: each thing with its kind and path or address, and where. A folder stands for the sound and videos directly in it. At most 500 |
| `ai-apps-changed` | None. An AI app has connected, given its name or gone |
| `notice` | AppError |
| `call-notice` | CallNotice, or null once nothing is asked. Main window only; the floating control gets it in `float-status` |
| `navigate` | Route from the menu bar |

`import_audio` and `add_note_file` accept only files from the open panel or a drop that macOS reported to Rust (`Picked` in `state.rs`, `drops.rs`). Nothing the page says adds to them. Positions are CSS pixels: macOS gives points of the window. A link dragged from a browser comes without files, so its address is read from the drag pasteboard (`platform.rs`).

Only `src/services/api.ts` may import from Tauri. ESLint enforces this.

## Test driver

`src-tauri/src/driver.rs` lets the end-to-end tests operate the real window. It runs any script placed in the data folder. A script that starts with `//drop`, followed by one path or web address per line, takes the same way as files dropped onto the window. A first line such as `@120,300` says where, in CSS pixels. It is compiled only with the `dev-harness` feature, and a release build with that feature does not compile. See [testing](testing.md).
