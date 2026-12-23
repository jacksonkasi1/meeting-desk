# Reference repository analysis

Static reading of both checkouts; neither was built or modified. Line numbers refer to the commits below.

| Repository | Commit | Licence | Use here |
|---|---|---|---|
| [cjpais/handy](https://github.com/cjpais/handy) | `cbde284ecdd9c157a9fea81ee7459b4967f9d840` | MIT (c) 2025 CJ Pais. Name, logo and icons are not open source (`README.md:537`) | Published crate as a dependency; patterns re-implemented |
| [altic-dev/FluidVoice](https://github.com/altic-dev/FluidVoice) | `d0fe3cc5a287143ec5efe29937ff645b57a051d5` | GPLv3 since 23 Feb 2026 (`README.md:366`) | Behaviour study only. No code copied or translated |

## Handy

Paths are under `src-tauri/`.

| Feature | How Handy does it | Meeting Desk |
|---|---|---|
| Microphone capture | `handy-recorder` 0.1.2 through one `Option<OpenMicrophone>` (`src/managers/audio.rs:515-580`) | **Reuse the crate** (MIT). Its source shows independent `Recorder` instances, `Channels::All`, dropped-frame counts and disconnect errors |
| Channels | Requests `MixToMono` or one channel (`audio.rs:508`) | Request all channels; keep separate tracks when asked |
| Device loss | Failure sets a flag; the stream reopens on the next recording (`audio.rs:519-521, 1066-1069`) | Independent: reconnect during the meeting and record a gap |
| Missing device | Falls back to the default microphone (`audio.rs:1008-1012`) | Not adopted: silently recording another microphone is wrong for a meeting |
| Buffering | Whole recording in an unbounded `Vec<f32>` (`src/audio_toolkit/audio/sink.rs:93, 166-169`), then a plaintext WAV (`src/actions.rs:775-783`) | Independent: bounded blocks, encrypted before disk |
| Voice activity | Silence is removed from stored audio (`sink.rs:194-202`) | Voice activity is metadata only, so the timeline survives |
| Long files | Background jobs cut at pauses, 30 s target, 40 s maximum (`src/audio_toolkit/chunking.rs:23-26`) | Same idea, written independently, with timeline offsets |
| Transcription | `transcribe-cpp`; only `.text` and `.language` are kept (`src/managers/transcription.rs:1413-1431`) | whisper.cpp with word times for Whisper; `transcribe-cpp` for other models (see below) |
| Fault isolation | App relaunches itself as a worker, framed messages over stdio (`src/engine_supervisor/mod.rs:1-20`) | Pattern adopted, written independently; adds a no-network sandbox |
| Idle unload | Worker exits after 5 minutes idle (`src/settings.rs:150-155`) | Pattern adopted |
| Downloads | Resume and SHA-256 on the HTTP path (`src/managers/model/download.rs:104-455`); no Handy-side hash check after the Hugging Face path (`model.rs:2097`) | Hash mandatory on every path |
| Job queue | In-memory `VecDeque`s (`src/managers/transcription_jobs.rs:58-110`) | Independent: persistent, with checkpoints |
| History | Plaintext SQLite (`src/managers/history.rs:24-35`) | Independent: SQLCipher |
| Bindings | tauri-specta release candidate (`Cargo.toml:92-94`) | `ts-rs`, stable |
| Tauri configuration | `csp: null`, asset scope `**` (`tauri.conf.json:15-23`), updater | Not adopted: strict CSP, no asset protocol, no updater |

**Two runtimes.** The brief names whisper.cpp, so Whisper runs on whisper.cpp through `whisper-rs`, which gives word times. Handy's runtime, `transcribe-cpp` 0.6.0 (MIT), is used as a published dependency for the other speech models. Both contain their own copy of ggml, so they are built into separate worker programs.

**Limits of Handy for meetings:** one microphone, no crash recovery of audio, no encryption, no diarization, and its Rust tests run only on Ubuntu in CI.

## FluidVoice (FluidMeet)

Paths are under `Sources/Fluid/Services/Meeting/` unless noted.

### What actually runs

| Part | State | Evidence |
|---|---|---|
| Parakeet/Nemotron backend | Active default | `Backend/MeetingTranscriptionBackend.swift:25` |
| Nemotron-3 Sortformer diarizer, 8 slots | Active | `Backend/MeetingProductionParakeetNemotronRuntime.swift:163-196` |
| Fluid Speech Pro, else Parakeet TDT v3 | Active final recogniser | `MeetingProcessingConfiguration.swift:25`; `MeetingProcessingPipeline.swift:1410-1419` |
| `SpeakerDiarizationService.swift` | Legacy for meetings; used for file transcription | `MeetingProcessingPipeline.swift:2103, 2327` |
| WeSpeaker voice matching | Implemented, no caller found | `Backend/MeetingProductionParakeetNemotronRuntime.swift:120-161` |

So returning speakers are currently recognised by the diarizer's own slot continuity on one track, not by voice matching.

### Behaviour studied

| Feature | FluidMeet | Meeting Desk (independent) |
|---|---|---|
| Tracks | Application audio plus one microphone (`MeetingModels.swift:31-34`) | Any number of microphones or channels |
| Chunks | 60 s uncompressed CAF, hashed, not encrypted (`MeetingAudioChunkWriter.swift:567-584`) | Short AES-256-GCM blocks |
| Overflow | Samples dropped and reported; saturated finalisation discards a chunk (`MeetingAudioChunkWriter.swift:652-673`) | Reported as a gap; a failed write stops recording and keeps what exists |
| Timeline | One canonical timeline, typed gaps, drift correction (`Backend/MeetingAnalysisManifest.swift:297-327`) | Host-clock timeline, per-track drift estimate, explicit gaps |
| Memory | Meeting PCM held in RAM with a cap; processing fails beyond it (`Backend/MeetingEpochAudioMaterializer.swift:68-101`) | Bounded stretches, speakers reconciled between them |
| Word to speaker | Overlap rules; ambiguous unless one speaker clearly leads (`Backend/MeetingParakeetNemotronBackend.swift:638-746`) | Same principle, own rules and thresholds |
| Uncertainty | A later step gives unresolved text to the previous speaker (`MeetingProcessingPipeline.swift:1744-1785`) | Not adopted: uncertain passages stay flagged |
| Duplicates | English stop-word text comparison in a 2 s window (`MeetingEchoDetector.swift:5-47`) | Text, time and signal level; works across scripts; only clear copies are removed, and the count is audited |
| Turns | Merged up to 3 s apart and 30 s long (`MeetingProcessingPipeline.swift:1723-1843`) | Own turn rules |
| Retry | Checkpoints serve only the legacy path (`MeetingProcessingPipeline.swift:2057-2094`) | Checkpoint after every window |
| Recovery | Chunks reconciled by hash; session marked interrupted (`MeetingSessionStore.swift:405-554`) | Blocks authenticated and adopted; job re-queued |
| One heavy model at a time | Residency coordinator (`MeetingModelResidencyCoordinator.swift:44-245`) | One worker process per heavy model, run in sequence |
| Speaker editing | Colour, sample quote, name, merge, undo (`Sources/Fluid/UI/MeetingAssignSpeakersSheet.swift`) | Same workflow, plus reassigning any single segment |
| Transcript | Timestamp column, coloured names, double-click to edit (`Sources/Fluid/UI/MeetingSessionCanvases.swift:1331-1511`) | Same workflow, original design |

**Known limits of FluidMeet:** more than eight speakers is unreliable, plaintext storage, one microphone, full restart on retry.

## Licensing notes

- `handy-recorder` 0.1.2 and `handy-cpal` are used as published crates under their own licences.
- Speech and speaker model licences are recorded in [model-management.md](model-management.md).
- Third-party notices ship in `THIRD_PARTY_NOTICES.md`.
