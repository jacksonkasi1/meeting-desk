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
