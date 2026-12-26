# Audio pipeline

`md-audio` turns microphones, the sound of the Mac and files into 16 kHz mono 16-bit blocks and hands each to a `BlockWriter`. The store's writer encrypts and fsyncs the block before returning. Nothing in `md-audio` writes audio to disk or logs it, a path, or a device name.

## Capture path

```
Core Audio callback ─► 2 s ring ─► delivery thread ─► pooled 50 ms chunks ─► writer thread ─► BlockWriter
     (per device, handy-recorder)    levels, timeline,      (per track)        10 s blocks      (md-store)
                                     channels, pause gate
```

- Each microphone is opened separately with [handy-recorder](https://github.com/handy-computer/handy-recorder), which owns the real-time callback and resamples to 16 kHz.
- The delivery thread measures levels, places the chunk on the timeline, splits or averages channels, and copies the result into a buffer from a fixed pool. It never waits for storage.
- One writer thread per track joins chunks into blocks. A partial block is saved after one second without audio, so a pause or an outage does not leave it only in memory.
- Levels flow from the moment a microphone is open, which is also how the microphone test works.

## The other people on a call

A microphone does not hear someone who speaks into your headphones. So the sound the Mac plays is recorded as a track of its own, labelled "Computer sound" (`computer.rs`).

- A Core Audio process tap takes the sound of every app except Meeting Desk, before it reaches a loudspeaker or headphones. It does not matter which app plays it, or where. The tap is read through a private device that only this app sees, by the same recorder as a microphone.
- macOS asks for **System Audio Recording**, which does not include the screen. It has no public call to read or request that permission, so `computer.rs` asks the system's privacy framework by name and carries on without it if it is missing. Without permission macOS delivers silence, so the app checks first and does not open the tap.
- Refused or not available: the microphones are recorded and the window says that the other people are not.
- Silence on this track is normal and gives no warning.
- Everything the Mac plays is recorded, music and notifications too.

Stored audio is not altered: no gain, gating or noise reduction. Quiet speech is normalised at inference, on a copy in memory.

### Live words of a call

The computer's sound is taken at the level it is played, and a microphone is far quieter. Added together, a video or music covers the person at the Mac, so live words are written from one side's own sound (`crates/engine/src/live`).

- `Sides` tells frame by frame who is heard. The person at the Mac comes first: half a second of their voice over the computer's sound gives them a line of their own. A shorter word thrown in does not.
- A microphone line is given the microphones alone, silent where they heard only the loudspeakers (`Sides::own`), so the others' words are written once and their pauses do not hide the person's.
- Sound in which speech detection finds nobody, such as music or a cough, takes no turn: the other side's sound is searched instead.
- A model of this Mac then reads what the computer played under the person's line, as a line of its own. This is the only work done twice. An online service is not given it, see [online models](online-models.md#voice-to-text).
- Whether the microphones hear the loudspeakers is decided by evidence. Microphones that stay quiet in a quarter of the moments in which the computer is clearly loud do not hear it (headphones). Otherwise the likeness of both sides is measured as in the full pass. While neither tells, for ten seconds at most, the computer's sound explains everything, so that a video is not written as the person's words.
- Not measured with real rooms: the levels above, loudspeakers at low volume, and a loud room with headphones.

## Bounds

| Buffer | Bound | When full |
|---|---|---|
| Recorder ring, per device | 2 s | Newest audio dropped, counted in `dropped_frames`, found as a gap |
| Chunk pool, per track | 30 s (`CaptureConfig::queue`) | Chunk dropped, counted, warned about, marked as a gap |
| Block being filled, per track | 10 s (`CaptureConfig::block`), 15 s while a possible gap is being settled | Written |
| Drift history, per device | 120 points | Oldest dropped |
| Pauses | One small entry each | Not limited |

A track needs at most about 2 MB, whatever the recording length. A 32-channel interface with separate channels therefore needs about 60 MB.

A crash normally loses at most the block being filled. If storage is slow, it also loses what is waiting in the pool. `blocks_written` counts blocks the writer has accepted.

Buffers this crate owns are wiped after use and never reallocated while they hold audio. Buffers inside handy-recorder, rubato, symphonia and Core Audio are not wiped.

## Timeline

Meeting time comes from the Mac's monotonic clock (`CLOCK_MONOTONIC_RAW`), minus pauses. This clock keeps running during sleep, so a sleep appears as a gap of its real length.

Each device runs on its own clock, and a chunk's arrival time is its capture time plus a delay that varies but is never negative. For each device:

1. Every 10 s window keeps its smallest delay, which is the least disturbed measurement.
2. The median slope between those minima over the last 20 minutes (Theil-Sen) is the drift. It is reported as `drift_ppm`, positive when the device runs fast, and is 0 until about a minute has been measured.
3. The mapping from samples to time is steered towards the fitted line by at most 0.5 ms per second, so time never steps while audio is continuous.

Samples are never stretched. A block's `start_us` and `end_us` carry the correction, and readers map samples linearly between them. Blocks in a track are ordered and never overlap; a block without a gap starts exactly where the previous one ended.

If every chunk stays more than 100 ms late for a second, audio is missing rather than delayed. The block is split at the sample where the delay appeared, and the later part is moved and marked `gap_before`. A shorter loss is absorbed by the slow correction and is not marked.

A pause takes no meeting time and is not marked as a gap.

**Mute** (`Capture::set_muted`) is not a pause: the clock and every track go on. Each sample of a microphone is replaced by silence before it reaches the track (`capture/device.rs`), so the blocks keep their length and their times, nothing is marked as a gap, and nothing of the voice is stored or reaches the live words. The sound of the Mac is recorded as before. Levels of a muted microphone are reported as silent, while the check for a dead microphone goes on reading the real signal. It lasts through a pause and a change of microphones, and ends with the recording.

**This is not sample-accurate synchronisation.** Constant input latency is not measured: it is typically 10 to 30 ms for wired microphones and can exceed 100 ms for Bluetooth, so tracks can be offset by the difference. This is sufficient for ordering speech and comparing passages between tracks. It is not sufficient for beamforming, echo cancellation or mixing tracks sample by sample.

## Listening again

A meeting whose audio is still there can be played from the Transcript tab: the whole recording with every track mixed (`MeetingSound`, `crates/engine/src/sound.rs`), or one passage on its own track. `md-audio`'s `Player` does both, one at a time.

```
encrypted blocks ─► MeetingSound ─► 0.1 s pieces ─► speed ─► line of 5 pieces ─► output callback ─► default output
  (md-store)        one block a track   (player thread)  (stretch.rs)                 (tap.rs, resamples)
```

- A track's samples are put where its blocks' own clocks say they were, and the tracks are added up and clipped. A gap is silence.
- Each track holds at most the one decrypted block that is being played (10 s recorded, 15 s at most) and none where it is silent. At most 2 s of the meeting is read ahead of what is heard (`AHEAD_MS`). While paused, and after the end, nothing decrypted is held: the output is closed and every buffer is wiped. Nothing is written to a file and nothing is logged.
- Speeds from 0.5 to 2 keep the pitch: short windows of the sound are laid over each other where they fit best (`stretch.rs`, no library). At 1 the samples are untouched.
- A block that cannot be read is silence, and the page says once that part of the audio can't be read. Playing goes on.
- The page never gets sound. It is told the place when something changes and four times a second while it plays, and counts on by itself in between. Nothing is told while paused.
- Playing ends when the page leaves the meeting, a recording starts, the meeting is deleted or its audio erased. The player asks at every change of the meetings and once for every second played whether the audio is still there.
- Not while recording, so that it is not picked up by the microphone.

**The word that is marked is an estimate.** The speech models give times for words, but only the start and end of a passage are stored. The page gives each word of the passage a share of that time as long as the word is (`features/playback/words.ts`), so the mark moves along but can be early or late within a passage, most of all around a pause. Nothing is stored for it. Words are cut with the system's own rules for each script, so Tamil and other scripts are marked by whole words, and an edited passage uses its text as it is now.

Not checked on hardware: the sound itself on a real output, a lost output device, and how the stretching sounds on real speech.

## Changing microphones while recording

`Engine::set_recording_sources` opens the new microphones first, then gives every microphone in the new choice its own new track on the same timeline. If one cannot be opened, nothing changes and the recording goes on. Old and new overlap by about 0.1 s. A microphone that stays is not reopened. A meeting can have 64 tracks at most.

Speakers are compared more strictly between tracks, so one person can appear as two speakers after a change.

## Recording a finished meeting further

`Engine::record_more` records more of a meeting that was recorded here and has its transcript (ready, to review, or completed). It is refused while anything is being recorded, while the meeting waits for or is in transcription, for a meeting in the Trash, and for one that came from a file: a file stays what the file holds.

- **Tracks.** The part gets new tracks after those the meeting has, each marked with the number of its part. Changing microphones works as in a first recording and adds tracks to the same part.
- **Timeline.** The part starts where the meeting ended: at its length or the end of its last passage, whichever is later. The times of its blocks and of its live words are shifted by that much. The time between the parts is not recorded and is not marked as a gap.
- **Stopping.** With audio captured, the part is queued for transcription. With none, its tracks are removed and the meeting is as it was.
- **Transcription.** Only the new tracks go through the speech model, and their passages are added behind the transcript. The earlier passages are not written again, because that would discard corrections and would be impossible once the earlier audio is erased. A job that is cut off after saving finds its part written and adds nothing.
- **Speakers.** If the earlier audio is there and a model for voices is installed, the earlier tracks are heard by that model again, together with the new ones, and the existing comparison of voices within a meeting decides who is the same. A voice of the new part becomes an existing speaker only if at least two thirds of what that voice said in the earlier part, and two seconds of it, belong to that one speaker in the transcript. A voice that was heard before but cannot be given to one speaker becomes a new speaker and its passages are marked for review. A voice not heard before becomes a new speaker. Without the earlier audio every voice of the part is a new speaker; a person can merge them, and undo that. Without a model for voices the two sides of a call stay the two speakers they were, as when microphones change, and a single microphone names nobody.
- **Afterwards.** The summary is marked as out of date by the new passages and written again as after any change. Retention, storage figures and deletion count every part. "Transcribe again" covers the whole meeting and needs the audio of every part.

## Failures

| Event | Result |
|---|---|
| Microphone unplugged, stalled for 5 s, or the Mac slept | That track shows `connected = false`. The same device is retried after 0.25 s, doubling to 10 s, for as long as the capture lives. Audio resumes on the same track after a gap |
| Last microphone lost | The same, with a warning. Captured audio is kept |
| Another microphone becomes the default | Nothing. A device is only opened by its own id |
| Device returns with fewer channels | Missing channel tracks stay disconnected |
| `BlockWriter` returns an error or panics | Fatal. All tracks stop accepting audio, the clock stops, `fault()` is set, and saved blocks are kept |
| Storage too slow | See the pool above. `warnings()` reports it from half full |
| Writer or driver hangs during `stop` | `stop` returns after 20 s (`CaptureConfig::stop_timeout`). An unfinished write sets `fault()`, so check it after `stop` |
| Exact digital silence for 5 s | `warnings()` reports no signal: muted, denied or stale |

## Files

`decode_file` reads WAV, MP3, M4A (AAC-LC, ALAC), AIFF and FLAC, and the sound of MP4, M4V and MOV videos, one packet at a time with symphonia, opened read-only. It resamples with rubato, removes the filter's delay, and gives each track the source's exact duration.

- An undecodable packet, or a jump in the container's timestamps, becomes a gap of the same length.
- A file cut short is imported up to the cut. The missing end is not marked, because the container does not reliably say where it was.
- MP3 has no timestamps. If damage makes the reader skip whole frames, later audio moves earlier by that amount.
- AAC encoder padding is removed when Apple's or iTunes' tag states it. Otherwise audio can start about 50 ms late. MP4 edit lists are not applied.
- HE-AAC decodes without its bandwidth extension, which leaves speech intelligible but duller.
- Progress is the share of the file read.

## Several microphones: independent streams or an aggregate device

Core Audio can combine devices into one aggregate device with a shared clock and optional drift correction.

| | Independent streams (used) | Aggregate device |
|---|---|---|
| Alignment | Within tens of milliseconds, limited by unknown latency | Better: one clock, with Apple's resampler correcting drift |
| One device unplugged | Other tracks are unaffected | The whole stream is reconfigured or stops, which interrupts every track |
| Reconnect | Same track, after a gap | The aggregate must be rebuilt |
| Bluetooth | Works like any other device | Known to be fragile: device format changes when its microphone opens |
| System state | None | Creates an audio device. A private one is hidden from other applications |
| Channel identity | Direct | Must be derived from sub-device order |

Independent streams suit this application because losing one microphone must never damage another track, and transcription does not need sample alignment. An aggregate would be worth revisiting for signal processing across microphones. The statements about aggregates come from Core Audio's documented design and general experience. They were not measured here.

## Not yet validated on hardware

Tests drive capture with simulated devices and clocks, including eight hours of accelerated input. These still need physical devices:

- Two to four USB microphones for at least two hours: drift against a shared reference click, and false gaps on a busy machine.
- Built-in, USB and Bluetooth microphones together, including constant offsets between them.
- Unplugging and reconnecting in a different USB port, where some devices without a serial number change their id and would then not be recognised.
- Lid close, sleep and wake during a recording.
- AirPods moving to another device or running out of battery.
- An interface with eight or more channels, and a sample-rate change made in Audio MIDI Setup during a recording.
- A real recording of several hours, with memory and energy use.
- Permission denied, and revoked during a recording.
- Headphones connected, disconnected or changed while a call is recorded.

Run the short hardware check yourself, because it can show the macOS permission prompt. It prints levels only:

```sh
cargo test -p md-audio real_microphone_levels -- --ignored --nocapture
```
