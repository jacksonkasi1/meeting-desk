//! A call played on loudspeakers is also picked up by the microphone. The
//! computer's own track already holds those voices, so what the microphone
//! heard of them is silenced before anything listens to it. Otherwise the
//! others would be written twice and look like more people in the room.
//!
//! Both tracks are compared by loudness in a few bands. That finds which
//! moments the loudspeakers explain, whatever the room does to the sound. Only
//! such moments are silenced: with headphones nothing matches, and where the
//! person at the Mac talks over the call, they are louder than the echo.

use crate::reader::{ms_to_samples, TrackReader};
use md_types::{Result, SAMPLE_RATE};

/// 20 ms.
pub(crate) const FRAME: usize = SAMPLE_RATE as usize / 50;
pub(crate) const BANDS: [f32; 8] = [250.0, 400.0, 630.0, 1000.0, 1600.0, 2500.0, 4000.0, 6000.0];
pub(crate) type Loudness = [f32; BANDS.len()];
/// In dB. Quieter is silence.
pub(crate) const FLOOR: f32 = -75.0;
/// The room and the volume may change, so they are measured this often.
pub(crate) const SECTION: usize = 30 * 50;
/// How early or late the echo may arrive, in frames: clocks differ a little,
/// and wireless speakers play later.
const EARLIEST: i64 = -4;
pub(crate) const LATEST: i64 = 30;
/// Loud moments needed to measure an echo.
const LEAST_LOUD: usize = 60;
/// How closely the microphone must follow the loudspeakers, and how much
/// better than at a typical wrong delay.
const FOLLOWS: f32 = 0.3;
const STANDS_OUT: f32 = 0.2;
/// How fast sound fades in a room, per frame.
const FADES_DB: f32 = 1.2;
/// A louder sound than the expected echo is somebody in the room.
const LOUDER_DB: f32 = 7.0;
const OWN_SHARE: f32 = 0.35;
/// Speech is kept whole: short pauses in it, and a little around it.
pub(crate) const PAUSE: usize = 15;
pub(crate) const SHORTEST: usize = 7;
pub(crate) const AROUND: usize = 6;

/// What the Mac played during a meeting.
pub struct Playback<'a> {
    tracks: Vec<TrackReader<'a>>,
}

impl<'a> Playback<'a> {
    pub fn new(tracks: Vec<TrackReader<'a>>) -> Self {
        Self { tracks }
    }

    /// Silences the echo in `pcm`, which `microphone` holds from sample `at`.
    pub fn silence_in(
        &mut self,
        microphone: &TrackReader,
        at: usize,
        pcm: &mut [i16],
    ) -> Result<()> {
        if self.tracks.is_empty() {
            return Ok(());
        }
        let mut played = zeroize::Zeroizing::new(vec![0i16; pcm.len()]);
        // In short pieces, because the two clocks drift apart.
        let piece = ms_to_samples(1_000);
        for (i, out) in played.chunks_mut(piece).enumerate() {
            let start_ms = microphone.timeline_ms(at + i * piece);
            for track in &mut self.tracks {
                let (from, to) = track.samples_for(start_ms, start_ms + 1_000);
                let from_ms = track.timeline_ms(from);
                if to <= from || from_ms >= start_ms + 1_000 {
                    continue;
                }
                let skip = ms_to_samples(from_ms - start_ms).min(out.len());
                let sound = track.read(from, from + (out.len() - skip))?;
                for (o, s) in out[skip..].iter_mut().zip(sound.iter()) {
                    *o = o.saturating_add(*s);
                }
            }
        }
        silence(pcm, &played);
        Ok(())
    }
}

/// How the loudspeakers reach the microphone.
#[derive(Clone, Copy)]
pub(crate) struct Path {
    delay: i64,
    /// Per band, in dB.
    gain: Loudness,
}

impl Path {
    /// What the microphone should hear of the loudspeakers in frame `i`, given
    /// the [`fading`] sound. None where that sound is not known.
    pub(crate) fn echo(&self, fading: &[Loudness], i: usize) -> Option<Loudness> {
        let source = usize::try_from(i as i64 - self.delay).ok()?;
        let source = fading.get(source)?;
        Some(std::array::from_fn(|b| source[b] + self.gain[b]))
    }
}

fn silence(pcm: &mut [i16], played: &[i16]) {
    let sound = loudness(played);
    if !sound.iter().any(is_loud) {
        return;
    }
    let heard = loudness(pcm);
    let sections = heard.len().div_ceil(SECTION);
    let mut paths: Vec<Option<Path>> = (0..sections)
        .map(|s| measure(&heard, &sound, s * SECTION))
        .collect();
    // Where people talk over each other a path cannot be measured, but it is
    // the same as just before or after.
    for i in 1..paths.len() {
        paths[i] = paths[i].or(paths[i - 1]);
    }
    for i in (1..paths.len()).rev() {
        paths[i - 1] = paths[i - 1].or(paths[i]);
    }
    let Some(paths) = paths.into_iter().collect::<Option<Vec<Path>>>() else {
        return;
    };

    let fading = fading(&sound);
    let own: Vec<bool> = heard
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let echo = paths[i / SECTION].echo(&fading, i);
            echo.is_none_or(|e| is_own(h, &e))
        })
        .collect();
    for (i, keep) in whole(own).into_iter().enumerate() {
        if !keep {
            let end = pcm.len().min((i + 1) * FRAME);
            pcm[i * FRAME..end].fill(0);
        }
    }
}

/// Whether somebody in the room made a good part of this sound.
pub(crate) fn is_own(heard: &Loudness, echo: &Loudness) -> bool {
    let power = |db: f32| 10f32.powf(db / 10.0);
    let all: f32 = heard.iter().map(|h| power(*h)).sum();
    let own: f32 = heard
        .iter()
        .zip(echo)
        .map(|(h, e)| (power(*h) - power(*e + LOUDER_DB)).max(0.0))
        .sum();
    own > OWN_SHARE * all
}

/// Joins what belongs to one remark and leaves out clicks.
fn whole(mut own: Vec<bool>) -> Vec<bool> {
    fill(&mut own, false, SHORTEST);
    fill(&mut own, true, PAUSE);
    let mut out = own.clone();
    for (i, _) in own.iter().enumerate().filter(|(_, own)| **own) {
        let end = (i + AROUND + 1).min(out.len());
        out[i.saturating_sub(AROUND)..end].fill(true);
    }
    out
}

/// Turns runs of the opposite shorter than `least` into `value`.
pub(crate) fn fill(flags: &mut [bool], value: bool, least: usize) {
    let mut from = 0;
    while from < flags.len() {
        let run = flags[from..]
            .iter()
            .take_while(|f| **f == flags[from])
            .count();
        let inside = from > 0 && from + run < flags.len();
        if flags[from] != value && run < least && inside {
            flags[from..from + run].fill(value);
        }
        from += run;
    }
}

/// None if the microphone does not follow the loudspeakers in this section.
pub(crate) fn measure(heard: &[Loudness], sound: &[Loudness], from: usize) -> Option<Path> {
    let to = (from + SECTION).min(sound.len());
    let loud: Vec<usize> = (from..to).filter(|&i| is_loud(&sound[i])).collect();
    if loud.len() < LEAST_LOUD {
        return None;
    }
    let pairs = |delay: i64| -> Vec<(Loudness, Loudness)> {
        loud.iter()
            .filter_map(|&i| {
                let at = usize::try_from(i as i64 + delay).ok()?;
                Some((sound[i], *heard.get(at)?))
            })
            .collect()
    };
    let mut tried: Vec<(i64, f32)> = (EARLIEST..=LATEST)
        .map(|delay| (delay, likeness(&pairs(delay))))
        .collect();
    tried.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (delay, follows) = tried[0];
    if follows < FOLLOWS || follows - tried[tried.len() / 2].1 < STANDS_OUT {
        return None;
    }
    let pairs = pairs(delay);
    let gain = std::array::from_fn(|b| {
        let mut gains: Vec<f32> = pairs.iter().map(|(s, h)| h[b] - s[b]).collect();
        let middle = gains.len() / 2;
        *gains.select_nth_unstable_by(middle, f32::total_cmp).1
    });
    Some(Path { delay, gain })
}

/// Mean correlation of the bands.
fn likeness(pairs: &[(Loudness, Loudness)]) -> f32 {
    let n = pairs.len().max(1) as f32;
    let band = |b: usize| {
        let mean = |f: &dyn Fn(&(Loudness, Loudness)) -> f32| pairs.iter().map(f).sum::<f32>() / n;
        let (x, y) = (mean(&|p| p.0[b]), mean(&|p| p.1[b]));
        let xy = mean(&|p| (p.0[b] - x) * (p.1[b] - y));
        let xx = mean(&|p| (p.0[b] - x).powi(2));
        let yy = mean(&|p| (p.1[b] - y).powi(2));
        xy / (xx * yy).sqrt().max(f32::EPSILON)
    };
    (0..BANDS.len()).map(band).sum::<f32>() / BANDS.len() as f32
}

pub(crate) fn is_loud(l: &Loudness) -> bool {
    l.iter().any(|db| *db > -50.0)
}

/// How the sound lingers in a room.
pub(crate) fn fading(sound: &[Loudness]) -> Vec<Loudness> {
    let mut last = [FLOOR; BANDS.len()];
    sound
        .iter()
        .map(|now| {
            last = std::array::from_fn(|b| now[b].max(last[b] - FADES_DB));
            last
        })
        .collect()
}

/// The loudness of every frame in each band.
fn loudness(pcm: &[i16]) -> Vec<Loudness> {
    let mut ear = Ear::new();
    pcm.chunks(FRAME).map(|frame| ear.hear(frame)).collect()
}

/// Measures one frame after another.
pub(crate) struct Ear([BandPass; BANDS.len()]);

impl Ear {
    pub(crate) fn new() -> Self {
        Self(BANDS.map(BandPass::new))
    }

    pub(crate) fn hear(&mut self, frame: &[i16]) -> Loudness {
        std::array::from_fn(|b| {
            let power: f32 = frame
                .iter()
                .map(|s| self.0[b].next(f32::from(*s) / 32_768.0).powi(2))
                .sum();
            (10.0 * (power / frame.len() as f32).max(1e-12).log10()).max(FLOOR)
        })
    }
}

/// A second-order band-pass filter, about half an octave wide.
struct BandPass {
    gain: f32,
    a1: f32,
    a2: f32,
    x: [f32; 2],
    y: [f32; 2],
}

impl BandPass {
    fn new(centre: f32) -> Self {
        const Q: f32 = 2.0;
        let w = std::f32::consts::TAU * centre / SAMPLE_RATE as f32;
        let alpha = w.sin() / (2.0 * Q);
        let a0 = 1.0 + alpha;
        Self {
            gain: alpha / a0,
            a1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha) / a0,
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }

    fn next(&mut self, x: f32) -> f32 {
        let y = self.gain * (x - self.x[1]) - self.a1 * self.y[0] - self.a2 * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const SECOND: usize = SAMPLE_RATE as usize;

    /// Noise whose loudness and colour change like speech.
    pub(crate) fn voice(seed: u64, seconds: usize, talks: impl Fn(usize) -> bool) -> Vec<f32> {
        let mut state = seed;
        let mut random = move || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (state >> 33) as f32 / (1u64 << 31) as f32 * 2.0 - 1.0
        };
        let mut out = Vec::new();
        let mut filter = BandPass::new(500.0);
        let mut volume = 0.0;
        for i in 0..seconds * SECOND {
            if i % (SECOND / 8) == 0 {
                filter = BandPass::new(300.0 + 1_500.0 * (random() + 1.0));
                volume = if talks(i / SECOND) {
                    0.1 + 0.4 * (random() + 1.0)
                } else {
                    0.0
                };
            }
            out.push(filter.next(random()) * volume);
        }
        out
    }

    /// What a microphone hears of a loudspeaker: later, quieter and blurred.
    pub(crate) fn in_a_room(sound: &[f32], delay_ms: i64, gain: f32) -> Vec<f32> {
        let mut out = vec![0.0; sound.len()];
        for (extra, share) in [(0, 1.0), (11, 0.5), (23, 0.35), (47, 0.2), (90, 0.1)] {
            let delay = ms_to_samples(delay_ms + extra);
            for (o, s) in out[delay..].iter_mut().zip(sound) {
                *o += s * share * gain;
            }
        }
        out
    }

    pub(crate) fn pcm(parts: &[&[f32]]) -> Vec<i16> {
        (0..parts[0].len())
            .map(|i| (parts.iter().map(|p| p[i]).sum::<f32>() * 32_767.0) as i16)
            .collect()
    }

    /// Share of the seconds' energy that is left.
    fn left(before: &[i16], after: &[i16], seconds: impl Iterator<Item = usize>) -> f64 {
        let (mut a, mut b) = (0.0, 0.0);
        for s in seconds {
            for i in s * SECOND..(s + 1) * SECOND {
                b += f64::from(before[i]).powi(2);
                a += f64::from(after[i]).powi(2);
            }
        }
        a / b.max(1.0)
    }

    #[test]
    fn the_call_is_silenced_and_the_person_at_the_mac_is_kept() {
        let friend = voice(7, 40, |s| s % 8 < 4);
        let me = voice(99, 40, |s| s % 8 >= 4);
        let mic = pcm(&[&me, &in_a_room(&friend, 60, 0.25)]);
        let mut out = mic.clone();
        silence(&mut out, &pcm(&[&friend]));
        let echo = left(&mic, &out, (0..40).filter(|s| (1..4).contains(&(s % 8))));
        let own = left(&mic, &out, (0..40).filter(|s| s % 8 >= 5));
        assert!(echo < 0.1, "{echo}");
        assert!(own > 0.95, "{own}");
    }

    #[test]
    fn talking_over_the_call_is_kept() {
        let friend = voice(7, 40, |_| true);
        let me = voice(99, 40, |s| s % 10 >= 7);
        let mic = pcm(&[&me, &in_a_room(&friend, 120, 0.12)]);
        let mut out = mic.clone();
        silence(&mut out, &pcm(&[&friend]));
        let own = left(&mic, &out, (0..40).filter(|s| s % 10 >= 7));
        assert!(own > 0.85, "{own}");
        let echo = left(&mic, &out, (0..40).filter(|s| (1..7).contains(&(s % 10))));
        assert!(echo < 0.15, "{echo}");
    }

    #[test]
    fn with_headphones_nothing_changes() {
        let friend = voice(7, 40, |s| s % 8 < 5);
        let me = voice(99, 40, |s| s % 8 >= 3);
        let mic = pcm(&[&me]);
        let mut out = mic.clone();
        silence(&mut out, &pcm(&[&friend]));
        assert_eq!(out, mic);
    }

    #[test]
    fn a_silent_call_changes_nothing() {
        let mic = pcm(&[&voice(3, 5, |_| true)]);
        let mut out = mic.clone();
        silence(&mut out, &vec![0; mic.len()]);
        assert_eq!(out, mic);
    }
}
