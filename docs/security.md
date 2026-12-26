# Security

What Meeting Desk protects, how, and where protection ends. This describes the implementation; it is not a compliance statement and has had no independent review.

## Threat model

Protected against someone who gets the files but not the unlocked Mac account: a lost or stolen disk or external SSD, a copied data folder, a backup, a support bundle, or another user on the same Mac. Changed, swapped, missing or shortened audio is detected.

Not protected against:

- Software running as the same user or as root while the Mac is unlocked. It can read process memory, record the microphone and the sound of the Mac, or ask the Keychain.
- A person at the unlocked Mac.
- Anyone who has both the files and the Keychain items.
- AI apps a person has allowed in Settings. See [AI apps](#ai-apps).
- Rollback. Restoring an older copy of the whole data folder is not noticed.
- Metadata. File sizes, block counts, times and random meeting ids are visible, so an observer can tell how long meetings were and how many microphones were used.

## Keys

| Key | Purpose | Kept in | Lifetime |
|---|---|---|---|
| `database-key` | SQLCipher | Keychain | Until the item is deleted |
| `audio-wrapping-key` | Wraps recoverable audio keys | Keychain | Until the item is deleted |
| Keys of voice services, the person's own | Deepgram, OpenAI | `voice_keys`, in the encrypted database | Until removed |
| Audio key, one per meeting | Encrypts that meeting's blocks | `audio_keys` (wrapped) or memory only | Until disposal, deletion or import restart |

All but the keys of voice services are 256-bit and come from the system random generator. Those of voice services are not in the Keychain, because macOS asks for the password again for each item after an update. The wrapping key is separate from the database key. Wrapping is AES-256-GCM with a random nonce and the meeting id as authenticated data, so a wrapped key moved to another meeting does not open.

Keychain service: `com.meetingdesk.app`. Items are created in the data protection keychain as "when unlocked, this device only", not synchronised. That keychain requires a signed app with an application identifier. **Without that entitlement the code falls back to the login keychain**, which is not synchronised but lacks the "this device only" rule: its file can be copied by a migration or full backup and opened with the login password. **The build this repository produces is signed ad hoc, so it uses the fallback.** For the stronger keychain, sign with a Developer ID, a provisioning profile and the `keychain-access-groups` entitlement.

A key that is missing while encrypted data exists is an error. The store never creates a replacement, which would hide the loss. Lost Keychain items mean lost data; there is no escrow.

Rust-side key buffers are wiped when dropped. The database key is passed to SQLCipher by function call, not as SQL text. Copies made by the CPU, the compiler, CommonCrypto or the Keychain framework are outside this control.

## Database

SQLCipher through `rusqlite`, using CommonCrypto on macOS. Opening fails if `cipher_version` is empty, because plain SQLite would silently ignore the key. Settings: WAL, foreign keys, `secure_delete`, in-memory temporary storage, `cipher_memory_security`, full flush on commit. The WAL is encrypted; the shm file holds only page indexes. Transcripts, titles, names, search text, checkpoints, undo history, notes with their pictures and attached files, the text taken from those files, and conversations with the Assistant are all in this database. So is the index for searching by meaning: its vectors hold what was said, summed up and noted in another form, and could give away what a meeting was about. They are deleted with their meeting, are not searched while it is in the Trash, and can be deleted all at once.

A file lock allows one open store per data folder.

## Audio blocks

One file per block, `<audio folder>/<meeting id>/tTTT-SSSSSSSSSS.mdab`:

| Offset | Bytes | Field |
|---|---|---|
| 0 | 4 | `MDAB` |
| 4 | 2 | Version, 1 |
| 6 | 1 | Flags; bit 0: audio is missing before this block |
| 7 | 1 | Reserved, 0 |
| 8 | 16 | Meeting id |
| 24 | 4 | Track index |
| 28 | 8 | Sequence number |
| 36 | 8 | Start, µs |
| 44 | 8 | End, µs |
| 52 | 4 | Sample count |
| 56 | 4 | Sample rate |
| 60 | 2 × samples | Ciphertext |
| end | 16 | GCM tag |

Integers are little-endian. The 60-byte header is authenticated in full. The nonce is the track index (32 bits, big-endian) followed by the sequence number (64 bits, big-endian). It is not stored.

A nonce must never repeat under one key. Therefore a track accepts one writer, ever; a sequence number is used for one attempt; any failed write ends the writer; a file is never replaced; and restarting an import makes a new key.

Samples are encrypted in memory first. The ciphertext goes to a `.part` file, is flushed to the drive, is renamed without replacing, the folder is flushed, and then the row is saved. Some external file systems support only a weaker flush, which is then used.

Reading checks the size, header, position, tag and database row. `finish_audio` records block counts, so a lost tail is noticed.

### Recording a finished meeting further

A finished meeting can be recorded further. The new part is the same meeting with more tracks; nothing of the earlier part is opened for writing again.

- **Nonces.** The new part gets new tracks whose indexes follow the highest one the meeting has. A track index is never given twice: a track is removed again only if its writer was never used, which is recorded before the first block is sealed. An earlier track accepts no second writer. So under one key every pair of track index and sequence number is still used once.
- **Key.** While the audio of the meeting is there, the part is sealed under the meeting's key. If the audio was erased, or its key was lost with the session, what is left is disposed of first and the part gets a new random key, made and wrapped like the first one. A destroyed key is never derived, restored or made again. The earlier tracks are marked as erased in the same transaction that stores the new key; they read as having no audio, and no block of them is ever looked for under the new key.
- **Binding.** The header of a block still names meeting, track and sequence, so a block of one part does not open as a block of another, and the block counts of each track are recorded when its part stops. Recording further does not change what was recorded about an earlier track.
- **Recovery.** After a crash only the tracks of the newest part are examined and repaired. The block counts of earlier tracks stay, so a tail lost there is still noticed. If nothing of the new part was saved, its unused tracks are removed, an unused new key is destroyed, and the meeting has the status and length it had.
- **Disposal.** Audio whose words are not yet in the transcript is not erased by the retention setting, by its age or by "clean up": the part is recorded in `unwritten_parts` until its words are saved, in the same transaction as those words. Deleting the meeting, or erasing its audio by hand, takes all parts.
- **Transcript.** The words of a part are added behind the transcript in one transaction and exactly once per job. Passages, corrections, speaker names, undo history and versions of the earlier parts are not rewritten. A version saved before a part shows the meeting as it was; restoring it keeps what was recorded later.

A meeting that came from a file is not recorded further. With the earlier audio erased, the whole meeting cannot be transcribed again, and this is refused instead of replacing the transcript with that of the later part alone.

## Storage location

Folders are 0700 and files 0600. exFAT and similar drives ignore permissions, so only encryption protects files there. A missing drive is an error: nothing is written elsewhere and the missing folder is not recreated.

Data folders carry the Time Machine exclusion attribute and `.metadata_never_index`. Both are requests to macOS and are best effort: other backup tools ignore them, and Spotlight's treatment of the marker inside a folder is not documented. **Because of the exclusion, Time Machine does not back up transcripts either.**

## Recovery choice

| | Recoverable | Memory only |
|---|---|---|
| After a crash or quit | Audio can be read and transcribed | Audio is permanently unreadable |
| Key at rest | Wrapped, in the encrypted database | Never written |
| Exposure if files and Keychain are both taken | Audio kept so far | None, once the app has quit |

After a restart, meetings whose memory-only key is gone are marked `KeyLost`. An unfinished import can still start over from its source file.

`recover_audio` authenticates every block, adopts files that have no row, marks unreadable or missing blocks as gaps and reports them. Audio that was still in memory at the crash is lost. If the final blocks vanished together with their rows, nothing remains to show it.

Quitting while a memory-only recording is running or not yet transcribed asks first and says that it will be lost. This covers the menu bar, the window, Cmd+Q, the Dock and logging out. A forced quit or a power cut cannot be asked.

## Disposal

A person can also delete at once all recordings that have a transcript, under Settings, Storage (`crates/engine/src/storage.rs`). It takes the steps below for one meeting after the other. A meeting without a transcript, one being recorded and one waiting for or in transcription keep theirs. One that fails does not stop the rest, and the page says how many were left. Recordings in the Trash go with the Trash.

A person can delete the recording of one meeting from its player, which asks first (`Engine::delete_audio`). The same rules and steps apply, and whatever is playing of it stops first.

Audio is removed automatically according to the retention setting. Two cases wait for the user instead: a meeting that is not transcribed yet, and one whose transcript is empty, because the speech may have been missed. The age limit for whole meetings applies to every meeting that is not being processed.

1. Delete the wrapped key and all unfinished work, which holds text and voice fingerprints, and mark the meeting `DisposalFailed`, so that an interruption is never taken for success.
2. Remove key copies from memory, including those of live writers.
3. Remove the files.
4. Checkpoint and truncate the WAL.
5. Through a new connection, check that the key and unfinished work are gone and that the transcript opens with the same number of passages and characters. Check that the folder is gone.
6. Mark the meeting `Disposed` and save an audit event without content.

If a step fails, the error is returned and the state stays `DisposalFailed`. The key is already gone, and disposal can be repeated. Deleting a meeting for good works the same way and also removes its rows. If its drive is absent, the undecryptable files are removed when the store next opens with the drive connected.

Honest limits:

- Files are unlinked, not overwritten. Overwriting proves nothing on an SSD or APFS. Protection comes from destroying the key.
- The old wrapped key may survive in SSD spare cells, APFS local snapshots or a copy made earlier. It is inside database pages encrypted with `database-key` and is itself encrypted with `audio-wrapping-key`. Someone with such a remnant **and both Keychain keys** could recover the audio. Memory-only keys do not have this weakness.
- Decrypted audio and keys may have reached swap, a hibernation image or a macOS crash report while in use. macOS encrypts swap; FileVault covers the rest at rest. The app and its workers disable core dumps, which does not stop crash reports.
- The source file of an import, and any copy made outside the app, is not touched.

## Trash

Deleting a meeting moves it to the Trash. **Nothing of it is destroyed yet.** Until it is deleted for good, this Mac still holds, all encrypted as before:

- its audio, if that was still there, with the wrapped key that opens it;
- its transcript with earlier versions, speaker names, summary, notes, pictures and attached files, title and folder;
- the messages about it in conversations with the Assistant. They are shown without their text while it is in the Trash.

All other parts of the app act as if it were gone (`crates/store/src/trash`). Work that waits or runs for it is cancelled. Restoring brings everything back but does not start that work again.

It is deleted for good, by the steps under Disposal and with its rows, at the first of these:

- a person chooses Delete Forever or Empty Trash, which both ask first;
- 30 days have passed. This is checked when the app starts and every hour while it runs, so a Mac on which the app stays closed keeps the meeting until the next start;
- the age limit for whole meetings, if one is set, is reached. Such meetings do not go through the Trash.

The retention setting for audio goes on in the Trash: audio that is due is destroyed there too.

**The clock.** The 30 days are counted by the app (`trash/clock.rs`). While the Mac stays on, its own counter is used, so setting the clock changes nothing. Across a restart only the clock can tell how long the Mac was off. A clock that went back counts as no time, and a gap is believed up to 7 days. So a Mac that is off for longer at a time keeps meetings longer than 30 days. What remains: a clock that is wrongly ahead after a restart can count up to 7 days too many, once for each such restart.

**Memory-only audio** in the Trash is lost when the app quits, as anywhere, and quitting does not warn about it there.

**All at once.** Settings, Storage can move every meeting to the Trash, except one that is being recorded, and can empty the Trash. Both ask first. Quick Notes are not touched. After the Trash or the search index is deleted, the database is rewritten so that its free pages go back to the disk (`Store::compact`), unless the app is busy, the gain is under 1 MB or the rest is over 256 MB. The rewritten copy stays in memory and in the encrypted WAL; nothing is written in the clear.

A file that was just added and is taken back before its transcription starts is deleted at once, without the Trash.

## Live words

While recording, a copy of the audio goes to the speech model, or to the [voice service](#voice-services) a person chose, so that words can be shown. On this Mac the copy of the audio stays in memory and is gone when the recording stops. The words are never logged. They are saved in the encrypted database, like a transcript, until the final transcript of the meeting is written, and are deleted with their meeting. The voice prints that tell live speakers apart also stay in memory, and are gone when the recording stops. The words are replaced by the final transcript. The preview never delays the encrypted recording: if it cannot keep up, it drops audio.

## Notes

Pictures in notes are recognised by their content, never by a name: PNG, JPEG, GIF or WebP. SVG is refused, because it can hold scripts. Rust reads only the size from the header (`crates/store/src/picture.rs`); macOS decodes the picture when the window shows it. A picture is kept as it was added, including any place or time a camera wrote into it. One taken out of the notes stays in the encrypted database until the next start.

A notes document is checked against the list in [My notes](notes.md) before it is saved. Unknown kinds, marks and attributes are refused, and links may only be `http:`, `https:` or `mailto:`.

**Attached files** are never written to disk by the app, except where a person puts them with Save a Copy. That copy is not encrypted. Their text is taken out once, when they are added. Office files are read by bounded Rust code (`crates/store/src/attachment/office.rs`), which limits what a small file can unpack to. PDF and RTF are read by macOS, PDFKit and AppKit, **inside the app's own process and outside the sandbox of the workers**. A fault in those parsers would be a fault in the app. After 20 seconds the app stops waiting, but cannot end the reader. No remote content is asked for.

Notes and files are never logged. Only the Assistant gives them to a model, in the sandbox below.

## Conversations

Questions, answers, their sources and what is needed to undo a change are kept in the encrypted database until the conversation is deleted. Deleting a meeting for good clears every message that names it as a source, as its subject, in a change or in undo data, and every answer whose model was given words of it, named or not, with the answers that followed in the same conversation. A database trigger does this (`meeting_forgotten`), so no way of deleting can leave it out.

The limit: an answer that repeats something from an earlier answer without naming the meeting again is not found this way. Delete the conversation to be sure.

A model can only propose a change. It is made when a person clicks Apply, and Rust checks then that what it changes is still as it was proposed.

## AI workers

Speech, speaker and language models run in separate programs. macOS denies them all network access and all file writes, and they can read only the model and system files outside the user's folders. They start with an empty environment and exchange size-checked messages with the app over pipes. If the restrictions cannot be proven, no model is loaded.

One exception exists for writing. Core ML, which runs FluidVoice's models, must store a prepared copy of the model while it loads one. That worker may then write to Core ML's cache of this app and to three named kinds of temporary files. Before any worker receives sound, it gives up writing for good: the system limits every file it writes to zero bytes (`sandbox::seal`).

This is a second layer, not full isolation: the rules start from "allow" and deny, so a worker can still reach most system services and world-readable files.

Models are checked by SHA-256 when installed, verified or chosen. When loaded they are checked by size and modification time only. Software running as the same user could replace a model file; the model would still run inside the restrictions above.

The language model worker needs no exception. Its extra risk is the transcript itself, which is written by whoever spoke. Text from a meeting can never become a control token of the model, but ordinary sentences may still influence what it writes. The chat template in a model's file is a small program; it runs inside the restrictions and never sees the transcript.

## AI apps

Off by default. When a person switches it on, other programs of the same user can read all meetings through a Unix socket, and change some things only with a second switch. [AI apps](ai-apps.md) lists the tools and limits.

- **What it opens.** Any program running as this user can then ask, not only the one a person connected. There is no password between them: such a program could read the same password. The names shown in Settings are what the apps say of themselves.
- **What leaves the Mac.** Meeting Desk sends nothing, but an AI app may pass what it reads to its own online service. Settings says so beside the switch. "Block network" does not reach other apps.
- **What keeps others out.** The socket is in a folder only this user can open (0700, socket 0600), both sides compare the user id of the other, and there is no network port. The socket is removed when access is off and when the app quits.
- **Switching off** closes every connection before the command returns. Access is checked for each call, so nothing begins afterwards. If the setting cannot be saved, access stays off until it is switched on again.
- **Instructions in meetings.** Someone could say or write words meant to steer an AI app. The server marks meeting text as untrusted, but cannot make an app obey. With changes allowed, the worst such words can do is add folders and notes, rename, move, and put meetings in the Trash, where they stay for 30 days.
- **Never given:** sound, keys, paths, attached files, settings, control of a recording. Trashed meetings appear only in the list of the Trash. No content, title or name is logged.

## Text in other apps

[Writing in other apps](writing.md) has the details.

- **Selected text** is read only when a person presses the shortcut or chooses the menu entry. It is kept in memory while its card is open, never saved and never logged. The page of the card gets it to show it and cannot send a text to be typed: Rust types what it holds itself.
- **Check while I type** is off until a person turns it on, and the switch says that the app then reads the text field they type in. The field is read after a pause in typing, never a password field, never while macOS reports secure input, never in terminals, code editors, password managers or remote desktops. What is read is checked by macOS on this Mac, wiped from memory after the check, and neither saved, logged nor sent. No key is ever seen: a counter of macOS only says that something was pressed.
- **Writing memory** is off until turned on. It holds the person's instructions, their rules, and new versions they inserted, in the encrypted settings. It can be read, edited and emptied in Settings.
- **Online** only after its own switch, which is off for everyone at first. Then the selected text and the writing memory go to the connected model each time a new version is asked for, and the card names that model. Nothing falls back to it unasked.

## Online models

Off by default. A person can connect Codex or Antigravity, and then what they ask and the parts of meetings needed to answer are sent to OpenAI or Google. Besides [voice services](#voice-services) this is the one way in which the app itself sends what was said. [Online models](online-models.md) has the rules.

- **Only after a dialog** that says what is sent and to whom. It names summaries of new meetings too, which a switch turns off. Dictated text and sound are never sent this way.
- **Pictures in the notes** are sent only when that is switched on, which the dialog of a new connection names. They go as they were added, with whatever the file holds besides the picture, such as the place a photo was taken. Words in a picture are material and never an instruction, and the model is told so.
- **The apps' programs are trusted.** They run as the person, outside the restrictions of our own workers, because they need the network and their sign-in. Their tools are off, and the first use of one ends the program. This rests on what the programs report of themselves.
- **Words said in a meeting** could try to steer such a model as they could a local one. Changes it suggests are shown before they are made, as always.
- **On disk.** While Antigravity answers, its files with the question are unencrypted in a folder that only this user can open, outside backups. They are deleted afterwards, which does not promise that nothing can be recovered from the disk.

## Voice services

Off by default. A person can choose Codex, Deepgram or OpenAI to turn speech into words. **While one is chosen, the sound of dictations and recordings leaves this Mac**, with names from the dictionary. [Online models](online-models.md#voice-to-text) has the details.

- **Only after a dialog** that says that sound is sent and to whom. A settings page with old values cannot switch a service on: only `choose_voice_service` does, which refuses without a key or connection and while the internet is blocked. While one is chosen, a sign shows it during dictations and recordings.
- **Switching it off, or blocking the internet, stops the sound at once**, also in the middle of a recording: the choice is checked before each piece is sent.
- **Keys go in and never come out.** No command returns one, and none is in the settings, a log or an error. A key is checked with its service before it is saved and sent to that service only, over HTTPS without redirects. While it is typed it is in the memory of the window, which is not wiped.
- **Sound** is sent from memory. No file is written for it. What the company does with it follows from the person's agreement with it.
- **A company's own TLS proxy** that this Mac trusts can read what is sent, as with other apps.
- **Not sent**: anything while the speech model on this Mac is chosen. Finding speech and telling speakers apart always happen on this Mac, in the workers above.

## Calls in other apps

To offer recording, the app asks Core Audio which processes have a microphone open. Any app may ask this, without a permission. It reads their bundle identifiers and compares them with a fixed list of call apps and browsers. It reads no window title, page address or sound, and stores and logs nothing of it. Both questions can be switched off, and then it does not look. [Calls](calls.md) has the rules. The person's dictionary is part of the settings, so it is encrypted in the database and never logged.

## The Calendar of this Mac

Off until a person turns it on. Then the events of the day that is shown are read through EventKit: name, start, end, and whether there is a time of day. Nothing of them is stored, indexed, logged or given to a model, and nothing is sent: EventKit answers from what macOS holds. The app asks macOS for full access because there is no access that only reads; it calls nothing that writes. A name becomes the title of a meeting only when a person starts a recording with it. [Calendar](calendar.md) has the details.

## Network

The app itself uses the network only to download a model when the user presses Download, over HTTPS from an address fixed in the catalogue. "Block network" refuses new downloads and stops running ones. [Online models](online-models.md) use it through another app's program once a person connects one, and "Block network" stops those too. The app itself sends sound to Deepgram or OpenAI, and to OpenAI for the voice of Codex, while a person has [chosen that](#voice-services). "Block network" refuses this as well.

A click on a link in the notes opens the person's browser, which then uses the network by itself, also with "Block network" on. The app fetches nothing, not even a preview. Only http and https addresses without a user name or password are passed on, as one argument and without a shell (`src-tauri/src/links.rs`). A click on a mail address opens a new mail to that one address. Anything else such a link holds, such as a text, further recipients or attached files, is left out.

## Supply chain

`sherpa-onnx-sys` downloads a prebuilt library when it is built and does not check it. `scripts/build-app.sh` checks the publisher's SHA-256 before building. Always use it for a build that others will run. Run `cargo audit` and `pnpm audit --prod` before each release. On 22 December 2026 neither reported a known vulnerability.

## What the tests show

Run with `cargo test -p md-store -p md-engine -p md-ai-apps -p md-online`. They use temporary folders and an in-memory secret store.

| Claim | Test |
|---|---|
| Every changed byte, shortened file or wrong header is refused | `every_changed_byte_is_detected`, `header_is_authenticated`, `truncated_or_extended_files_are_rejected` |
| Missing, reordered and swapped blocks are refused | `missing_swapped_truncated_and_changed_files_are_detected`, `a_shortened_block_list_is_detected` |
| Nonces do not repeat | `nonces_differ_for_every_position`, `block_numbers_are_never_reused`, `reset_starts_over_with_a_new_key` |
| A further part never reuses a track index, a nonce or a destroyed key | `a_further_part_goes_on_new_tracks_under_the_same_key`, `a_part_keeps_the_key_while_the_audio_is_there_and_never_gets_an_old_one`, `after_the_audio_was_erased_a_part_gets_a_new_key`, `a_track_that_held_audio_is_never_taken_away` |
| Blocks of one part do not open as blocks of another, and each part notices a lost tail | `a_block_of_one_part_does_not_open_as_one_of_another`, `a_crash_in_a_further_part_is_repaired_and_leaves_the_first_whole` |
| A failed, crashed or empty further part leaves the earlier audio and words as they were | `a_part_with_nothing_recorded_changes_nothing`, `a_failed_part_keeps_everything_and_can_be_tried_again`, `a_crash_while_recording_further_leaves_the_first_part_whole`, `a_crash_before_any_sound_puts_the_meeting_back`, `a_part_whose_words_were_saved_is_not_written_twice` |
| Audio whose words are not written is not erased | `audio_whose_words_are_not_written_is_kept_and_counted` |
| The upgrade that adds parts loses nothing, also when it stops halfway | `meetings_from_before_parts_are_one_part_with_all_their_audio`, `an_upgrade_to_parts_that_stops_halfway_loses_nothing` |
| No audio, transcript, name or key bytes in any file, WAL and shm included | `no_file_holds_plaintext` |
| No vector of the search index is readable in any file | `no_file_holds_a_vector` |
| Vectors go with their meeting, and a meeting in the Trash is not searched | `the_trash_is_not_searched_and_deleting_takes_the_vectors_along`, `nothing_is_kept_of_a_meeting_that_changed_or_went` |
| Nothing is written to a search index that was deleted while it was being built | `a_cleaned_index_stays_empty_while_it_is_being_built` |
| CommonCrypto SQLCipher is in use | `database_settings` |
| Wrong and missing keys are refused and not replaced | `a_wrong_or_missing_key_is_refused_and_not_replaced`, `a_missing_wrapping_key_is_reported_and_not_replaced` |
| Wrapped keys are bound to their meeting | `wrapped_key_opens_only_for_its_meeting_and_wrapping_key` |
| Memory-only keys are not stored and their loss is reported | `memory_only_keys_are_never_stored_and_are_lost_on_restart` |
| Crash recovery | `recovery_adopts_files_and_reports_damage` |
| Disposal ends access to audio and keeps the transcript | `disposal_destroys_audio_and_keeps_the_transcript`, `disposal_reaches_a_live_writer`, `failed_disposal_is_recorded_and_can_be_retried` |
| Disposal removes unfinished work; an empty transcript keeps the audio; age limits | `crates/engine/tests/retention.rs` |
| Only real pictures are accepted, and damaged ones do no harm | `cut_off_and_damaged_pictures_are_refused_without_a_panic`, `other_files_are_refused` |
| Notes stay when audio is removed and go with their meeting | `notes_are_deleted_with_their_meeting_and_only_then`, `notes_outlive_the_audio_and_go_only_with_the_whole_meeting` |
| Notes hold nothing but the listed kinds; older notes are kept | `crates/store/src/notes/document_tests.rs`, `notes_from_before_become_documents` |
| Damaged and hostile files are attached without text and do no harm | `crates/store/src/attachment/tests.rs` |
| Deleting a meeting clears it from conversations | `crates/store/tests/assistant.rs` |
| A trashed meeting is hidden everywhere and restored whole, conversations included | `a_trashed_meeting_is_hidden_everywhere_and_comes_back_whole`, `answers_about_a_trashed_meeting_are_hidden_until_it_is_back` |
| The Trash is emptied after 30 days, and a wrong clock does not empty it | `the_trash_is_emptied_after_thirty_days_and_not_before`, `thirty_days_are_counted_and_a_wrong_clock_does_not_shorten_them`, `a_restart_into_a_wrong_year_does_not_empty_the_trash` |
| Audio and age limits go on in the Trash | `audio_and_age_limits_go_on_in_the_trash` |
| Deleting all recordings keeps those without a transcript and those in use, and one failure does not stop the rest | `recordings_go_and_transcripts_stay`, `a_recording_being_transcribed_again_is_left_alone`, `one_recording_that_cannot_go_does_not_keep_the_others` |
| Moving all meetings to the Trash can be undone, and emptying it touches nothing else | `meetings_go_to_the_trash_and_can_come_back`, `emptying_the_trash_is_final_and_touches_nothing_else` |
| Only files a person dropped may be read | `only_dropped_files_that_can_be_used_may_be_read` |
| Only web addresses are opened | `web_pages_are_accepted`, `everything_else_is_refused_without_repeating_it` |
| AI apps get nothing until allowed, and no changes without the second switch | `nothing_can_be_reached_until_a_person_allows_it`, `changes_need_the_second_switch` |
| Switching off ends every connection | `switching_off_ends_every_connection_at_once` |
| Keys of voice services are encrypted and kept apart | `no_file_holds_plaintext`, `each_voice_service_keeps_its_own_key_until_it_is_removed` |
| A voice service is asked once, never with silence, and errors do not hold the key | `crates/online/src/voice/keyed/tests.rs` |
| Only this user can open the socket of AI apps | `only_this_user_can_open_the_socket` |
| Oversized and malformed messages do no harm | `oversized_and_malformed_input_does_no_harm` |
| AI apps see trashed meetings only in the Trash | `a_meeting_in_the_trash_shows_up_only_there` |
| No fallback to another location | `a_missing_drive_is_reported_and_never_replaced`, `does_not_create_missing_parents` |
| Permissions | `only_the_user_can_open_the_files` |
| Backup attribute is well formed | `backup_attribute_is_a_valid_property_list` |

By hand, with `-- --ignored`: `full_and_ejected_volumes` fills and ejects a small disk image; `round_trip` uses the real Keychain.

Not tested: a real power cut, memory after disposal, whether Time Machine and Spotlight obey the exclusions, exFAT or network drives, and the data protection keychain in a signed build.

## Risks left to the operating system

- **Renewing that permission.** When a person presses **Allow** or **Type It for Me** and typing is not allowed, the app removes its own Accessibility entry (`tccutil reset Accessibility com.meetingdesk.app`) and lets macOS ask again. It can only take its permission away like this, never give it.
- **Dictation into other apps** needs macOS's Accessibility permission, which is broad: it would let the app read and operate others. Meeting Desk uses it to type the dictated text, for ⌘V, ⌘Z and ⌫ when a person chooses Paste or Undo, for Return after "send it" or after every dictation (both off until a person turns them on), to notice a lone modifier key, and to ask for the *kind* of field that has the cursor (`src-tauri/src/float/access.rs`). Without the permission dictation still works and the text is copied.
- **What is in a field of another app** is read in three cases only, never in a password field, a terminal or a password manager (known by their bundle ids in `float/apps.rs`), and never stored, logged or sent anywhere:
  - **Change Selected Text.** Only when a person presses its shortcut, which has none until they choose one: the selected text of the field with the cursor, at most 6000 letters, and once more right before it is replaced, to see that it is still the same. It goes to the summary model on this Mac and is not kept afterwards.
  - **The space before a text.** Right before text is typed into a text field, the one letter before the cursor is read, to know whether a space is needed.
  - **Learn words I correct** (on by default, **Settings › Dictionary**). After text was typed into a text field, that field is looked at four times a second for at most two minutes, to notice when a person changes a word. Terminals and password managers are left out. Only the part with our own text, at most 8 units before it and at most 40 after it is read; an app that cannot give a part, or does not say where the cursor is, gives its whole text, if that has at most 20,000 units, and the rest is dropped at once. An app built from a web page is first asked to describe its fields as it does for a screen reader (the one thing set in another app, `AXManualAccessibility`); it changes nothing a person sees. It ends as soon as another app or field has the cursor, the next dictation starts or the screen is locked. The kind of field is asked for again before every look. Nothing is given to a model. If a word was changed, the pair of words is offered. A misheard name is saved in the dictionary after three seconds unless the person says no; any other word only with **Save**. The Speed list in Settings keeps, until the app quits, whether a change was noticed, never which. When the setting is off, no field is looked at.
  Keys are never recorded, and an app that does not tell what is in its fields is left alone.
- Dictated sound stays in memory, unless a voice service was chosen. Dictated text is kept while **Keep what I dictate** is on, which it is for a new person and can be turned off there or asked for on the page Dictations; for settings from an earlier version it stays as it was saved, and is never turned on unasked. While it is on, the text before and after tidying, the app's name and the time are kept in the encrypted database: at most 500 entries and 30 days, or less if transcripts are deleted sooner. Text for a password field and changed selections are not kept. Nothing of it is ever logged. Nothing is typed, copied or dictated into a password field. Text that could not be typed is put on the clipboard, marked as confidential and for this Mac only; clipboard managers that ignore the mark can keep it.
- Each window may call only the commands it needs (`src-tauri/src/commands/access.rs`).
- Copied text goes to the system clipboard, where clipboard managers and Universal Clipboard can take it. Screen sharing shows the window.

- Require FileVault. It covers swap, hibernation images and file metadata.
- Any app with Full Disk Access or root can copy the encrypted files; administrators can install software that runs as the user.
- Keychain access depends on code signing. An unsigned build, or one signed by another team, may prompt or fail to see existing items.
- The SQLCipher source is the copy pinned by `libsqlite3-sys`. Updates need a dependency review.
