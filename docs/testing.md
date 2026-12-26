# Testing

Most tests need no models, microphone or network. The ones that do are marked `ignored` or are separate programs, and must be run by hand. Report a test that was not run as not run.

All speech used in the tests is made by computer voices or is a plain tone. See [what the tests cannot cover](#what-automated-tests-cannot-cover).

## Everyday checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm check          # types, lint, interface tests, production build and bundle check
```

## Rust tests

Run one crate with `cargo test -p <crate>`. Run one file with `cargo test -p <crate> --test <file>`.

| Layer | What it covers | Real or fake |
|---|---|---|
| `md-types` | Exports the TypeScript types. No behaviour of its own | |
| `md-store`, in `src` | Block format, nonces, tampering, key handling, schema, search folding, system errors | Real encryption |
| `crates/store/tests` | `audio.rs`: recovery, damage, missing drive, key loss, disposal. `database.rs`: no plaintext in files, wrong key, job claims, checkpoints, search. `transcript.rs`: edits, undo, speakers | Real store in a temporary folder, keys in memory |
| `md-audio`, in `src` | Levels, resampling, clock drift, dropouts, pauses, lost and returning devices, slow or stuck storage | Fake microphones. One test uses the real recorder library with a fake device |
| `crates/audio/tests/decode.rs` | WAV, MP3, AAC, HE-AAC, ALAC, FLAC and AIFF files, MOV and M4V videos, damaged and cut files, cancelling | Real decoder, generated files |
| `md-worker-llama` | Summary model runner: prompts, grammars, cancelling, damaged files | A tiny generated model |
| `md-worker-core`, `md-worker-gguf` | Message protocol, audio preparation, language choice, word joining | No model |
| `md-inference`, in `src` | Catalogue, downloads and resume, import, memory, a worker that crashes or hangs | Local test server, fake worker |
| `crates/inference/tests/worker.rs` | A real worker process: sandbox, crash, cancel, closed input | Real process with the bundled speech detector |
| `crates/inference/tests/real_models.rs` | Speech, languages, speakers and their settings | Real models, computer voices. By hand |
| `md-engine`, in `src` | Windows, languages, alignment, speaker joining, voice check, duplicates, microphone mixing, choice of the live model, sides of a call and voices while recording | No model |
| `crates/engine/tests/workflow.rs` | Import to reviewed transcript, restart, retry, cancel, languages, speakers, audio removal | Real store and queue, fake models |
| `crates/engine/tests/failures.rs` | Missing models, damaged audio, unplugged drive, destroyed key, cancel and quit in every stage | Real store and queue, fake models |
| `crates/engine/tests/retention.rs` | When audio, unfinished work and old meetings are removed, and when they must not be | Real store and queue, fake models |
| `crates/engine/tests/live.rs` | Live preview: lines settle, long speech, a failing model, stopping, sides and voices, a video or music under the person at the Mac | Fake models |
| `crates/engine/tests/long.rs` | Meetings of 1 to 8 hours: nothing lost, bounded memory | Generated tones, fake models, faster than real time |

A fake model recognises a tone as speech. Passing tests with fake models say nothing about accuracy.

### Tests run by hand

| Test | Command | Needs |
|---|---|---|
| Real models | `cargo test -p md-inference --test real_models -- --ignored --nocapture --test-threads=1` | Models in `MD_TEST_MODELS` or `../dev-models`, Swift, and the macOS voices named in `crates/inference/tests/fixtures/speech.json` |
| Real microphone | `cargo test -p md-audio real_microphone_levels -- --ignored --nocapture` | A microphone. macOS may ask for permission |
| Playback | `cargo test -p md-audio plays_to_the_end_and_stops -- --ignored` | Speakers. Plays a short tone |
| Keychain | `cargo test -p md-store round_trip -- --ignored` | Writes to your real Keychain |
| Full and ejected disk | `cargo test -p md-store --test audio full_and_ejected_volumes -- --ignored` | Mounts a small disk image |
| 2, 4 and 8 hour meetings | `cargo test -p md-engine --test long -- --ignored --nocapture two_hours`, then `four_hours` and `eight_hours` | Time. Run each on its own, so its memory figure is its own |

## Interface tests

`pnpm test` runs `tests/ui` with vitest. The real screens run in jsdom against a sample backend in `tests/ui/mock`, which replaces the Tauri calls. The files follow the screens: `app`, `call-sound`, `format`, `live`, `meetings`, `model-facts`, `models`, `navigation`, `processing`, `recording`, `settings`, `stores`, `transcript`. `styles` fails when a screen sets its own colour, size or radius instead of using a shared one. Accessibility rules are checked with axe. jsdom has no layout, so these tests cannot see visual faults.

`tests/ui/check-bundle.mjs` runs at the end of `pnpm build`. It fails if sample data, a remote address or an inline script reaches the production files.

**Screenshots** show the screens and states listed in `shots.mjs`, in five window sizes, light and dark. The script reports page errors and steps that failed. It fails if the window, the page or the Assistant can be scrolled by code or holds more than fits. A person has to look at the pictures.

```sh
pnpm dev --mode mock
PLAYWRIGHT_CORE=<path to playwright-core> CHROMIUM=<browser executable> \
  node tests/ui/screenshots.mjs http://localhost:<port> <output folder> [name filter]
```

`ONLY=1280x800-dark` limits the run to one size and theme.

## End-to-end tests

`tests/e2e/desk.py` starts a `dev-harness` build and operates its real window. It can click, type, call commands, take pictures, and end the app abruptly. `tests/e2e/run.py` uses it for one workflow with real models: live words, import, transcription, recording, pause, speakers, editing, search, quitting and a crash while recording, audio removal and a restart. `tests/e2e/first_day.py` does the same for a new user with one small speech model and no speaker model. `tests/e2e/while_recording.py` starts a recording, uses the rest of the app meanwhile and comes back. `tests/e2e/local_models.py` uses every model other apps downloaded, or those of one app. `tests/e2e/mixed_languages.py` transcribes a meeting that mixes languages, with the languages chosen and not; `MD_MODELS=<folder>` picks another speech model. `tests/e2e/two_models.py` checks that a quick model writes the live words while a large one writes the final transcript. `tests/e2e/version_history.py` transcribes a meeting with two models, checks what the history keeps and says, and starts the app without its keys. `tests/e2e/summaries.py` drops a folder of audio, then checks the summaries, titles, notes and a restart with a real summary model. `tests/e2e/assistant.py` asks the Assistant, applies and undoes changes, and drops pictures, files and links on the notes. `tests/e2e/thoughts.py` writes during a recording, stops and restarts; like `while_recording.py` it needs no models. `tests/e2e/storage.py` makes a two-second recording, then cleans meetings and the Trash in Settings, Storage; it needs no models either. `tests/e2e/typing_check.py` turns on the check of typing, marks two mistakes in a window of its own, opens the menu of one and takes its suggestion; the pointer is moved for it. Neither do `tests/e2e/floating.py`, `small_windows.py` and `notetaker.py`, which operate the floating button, Quick Notes and the Notetaker. Their windows come to the front, so do not type meanwhile. `crates/inference/tests/fluidvoice.rs` times each of FluidVoice's models through the confined worker. `tests/e2e/screens.py` takes pictures of every screen in four sizes, light and dark, and reports content that is cut off or a page that ignores the theme. A person still has to look at the pictures. During the run it also looks for network connections, readable text on disk and transcript text in the log.

```sh
python3 tests/fixtures/make.py <fixtures>      # board.wav, board.ref and others
pnpm build:test-app
python3 tests/e2e/run.py <installed models> <meeting.wav> <script.ref> [screenshot folder]
python3 tests/e2e/first_day.py <one speech model and silero-vad> <meeting.wav>
python3 tests/e2e/while_recording.py
python3 tests/e2e/thoughts.py [pictures]
python3 tests/e2e/floating.py [pictures]
python3 tests/e2e/dictation_words.py [pictures]
python3 tests/e2e/typing.py
python3 tests/e2e/storage.py [pictures]
python3 tests/e2e/assistant.py <installed models> <summary model file> <its id> <folder of audio> [pictures]
python3 tests/e2e/local_models.py <meeting.wav with its .ref> [pictures] [Handy or FluidVoice]
python3 tests/e2e/mixed_languages.py <meeting.wav> <language>...
python3 tests/e2e/two_models.py <Whisper Large v3, SraVaani 1.5 and silero-vad> <meeting.wav>
python3 tests/e2e/version_history.py <meeting.wav> [pictures]
python3 tests/e2e/call_sound.py <SraVaani 1.5, Speaker separation and silero-vad> [pictures]
python3 tests/e2e/screens.py <installed models> <meeting.wav> <pictures> [light or dark]
```

- `<installed models>` is a `models` folder from an installed app. It is copied. `run.py` also accepts `local`, for the models of Handy and FluidVoice on this Mac.
- `<script.ref>` has one line per sentence: start, end, speaker and text, separated by tabs.
- It needs a microphone and permission to use it. It records less than a minute, then a second short recording that is cut off on purpose.
- `call_sound.py` plays two short sentences. macOS must allow the terminal to record the sound of this Mac.
- `typing.py` puts a small window of its own in front for some seconds and types only there. macOS must allow the terminal under Accessibility.
- Data and keys are kept in a temporary folder, not in your library or Keychain.

## Measuring programs

All use real models and temporary data. They need a worker: `cargo build --release -p md-inference` makes `target/release/md-worker`.

```sh
# The whole pipeline on audio files: time, memory and, with --text, the transcript
cargo run --release -p md-engine --example bench -- <models> <worker> <speech model id> <language|auto> <audio>... [--text] [--import=<model file>]

# The live preview at real speed: how long after each sentence its words appear. With NAME.ref and
# NAME.computer.wav from tests/fixtures/make.py also who was shown as the speaker. `plain` leaves speakers out
cargo run --release -p md-engine --example live -- <models> <worker> <speech model id> <language|auto> <wav> [plain]

# Summaries and titles with the application's own prompts
cargo run --release -p md-engine --example summaries -- <worker> <summary model.gguf> <talk.txt>...

# Real requests to the Assistant, about invented meetings: prints each request and what came of it
MD_MODELS=<models> MD_WORKER=<worker> cargo test -p md-engine --test assistant_real -- --ignored --nocapture

# Questions while live words are shown at real speed: how long an answer takes, and how late the words are
MD_MODELS=<models> MD_WORKER=<worker> MD_SPEECH=<two minutes.wav> cargo test -p md-engine --lib live_test -- --ignored --nocapture
```

To compare a transcript with its script, add `--text` and pipe the output into `python3 tests/fixtures/score.py <name.ref>`.

The `live` example needs a 16 kHz, mono, 16-bit WAV file. Results belong in [benchmark results](benchmark-results.md).

## Requirements and their tests

| Area | Automatic | By hand or with models |
|---|---|---|
| Capture | `md-audio` in `src` (`capture/tests`), `decode.rs` | `real_microphone_levels`, `run.py`, `call_sound.py` |
| Encryption | `md-store` in `src`, `store/tests/audio.rs`, `store/tests/database.rs` | Keychain test, `run.py` (no readable text on disk) |
| Queue | `store/tests/database.rs`, `workflow.rs`, `failures.rs`, `processing.test.tsx` | `run.py` (recording while a job runs) |
| Recovery | `store/tests/audio.rs`, `store/tests/database.rs`, `workflow.rs`, `failures.rs` | `run.py` (crash while recording, restart) |
| Speakers | `md-engine` in `src` (`speakers`, `voices`, `align`, `duplicates`), `workflow.rs`, `failures.rs`, `transcript.test.tsx` | `real_models.rs`, `run.py`, `bench` |
| Languages | `md-engine` in `src` (`languages`), `md-worker-gguf`, `workflow.rs`, `models.test.tsx` | `real_models.rs`, `run.py`, `bench` |
| Live preview | `engine/tests/live.rs`, `live.test.tsx` | `live` example, `run.py` |
| Failures | `failures.rs`, `worker.rs`, `md-inference` in `src`, `capture/tests`, `decode.rs` | Full and ejected disk |
| Security | `worker.rs` (sandbox), `store/tests`, `retention.rs`, `check-bundle.mjs` | `run.py` (connections, log, readable text) |
| Long duration | `capture/tests/timing.rs`, `long.rs` (1 hour), `workflow.rs` (returning speaker) | `long.rs` (2, 4 and 8 hours) |
| Interface | `tests/ui/*.test.ts*` | Screenshots, `run.py` |

### Gaps

No automatic test covers these:

- A job giving way to the live preview. Only `run.py` checks it.
- `transcribe.cpp` with a real model. Only `real_models.rs` and `bench` check it.

## What automated tests cannot cover

These need a person and real equipment:

- A real microphone being unplugged and plugged in again, including Bluetooth.
- Several real microphones recording at once.
- A real call with Discord, Google Meet or another app, and connecting or removing headphones during it. `call_sound.py` plays the other person with a small program instead.
- Noticing real calls (docs/calls.md): the rules are tested with invented apps and times. Which name each call app and browser gives its microphone process, and the card on the floating control, need real calls.
- Whether dictionary hints help the speech models, and that they do no harm.
- An external SSD being removed during a recording or a job. The disk image test covers only a forced unmount.
- Real people speaking. All speech fixtures are synthetic voices. Accents, noise, laughter and people talking over each other in a real room are untested.
- A recording of several hours in real time. The long tests run faster than real time.
- Keychain prompts, including the ones macOS shows after an update or a rebuild.
- Notarised builds on another Mac: first opening, microphone permission and an update over an older version.

## Results

23 December 2026, Mac mini M6, 24 GB, macOS 27.2. The long meetings, disk tests, audits and the quality table are from the day before.

Version 0.12.0 places the start of the top bar, adds Mute to a recording and reads the Calendar of the Mac. No AI model was run and the real app was not started. The Rust and interface tests passed; on the busy Mac one interface test ran out of time in some runs and passed when run again. The places of the buttons of the window were measured on macOS 27.2 with a small AppKit program that moves them as the window library does (centres 25, 48 and 71 px from the left, 22 px from the top), and the pictures of `screenshots.mjs` were looked at for the row beside them, in a small window, in both themes, with the sidebar as icons and as a window that fills the screen. Still to be seen in the real app: the buttons of the window beside that row, also after leaving the full screen; on macOS 14 and 15 these buttons have another size, so they may stand a few pixels off the line. `a_muted_microphone_records_silence_in_time_and_the_call_goes_on` checks every sample of a muted recording with pretended microphones; a real voice and a real call were not recorded, and `language_and_microphones_change_while_recording`, which also mutes, needs a microphone and stays ignored. The messages to EventKit are checked against what it declares (`eventkit_is_asked_as_it_declares`); the question of macOS and real events need the built app and a person.

Version 0.4.5 closes the floating buttons even if macOS never says that the pointer left. `tests/e2e/floating.py` covers it with a pretended pointer in the real app.

Version 0.4.4 no longer destroys a closed small window. `tests/e2e/closed_windows.py` closes Quick Notes twice in the real app and passes; with the old code the same test app ended, as it did for a person after five minutes. No real model was run.

Version 0.4.3 changes how the Assistant reads the answers of a model. The new cases are tested with written answers such as "null" (`crates/engine/src/assistant/tests/careless.rs`). No real model was run, so how good its names and folders are was not measured.

Version 0.4.2 renews the Accessibility permission after an update and silences other sounds during dictation. The interface and Rust tests passed again, and `cargo test -p md-audio --lib hush -- --ignored` silenced this Mac's real output and set it back. That macOS then asks and typing works needs a person at System Settings and is not covered by a test.

Version 0.10.2, 25 December 2026, the same Mac. No AI model of this Mac was run:

- Before the last change, all Rust tests: 1,109 passed, 29 ignored. That change concerns a service switched off during a recording. After it: the engine's own tests and its live, voice, failure and recording tests, all passed. 689 interface tests passed.
- One invented English recording through the real Codex, see [Online models](online-models.md#voice-to-text).
- Version 0.10.7 (25 December 2026): 1,138 Rust tests and 693 interface tests passed, 29 Rust tests that need real models or services were not run; clippy, formatting and lint clean. That the last words are waited for was tested with a stand-in, not with a voice and the real Codex. Three silent calls to it connected in 1.3 to 1.6 s with a program that waits; the answer to the offer took 0.7 to 1.1 s of that. Noticing a changed word was tested with stand-in fields and on our own pages, not by hand in other apps.
- Version 0.10.6 (25 December 2026): all Rust tests passed (1,124, 29 ignored) and all 692 interface tests; one of those ran out of time while the compiler ran beside it, and passed when all were run again. A person timed four dictations in 0.10.4. Within 30 seconds of another one it was ready after 0.1 s and the last words came 1.2 s and 1.3 s after stopping; otherwise after 1.7 s and 2.0 s, and 1.7 s and 2.8 s. That the call stays open for 5 minutes was tested with stand-ins, not with the real service.
- Version 0.10.5 (25 December 2026): all Rust tests passed (1,122, 29 ignored) and all 692 interface tests. One dictation with the real Codex in 0.10.4 was timed by a person: ready 2.0 s, last words 2.8 s after stopping, tidying 1.8 s. What 0.10.5 does about it was tested with stand-ins and has not been timed with the real service.
- Version 0.10.4 (25 December 2026): all Rust tests passed (1,119, 29 ignored) and all 692 interface tests. Three silent connections to the real Codex were timed: 2.5 s when it had to be started, 1.3 s and 1.4 s when it was waiting. Noticing a corrected word in our own texts was tested on the pages, not by hand in the installed app. What the check on tidied words lets through was tested with written examples, not with a real model.
- Version 0.10.3 (25 December 2026): all Rust tests passed (1,112, 29 ignored) and all 689 interface tests. The faster start, words and paste with Codex were tested with a stand-in, not with the real service.
- One real recording that mixes Tamil and English was transcribed again in the installed app. One late word stood on the wrong line, which 0.10.3 corrects.
- Not tried: a live recording that becomes the transcript in the installed app, several people, and a long meeting.

Version 0.10.0, 25 December 2026, the same Mac. No AI model of this Mac was run:

| Check | Result |
|---|---|
| Interface tests | 689 passed. Types and lint clean |
| Rust workspace | 1,097 passed, 29 ignored; most of those need real models. Formatting and Clippy clean |
| Voice to text with the real Codex, through `md-online` | Three invented recordings in computer voices, 6 to 11 seconds, English and Tamil: no word wrong or missing |
| The same in the app: a real microphone, several people, a long meeting | **Not tested** |
| Deepgram and OpenAI with a real key | **Not tested**, only against a server on this Mac |
| How well Codex reads a picture in the notes | **Not tested** |

Version 0.8.0, 25 December 2026, the same Mac. No AI model was run:

| Check | Result |
|---|---|
| Interface tests | 661 passed. Types and lint clean |
| Rust workspace | 1,033 passed, 29 ignored; most of those need real models. Formatting and Clippy clean |
| `tests/e2e/storage.py`, measuring and cleaning in Settings, Storage, in the real app, also after opening it again | 7 of 7 passed |
| `tests/e2e/library.py` in the real app | 16 of 16 passed |
| The new screens in pictures | A selection looked at, in light and dark |
| General chat: which questions a real model takes for general ones, and how good its answers are | **Not tested** |
| Searching by meaning with the real EmbeddingGemma: quality, speed, memory, battery | **Not tested** |
| TitaNet Large on any audio, and the words the converted Parakeet v3 writes | **Not tested** |

Version 0.7.4, 25 December 2026, the same Mac. No AI model was run: 945 Rust tests passed, 26 ignored. Of 637 interface tests two ran out of time on the busy Mac and passed when run again. The real app was not run, and nothing was tried with a real voice.

Version 0.7.2, 24 December 2026, the same Mac. No AI model was run:

| Check | Result |
|---|---|
| Interface tests | 634 passed. Types and lint clean |
| Rust workspace | 936 passed, 26 ignored; most of those need real models. Formatting and Clippy clean |
| `tests/e2e/typing.py`, really typing into a window of the test's own: the space, a corrected name, Return | 7 of 7 passed |
| `tests/e2e/floating.py` and `tests/e2e/dictation_words.py` in the real app | 15 of 15 and 8 of 8 passed |
| The same with a real voice, in Claude, WhatsApp and other apps | **Not tested** |

Version 0.7.1, 24 December 2026, the same Mac. No AI model was run:

| Check | Result |
|---|---|
| Interface tests | 634 passed. Types and lint clean |
| Rust workspace | 936 passed, 26 ignored; most of those need real models. Formatting and Clippy clean |
| `tests/e2e/floating.py` and `tests/e2e/dictation_words.py` in the real app | 15 of 15 and 8 of 8 passed |
| Which questions the text field of a real app answers, by lengths only | Claude answers all that learning needs; WhatsApp answers none |
| Noticing a correction, Return and the space before a text, in real apps with a real voice | **Not tested** |

Version 0.7.0, 24 December 2026, the same Mac. No AI model was run:

| Check | Result |
|---|---|
| Interface tests | 634 passed. Types and lint clean |
| Rust workspace | 931 passed, 26 ignored; most of those need real models. Formatting and Clippy clean |
| `tests/e2e/floating.py`, the floating control in the real app | 15 of 15 passed |
| `tests/e2e/dictation_words.py`, voice shortcuts, corrected words and the history in the real app, also after opening it again | 8 of 8 passed |
| The circle, the offer to learn a word and the label for changing selected text, in pictures | Looked at in light and dark, in all three places where they can be |
| Reading a corrected word from fields of real apps such as Chrome, Slack, Mail and Word; pressing Return in them | **Not tested** |
| Changing selected text with a real model, any of it with a real voice, how long the circle shows | **Not tested** |

Version 0.6.0, 24 December 2026, the same Mac. No AI model was run:

| Check | Result |
|---|---|
| Interface tests | 602 passed. Types and lint clean |
| Rust workspace | 869 passed, 26 ignored; most of those need real models |
| The call offer in pictures, with the icon of an installed app | Looked at in all three places |
| The call offer on a real call, lists written by a real model, corrections with a real voice | **Not tested** |

Version 0.5.0, 24 December 2026, the same Mac. No AI model was run:

| Check | Result |
|---|---|
| Interface tests | 600 passed. Types, lint, production build and bundle check clean |
| Rust workspace | 864 passed, 26 ignored; most of those need real models |
| `tests/e2e/library.py`, folders, the Trash, the dictionary and an MCP connection through the bundled helper, in the real app | 16 of 16 passed |
| Call reminders with a real call, lists and the dictionary with a real voice, a real AI app | **Not tested** |

Version 0.4.1, 24 December 2026, the same Mac. No AI model was run:

| Check | Result |
|---|---|
| Interface tests | 571 passed. Types and lint clean |
| Rust workspace | 731 passed, 25 ignored; most of those need real models |
| `tests/e2e/shortcuts.py`, real key events in the real app | 6 of 6 passed |
| `tests/e2e/floating.py`, the real app | 13 of 13 passed |

Not tried: Undo, typing and mouse buttons in other apps, and the sounds. Test builds leave the clipboard, the mouse and other apps alone.

Version 0.4.0, 24 December 2026, the same Mac. No AI model was run, because it slows this Mac down for its user:

| Check | Result |
|---|---|
| Interface tests | 564 passed. Types and lint clean |
| Rust workspace | 729 passed, 25 ignored; most of those need real models |
| `tests/e2e/floating.py`, the real app | 13 of 13 passed, twice. The words came from the test, not from a microphone |
| `tests/e2e/small_windows.py`, Quick Notes in the real app | 9 of 9 passed, twice |
| `tests/e2e/notetaker.py`, the real app | 6 of 6 passed |
| `tests/e2e/while_recording.py` and `thoughts.py` | 7 of 7 and 7 of 7 passed |
| Typing into other apps, ⌥ alone, Undo and Paste, dragging the button by hand | **Not tested.** They need the Accessibility permission of the person at the Mac |
| Dictation with a real voice, and the Assistant's answers after its changes | **Not tested.** They need a real model |

Version 0.3.0, 24 December 2026, the same Mac. Tests with real models were stopped early, because this Mac was needed for other work:

| Check | Result |
|---|---|
| Rust workspace | 621 passed, 25 ignored; most of those need real models |
| `tests/e2e/while_recording.py` and `thoughts.py`, the real app without models | 7 of 7 and 7 of 7 passed |
| `tests/e2e/assistant.py` with SraVaani 1.5 and Qwen 3.5 2B, on an earlier build | **Not completed.** Questions, sources, translation, Apply and Undo, notes, dropped files and links passed. Folders for all meetings failed; that is fixed, with an interface test. A question during a recording, stopping, a restart and deleting were not reached |
| Questions to Qwen 3.5 2B and Gemma 4 12B | See [Benchmarks](benchmark-results.md) and [Assistant](assistant.md) |
| `run.py`, `summaries.py`, `older_meetings.py`, `first_day.py`, `version_history.py`, `call_sound.py`, `two_models.py`, `screens.py` | **Not run** for this version |
| Live speakers in the real app, or with real people | **Not tested** |

Version 0.2.1, 24 December 2026, the same Mac:

| Check | Result |
|---|---|
| `tests/e2e/older_meetings.py`, the real app with SraVaani 1.5 and Qwen 3.5 2B | 10 of 10 passed: three older meetings summarised with one button, after a recording, Stop and a restart |
| `tests/e2e/summaries.py` with the same models | 21 of 21 passed |

Version 0.2.0, 24 December 2026, the same Mac:

| Check | Result |
|---|---|
| `tests/e2e/summaries.py`, the real app with SraVaani 1.5 and Gemma 4 12B | 21 of 21 passed. Three files dropped together were transcribed, summarised and titled in 48 s |
| `tests/e2e/run.py` with Whisper Large v3 and SraVaani 1.5 | 35 of 35 passed |
| `tests/e2e/first_day.py`, `while_recording.py`, `version_history.py`, `call_sound.py` | 5 of 5, 7 of 7, 7 of 7 and 9 of 9 passed |

Not tested: dragging from Finder by hand, pasting a real screenshot into the notes, and VoiceOver by ear.

Earlier versions:

| Check | Result |
|---|---|
| `cargo fmt`, `cargo clippy -D warnings` | Clean |
| `cargo test --workspace` | 280 passed, 0 failed, 19 marked `ignored` |
| `pnpm check` | 173 passed. Types, lint, production build and bundle check clean |
| `tests/e2e/run.py`, the real app with Whisper Large v3 and Parakeet v3 | 35 of 35 passed |
| `tests/e2e/first_day.py`, the real app with only Whisper Large v3 Turbo (compact) | 4 of 4 passed. Live words were ready about a second after the click |
| `tests/e2e/screens.py`, the real app | 256 pictures in four window sizes, light and dark, 0 problems. The display allowed 1728 x 1050, not 1728 x 1117 |
| Meetings of 2, 4 and 8 hours (generated audio, fake models, faster than real time) | Passed. Memory grew by 75, 80 and 81 MB |
| Full and ejected disk | Passed |
| Real speech models, languages, speakers | Passed, with computer voices. Every model in the catalogue ran on this Mac |
| Release app | Signature valid, no test code inside, starts, and reads its key back from the Keychain at the second start |
| `cargo audit`, `pnpm audit --prod` | No known vulnerability |

One audio test failed once in about ten runs. It assumed that the writer was already stuck when audio arrived. The test now waits for that; the application was right.

**Quality with computer voices**, whole pipeline, Whisper Large v3, automatic language:

| Meeting (`tests/fixtures/make.py`) | English words wrong | Lines in their own language | Lines with the right speaker |
|---|---|---|---|
| Four people, one Hindi sentence | 0 of 129 | 12 of 12 | 12 of 12 |
| The same with background noise | 0 of 129 | 12 of 12 | 12 of 12 |
| One person | 0 of 18 | 2 of 2 | 2 of 2 |
| 45 s silence, a returning speaker, quiet speech, two people at once | 0 of 71 | 6 of 6 | 6 of 6 |
| Indian English, Hindi, Tamil and mixed sentences | 0 of 27 | 8 of 8 | 4 of 8 |

- In the last meeting the Hindi and the Tamil voice were taken for one person, so two speakers were found instead of three.
- English words inside Hindi or Tamil sentences are written in Hindi or Tamil letters.

**Live words**, Whisper Large v3 Turbo (compact), computer voices with Indian accents, short phrases with pauses: the first word appeared after 1.5 to 2.6 s, before the change after 6.9 s. The speech detector had been compiling graphics code for 5 s at every start. Later words follow about one second behind. Finished lines were right for an Indian English and a Tamil voice, apart from one word; a Hindi voice's last two English words were written in Hindi letters.

**Live words while following speech**, Nemotron 3.5, the same voices: words appeared 0.3 to 0.9 s after they were spoken, in steps of about 0.3 s, using 4 % of the time of the sound. Before, each step read the whole sentence again.

**Not run**

- Everything in [What automated tests cannot cover](#what-automated-tests-cannot-cover).
- `real_microphone_levels`, `plays_to_the_end_and_stops`, and `round_trip` for the Keychain. The end-to-end test records from a real microphone, and the release app used the real Keychain.
- Any Mac other than this one.
