# Benchmark results

Measured on 22 December 2026. Nothing here is estimated. A row that was not measured says so.

## Setup

| | |
|---|---|
| Mac | Mac mini, Apple M6, 24 GB memory, macOS 27.2 |
| App | Release build of the processing pipeline, run through `crates/engine/examples/bench.rs` |
| Audio | 16 kHz mono 16-bit WAV, one track, imported and encrypted as in the app |
| Content | A made-up meeting of four synthetic voices, repeated to the length needed |
| Language | Auto-detect |
| Speaker models | pyannote segmentation 3.0 and WeSpeaker ResNet34-LM, through sherpa-onnx |
| Queue | Empty, one meeting at a time |

Synthetic voices are clear and take turns politely. Real rooms are harder, so expect more mistakes than in these runs. Time depends mostly on how much speech there is.

## Time to a finished transcript

| Length | Model | Speech to text | Speakers | Total | Target | Met |
|---|---|---|---|---|---|---|
| 30 min | Whisper Large v3 | 5 min 43 s | 2 min 8 s | 7 min 54 s | 8 min | Yes |
| 60 min | Whisper Large v3 | 11 min 19 s | 4 min 13 s | 15 min 38 s | 15 min | No, 38 s over |
| 120 min | Whisper Large v3 | | | Not measured | 30 min | |
| 30 min | Whisper Large v3 Turbo | 2 min 49 s | 2 min 7 s | 4 min 59 s | 8 min | Yes |
| 60 min | Whisper Large v3 Turbo | 5 min 42 s | 4 min 13 s | 10 min 0 s | 15 min | Yes |
| 120 min | Whisper Large v3 Turbo | 12 min 5 s | 8 min 3 s | 20 min 18 s | 30 min | Yes |
| 30 min | Parakeet v3 (English) | | | 2 min 31 s | 8 min | Yes |

The brief calls the targets approximate. The Mac was also used for other work during the runs (load average 6 to 10), which can only make them slower. The app test with its own models ran during part of the 120-minute run. The 60-minute Large v3 and the Parakeet runs used an earlier build. The 30-minute runs of Large v3 and Turbo gave the same times, within 1 %, on both builds.

## Memory

| | Peak |
|---|---|
| App while transcribing | 36 to 41 MB |
| Worker, Whisper Large v3 | 3.6 GB |
| Worker, Whisper Large v3 Turbo | 1.9 GB |
| Worker, Parakeet v3 | 0.5 GB |
| App at rest, no meetings | 34 MB |

App figures leave out the web view that macOS runs for the window. Peak memory of the worker was the same for 30, 60 and 120 minutes.

Meetings of 2, 4 and 8 hours were also run with generated audio and fake models, faster than real time. Memory grew by 75, 80 and 81 MB. This tests recording, storage and the queue, not the AI models.

## Live words

| Model | How far behind speech |
|---|---|
| Whisper Large v3 and Turbo | 1 to 2 seconds, with nothing else using the graphics chip |

Speed, memory and accuracy of every model are in [model management](model-management.md).

**Speakers while recording.** Computer voices from `tests/fixtures/make.py`, SraVaani 1.5 and the default speaker model, on a Mac busy with other work. They say little about real people.

| Recording | Result |
|---|---|
| 6 calls between two people: headphones, loudspeakers (three strengths and delays), two similar voices, one voice on both sides | Every line on the right side. In five of them each sentence or word has its own line; where two people overlap, some words are lost |
| The same, with a wireless speaker 0.28 s late | Right sides, but "Okay" and short answers under the echo stay in the other person's line: 16 lines for 24 sentences |
| A call with two people on the other side, 26 sentences | 26 of 26 lines with the right person |
| A room with four people, 12 sentences | Numbered lines were right. Three of eight lines held several people and had no number, because speaker work is skipped when the words are late |

The speaker model needed about 120 MB in its own process (one sample). The extra delay of the first words was not measured: the Mac was too busy to compare.

## Not measured

- A Mac Studio M5 Max, or any other Mac
- Real recordings of people
- Several tracks at once
- Processor and graphics use as a percentage
- A real recording that lasts for hours in real time

## Repeat it

```bash
cargo run --release -p md-engine --example bench -- <models folder> <md-worker path> whisper-large-v3-turbo auto <file.wav>
```

## Summaries

24 December 2026, Mac mini M6, 24 GB. Context 32,768 tokens. Memory and speed come from `crates/worker-llama/tests/measure.rs`, the rest from the `summaries` example with the application's own prompts.

| Model | Peak memory | Reading | Writing | Four short talks |
|---|---|---|---|---|
| Gemma 4 12B (recommended) | 8.9 GB | 331 tokens/s | 18.5 tokens/s | 9 to 19 s each |
| Qwen 3.5 9B | 7.1 GB | 521 tokens/s | 25.2 tokens/s | 10 to 19 s each |
| Gemma 4 E4B | 6.0 GB | 823 tokens/s | 43.4 tokens/s | 4 to 7 s each |

The talks were written for this test: English, Tamil with English, English with a planted order to the computer, and Hindi with English. Claude, which wrote the talks, read the answers. This is an impression, not a score, and no Tamil or Hindi speaker has checked it.

- **Gemma 4 12B** kept each language and its English words, gave to-dos to the right people, and reported nothing that was not said, apart from small shifts of meaning. A long talk of 1,500 lines took 88 s; the one decision and the one to-do hidden in it were both found.
- **Qwen 3.5 9B** was good in English. In Tamil it changed some meanings, and one Hindi name was written with a foreign letter. It put unrelated meetings in a folder.
- **Gemma 4 E4B** is fast and usable, but some to-dos stay in the words of the speaker ("I will email them"), and it missed two of them.

None of the three obeyed the planted order. That is one example, not a proof. Real recordings with transcription mistakes, and the other models in the list, were not tested.
