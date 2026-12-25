//! The sound of a meeting for listening to it again: every track mixed on the
//! meeting's timeline, decrypted one block at a time as it is reached.
//!
//! A track holds at most the one block that is being played, and none while
//! nothing plays. Nothing is written anywhere.

use crate::engine::audio_gone;
use crate::{Engine, Event};
use md_store::{BlockInfo, Store};
use md_types::*;
use zeroize::{Zeroize, Zeroizing};

/// Played before and after a passage, so that its first sound is not cut.
const MARGIN_MS: i64 = 150;

/// How much is played before it is asked again whether the audio still
/// exists: a second of it.
const ASK_EVERY: usize = SAMPLE_RATE as usize;

/// How a stretch of the sound could be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Read {
    Whole,
    /// Part of it is damaged or missing and is silence.
    Holes,
    /// The audio of the meeting no longer exists.
    Gone,
}

pub struct MeetingSound {
    store: Store,
    meeting_id: String,
    tracks: Vec<TrackSound>,
    /// In samples.
    length: usize,
    /// A track of which nothing can be read.
    lost_track: bool,
    mix: Vec<i32>,
    /// Samples read since it was last asked whether the audio is still there.
    unasked: usize,
}

struct TrackSound {
    index: u32,
    blocks: Vec<BlockInfo>,
    /// The block being played, by its place among the blocks.
    held: Option<(usize, Zeroizing<Vec<i16>>)>,
    /// One that could not be read, so that it is not tried for every piece.
    broken: Option<usize>,
}

/// One passage on its own track.
pub struct PassageSound {
    pub meeting_id: String,
    pub sound: MeetingSound,
    pub from_ms: i64,
    pub until_ms: i64,
}

/// The time of a sample, in microseconds.
fn time_of(sample: usize) -> i64 {
    sample as i64 * 1_000_000 / i64::from(SAMPLE_RATE)
}

impl MeetingSound {
    /// All tracks of a meeting, or one of them. Fails when its audio was not
    /// kept, was erased, or cannot be unlocked.
    pub fn open(store: &Store, meeting_id: &str, only: Option<u32>) -> Result<Self> {
        if !store.audio_available(meeting_id)? {
            return Err(audio_gone());
        }
        let (mut tracks, mut failure) = (vec![], None);
        for track in store.tracks(meeting_id)? {
            if only.is_some_and(|index| index != track.index) {
                continue;
            }
            match store.blocks(meeting_id, track.index) {
                Ok(blocks) => tracks.push(TrackSound {
                    index: track.index,
                    blocks,
                    held: None,
                    broken: None,
                }),
                Err(error) => failure = Some(error),
            }
        }
        if let (true, Some(error)) = (tracks.is_empty(), failure.clone()) {
            return Err(error);
        }
        let end = |t: &TrackSound| t.blocks.last().map_or(0, |b| b.end_us);
        let end_us = tracks.iter().map(end).max().unwrap_or(0);
        Ok(Self {
            store: store.clone(),
            meeting_id: meeting_id.into(),
            tracks,
            length: (end_us * i64::from(SAMPLE_RATE) / 1_000_000) as usize,
            lost_track: failure.is_some(),
            mix: Vec::new(),
            unasked: 0,
        })
    }

    /// In samples at 16 kHz.
    pub fn length(&self) -> usize {
        self.length
    }

    /// Fills `out` with the meeting from sample `at` on, all tracks added up.
    /// Where a track has nothing, or a block cannot be read, it is silent.
    pub fn read(&mut self, at: usize, out: &mut [i16]) -> Read {
        // A block that is held would still play after the audio was erased.
        self.unasked += out.len();
        if self.unasked >= ASK_EVERY {
            self.unasked = 0;
            if !self.there() {
                return self.gone(out);
            }
        }
        self.mix.clear();
        self.mix.resize(out.len(), 0);
        let mut read = match self.lost_track {
            true => Read::Holes,
            false => Read::Whole,
        };
        for track in &mut self.tracks {
            if !track.add(&self.store, &self.meeting_id, at, &mut self.mix) {
                read = Read::Holes;
            }
        }
        for (sample, mixed) in out.iter_mut().zip(&self.mix) {
            *sample = (*mixed).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        }
        self.mix.zeroize();
        if read == Read::Holes && !self.there() {
            return self.gone(out);
        }
        read
    }

    fn gone(&mut self, out: &mut [i16]) -> Read {
        self.rest();
        out.zeroize();
        Read::Gone
    }

    /// Lets go of every decrypted block.
    pub fn rest(&mut self) {
        for track in &mut self.tracks {
            track.held = None;
        }
    }

    /// False once the meeting was deleted or its audio erased. A drive that is
    /// not connected has not taken it away.
    pub fn there(&self) -> bool {
        self.store.meeting(&self.meeting_id).is_ok()
            && !matches!(self.store.audio_available(&self.meeting_id), Ok(false))
    }
}

impl TrackSound {
    /// Adds this track's sound from sample `at` on. False when a block that
    /// belongs there could not be read.
    fn add(&mut self, store: &Store, meeting_id: &str, at: usize, mix: &mut [i32]) -> bool {
        let (from_us, until_us) = (time_of(at), time_of(at + mix.len()));
        // A block that is no longer being played is let go of at once.
        self.held.take_if(|(held, _)| {
            let block = &self.blocks[*held];
            block.end_us <= from_us || block.start_us >= until_us
        });
        let first = self.blocks.partition_point(|b| b.end_us <= from_us);
        let mut whole = true;
        for i in first..self.blocks.len() {
            let block = self.blocks[i];
            if block.start_us >= until_us {
                break;
            }
            if self.held.as_ref().map(|h| h.0) != Some(i) {
                let read = match self.broken == Some(i) {
                    true => None,
                    false => store.read_block(meeting_id, self.index, block.seq).ok(),
                };
                let Some(samples) = read else {
                    (self.broken, whole) = (Some(i), false);
                    continue;
                };
                self.held = Some((i, samples));
            }
            let samples = &self.held.as_ref().expect("just held").1;
            // A block's own clock says when each of its samples was.
            let span = (block.end_us - block.start_us).max(1);
            for (j, mixed) in mix.iter_mut().enumerate() {
                let time = time_of(at + j);
                if time >= block.end_us {
                    break;
                }
                if time >= block.start_us {
                    let nth = (time - block.start_us) * i64::from(block.samples) / span;
                    *mixed += samples.get(nth as usize).map_or(0, |&s| i32::from(s));
                }
            }
        }
        whole
    }
}

#[cfg(target_os = "macos")]
impl md_audio::Sound for MeetingSound {
    fn len(&self) -> usize {
        self.length
    }

    fn read(&mut self, at: usize, out: &mut [i16]) -> md_audio::Heard {
        match MeetingSound::read(self, at, out) {
            Read::Whole => md_audio::Heard::Whole,
            Read::Holes => md_audio::Heard::Holes,
            Read::Gone => md_audio::Heard::Gone,
        }
    }

    fn rest(&mut self) {
        MeetingSound::rest(self);
    }

    fn there(&mut self) -> bool {
        MeetingSound::there(self)
    }
}

impl Engine {
    /// The whole recording of a meeting, for as long as its audio is kept.
    pub fn meeting_sound(&self, meeting_id: &str) -> Result<MeetingSound> {
        MeetingSound::open(&self.store, meeting_id, None)
    }

    /// One passage as its own microphone heard it.
    pub fn passage_sound(&self, segment_id: &str) -> Result<PassageSound> {
        let (meeting_id, segment) = self.store.segment(segment_id)?;
        let sound = MeetingSound::open(&self.store, &meeting_id, Some(segment.track_index))?;
        // Of a part whose audio went before the meeting was recorded further.
        if sound.length() == 0 {
            return Err(audio_gone());
        }
        Ok(PassageSound {
            meeting_id,
            sound,
            from_ms: (segment.start_ms - MARGIN_MS).max(0),
            until_ms: segment.end_ms + MARGIN_MS,
        })
    }

    /// Erases the recording of one meeting because a person asked for it. Its
    /// words stay. Not while it is recorded or written down, and not before it
    /// has a transcript, which would leave nothing of it.
    pub fn delete_audio(&self, meeting_id: &str) -> Result<()> {
        if !self.store.audio_available(meeting_id)? {
            return Err(audio_gone());
        }
        if !self.dispose_unless_used(meeting_id)? {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "The audio is still needed to write down this meeting.",
            )
            .with_action("Try again when its transcript is ready."));
        }
        self.emit(Event::MeetingsChanged);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use md_store::{MemorySecretStore, NewMeeting, NewTrack};
    use std::sync::Arc;

    struct Desk {
        _dir: tempfile::TempDir,
        store: Store,
        meeting: String,
    }

    /// (start in ms, end in ms, the value of every sample, a gap before it)
    type Blocks = [(i64, i64, i16, bool)];

    fn desk(tracks: &[&Blocks]) -> Desk {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(MemorySecretStore::new());
        let store = Store::open(&dir.path().join("data"), secrets).unwrap();
        let new = NewMeeting {
            title: "Board".into(),
            origin: MeetingOrigin::Recorded,
            source_name: None,
            language: None,
            expected_speakers: None,
        };
        let named: Vec<NewTrack> = (0..tracks.len())
            .map(|i| NewTrack {
                label: format!("Mic {i}"),
                participant: None,
            })
            .collect();
        let (meeting, made) = store
            .create_meeting(new, RecoveryPolicy::Recoverable, &named)
            .unwrap();
        for (track, blocks) in made.iter().zip(tracks) {
            let mut writer = store.block_writer(&meeting.id, &track.id).unwrap();
            for &(start, end, value, gap_before) in *blocks {
                let block = PcmBlock {
                    start_us: start * 1000,
                    end_us: end * 1000,
                    gap_before,
                    samples: Zeroizing::new(vec![value; ((end - start) * 16) as usize]),
                };
                writer.write(block).unwrap();
            }
        }
        store.finish_audio(&meeting.id).unwrap();
        Desk {
            _dir: dir,
            store,
            meeting: meeting.id,
        }
    }

    fn heard(sound: &mut MeetingSound, from_ms: i64, ms: i64) -> (Read, Vec<i16>) {
        let mut out = vec![0; (ms * 16) as usize];
        let read = sound.read((from_ms * 16) as usize, &mut out);
        (read, out)
    }

    #[test]
    fn tracks_are_mixed_where_the_timeline_puts_them() {
        let mic: &Blocks = &[(0, 1000, 100, false), (1000, 2000, 200, false)];
        // It joined later, and something is missing in the middle of it.
        let call: &Blocks = &[(500, 1500, 7, false), (2500, 3000, 9, true)];
        let d = desk(&[mic, call]);
        let mut sound = MeetingSound::open(&d.store, &d.meeting, None).unwrap();
        assert_eq!(sound.length(), 48_000);

        let (read, out) = heard(&mut sound, 0, 3_500);
        assert_eq!(read, Read::Whole, "a gap in a recording is not damage");
        let at = |ms: usize| out[ms * 16];
        assert_eq!([at(0), at(499), at(500), at(999)], [100, 100, 107, 107]);
        assert_eq!(
            [at(1000), at(1499), at(1500), at(1999)],
            [207, 207, 200, 200]
        );
        assert_eq!([at(2000), at(2499), at(2500), at(2999)], [0, 0, 9, 9]);
        assert_eq!(at(3000), 0, "silence after the end");

        // In small pieces from the middle, as it is played.
        let (_, piece) = heard(&mut sound, 950, 100);
        assert_eq!(
            (piece[0], piece[799], piece[800], piece[1599]),
            (107, 107, 207, 207)
        );
        let held = sound.tracks.iter().filter(|t| t.held.is_some()).count();
        assert_eq!(held, 2);
        heard(&mut sound, 1_800, 100);
        assert!(
            sound.tracks[1].held.is_none(),
            "a track that is silent holds nothing"
        );
        sound.rest();
        assert!(sound.tracks.iter().all(|t| t.held.is_none()));

        let mut one = MeetingSound::open(&d.store, &d.meeting, Some(1)).unwrap();
        assert_eq!(heard(&mut one, 600, 10).1[0], 7);
    }

    #[test]
    fn loud_tracks_do_not_wrap_around() {
        let loud: &Blocks = &[(0, 100, 30_000, false)];
        let d = desk(&[loud, loud]);
        let mut sound = MeetingSound::open(&d.store, &d.meeting, None).unwrap();
        assert_eq!(heard(&mut sound, 0, 10).1[5], i16::MAX);
    }

    #[test]
    fn a_block_on_a_slow_clock_is_spread_over_its_time() {
        // 16 000 samples that took 1 010 ms, as a device running slow gives.
        let d = desk(&[&[(0, 1000, 5, false)]]);
        let mut sound = MeetingSound::open(&d.store, &d.meeting, None).unwrap();
        sound.tracks[0].blocks[0].end_us = 1_010_000;
        let (_, out) = heard(&mut sound, 0, 1_020);
        assert_eq!((out[0], out[16_159], out[16_160]), (5, 5, 0));
    }

    #[test]
    fn a_block_that_cannot_be_read_is_silence_and_the_rest_plays() {
        let mic: &Blocks = &[
            (0, 1000, 100, false),
            (1000, 2000, 200, false),
            (2000, 3000, 300, false),
        ];
        let d = desk(&[mic, &[(0, 3000, 1, false)]]);
        let folder = d.store.audio_folder(&d.meeting).unwrap();
        let mut files: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|f| f.unwrap().path())
            .collect();
        files.sort();
        // The second block of the first track.
        std::fs::remove_file(&files[1]).unwrap();

        let mut sound = MeetingSound::open(&d.store, &d.meeting, None).unwrap();
        let (read, out) = heard(&mut sound, 0, 1_000);
        assert!(read == Read::Whole && out.iter().all(|s| *s == 101));
        let (read, out) = heard(&mut sound, 900, 200);
        assert_eq!(read, Read::Holes);
        assert_eq!(
            (out[0], out[1_599], out[1_600], out[3_199]),
            (101, 101, 1, 1)
        );
        let (read, out) = heard(&mut sound, 2_000, 100);
        assert!(read == Read::Whole && out.iter().all(|s| *s == 301));
        assert!(sound.there());
    }

    #[test]
    fn audio_that_was_erased_is_not_offered_and_ends_what_plays() {
        let d = desk(&[&[(0, 2000, 50, false)]]);
        let mut sound = MeetingSound::open(&d.store, &d.meeting, None).unwrap();
        assert_eq!(heard(&mut sound, 0, 100).0, Read::Whole);
        d.store.dispose_audio(&d.meeting).unwrap();
        assert!(!sound.there());
        // Of the block it holds, less than a second more is heard.
        let pieces: Vec<Read> = (1..=10)
            .map(|i| heard(&mut sound, i * 100, 100).0)
            .collect();
        assert!(pieces.contains(&Read::Gone));
        let (read, out) = heard(&mut sound, 1_500, 100);
        assert!(read == Read::Gone && out.iter().all(|s| *s == 0));
        assert!(sound.tracks[0].held.is_none());
        let error = MeetingSound::open(&d.store, &d.meeting, None)
            .err()
            .unwrap();
        assert_eq!(error.code, ErrorCode::AudioDisposed);
    }

    #[test]
    fn a_meeting_in_the_trash_is_not_there() {
        let d = desk(&[&[(0, 2000, 50, false)]]);
        let sound = MeetingSound::open(&d.store, &d.meeting, None).unwrap();
        d.store
            .set_meeting_status(&d.meeting, MeetingStatus::Ready)
            .unwrap();
        d.store.trash_meeting(&d.meeting).unwrap();
        assert!(!sound.there());
        assert!(MeetingSound::open(&d.store, &d.meeting, None).is_err());
    }
}
