//! Which side of a call speaks while it is recorded: the microphones or the
//! computer.
//!
//! Loudspeakers are heard by the microphones too. As in the full pass, the
//! loudness of both sides is compared in a few bands, which shows how the
//! loudspeakers reach the microphones. What that explains is the other side.
//! Until it is known, the computer's sound is taken to explain everything.
//!
//! The person at the Mac comes first. The computer's sound is taken as it is
//! played, at full level, and a microphone is far quieter: added together, a
//! video or music would cover the voice. So each side is written from its own
//! sound, and whoever talks at the Mac while the computer plays gets a line of
//! their own from the microphones, without what the loudspeakers explain.

use super::mix::Mix;
use crate::echo::{
    self, Ear, Loudness, Path, AROUND, BANDS, FLOOR, FRAME, LATEST, PAUSE, SECTION, SHORTEST,
};
use crate::speakers::Side;
use std::ops::Range;
use zeroize::Zeroizing;

/// Loud moments of the other side after which a missing echo means that there
/// is none, as with headphones.
const NO_ECHO: usize = 150;
/// With headphones the microphones are quiet at least this often while the
/// computer is clearly loud: one moment in so many. Nobody talks without a
/// breath.
const QUIET_OF: usize = 4;
/// Clearly loud, in dB: an echo of it would be heard.
const STRONG_DB: f32 = -35.0;
/// Measurements that may fail before a missing echo means that there is
/// none, where the microphones are never quiet, as in a loud room.
const UNSURE: usize = 10;
/// How often the echo is measured again, in frames.
const MEASURE_EVERY: usize = 50;
/// A known echo is forgotten after so many measurements without it. It cannot
/// be measured while both sides talk.
const FORGET: usize = 30;
/// Speech is this much above the usual background, in dB.
const ABOVE_DB: f32 = 10.0;
const QUIETEST_DB: f32 = -60.0;
/// A background is never taken to be louder than this, or steady speech would
/// become one.
const LOUDEST_BACKGROUND_DB: f32 = -42.0;
/// Bands in which a voice must be heard.
const LEAST_BANDS: usize = 2;

/// Frames of one side alone. Less is a noise, or a word under the other voice.
const A_WORD: usize = 12;
/// Enough to end the line of the side that spoke before.
const A_REPLY: usize = 25;
/// Silence after which one word is enough too.
const AFTER_A_WORD: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    /// None when nothing tells.
    pub side: Option<Side>,
    /// The side whose own sound holds what is said. None when only loudness
    /// tells, which is too little to leave the other side unheard.
    pub sound: Option<Side>,
    /// Where the other side took over, in samples from the start of the range.
    pub change: Option<usize>,
}

/// Who is heard in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Moment {
    room: bool,
    call: bool,
}

pub struct Sides {
    ears: [Ear; 2],
    /// Loudness of the microphones and of the computer, frame by frame.
    heard: Vec<Loudness>,
    played: Vec<Loudness>,
    /// Meeting position of the first frame, in samples.
    from: i64,
    path: Option<Path>,
    missed: usize,
    /// Measured, and there is no echo.
    no_echo: bool,
    unmeasured: usize,
    background: [Loudness; 2],
}

impl Sides {
    pub fn new() -> Self {
        Self {
            ears: [Ear::new(), Ear::new()],
            heard: vec![],
            played: vec![],
            from: 0,
            path: None,
            missed: 0,
            no_echo: false,
            unmeasured: 0,
            background: [[FLOOR; BANDS.len()]; 2],
        }
    }

    /// Carries on after a gap. The room is most likely the same.
    pub fn restart(&mut self) {
        self.heard.clear();
        self.played.clear();
    }

    /// Listens to what is new among the first `ready` samples.
    pub fn listen(&mut self, mix: &Mix, ready: usize) {
        if self.heard.is_empty() {
            self.from = mix.base();
        }
        // The preview may have moved on by a part of a frame.
        let known = (self.heard.len() * FRAME) as i64;
        self.from = self.from.max(mix.base() - known);
        let start = (self.from + known - mix.base()) as usize;
        let frames = ready.saturating_sub(start) / FRAME;
        if frames == 0 {
            return;
        }
        let range = start..start + frames * FRAME;
        let [room, call] = [Side::Room, Side::Call].map(|s| mix.side(s, range.clone()));
        for (room, call) in room.chunks(FRAME).zip(call.chunks(FRAME)) {
            self.heard.push(self.ears[0].hear(room));
            self.played.push(self.ears[1].hear(call));
        }
        self.unmeasured += frames;
        if self.unmeasured >= MEASURE_EVERY {
            self.unmeasured = 0;
            self.measure();
        }
        // A section for measuring, and all that is still to be shown.
        let shown = ((mix.base() - self.from).max(0) as usize / FRAME).min(self.heard.len());
        let old = shown.min(self.heard.len().saturating_sub(SECTION));
        self.heard.drain(..old);
        self.played.drain(..old);
        self.from += (old * FRAME) as i64;
    }

    fn measure(&mut self) {
        let last = self.heard.len().saturating_sub(SECTION);
        let (heard, played) = (&self.heard[last..], &self.played[last..]);
        self.background = [background(heard), background(played)];
        let loud = played.iter().filter(|l| echo::is_loud(l)).count();
        // Loudspeakers that a microphone hears never leave it quiet while
        // they are loud. This tells more surely than a likeness, which a few
        // seconds of two people may show by chance: the words of the person
        // at the Mac would then be taken for the loudspeakers'.
        let strong = |l: &&Loudness| l.iter().any(|b| *b > STRONG_DB);
        let quiet = |l: &Loudness| l.iter().all(|b| *b <= QUIETEST_DB);
        let clear = played.iter().filter(strong).count();
        let unheard = heard.iter().zip(played);
        let unheard = unheard.filter(|(h, p)| strong(p) && quiet(h)).count();
        if clear >= NO_ECHO && unheard * QUIET_OF >= clear {
            self.path = None;
            self.missed = 0;
            self.no_echo = true;
        } else if let Some(path) = echo::measure(heard, played, 0) {
            self.path = Some(path);
            self.missed = 0;
            self.no_echo = false;
        } else if loud >= NO_ECHO {
            // It also fails while somebody talks over the loudspeakers. For
            // a while the computer then still explains everything, or what
            // a video says would be written as the words of that person.
            self.missed += 1;
            let sure = if self.path.is_some() { FORGET } else { UNSURE };
            if self.missed >= sure {
                self.path = None;
                self.no_echo = true;
            }
        }
    }

    /// Who speaks first in these samples of `mix`, and until when.
    pub fn turn(&self, mix: &Mix, samples: Range<usize>) -> Turn {
        let at = |sample: usize| {
            let frame = (mix.base() + sample as i64 - self.from) / FRAME as i64;
            (frame.max(0) as usize).min(self.heard.len())
        };
        let range = at(samples.start)..at(samples.end);
        let moments = self.moments(range.clone());
        let (sound, change) = follow(&moments);
        let side = sound.or_else(|| self.louder(range.clone()));
        let change = change.map(|between| {
            let frame = range.start + between.start + self.quietest(range.start, between);
            let position = self.from + (frame * FRAME + FRAME / 2) as i64 - mix.base();
            (position.max(0) as usize).clamp(samples.start, samples.end) - samples.start
        });
        Turn {
            side,
            sound,
            change,
        }
    }

    fn moments(&self, range: Range<usize>) -> Vec<Moment> {
        // What came before decides how a sound at the start is read.
        let first = range.start.saturating_sub(SECTION / 10);
        let (own, mut call) = self.judge(first..range.end);
        let heard = &self.heard[first..range.end];
        let voice = heard.iter().map(|h| is_voice(h, &self.background[0]));
        let mut room: Vec<bool> = voice.zip(own).map(|(voice, own)| voice && own).collect();
        for flags in [&mut room, &mut call] {
            echo::fill(flags, false, SHORTEST);
            echo::fill(flags, true, PAUSE);
        }
        room.into_iter()
            .zip(call)
            .skip(range.start - first)
            .map(|(room, call)| Moment { room, call })
            .collect()
    }

    /// For each of these frames: whether the loudspeakers do not explain what
    /// the microphones heard, and whether the computer played a voice.
    fn judge(&self, frames: Range<usize>) -> (Vec<bool>, Vec<bool>) {
        let played = &self.played[frames.clone()];
        let fading = echo::fading(played);
        let call: Vec<bool> = played
            .iter()
            .map(|l| is_voice(l, &self.background[1]))
            .collect();
        let own = self.heard[frames]
            .iter()
            .enumerate()
            .map(|(i, heard)| match &self.path {
                Some(path) => path
                    .echo(&fading, i)
                    .is_some_and(|echo| echo::is_own(heard, &echo)),
                None if self.no_echo => true,
                None => {
                    let echo_ends = i.saturating_sub(LATEST as usize + PAUSE);
                    !call[echo_ends..=i].contains(&true)
                }
            })
            .collect();
        (own, call)
    }

    /// The microphones alone in these samples of `mix`, silent where they
    /// heard only the loudspeakers. The words of the other side would be
    /// written twice otherwise, and its pauses would not end a line. As in the
    /// full pass, speech is kept whole.
    pub fn own(&self, mix: &Mix, samples: Range<usize>) -> Zeroizing<Vec<i16>> {
        let mut pcm = mix.side(Side::Room, samples.clone());
        if self.no_echo || self.heard.is_empty() {
            return pcm;
        }
        let frame = |sample: usize| (mix.base() + sample as i64 - self.from) / FRAME as i64;
        let known = self.heard.len();
        let last = (frame(samples.end).max(0) as usize + 1).min(known);
        let first = (frame(samples.start).max(0) as usize).min(last);
        let before = first.saturating_sub(SECTION / 10);
        if last == before {
            return pcm;
        }
        let (mut keep, _) = self.judge(before..last);
        echo::fill(&mut keep, false, SHORTEST);
        echo::fill(&mut keep, true, PAUSE);
        let kept = keep.clone();
        for (i, _) in kept.iter().enumerate().filter(|(_, kept)| **kept) {
            let end = (i + AROUND + 1).min(keep.len());
            keep[i.saturating_sub(AROUND)..end].fill(true);
        }
        for (i, sample) in pcm.iter_mut().enumerate() {
            // What has not been judged yet is taken like the frame before.
            let at = frame(samples.start + i).clamp(before as i64, last as i64 - 1);
            if !keep.get(at as usize - before).copied().unwrap_or(true) {
                *sample = 0;
            }
        }
        pcm
    }

    /// Whether the computer played a voice in these samples of `mix` for long
    /// enough to have said something.
    pub fn call_speaks(&self, mix: &Mix, samples: Range<usize>) -> bool {
        let at = |sample: usize| {
            let frame = (mix.base() + sample as i64 - self.from) / FRAME as i64;
            (frame.max(0) as usize).min(self.heard.len())
        };
        let moments = self.moments(at(samples.start)..at(samples.end));
        moments.iter().filter(|m| m.call).count() >= A_REPLY
    }

    /// For speech too quiet or too short to follow.
    fn louder(&self, range: Range<usize>) -> Option<Side> {
        let loudest = |side: &[Loudness]| {
            let all = side[range.clone()].iter().flatten().copied();
            all.fold(FLOOR, f32::max)
        };
        let (room, call) = (loudest(&self.heard), loudest(&self.played));
        if call > QUIETEST_DB {
            Some(Side::Call)
        } else {
            (room > FLOOR).then_some(Side::Room)
        }
    }

    /// The best frame to cut in, counted from the start of `between`.
    fn quietest(&self, first: usize, between: Range<usize>) -> usize {
        let power = |db: &Loudness| db.iter().map(|b| 10f32.powf(b / 10.0)).sum::<f32>();
        let loudness: Vec<f32> = between
            .map(|i| power(&self.heard[first + i]) + power(&self.played[first + i]))
            .collect();
        let least = loudness.iter().copied().fold(f32::MAX, f32::min);
        // In the middle of the silence rather than at a word.
        let quiet: Vec<usize> = (0..loudness.len())
            .filter(|&i| loudness[i] <= 2.0 * least)
            .collect();
        quiet.get(quiet.len() / 2).copied().unwrap_or(0)
    }
}

fn is_voice(sound: &Loudness, background: &Loudness) -> bool {
    let bands = sound.iter().zip(background);
    let above = bands.filter(|(s, b)| **s > (**b + ABOVE_DB).max(QUIETEST_DB));
    above.count() >= LEAST_BANDS
}

/// What is heard when nobody speaks: the loudness of the quietest tenth.
fn background(sound: &[Loudness]) -> Loudness {
    // Nothing at all is a pause or a device that delivers nothing.
    let real: Vec<&Loudness> = sound
        .iter()
        .filter(|l| l.iter().any(|b| *b > FLOOR))
        .collect();
    if real.is_empty() {
        return [FLOOR; BANDS.len()];
    }
    std::array::from_fn(|b| {
        let mut band: Vec<f32> = real.iter().map(|l| l[b]).collect();
        let tenth = band.len() / 10;
        let (_, value, _) = band.select_nth_unstable_by(tenth, f32::total_cmp);
        value.min(LOUDEST_BACKGROUND_DB)
    })
}

/// The side that speaks first, and the frames between it and the other side
/// if that one takes over. A word thrown in by the other side changes nothing.
/// While both speak, it is the person at the Mac who is followed: their words
/// are only clear in the microphones, and the computer's sound is still there
/// to be read by itself.
fn follow(moments: &[Moment]) -> (Option<Side>, Option<Range<usize>>) {
    let mut now: Option<Side> = None;
    let (mut spoken, mut last) = (0, 0);
    let (mut reply, mut reply_from, mut quiet) = (0, 0, 0);
    let between = |last: usize, reply: usize| {
        // Without a moment of silence, a little of both sides to choose from.
        let from = (last + 1).min(reply.saturating_sub(3));
        from..(reply + 1).min(moments.len())
    };
    for (i, m) in moments.iter().enumerate() {
        let side = match (m.room, m.call) {
            (false, false) => {
                quiet += 1;
                if reply >= A_WORD && quiet >= AFTER_A_WORD {
                    return (now, Some(between(last, reply_from)));
                }
                continue;
            }
            (true, _) => Side::Room,
            (false, true) => Side::Call,
        };
        quiet = 0;
        if now.is_none_or(|n| n == side) {
            now = Some(side);
            spoken += 1;
            reply = 0;
            last = i;
            continue;
        }
        if reply == 0 {
            reply_from = i;
        }
        reply += 1;
        if spoken < A_WORD && reply >= A_WORD {
            // What came before was a noise, or the end of the last line.
            now = Some(side);
            (spoken, reply, last) = (reply, 0, i);
        } else if reply >= A_REPLY {
            return (now, Some(between(last, reply_from)));
        }
    }
    (now, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::echo::tests::{in_a_room, pcm, voice};
    use crate::reader::ms_to_samples;

    const BOTH: [Side; 2] = [Side::Room, Side::Call];
    const YOU: Option<Side> = Some(Side::Room);
    const OTHERS: Option<Side> = Some(Side::Call);

    /// Lines as the preview would end them, as (side, start, end) in tenths of
    /// a second. Audio arrives in pieces, as it does from a microphone.
    fn lines(room: &[i16], call: &[i16]) -> Vec<(Option<Side>, usize, usize)> {
        let (mut mix, mut sides) = (Mix::new(), Sides::new());
        let mut out = vec![];
        for (i, (r, c)) in room.chunks(1600).zip(call.chunks(1600)).enumerate() {
            mix.add(0, &BOTH, i as i64 * 100_000, r);
            mix.add(1, &BOTH, i as i64 * 100_000, c);
            let ready = ms_to_samples(mix.ready_ms());
            sides.listen(&mix, ready);
            let turn = sides.turn(&mix, 0..ready);
            if let Some(change) = turn.change {
                let start = mix.base() as usize / 1600;
                mix.consume((change / 16) as i64);
                out.push((turn.side, start, mix.base() as usize / 1600));
            }
        }
        let ready = ms_to_samples(mix.ready_ms());
        let last = sides.turn(&mix, 0..ready).side;
        out.push((last, mix.base() as usize / 1600, room.len() / 1600));
        out
    }

    fn sides_of(lines: &[(Option<Side>, usize, usize)]) -> Vec<Option<Side>> {
        lines.iter().map(|l| l.0).collect()
    }

    fn assert_near(at: usize, tenths: usize) {
        assert!(at.abs_diff(tenths) <= 4, "{at} is not near {tenths}");
    }

    #[test]
    fn sides_that_take_turns_get_lines_of_their_own() {
        let friend = voice(7, 24, |s| s % 8 < 4);
        let me = voice(99, 24, |s| s % 8 >= 4);
        let found = lines(&pcm(&[&me]), &pcm(&[&friend]));
        assert_eq!(
            sides_of(&found),
            [OTHERS, YOU, OTHERS, YOU, OTHERS, YOU],
            "{found:?}"
        );
        for (i, line) in found.iter().enumerate() {
            assert_near(line.1, i * 40);
        }
    }

    #[test]
    fn the_call_heard_through_loudspeakers_is_not_the_person_at_the_mac() {
        for (delay, gain) in [(60, 0.25), (120, 0.6), (250, 0.1)] {
            let friend = voice(7, 32, |s| s % 16 < 10);
            let me = voice(99, 32, |s| s % 16 >= 10);
            let room = pcm(&[&me, &in_a_room(&friend, delay, gain)]);
            let found = lines(&room, &pcm(&[&friend]));
            assert_eq!(
                sides_of(&found),
                [OTHERS, YOU, OTHERS, YOU],
                "{delay} ms, {gain}: {found:?}"
            );
            for (line, at) in found.iter().zip([0, 100, 160, 260]) {
                assert_near(line.1, at);
            }
        }
    }

    #[test]
    fn a_word_thrown_in_does_not_end_a_line() {
        let friend = voice(7, 16, |_| true);
        // In a short pause of the friend.
        let mut me = vec![0.0; friend.len()];
        let mut call = pcm(&[&friend]);
        call[ms_to_samples(12_000)..ms_to_samples(12_350)].fill(0);
        let word = voice(5, 1, |_| true);
        me[ms_to_samples(12_050)..ms_to_samples(12_300)]
            .copy_from_slice(&word[..ms_to_samples(250)]);
        let found = lines(&pcm(&[&me]), &call);
        assert_eq!(sides_of(&found), [OTHERS], "{found:?}");
    }

    #[test]
    fn whoever_talks_at_the_mac_while_the_computer_plays_gets_a_line_of_their_own() {
        let friend = voice(7, 16, |_| true);
        let me = voice(99, 16, |s| (6..9).contains(&s));
        let found = lines(&pcm(&[&me]), &pcm(&[&friend]));
        assert_eq!(sides_of(&found), [OTHERS, YOU, OTHERS], "{found:?}");
        assert_near(found[1].1, 60);
        assert_near(found[1].2, 90);
    }

    #[test]
    fn with_headphones_somebody_who_talks_over_a_video_from_the_start_is_heard() {
        let video = voice(7, 20, |_| true);
        let me = voice(3, 20, |s| s % 4 < 2);
        let found = lines(&pcm(&[&me]), &pcm(&[&video]));
        for at in [40, 80, 120, 160] {
            let mine = found.iter().find(|l| l.0 == YOU && l.1.abs_diff(at) <= 4);
            assert!(mine.is_some(), "nothing of mine at {at}: {found:?}");
        }
    }

    #[test]
    fn a_video_on_loudspeakers_is_not_the_person_who_talked_over_it_from_the_start() {
        let video = voice(7, 30, |_| true);
        // Without a breath, so that the loudspeakers cannot be measured yet.
        let me = voice(99, 30, |s| s < 8);
        let room = pcm(&[&me, &in_a_room(&video, 60, 0.25)]);
        let found = lines(&room, &pcm(&[&video]));
        assert_eq!(found.last().unwrap().0, OTHERS, "{found:?}");
        for line in found.iter().filter(|l| l.0 == YOU) {
            assert!(line.2 <= 90, "the video alone is not mine: {found:?}");
        }
    }

    /// Share of the seconds' energy that is left.
    fn left(before: &[i16], after: &[i16], seconds: impl Iterator<Item = usize>) -> f64 {
        let (mut a, mut b) = (0.0, 0.0);
        for i in seconds.flat_map(|s| s * 16_000..(s + 1) * 16_000) {
            b += f64::from(before[i]).powi(2);
            a += f64::from(after[i]).powi(2);
        }
        a / b.max(1.0)
    }

    #[test]
    fn the_microphones_alone_are_silent_where_they_heard_only_the_loudspeakers() {
        let video = voice(7, 30, |_| true);
        let me = voice(99, 30, |s| s % 10 >= 7);
        let room = pcm(&[&me, &in_a_room(&video, 120, 0.12)]);
        let call = pcm(&[&video]);
        let (mut mix, mut sides) = (Mix::new(), Sides::new());
        for (i, (r, c)) in room.chunks(1600).zip(call.chunks(1600)).enumerate() {
            mix.add(0, &BOTH, i as i64 * 100_000, r);
            mix.add(1, &BOTH, i as i64 * 100_000, c);
            sides.listen(&mix, ms_to_samples(mix.ready_ms()));
        }
        let own = sides.own(&mix, 0..room.len());
        assert_eq!(own.len(), room.len());
        // Once the loudspeakers have been measured.
        let echo = left(&room, &own, (11..30).filter(|s| (1..6).contains(&(s % 10))));
        let mine = left(&room, &own, (11..30).filter(|s| s % 10 >= 8));
        assert!(echo < 0.15, "{echo}");
        assert!(mine > 0.85, "{mine}");
        // With headphones nothing is taken away.
        let (mut mix, mut sides) = (Mix::new(), Sides::new());
        let alone = pcm(&[&me]);
        for (i, (r, c)) in alone.chunks(1600).zip(call.chunks(1600)).enumerate() {
            mix.add(0, &BOTH, i as i64 * 100_000, r);
            mix.add(1, &BOTH, i as i64 * 100_000, c);
            sides.listen(&mix, ms_to_samples(mix.ready_ms()));
        }
        let own = sides.own(&mix, 0..alone.len());
        let mine = left(&alone, &own, (11..30).filter(|s| s % 10 >= 7));
        assert!(mine > 0.99, "{mine}");
    }

    #[test]
    fn a_one_word_reply_has_a_line_of_its_own() {
        let friend = voice(7, 6, |s| s < 3);
        let mut me = vec![0.0; friend.len()];
        let word = voice(5, 1, |_| true);
        let at = ms_to_samples(3_300);
        me[at..at + ms_to_samples(350)].copy_from_slice(&word[..ms_to_samples(350)]);
        let found = lines(&pcm(&[&me]), &pcm(&[&friend]));
        assert_eq!(sides_of(&found), [OTHERS, YOU], "{found:?}");
        assert_near(found[1].1, 31);
    }

    #[test]
    fn a_noisy_or_silent_microphone_says_nothing() {
        let friend = voice(7, 20, |s| s % 5 < 4);
        let call = pcm(&[&friend]);
        assert_eq!(sides_of(&lines(&vec![0; call.len()], &call)), [OTHERS]);
        // A steady fan.
        let mut state = 1u32;
        let fan: Vec<i16> = (0..call.len())
            .map(|_| {
                state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (state >> 16) as i16 / 64
            })
            .collect();
        let found = lines(&fan, &call);
        assert_eq!(sides_of(&found), [OTHERS], "{found:?}");
    }

    #[test]
    fn a_silent_call_leaves_everything_to_the_microphone() {
        let me = pcm(&[&voice(3, 10, |s| s % 3 < 2)]);
        assert_eq!(sides_of(&lines(&me, &vec![0; me.len()])), [YOU]);
    }
}
