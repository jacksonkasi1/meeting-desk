//! Turns arriving audio into lines.
//!
//! Where a microphone and the computer's sound are both recorded, a line is
//! written from the sound of its own side, never from both added together:
//! the computer's sound is far louder and would cover the person at the Mac.
//! One line is open at a time, and that person comes first. What the computer
//! played under their words is read afterwards by a model of this Mac. A
//! service is not given it: it hears one sound at the pace of speech, and a
//! second call at the same time could use the person's allowance twice or be
//! refused. The finished transcript adds it, see `kept::missed`.

use super::kept::Kept;
use super::language::Languages;
use super::mix::Mix;
use super::page::Lines;
use super::parts;
use super::sides::{Sides, Turn};
use super::speakers::{Speakers, Spoken};
use super::tee::Heard;
use super::Room;
use crate::reader::{ms_to_samples, samples_to_ms};
use crate::speakers::Side;
use crate::{align, legible, windows};
use md_types::*;
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};
use zeroize::{Zeroize, Zeroizing};

/// Silence that ends a sentence.
const PAUSE_MS: i64 = 600;
/// The words of a service that follows speech arrive about a second after it.
/// Its line stays open for them, unless somebody speaks again.
const SERVICE_PAUSE_MS: i64 = 1100;
/// How often such a service is given sound, and its words are shown.
pub const FLOW: Duration = Duration::from_millis(50);
/// Longest stretch shown as one line.
pub const LINE_MS: i64 = 15_000;
const LEAST_MS: i64 = 500;
/// Speech needed before a new sentence first appears.
const FIRST_MS: i64 = 700;
/// New speech needed before an unfinished sentence is shown again. A slower
/// model waits for twice the time it needs.
const REFRESH_MS: i64 = 400;
/// A model that answers within this may start a sentence sooner.
const INSTANT: Duration = Duration::from_millis(250);
const INSTANT_FIRST_MS: i64 = 500;
/// With less silence than this between two lines, the same person goes on.
const GOES_ON_MS: i64 = 400;
/// Nobody asks who spoke while more than this waits to be written.
const BUSY_MS: i64 = 15_000;

pub struct Models<'a> {
    pub vad: &'a mut dyn VoiceActivityProvider,
    pub speech: &'a mut dyn SpeechToTextProvider,
    pub room: &'a dyn Room,
}

impl Models<'_> {
    /// Loads both. Unlike `load`, this can be cancelled, so stopping a
    /// recording never waits for a large model.
    pub fn warm_up(&mut self, options: &TranscribeOptions, cancel: &CancelToken) -> Result<()> {
        let silence = [0; SAMPLE_RATE as usize];
        if self.speech.may_repeat() {
            self.vad.detect(&silence, cancel)?;
            self.speech.transcribe(&silence, options, cancel)?;
            return Ok(());
        }
        // A service takes over a second to connect and needs nothing of this
        // Mac for it, so it does not wait until speech detection is loaded.
        let (vad, speech) = (&mut *self.vad, &mut *self.speech);
        std::thread::scope(|scope| {
            let service = scope.spawn(|| speech.transcribe(&silence, options, cancel));
            let found = vad.detect(&silence, cancel);
            let fault = || AppError::internal("The speech model could not be started.");
            let connected = service.join().map_err(|_| fault())?;
            found?;
            connected.map(|_| ())
        })
    }
}

pub struct Listener {
    pub mix: Mix,
    pub group: usize,
    pub language: Languages,
    /// Nothing more is coming for now, so what there is becomes final.
    pub settle: bool,
    pub last_heard: Instant,
    /// Whether unfinished lines are shown.
    pub drafts: bool,
    /// Where the last speech ended, or listening began, and up to where the
    /// sound was searched for speech, both in ms.
    searched: Option<(i64, i64)>,
    /// What each track of the group holds.
    tracks: Arc<[Side]>,
    sides: Sides,
    speakers: Speakers,
    /// The other side has said something, so this is a call. The computer's
    /// sound is also recorded in meetings where it plays nothing.
    call: bool,
    /// Lines from the microphones before that.
    before_call: Vec<u32>,
    line: u32,
    /// The last line with words, its side and where its speech ended.
    previous: Option<(u32, Option<Side>, i64)>,
    /// The last line that ended, whose last word may not be complete.
    ended: Option<u32>,
    /// Sound of this line that a service was given with the line before, in
    /// ms. Heard twice, its words would come twice.
    given_ms: i64,
    /// Whose sound that was. The other side's has not been heard at all.
    given_of: Option<Side>,
    /// Audio already covered by the unfinished line on screen.
    shown_ms: i64,
    /// How much of the unfinished line the model has been given, if it is one
    /// that follows speech.
    followed_ms: Option<i64>,
    /// From where it was given. A service counts from there what it has, so
    /// the line must not begin elsewhere once its speech is searched again.
    begun_ms: Option<i64>,
    /// Where the line that is followed began, and its side.
    open: Option<(i64, Option<Side>)>,
    /// Whose sound it is given.
    open_sound: Option<Side>,
    /// When sound was last passed on without looking for speech.
    flowed: Instant,
    /// False while this line has to be read as a whole each time: the model
    /// cannot follow speech, or somebody else uses it too.
    follows: bool,
    /// What it wrote for that line so far.
    draft: Zeroizing<String>,
    last_cost: Duration,
}

impl Listener {
    pub fn new(speakers: Speakers) -> Self {
        Self {
            mix: Mix::new(),
            group: 0,
            language: Languages::default(),
            settle: false,
            last_heard: Instant::now(),
            drafts: true,
            searched: None,
            tracks: Arc::new([]),
            sides: Sides::new(),
            speakers,
            call: false,
            before_call: vec![],
            line: 0,
            previous: None,
            ended: None,
            given_ms: 0,
            given_of: None,
            shown_ms: 0,
            followed_ms: None,
            begun_ms: None,
            open: None,
            open_sound: None,
            flowed: Instant::now(),
            follows: true,
            draft: Zeroizing::default(),
            last_cost: Duration::ZERO,
        }
    }

    /// How long nobody has spoken.
    pub fn silence_ms(&self) -> i64 {
        self.searched.map_or(0, |(spoke, until)| until - spoke)
    }

    /// Hears what follows, also after a gap or from other microphones.
    pub fn follow(
        &mut self,
        heard: &Heard,
        models: &mut Models,
        page: &dyn Lines,
        cancel: &CancelToken,
    ) -> Result<()> {
        if heard.group > self.group || self.mix.is_after_gap(heard.start_us) {
            self.settle = true;
            self.step(models, page, cancel)?;
            self.restart();
        }
        self.hear(heard);
        Ok(())
    }

    pub fn hear(&mut self, heard: &Heard) {
        self.last_heard = Instant::now();
        if self.group != heard.group || self.tracks.is_empty() {
            if self.group != heard.group {
                // Another microphone hears the room differently.
                self.sides = Sides::new();
                self.before_call.clear();
            }
            self.group = heard.group;
            self.tracks = heard.sides.clone();
        }
        self.mix
            .add(heard.track, &heard.sides, heard.start_us, &heard.samples);
    }

    /// Brings what was heard to its end, once no more is coming.
    pub fn end(
        &mut self,
        models: &mut Models,
        page: &dyn Lines,
        cancel: &CancelToken,
    ) -> Result<()> {
        self.mix.end();
        self.settle = true;
        loop {
            let before = self.mix.ready_ms();
            self.step(models, page, cancel)?;
            if self.mix.ready_ms() >= before {
                return Ok(());
            }
        }
    }

    /// Carries on after a gap without keeping silence for it in memory.
    pub fn restart(&mut self) {
        self.mix = Mix::new();
        self.sides.restart();
        self.previous = None;
        self.given_ms = 0;
        self.next_line();
        self.settle = false;
    }

    fn next_line(&mut self) {
        self.line += parts::MOST;
        self.shown_ms = 0;
        self.followed_ms = None;
        self.begun_ms = None;
        self.open = None;
        self.follows = true;
        self.language.line = None;
    }

    /// Passes on new sound of an open line at once, and shows the words that
    /// have come, without looking for speech first. Only for a service that
    /// follows speech: the models of this Mac would be kept too busy.
    pub fn flow(
        &mut self,
        models: &mut Models,
        page: &dyn Lines,
        cancel: &CancelToken,
    ) -> Result<()> {
        if self.flowed.elapsed() < FLOW || models.speech.may_repeat() || !models.room.alone() {
            return Ok(());
        }
        self.flowed = Instant::now();
        self.add_rest(models, page);
        let (Some(from), Some((start_ms, side))) = (self.followed_ms, self.open) else {
            return Ok(());
        };
        let end = self.mix.ready_ms().min(windows::MAX_WINDOW_MS).max(from);
        if self.both() {
            self.sides.listen(&self.mix, ms_to_samples(end));
        }
        let new = self.sound(self.open_sound, ms_to_samples(from)..ms_to_samples(end));
        let options = self.language.options();
        if let Some(text) = models.speech.listen(&new, &options, false, cancel)? {
            self.followed_ms = Some(end);
            self.show_draft(text.trim(), start_ms, end, side, page);
        }
        Ok(())
    }

    fn show_draft(
        &mut self,
        text: &str,
        start_ms: i64,
        end: i64,
        side: Option<Side>,
        page: &dyn Lines,
    ) {
        if self.shown_ms > 0 || !text.is_empty() {
            self.draft = Zeroizing::new(text.to_owned());
            self.show(start_ms, text.to_owned(), false, side, page);
            self.shown_ms = end;
        }
    }

    /// Waits for what a service may still send for a line that has ended.
    pub fn last_words(
        &mut self,
        models: &mut Models,
        page: &dyn Lines,
        cancel: &CancelToken,
    ) -> Result<()> {
        if !models.speech.may_repeat() && models.room.alone() {
            models.speech.finish_words(cancel)?;
            self.add_rest(models, page);
        }
        Ok(())
    }

    /// Puts a word that came late where it belongs.
    fn add_rest(&self, models: &mut Models, page: &dyn Lines) {
        if let Some(rest) = models.speech.rest_of_line() {
            // It is nobody else's word while nobody else uses the model.
            if let Some(line) = self.ended.filter(|_| models.room.alone()) {
                page.rest(line, &rest);
            }
        }
    }

    pub fn step(
        &mut self,
        models: &mut Models,
        page: &dyn Lines,
        cancel: &CancelToken,
    ) -> Result<()> {
        // Another line may already be waiting behind a change of side.
        while self.line(models, page, cancel)? {}
        Ok(())
    }

    /// True when a line ended and more may already be waiting behind it.
    fn line(
        &mut self,
        models: &mut Models,
        page: &dyn Lines,
        cancel: &CancelToken,
    ) -> Result<bool> {
        self.add_rest(models, page);
        let mut total = self.mix.ready_ms().min(windows::MAX_WINDOW_MS);
        if total < LEAST_MS {
            return Ok(false);
        }
        let mut turn = self.turn(total);
        let all = 0..ms_to_samples(total);
        let mut pcm = self.sound(turn.sound, all.clone());
        let mut spans = models.vad.detect(&pcm, cancel)?;
        if let (true, Some(silent)) = (spans.is_empty(), turn.sound) {
            // Music, or a noise at the Mac, is nobody's turn. It does not
            // keep the words of the other side waiting.
            let other = Some(other(silent));
            let theirs = self.sound(other, all);
            let found = models.vad.detect(&theirs, cancel)?;
            if !found.is_empty() {
                (pcm, spans) = (theirs, found);
                turn = Turn {
                    side: other,
                    sound: other,
                    change: None,
                };
            }
        }
        if self.open.is_some() && self.open_sound != turn.sound {
            self.begin_anew(models, page);
        }
        if self.given_of != turn.sound {
            (self.given_ms, self.given_of) = (0, turn.sound);
        }
        let from = self.mix.start_ms();
        let spoke = spans.last().map(|s| from + s.end_ms);
        let before = self.searched.map_or(from, |s| s.0);
        self.searched = Some((spoke.unwrap_or(before), from + total));
        // Only in front of speech: a change may lie in what is not speech.
        let mut change = turn.change.map(samples_to_ms);
        if let (Some(cut), Some(side)) = (change, turn.sound) {
            let goes_on = spans.iter().any(|s| s.end_ms > cut);
            let after = ms_to_samples(cut)..ms_to_samples(total);
            // Or of the one who has answered, heard in their own sound.
            if !goes_on && !self.speaks(Some(other(side)), after, models, cancel)? {
                change = None;
            }
        }
        // A pause that passed while the model was busy. With much waiting,
        // fewer and longer lines are quicker.
        let missed = first_pause(&spans).filter(|_| total <= LINE_MS);
        let more = change.is_some() || missed.is_some();
        if let Some(cut) = change.into_iter().chain(missed).min() {
            total = cut;
            pcm.truncate(ms_to_samples(total));
            spans.retain(|s| s.start_ms < total);
            spans
                .iter_mut()
                .for_each(|s| s.end_ms = s.end_ms.min(total));
        }
        let (Some(first), Some(last)) = (spans.first(), spans.last()) else {
            // Keep a little in case a word is just starting.
            let past = if more { total } else { total - LEAST_MS };
            self.given_ms = (self.followed_ms.unwrap_or(self.given_ms) - past).max(0);
            self.mix.consume(past);
            self.shown_ms = 0;
            self.followed_ms = None;
            self.begun_ms = None;
            self.open = None;
            return Ok(more);
        };
        let service_follows = self.followed_ms.is_some() && !models.speech.may_repeat();
        let pause = if service_follows {
            SERVICE_PAUSE_MS
        } else {
            PAUSE_MS
        };
        let paused = total - last.end_ms >= pause;
        let settled = paused || more || total >= LINE_MS || self.settle;
        let end = match (paused, settled) {
            (true, _) => (last.end_ms + 200).min(total),
            (false, true) if more => total,
            (false, true) => samples_to_ms(windows::stretch_end(&spans, &pcm)),
            (false, false) => total,
        };
        let start = (first.start_ms - 200).max(self.given_ms).clamp(0, end);
        let begun = self.begun_ms.filter(|_| service_follows);
        let start = begun.map_or(start, |begun| begun.min(end));
        // A service hears only at the pace of speech, so it is not kept waiting.
        if !settled && !self.drafts && models.speech.may_repeat() {
            return Ok(false);
        }
        if !settled && self.follows && models.room.alone() {
            let from = self.followed_ms.unwrap_or(start);
            if end <= from {
                return Ok(false);
            }
            let new = &pcm[ms_to_samples(from)..ms_to_samples(end)];
            let new_line = self.followed_ms.is_none();
            let options = self.language.options();
            let line = models.speech.listen(new, &options, new_line, cancel)?;
            // Whoever came in between has taken the line's beginning away.
            if let Some(text) = line.filter(|_| models.room.alone()) {
                self.begun_ms.get_or_insert(from);
                self.followed_ms = Some(end);
                self.open = Some((first.start_ms, turn.side));
                self.open_sound = turn.sound;
                self.show_draft(text.trim(), first.start_ms, end, turn.side, page);
                return Ok(false);
            }
        }
        if !settled {
            self.follows = false;
            if !models.speech.may_repeat() {
                return Ok(false);
            }
        }
        // An unfinished sentence is only shown while there is time for it.
        let instant = !self.last_cost.is_zero() && self.last_cost < INSTANT;
        let refresh = if self.shown_ms == 0 {
            if instant {
                INSTANT_FIRST_MS
            } else {
                FIRST_MS
            }
        } else {
            REFRESH_MS.max(2 * self.last_cost.as_millis() as i64)
        };
        if !settled && end - self.shown_ms.max(start) < refresh {
            return Ok(false);
        }
        let phrase = &pcm[ms_to_samples(start)..ms_to_samples(end)];
        let (mut text, said) = self.read(phrase, !settled, models, cancel)?;
        if self.settle && !text.is_empty() {
            // Nothing follows that this would hold up.
            models.speech.finish_words(cancel)?;
            text.push_str(&models.speech.rest_of_line().unwrap_or_default());
        }
        let known = self.shown_ms > 0;
        // A draft that went on into the next line's words is not this one.
        let whole = self.shown_ms <= total;
        if text.is_empty() && known && self.followed_ms.is_some() && whole {
            // Words that were read once are not taken away again.
            text = self.draft.to_string();
        }
        let has_words = !text.is_empty();
        if settled && has_words {
            page.said(Kept {
                start_ms: self.mix.start_ms() + first.start_ms,
                end_ms: self.mix.start_ms() + end,
                text: text.clone(),
                computer: turn.side == Some(Side::Call),
            });
        }
        if known || has_words {
            self.show(first.start_ms, text, settled, turn.side, page);
        }
        if !settled {
            self.shown_ms = end;
            return Ok(false);
        }
        if has_words {
            self.settled(&spans, start..end, self.words(said), turn.side, page);
        }
        self.ended = Some(self.line);
        let given = self.followed_ms.filter(|_| !models.speech.may_repeat());
        let given = given.map_or(0, |given| given - end).max(0);
        self.next_line();
        if turn.sound == Some(Side::Room) && models.speech.may_repeat() {
            self.under(0..end, models, page, cancel)?;
        }
        self.mix.consume(end);
        self.given_ms = given;
        Ok(more)
    }

    /// The words of one stretch of sound.
    fn read(
        &mut self,
        phrase: &[i16],
        draft: bool,
        models: &mut Models,
        cancel: &CancelToken,
    ) -> Result<(String, Vec<SpeechSegment>)> {
        let began = Instant::now();
        let mut options = self.language.of_line(phrase, models.speech, cancel)?;
        options.draft = draft;
        let said = models.speech.transcribe(phrase, &options, cancel)?;
        self.last_cost = began.elapsed();
        let mut said = legible::readable(said, &models.speech.descriptor().id);
        said.retain(|s| !align::is_noise(s));
        let length = said.iter().map(|s| s.text.len() + 1).sum();
        let mut text = String::with_capacity(length);
        for s in &said {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(s.text.trim());
        }
        Ok((text, said))
    }

    /// What the computer played while the person at the Mac spoke, in these
    /// ms of what waits: a line of its own, read once. It costs a second
    /// reading only while both sides really speak.
    fn under(
        &mut self,
        line: Range<i64>,
        models: &mut Models,
        page: &dyn Lines,
        cancel: &CancelToken,
    ) -> Result<()> {
        let samples = ms_to_samples(line.start)..ms_to_samples(line.end);
        if !self.sides.call_speaks(&self.mix, samples.clone()) {
            return Ok(());
        }
        let pcm = self.mix.side(Side::Call, samples);
        let mut spans = models.vad.detect(&pcm, cancel)?;
        let (Some(first), Some(last)) = (spans.first().copied(), spans.last().copied()) else {
            return Ok(());
        };
        let from = (first.start_ms - 200).max(0);
        let to = (last.end_ms + 200).min(line.end - line.start).max(from);
        let phrase = &pcm[ms_to_samples(from)..ms_to_samples(to)];
        let (text, said) = self.read(phrase, false, models, cancel)?;
        if text.is_empty() {
            return Ok(());
        }
        for s in &mut spans {
            (s.start_ms, s.end_ms) = (s.start_ms + line.start, s.end_ms + line.start);
        }
        let (start, from, to) = (
            first.start_ms + line.start,
            from + line.start,
            to + line.start,
        );
        page.said(Kept {
            start_ms: self.mix.start_ms() + start,
            end_ms: self.mix.start_ms() + to,
            text: text.clone(),
            computer: true,
        });
        self.show(start, text, true, Some(Side::Call), page);
        // The person at the Mac may go on with their own next line.
        let before = self.previous;
        self.settled(&spans, from..to, self.words(said), Some(Side::Call), page);
        self.previous = before;
        self.next_line();
        Ok(())
    }

    fn both(&self) -> bool {
        self.tracks.contains(&Side::Room) && self.tracks.contains(&Side::Call)
    }

    /// What speech detection and the model are given for a line of this side:
    /// its own sound. All of it where nothing tells the sides apart.
    fn sound(&self, side: Option<Side>, samples: Range<usize>) -> Zeroizing<Vec<i16>> {
        match side.filter(|_| self.both()) {
            Some(Side::Room) => self.sides.own(&self.mix, samples),
            Some(Side::Call) => self.mix.side(Side::Call, samples),
            None => self.mix.all(samples),
        }
    }

    /// Whether somebody speaks in this sound.
    fn speaks(
        &self,
        side: Option<Side>,
        samples: Range<usize>,
        models: &mut Models,
        cancel: &CancelToken,
    ) -> Result<bool> {
        let pcm = self.sound(side, samples);
        Ok(!models.vad.detect(&pcm, cancel)?.is_empty())
    }

    /// The line that is followed turned out to be the other side's, so it is
    /// begun again with their sound. What was written of it is taken away.
    fn begin_anew(&mut self, models: &mut Models, page: &dyn Lines) {
        if models.room.alone() {
            models.speech.forget_words();
        }
        if let Some((start_ms, side)) = self.open.filter(|_| self.shown_ms > 0) {
            self.show(start_ms, String::new(), false, side, page);
        }
        self.draft = Zeroizing::default();
        self.given_ms = 0;
        self.shown_ms = 0;
        self.followed_ms = None;
        self.begun_ms = None;
        self.open = None;
    }

    /// Who speaks first in what is waiting, and until when.
    fn turn(&mut self, total: i64) -> Turn {
        let has = |side| self.tracks.contains(&side);
        if !(has(Side::Room) && has(Side::Call)) {
            // Microphones alone are not a side of anything.
            let side = has(Side::Call).then_some(Side::Call);
            return Turn {
                side,
                sound: None,
                change: None,
            };
        }
        let ready = ms_to_samples(total);
        self.sides.listen(&self.mix, ready);
        self.sides.turn(&self.mix, 0..ready)
    }

    /// After a line has its final words.
    fn settled(
        &mut self,
        spans: &[Span],
        shown: std::ops::Range<i64>,
        words: Vec<Word>,
        side: Option<Side>,
        page: &dyn Lines,
    ) {
        let both = self.tracks.contains(&Side::Call);
        if side == Some(Side::Call) && !self.call {
            self.call = true;
            let yours = std::mem::take(&mut self.before_call);
            page.yours(&yours);
            self.speakers.are_yours(yours);
        }
        let speech = |s: &Span| (s.start_ms.max(shown.start), s.end_ms.min(shown.end));
        let speech: Vec<_> = spans.iter().map(speech).filter(|(a, b)| b > a).collect();
        let (from, to) = (
            speech.first().map_or(shown.start, |s| s.0) + self.mix.start_ms(),
            speech.last().map_or(shown.end, |s| s.1) + self.mix.start_ms(),
        );
        let goes_on = self
            .previous
            .filter(|(_, before, ended)| *before == side && from - ended < GOES_ON_MS)
            .map(|p| p.0);
        self.previous = Some((self.line, side, to));
        if side == Some(Side::Room) && both {
            if self.call {
                // The person at the Mac is known without comparing voices.
                return;
            }
            self.before_call.push(self.line);
        }
        let side = side.unwrap_or(Side::Room);
        if !self.speakers.listens() || self.mix.ready_ms() - shown.end > BUSY_MS {
            return;
        }
        let start = ms_to_samples(shown.start);
        let mut pcm = self.mix.side(side, start..ms_to_samples(shown.end));
        let mut quiet = 0;
        for (a, b) in speech {
            pcm[quiet..ms_to_samples(a) - start].fill(0);
            quiet = ms_to_samples(b) - start;
        }
        pcm[quiet..].fill(0);
        self.speakers.said(Spoken {
            line: self.line,
            side,
            goes_on,
            start_ms: self.mix.start_ms() + shown.start,
            pcm,
            words,
        });
    }

    /// Wanted only to divide a line among those who spoke.
    fn words(&self, mut said: Vec<SpeechSegment>) -> Vec<Word> {
        if self.speakers.listens() {
            return words(said);
        }
        for s in &mut said {
            s.text.zeroize();
            s.words.iter_mut().for_each(|w| w.text.zeroize());
        }
        vec![]
    }

    fn show(
        &self,
        start_ms: i64,
        text: String,
        settled: bool,
        side: Option<Side>,
        page: &dyn Lines,
    ) {
        page.line(LiveLine {
            id: self.line,
            start_ms: self.mix.start_ms() + start_ms,
            text,
            settled,
            speaker: match side {
                Some(Side::Call) => Some(LiveSpeaker::Others),
                Some(Side::Room) if self.call => Some(LiveSpeaker::You),
                _ => None,
            },
        });
    }
}

fn other(side: Side) -> Side {
    match side {
        Side::Room => Side::Call,
        Side::Call => Side::Room,
    }
}

/// Where the first pause between two stretches of speech is long enough.
fn first_pause(spans: &[Span]) -> Option<i64> {
    let pause = |w: &&[Span]| w[1].start_ms - w[0].end_ms >= PAUSE_MS;
    let w = spans.windows(2).find(pause)?;
    Some(w[0].end_ms + PAUSE_MS)
}

/// The words of a line, if every piece of it has them.
fn words(said: Vec<SpeechSegment>) -> Vec<Word> {
    if said.iter().any(|s| s.words.is_empty()) {
        return vec![];
    }
    let mut out = vec![];
    for mut segment in said {
        // Pieces of a line are written with a space between them.
        if let Some(first) = segment.words.first_mut() {
            first.text = format!(" {}", first.text.trim_start());
        }
        out.extend(segment.words);
    }
    out
}
