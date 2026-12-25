# Models

How Meeting Desk finds, installs, isolates and measures its AI models. The code is in `crates/inference` (application side, Whisper, speaker separation), `crates/worker-gguf` (second speech runtime), `crates/worker-llama` (summaries and search) and `crates/worker-core` (what the workers share).

## Catalogue

`crates/inference/catalogue.json` is the list of models the application trusts. It is compiled into the application and checked as a whole: one bad entry rejects the list.

| Field | Meaning |
|---|---|
| `id` | Permanent name, also the folder name on disk |
| `name`, `maker`, `summary` | Shown to the user in plain words |
| `purpose`, `runtime` | Select the adapter: `whisper.cpp`, `transcribe.cpp`, `sherpa-onnx` or `llama.cpp` |
| `languages` | Codes of the languages it is offered for (see Accuracy) |
| `memoryBytes` | Peak use measured on the test Mac plus about 15 %. For most summary models it is still an estimate, see below. Checked before every load against free memory plus an eighth of all memory, which macOS gains by compressing idle apps |
| `speed`, `live`, `accuracy` | See below |
| `wordTimestamps` | False when the model gives no time per word |
| `phraseByPhrase` | True when the model leaves things out if it hears several sentences at once. SraVaani 1.5 wrote nothing of a quieter second person in 28 s windows, and all of it phrase by phrase |
| `files` | Name, https address with a pinned revision, SHA-256 and size of each file |
| `options` | Settings for the adapter, which rejects anything it does not know |

**Speed** is `44 x log10(times real time)`, rounded and at most 100. "Times real time" is measured on 30 s windows on the test Mac: 6x gives 34, 15x gives 52, 180x gives 99. It compares models with each other only.

**Live** is true when a 3 s phrase returned in 0.5 s or less.

**Accuracy** is 100 minus the published FLEURS word error rate, rounded. The figures come from Handy's model catalogue (MIT, (c) 2025 CJ Pais), measured with 8-bit versions; compact and full versions share the figure of the base model. A language with more than 40 % published error is not listed for that model. That is why Whisper Small does not offer Hindi. We did not repeat these tests. It is empty for a model without published figures, such as SraVaani 1.5; the application then says "Not tested".

## Adding a model

1. Find the file at a fixed revision (never `main`), its size and its SHA-256. Read the licence at the source and make sure it allows commercial use.
2. Add an entry to `catalogue.json`. A model of a known runtime needs no code.
3. Put the file in `dev-models` beside the repository and run the measurement at the end of this page. Copy memory, speed and live from it.

Adding a runtime: implement `md_worker_core::Engine`, then add a row to `RUNTIMES` in `crates/inference/src/worker/mod.rs`. If its native libraries clash with those already linked, give it its own executable, as `md-worker-gguf` has, and use `Place::Beside`.

## Worker executables

whisper.cpp, transcribe.cpp and llama.cpp each contain a different version of ggml with the same symbol names, so one program cannot hold two of them. The application starts itself again with `--inference-worker` for `whisper.cpp` and `sherpa-onnx`, and starts `md-worker-gguf` for `transcribe.cpp` and `md-worker-llama` for `llama.cpp`. These files must be in the same folder as the application's executable (`Contents/MacOS`) and signed with it. Without one its models report that a part of Meeting Desk is missing; everything else works.

Building them needs CMake and a C++ compiler: `cargo build --release -p md-worker-gguf -p md-worker-llama`.

## Summary models

`md-worker-llama` runs language models in GGUF format with llama.cpp (crate `llama-cpp-2`, without its web client). It answers two requests: write a text, and count tokens.

- **Format.** The chat template in the model's file is used, rendered by `minijinja`. Only marks for the two texts go through it; the texts are put in afterwards. Instructions go to the system role, or in front of the material if the model has none. A template that has no place for both is refused.
- **Material is only material.** Words such as `<|im_end|>` in a transcript are read letter by letter and never become control tokens, so nobody can end their turn by saying one. Ordinary sentences may still influence what a model writes.
- **Thinking is off**, through the switch of the template. If a template has none, the passage is closed before the model starts, and thoughts at the beginning of an answer are removed.
- **Answers repeat.** Temperature 0.2 and a fixed seed. With a grammar (GBNF) every token must fit it.
- **Nothing is cut off silently.** A prompt that does not fit together with the longest allowed answer is an error, and so is a plain answer that has not ended by then. An answer with a grammar is returned as far as it got, because its form shows that the end is missing.
- **Context.** At most 32,768 tokens. The worker measures what a token costs, then takes what fits in an eighth of the memory while a third of it stays free for the rest of the Mac, but at least 4,096 tokens.
- **Memory of a request** in the model is overwritten after each answer.

Gemma 4 12B, Gemma 4 E4B and Qwen 3.5 9B were measured, see [benchmark results](benchmark-results.md#summaries). `memoryBytes` of the others is an estimate: the file, 1 GB, and the context (at most 3 GB). None has a `speed` or an `accuracy` yet. To measure one:

```sh
MD_MODEL=<file.gguf> cargo test --release -p md-worker-llama --test measure -- --ignored --nocapture
```

It prints load time, tokens per second for prompt and answer, peak memory and the answer. `crates/worker-llama/tests/measure.rs` lists the settings. The other tests of that crate make a model of 100 KB themselves; it writes nonsense but goes through everything else. The chat templates in `crates/worker-llama/tests/templates` are those of the listed models (Apache-2.0).

## Search model

EmbeddingGemma 300M turns a text into numbers that are close to those of a text with the same meaning. `md-worker-llama` runs it too, as another purpose (`search`) of the runtime `llama.cpp` and in a process of its own (`src/meaning.rs`).

- **Request.** `MeaningProvider::meanings` takes any number of texts and says whether they are questions or passages, because the model was trained with a different form for each: `task: search result | query: ...` and `title: none | text: ...`. The application sends at most 32 texts at once, so that a question need not wait for a whole meeting.
- **Answer.** One vector of 256 numbers and length 1 for each text, so the closeness of two is their dot product. The model gives 768 numbers and was trained so that the first 256 can be used alone. A vector of zeros or of no numbers is an error.
- **Length.** At most 1,024 tokens of a text are read, its form included; the rest is left out. The model could read 2,048, but llama.cpp sets aside 1 MB for each token of the longest text so far, for probabilities that are not used here.
- **Vectors hold what was said** in another form, so they are wiped like text in the worker and must be stored like it. Vectors of different models can't be compared.
- **Only listed models.** An unknown GGUF file of this kind is refused, because the forms above belong to this model.

`memoryBytes` is an estimate: the file, 1.1 GB for the longest text, and some working memory. Speed and quality have not been measured. The tests make a small model of the same family themselves (`crates/worker-llama/tests/search.rs`); it says nothing about meaning.

## Isolation

Each model runs in a child process, so a native crash or running out of memory cannot end a recording, and unloading returns all memory.

- Messages go over stdin and stdout: a fixed header, JSON of at most 4 MB and at most 30 minutes of audio. Standard output and error of the libraries go to `/dev/null`.
- Before it opens a model the worker confines itself with a macOS sandbox profile: no network, no file writes, no new programs, and no reading of `/Users` or `/Volumes` except the model's folder. It then tries a connection and a file write, and refuses to work unless both are denied.
- GPU code is compiled just before that, when the process has seen neither a model nor audio, because macOS then stores the result. Loading takes 0.1 to 2 s instead of 7 to 16 s. The first start after an update is still slow.
- The environment is empty, core dumps are off, priority is low, and audio and message buffers are wiped.
- Cancelling asks the model to stop and ends the process after 0.8 s. A crash or missed deadline is reported as such, and the next call starts a new worker.
- `sandbox_init` is deprecated by Apple but works on the tested system (macOS 27). If it ever stops working, models refuse to load.

## Hints

`TranscribeOptions.hints` holds words of the person's dictionary, the latest first, at most 240 bytes together: more would leave Whisper too little room for the text itself. A hint makes a word likelier and promises nothing, so the dictionary is applied to the text in any case.

| Models | Hints |
|---|---|
| Whisper | Yes, as the text before the sound. With automatic language it reads once more |
| GGUF models whose file supports a vocabulary, such as Qwen3, Nemotron and Parakeet TDT | Yes, but not while words appear live |
| Parakeet CTC, and all models of the Core ML worker | No |

An answer that only repeats the hints is thrown away. The effect on real speech has not been measured.

## Installing

**Download** happens only after the user asks and network access is allowed: https only, resumable, checked for free space, and installed only when the SHA-256 matches.

**Import, for computers without a connection.** Download the files listed in the catalogue on another computer, copy them over into one folder and choose one of them in Settings; the other parts of the same model are taken from that folder. File names do not matter; files are recognised by SHA-256. Speaker separation needs both of its files, but a part that an installed model shares need not be given again. A model that is not in the list is accepted and marked as unverified if it is a Whisper model in GGML format, a GGUF speech model of a family transcribe.cpp knows, or a GGUF language model of a family llama.cpp knows that has a chat template. The kind is read from the file (`general.architecture`), not from its name. Models split over several files, helper files such as `mmproj`, and everything else are refused. Imported files are never run as programs, but they are read by native code, which is one reason for the sandbox.

Any model can be removed at any time, also the one in use and the last one. If another of the same kind is installed, it takes over. Only a model that is working on a recording or a transcript at that moment has to finish first.

## Measurements

One Mac: Apple M6, 24 GB, macOS 27, development build with optimised native code, 22 December 2026, other programs running lightly. Each figure is from one final run; the time per phrase is the median of five phrases.

**Synthetic macOS voices were used throughout. They are clear and evenly paced. These figures compare models and settings and show that everything works. They do not show how accurate a model is in a real meeting.**

| Model | Times real time | 3 s phrase | 5 s phrase | Peak memory | Word times | Word start error, median / p90 | Test conversation, words wrong | Indian languages offered |
|---|---|---|---|---|---|---|---|---|
| Whisper Large v3 | 5.9 | 1.24 s | 1.37 s | 3.7 GB | yes | 70 / 232 ms | 7.2 % | Hindi, Tamil, and others |
| Whisper Large v3 (compact) | 8.2 | 1.16 s | 1.26 s | 1.6 GB | yes | 70 / 232 ms | 7.2 % | the same |
| Whisper Large v3 Turbo | 16 | 0.87 s | 0.92 s | 2.0 GB | yes | 160 / 388 ms | 8.0 % | the same |
| Whisper Turbo (compact) | 17 | 0.90 s | 0.94 s | 0.9 GB | yes | 160 / 384 ms | 6.5 % | the same |
| Whisper Small | 41 | 0.21 s | 0.23 s | 0.5 GB | yes | 180 / 341 ms | 8.5 % | Tamil |
| Cohere Transcribe 2 | 78 | 0.08 s | 0.09 s | 2.6 GB | yes | 25 / 58 ms | 4.7 % * | none |
| Cohere Transcribe 2 Nano | 182 | 0.03 s | 0.04 s | 0.7 GB | yes | 21 / 58 ms | 4.7 % * | none |
| Cohere Transcribe (March 2026) | 66 | 0.09 s | 0.11 s | 2.6 GB | no | - | 2.3 % * | none |
| Parakeet v3 | 176 | 0.03 s | 0.04 s | 1.0 GB | yes | 49 / 141 ms | 4.7 % * | none |
| Parakeet English | 186 | 0.03 s | 0.04 s | 0.9 GB | yes | 39 / 105 ms | 4.7 % * | none |
| Nemotron 3.5 | 99 | 0.05 s | 0.06 s | 1.0 GB | yes | 56 / 152 ms | 8.7 % | Hindi |
| SraVaani 1.5 | 178 | 0.05 s | 0.07 s | 0.85 GB | yes | 55 / 137 ms | - | Tamil, Hindi, and nine others |
| Qwen3 1.7B | 15 | 0.26 s | 0.35 s | 2.6 GB | no | - | 2.2 % | Hindi |
| Qwen3 0.6B | 33 | 0.11 s | 0.15 s | 1.3 GB | no | - | 1.4 % | Hindi |

`*` English sentences only. These models write the Hindi sentence as meaningless Latin text. Most of the "wrong" words are digits ("42" for "forty two"), so small differences here mean nothing.

GGUF models are read straight from the file. Their memory figure includes the file, which macOS can drop when memory is short.

### Choices made from measurements

- **Whisper word times: alignment (DTW).** Median start error in English for Large v3 was 110 ms, against 305 ms from timestamp tokens. This needs flash attention off.
- **Whisper decoding: greedy.** Beams of 2 and 5 were no more accurate on the test voices, and 5 was slower (3.1 to 3.7x against 4.9x) and used 0.5 GB more.
- **Word lag.** Parakeet English and Nemotron report words 250 and 180 ms late, so the catalogue corrects them (`wordLagMs`). The table shows the corrected values.
- **Language of a phrase (Whisper).** English is recognised from a short encoding in about 0.12 s; anything less than certain is repeated in full, about 1 s. Large v3, right answers for 1, 2 and 4 s phrases: English 45/45, 43/43, 35/35; Indian English 34/34, 32/32, 25/25; Hindi 17/17, 15/15, 12/12; Tamil 9/11, 10/10, 7/7. Turbo is weaker at 1 s: Hindi 14/17, Tamil 6/11.
- **Speaker separation: threshold 0.6, window step 0.25.** Thresholds of 0.7 and more merged similar voices. A smaller step was slower and not clearly better. Speaker turns are then cut at pauses and compared by voice, which corrected a quick answer that had been given to the person who asked.

Speaker separation on synthetic conversations with overlap: 2, 3 and 4 people were all counted correctly, with 3.0 %, 6.7 % and 9.6 % of time wrong. An 11 minute recording took 45 s (15x real time) and 0.4 GB.

## Speaker separation is not pyannote Community-1

It uses pyannote's segmentation model 3.0 and WeSpeaker voice prints, run by sherpa-onnx. Community-1 comes from the same model families but groups voices differently (VBx with PLDA), and this application does not have that step. Do not expect its published accuracy. Community-1 is offered on Hugging Face only after accepting its conditions with one's own account, so it is neither included nor downloaded.

### TitaNet Large, a second speaker model

It has the same segmentation model, and NVIDIA's TitaNet Large for the voice prints. **It has not been run on real meetings here, and not compared with the usual one.** WeSpeaker stays the recommended model.

Each model has its own measure of likeness: a limit that suits WeSpeaker cuts one TitaNet voice into many people. So the limits belong to the model (`options` in the catalogue):

- `threshold` 0.4 is strict on purpose. The diarizer then gives one person several numbers rather than one number to two people.
- `voices` holds how alike strangers get (`strangers`, 0.50) and what is surely one person (`same`, 0.70). The worker joins the numbers by the average of all that was said under them, the likest two first (`join_voices` in `turns.rs`). Someone heard for less than 8 s needs only the middle of the two. If a meeting has an expected number of people, joining goes on until there are no more than that.
- The engine's limits are on WeSpeaker's measure (0.30 and 0.55). `VoiceScale` brings the likenesses of other models onto it. For WeSpeaker it changes nothing.

The two TitaNet figures come from one published comparison on a single call, where strangers stayed below 0.50 and halves of one voice were above 0.84. They are a starting point, not a measurement of ours.

### Tamil mixed with English

Whisper Large v3 (Handy's GGUF file), ten sentences by one computer voice, letters wrong, 23 December 2026. English words written in Tamil letters count as wrong, so these figures only compare settings. "Far away" adds echo and room noise.

| Languages chosen | Clear | Far away |
|---|---|---|
| None, 0.1.3 | 30.4 % | 86.0 % |
| Tamil only, 0.1.3 | 38.3 % | 74.2 % |
| Tamil and English, 0.1.3 | 29.4 % | not measured |
| Tamil and English, now | 28.5 % | 66.4 % |

On 14 of 14 sentences the model was surer in the language really spoken than in the other one, by 0.12 or more in mean log probability. Left without a language and given room noise, it wrote sentences in Norwegian, Russian and Korean; those are what the new limits remove. What remains is the model: it misspells English words inside Tamil and turns some everyday Tamil into written Tamil. Run `crates/inference/tests/compare.rs` to repeat this or to try another model.

SraVaani 1.5 on the same kind of sentences, 23 December 2026 (10 Tamil, 5 Hindi, 5 English, computer voices):

| Speech | Whisper Large v3 | SraVaani 1.5 |
|---|---|---|
| Tamil and English, clear | 28.5 % | 20.1 % |
| Tamil and English, far away | 39.5 % | 13.5 % |
| Hindi and English | 33.6 % | 2.3 % |
| Indian English | 8.4 % | 0.0 % |

Part of the gap is spelling: SraVaani writes English words in Latin letters, as the reference does. It chooses the script by itself, ignores a language hint and never says which language it heard, so the worker names each sentence by its letters (`crates/worker-gguf/src/script.rs`). Urdu, Kashmiri and the smaller languages of its card are not offered: the converter advises against the first two, and we could not check the others.

## Licences

Read at the source on 22 December 2026. This is a summary, not legal advice.

| Model | Licence | Note |
|---|---|---|
| Whisper (all) | MIT, OpenAI | Some Hugging Face cards say Apache-2.0 |
| Cohere Transcribe (all) | Apache-2.0 | Cohere's own page for the March 2026 model asks for contact details first. The converted file used here is offered without that |
| Qwen3-ASR | Apache-2.0 | |
| Parakeet TDT 0.6B v3 | CC BY 4.0, NVIDIA | Credit required. The file of ggml-org is rewritten into another format on the user's Mac; the weights stay as they are |
| Parakeet Unified English 0.6B | NVIDIA Open Model License | States that commercial use is allowed. Also refers to NVIDIA's Trustworthy AI terms, contains an indemnity, and ends if one sues over the model. Have it reviewed before company use |
| SraVaani 1.5 | MIT, ARTPARK-IISc | An unofficial conversion by V3SPER, checked by SHA-256. The makers declare MIT on their card but ask for a login to download their own files; the converted file used here is offered without that. Trained partly on public speech data with its own terms |
| Nemotron 3.5 ASR | OpenMDW-1.1 | Free use; ends if one sues over the model |
| Speaker segmentation 3.0 | MIT, (c) 2022 CNRS | |
| WeSpeaker ResNet34-LM | CC BY 4.0 | Voice prints by the WeSpeaker project, trained on VoxCeleb. Used unchanged |
| TitaNet Large | CC BY 4.0, NVIDIA | Voice prints from NVIDIA NeMo, converted to ONNX by the sherpa-onnx project. Used unchanged. Credit required |
| Silero VAD 6.2.0 | MIT, Silero Team | Included in the application, with its licence in `crates/inference/assets` |

Summary models, read at the source on 24 December 2026. None asks for an account. All are Apache-2.0, which allows commercial use.

| Model | Maker | File from |
|---|---|---|
| Gemma 4 E2B, E4B, 12B, 26B | Google | Google |
| Qwen 3.5 2B, 4B, 9B, 35B | Alibaba | Unsloth |
| Ministral 3 8B, 14B | Mistral AI | Mistral AI |
| Mistral Small 3.2 24B | Mistral AI | Unsloth |
| Sarvam-M 24B | Sarvam AI | bartowski |
| Granite 4.2 8B | IBM | IBM |

Files from Unsloth and bartowski are unofficial conversions, pinned by SHA-256. The languages listed for a model are those its maker names; "multilingual" stands for makers that name a number only.

Search model: EmbeddingGemma 300M by Google, file from ggml-org, under the Gemma Terms of Use, which include a policy of prohibited uses. Unlike those above, they were not read for this page. Have them reviewed before company use.

The GGUF conversions of speech models are by the handy-computer project. transcribe.cpp, whisper.cpp, llama.cpp and ggml are MIT, sherpa-onnx is Apache-2.0.

## Limits

- Hindi and Tamil: only Whisper Large and Turbo offer both. English words inside Hindi are written in Devanagari.
- Left to itself, Nemotron writes English with an Indian accent in Hindi letters. When it does, the worker reads the sound again as English and keeps that if the words are accounted for and the model is about as sure as of the Hindi letters (measured on computer voices: English at most 0.04 below; Hindi read as English at least 0.06 below, with words missing, or empty). It never names the language itself, so the same reading decides English or Hindi for each phrase. Very short phrases can still be wrong, so a fixed language is safer. Qwen3 0.6B dropped the English half of one window that held English and Hindi. Without word times the application sends one phrase at a time, which avoids most of this.
- GGUF models other than Whisper do not report how sure they are of the language of a phrase. Models that cannot detect languages use the first allowed language they know, or English. A chosen language they do not know is an error.
- Parakeet and Cohere do not report which language they heard, so it stays unknown when several are possible.
- whisper.cpp ends the process when asked to align words to less than 160 ms of audio. The adapter prevents this, and a test covers odd lengths.
- `sherpa-onnx-sys` downloads a prebuilt library during the build without checking it. For release builds set `SHERPA_ONNX_ARCHIVE_DIR` to a folder with a checked copy. The archive used here, `sherpa-onnx-v2.0.4-osx-arm64-static-lib.tar.bz2`, has SHA-256 `9ad41dac6b0dec78a6750a494eb596c9eadce91e0f232bfe1b361b1ced7cd25e`.
- Only Apple Silicon Macs are supported.

## Repeating the measurements

Needs the models in `dev-models` beside the repository (or `MD_TEST_MODELS`) and the macOS voices named in `crates/inference/tests/fixtures/speech.json`.

```sh
cargo build -p md-worker-gguf
cargo test -p md-inference --test speech_models -- --ignored --nocapture --test-threads=1
cargo test -p md-inference --test real_models -- --ignored --nocapture --test-threads=1
```

## Models of other apps

`nearby.rs` looks for models in the folders of apps known to share our formats. It reads only file headers, changes nothing and sends nothing.

| App | Folder |
|---|---|
| Handy | `~/Library/Application Support/com.pais.handy/models`, and the repositories of `handy-computer` in `~/.cache/huggingface/hub` |
| FluidVoice | `~/Library/Caches/WhisperModels`, `~/Library/Application Support/FluidAudio/Models` and `~/Library/Application Support/FluidVoice/MeetingModels` |
| Apps that sort models by use | `models/asr`, `llm`, `embed` and `voices` in the app's folder in `~/Library/Application Support`, if at least two of them exist |
| Others | `.gguf`, `.bin` and `.onnx` files in the snapshots of `~/.cache/huggingface/hub` |

- A file as large as one in the catalogue is offered under its name. Adding it compares the checksum. Language models are offered only if they are in the catalogue. Other files must have a complete GGUF header of a speech model (`gguf.rs`) or be a whole Whisper GGML file (`ggml.rs`). These count as imported and not checked by us.
- A model of several files is known by its largest one. If the others are neither installed nor in a folder of another app, the row offers to download just those. Every download first uses matching files that are on this Mac, after comparing their checksum.
- A Parakeet v3 in the format of newer whisper.cpp versions (ggml-org, `ggml-parakeet-tdt-0.6b-v3-q8_0.bin`) is converted once, see below.
- The model is copied, so it keeps working when the other app deletes its own. APFS shares the space of the copy.
- It is loaded before it replaces the model in use. If that fails, the copy is removed.
- FluidVoice's own formats are folders (`host/fluid.rs` lists the known ones). A folder counts only when its essential files are there. Its small helper models are ignored, and any other model is mentioned as working only in that app.

### Parakeet from whisper.cpp's format

`parakeet.rs` writes the GGUF file that transcribe.cpp reads. Both formats hold the same 697 tensors with the same numbers, so nothing is computed: names and the description around them change, the weights are copied byte by byte.

- Only the one published file is accepted, by its checksum. It is never changed.
- Free space is checked first (669 MB; this copy does not share space with the original).
- Names, shapes and storage types of all tensors must be exactly as expected before anything is written. Then the new file is read again and every tensor compared with its source.
- After an error or a stop nothing is left. What a crash left is removed at the next start.

Checked: the tensor list of the real file, and a tiny model without meaning that transcribe.cpp loaded and ran after the conversion. **Not checked: the words the converted real model writes.** To repeat both:

```sh
cargo build -p md-worker-gguf
cargo test -p md-inference --lib converted -- --ignored
MD_PARAKEET=<the file> cargo test -p md-inference --lib published_file -- --ignored
```

### FluidVoice's own formats

`md-worker-fluid` runs them with [FluidAudio](https://github.com/altic-dev/FluidAudio) (Apache-2.0; its Cohere kernels are MIT), the separately published package below FluidVoice. Nothing of FluidVoice itself (GPLv3) is used. `native/fluid` wraps the package in a C interface; `Package.resolved` pins it.

| Model | Runs on | Languages |
|---|---|---|
| Cohere Transcribe 2 | GPU, M3 or newer | 14, without Hindi and Tamil |
| Parakeet v2 and v3, Fluid Parakeet Pro, Mini and Pico | Processor | English; v3 also 24 European ones |
| Nemotron 3 (speakers) | GPU | Any; up to eight people |

- They are offered from macOS 26 on, which the worker is linked against.
- The Neural Engine is not used: preparing a model for it took one to three minutes.
- Nemotron 3 gives no voice prints. With an installed catalogue speaker model, voices are compared with that one. Otherwise the meeting is examined 29 minutes at a time, and a person gets a new label in the next part.
- Its package is compiled when it is added, by the worker, confined and before any audio.
- Core ML keeps a prepared copy in `~/Library/Caches/com.meetingdesk.app`. Removing such a model deletes it.

Measured on 23 December 2026 on a Mac mini M6 with 28 s of a computer-voiced meeting:

| Model | Ready, first time | Ready, later | 28 s written in |
|---|---|---|---|
| Cohere Transcribe 2 | 2.4 s | 2.3 s | 0.24 s |
| Fluid Parakeet Pro | 1.3 s | 0.5 s | 0.54 s |
| Parakeet v2 | 1.3 s | 0.5 s | 0.74 s |

Nemotron 3 was ready in 4 s and found all 12 turns of the four voices in 57 s of the same meeting in 3.1 s. Parakeet v3, Mini and Pico were not on this Mac, so they are untested. So is a real meeting with overlapping voices.

### Whisper of Handy

Measured on 23 December 2026 with Handy's Whisper Large v3 (Q8_0, 1.7 GB) on a Mac mini M6: in use after 2.2 s, 1 MB of extra space, and 56 s of a meeting in English and Hindi written down in 11 s. Each phrase is read once more to learn its language; without that, Whisper translated the Hindi sentence into English. A sentence that mixed Tamil and English came out in Telugu letters.
