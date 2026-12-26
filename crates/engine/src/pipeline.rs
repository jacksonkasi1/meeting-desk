//! Turns one meeting's encrypted audio into a saved transcript. Every window
//! is checkpointed, so a retry continues where the last attempt stopped.

use crate::align::{align, flag, Heard, Passage, Turn};
use crate::dictionary::Dictionary;
use crate::earlier::{known_voices, next_name, Voice};
use crate::echo::Playback;
use crate::live::kept::{self, Kept};
use crate::reader::{ms_to_samples, samples_to_ms, Block, TrackReader};
use crate::speakers::{centroids, clean_excerpts, reconcile, LocalSpeaker, Side};
use crate::voices::{self, Verdict};
use crate::{duplicates, languages, legible, pauses, voice, windows, Providers};
use md_store::{NewSegment, NewSpeaker, NewTrack, PartSpeaker, Store};
use md_types::*;
use std::path::Path;
use std::time::{Duration, Instant};

/// Audio examined at once for speech detection: about 10 MB.
const STRETCH_MS: i64 = 5 * 60_000;
/// Audio given to the diarizer at once: about 20 MB. Longer stretches make
/// speaker counts steadier but take longer to redo after an interruption.
const DIARIZE_MS: i64 = 10 * 60_000;
/// The same for a model that cannot recognise a voice again: as much as a
/// worker takes, less the tail that may be added.
const DIARIZE_ALONE_MS: i64 = 29 * 60_000;

/// Where speech is in each stretch, whichever model writes it afterwards.
const SPEECH_FOUND: &str = "speech-found";
/// Work that takes longer than this is saved in between, so that a job which
/// gives way to a dictation again and again still gets further each time.
const SAVE_EVERY: Duration = Duration::from_secs(5);

/// Reports real work done. `fraction` is of the current stage.
pub trait Progress {
    fn stage(&mut self, state: JobState) -> Result<()>;
    fn advance(&mut self, fraction: f32) -> Result<()>;
}

pub struct Outcome {
    pub segments: usize,
    pub needs_review: bool,
}

pub struct Pipeline<'a> {
    pub store: &'a Store,
    pub providers: &'a dyn Providers,
    pub settings: &'a Settings,
    pub job: &'a Job,
    pub meeting: &'a Meeting,
    pub cancel: &'a CancelToken,
}

impl Pipeline<'_> {
    pub fn run(
        &self,
        speech: &mut dyn SpeechToTextProvider,
        progress: &mut dyn Progress,
    ) -> Result<Outcome> {
        progress.stage(JobState::Preparing)?;
        if self.store.part_is_written(&self.job.id)? {
            // Cut off after its words were added. Nothing is written twice.
            return self.as_saved();
        }
        // Only a recording that a service heard live has any.
        let lines = kept::load(self.store, &self.job.id)?;
        if lines.is_empty() {
            languages::check(speech.descriptor(), self.meeting.language.as_deref())?;
        }
        self.import_if_needed(progress)?;
        let plan = self.plan()?;
        let tracks = &plan.tracks;
        let mut readers = Vec::new();
        for t in tracks {
            readers.push(self.reader(t.index)?);
        }
        let silent = |(r, new): (&TrackReader, &bool)| !new || r.total_samples() == 0;
        // A further part without sound adds nothing, and is then done with.
        if !plan.adding && readers.iter().zip(&plan.new).all(silent) {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "This recording contains no audio.",
            ));
        }

        // Read apart from the tracks themselves, beside a microphone.
        let mut played = Playback::new(
            tracks
                .iter()
                .filter(|t| t.is_computer())
                .map(|t| self.reader(t.index))
                .collect::<Result<_>>()?,
        );

        progress.stage(JobState::Transcribing)?;
        let kept = self.on_tracks(&plan, &mut readers, &lines)?;
        let mut heard = Vec::new();
        let lengths = readers.iter().zip(&plan.new);
        let lengths = lengths.map(|(r, new)| if *new { r.total_samples() } else { 0 });
        let mut meter = Meter::new(tracks, lengths.collect(), progress);
        let mut filled = false;
        for (((t, r), kept), new) in tracks.iter().zip(&mut readers).zip(kept).zip(&plan.new) {
            let mut own = match new {
                true => self.transcribe(t, r, &mut played, speech, &lines, &mut meter)?,
                // Its words are in the transcript.
                false => vec![],
            };
            filled |= !own.is_empty();
            own.extend(kept);
            own.sort_by_key(|h| h.segment.start_ms);
            heard.push(own);
        }
        self.providers.release_speech(speech, self.settings);

        // The words matter most, so they are not held back when the model
        // that tells voices apart is not installed.
        let used = |d: &ModelDescriptor| UsedModel {
            id: d.id.clone(),
            name: Some(d.name.clone()),
        };
        let mut models = UsedModels {
            speech: Some(
                if lines.is_empty() || voice::is_online(&speech.descriptor().id) {
                    used(speech.descriptor())
                } else {
                    heard_live(filled.then_some(speech.descriptor()))
                },
            ),
            speaker: None,
        };
        let mut tells_speakers = match self.providers.diarizer(&self.settings.speaker_model) {
            Ok(diarizer) => {
                models.speaker = Some(used(diarizer.descriptor()));
                true
            }
            Err(e) if e.code == ErrorCode::ModelMissing => false,
            Err(e) => return Err(e),
        };
        let diarized = if tells_speakers {
            progress.stage(JobState::IdentifyingSpeakers)?;
            let lengths = readers.iter().map(TrackReader::total_samples);
            let mut meter = Meter::new(tracks, lengths.collect(), progress);
            match self.identify(&plan, &mut readers, &mut played, &heard, &mut meter) {
                // It was there a moment ago and went while the words were
                // written, or the files it needs are no longer all there.
                Err(e) if e.code == ErrorCode::ModelMissing => {
                    log::warn!("speakers were not told apart: {:?}", e.code);
                    tells_speakers = false;
                    models.speaker = None;
                    self.by_track(&plan, &heard)?
                }
                found => found?,
            }
        } else {
            self.by_track(&plan, &heard)?
        };

        progress.stage(JobState::Aligning)?;
        let mut passages: Vec<Passage> = Vec::new();
        let written = tracks.iter().zip(&readers).zip(&heard).zip(&plan.new);
        for ((t, r), h) in written.filter_map(|(track, new)| new.then_some(track)) {
            passages.extend(align(
                t.index,
                h,
                &diarized.turns[t.index as usize],
                &r.gaps_ms(),
            ));
        }
        for p in &mut passages {
            let unsure = |d: &&(u32, i64, i64)| {
                let shared = p.end_ms.min(d.2) - p.start_ms.max(d.1);
                d.0 == p.track && shared * 2 > d.2 - d.1
            };
            if diarized.doubtful.iter().any(|d| unsure(&d)) {
                flag(p, ReviewReason::UncertainSpeaker);
            }
        }
        if !tells_speakers {
            // Nobody was looked for, so there is nothing to check.
            for p in &mut passages {
                p.review.retain(|r| *r != ReviewReason::UncertainSpeaker);
            }
        }
        passages.sort_by_key(|p| (p.start_ms, p.track));
        let duplicates = duplicates::resolve(&mut passages, |track| plan.is_computer(track));
        self.cancel.check()?;
        if plan.adding {
            return self.add(&plan, &diarized, passages, duplicates, &models);
        }
        self.save(tracks, &passages, duplicates, &models)
    }

    /// What there is to read, and what of it to write. All of a meeting, or
    /// what was recorded since its transcript was written: then the earlier
    /// tracks are only listened to, for the voices that are heard again.
    fn plan(&self) -> Result<Plan> {
        let id = &self.meeting.id;
        let all = self.store.tracks(id)?;
        let alone = all.len() == 1;
        let Some(addition) = self.store.unwritten_part(id)? else {
            if !self.store.audio_is_whole(id)? {
                return Err(AppError::new(
                    ErrorCode::AudioDisposed,
                    "The audio of an earlier part of this meeting is no longer available.",
                ));
            }
            return Ok(Plan {
                new: vec![true; all.len()],
                tracks: all,
                earlier: vec![],
                adding: false,
                alone,
            });
        };
        let earlier: Vec<Track> = addition.earlier.iter().map(|t| t.0.clone()).collect();
        // Without a model for voices nothing of the earlier audio is needed.
        let listens = self
            .providers
            .diarizer(&self.settings.speaker_model)
            .is_ok();
        let heard_again = addition.earlier.into_iter();
        let mut tracks: Vec<Track> = heard_again
            .filter_map(|(track, has_audio)| (listens && has_audio).then_some(track))
            .collect();
        let mut new = vec![false; tracks.len()];
        new.extend(addition.new.iter().map(|_| true));
        tracks.extend(addition.new);
        Ok(Plan {
            tracks,
            new,
            earlier,
            adding: true,
            alone,
        })
    }

    /// What a job reports that has nothing left to write.
    fn as_saved(&self) -> Result<Outcome> {
        let segments = self.store.transcript(&self.meeting.id)?.segments;
        Ok(Outcome {
            segments: segments.len(),
            needs_review: segments.is_empty() || segments.iter().any(|s| !s.review.is_empty()),
        })
    }

    /// Without a model for voices. The transcript of a meeting that goes on
    /// was written the same way if it names no such model, and only then do
    /// its tracks say who the speakers of the new part are.
    fn by_track(&self, plan: &Plan, heard: &[Vec<Heard>]) -> Result<Diarized> {
        let mut tracks = Vec::new();
        let mut spoke = Vec::new();
        if plan.adding && self.meeting.speaker_model.is_none() {
            let before = self.store.transcript(&self.meeting.id)?.segments;
            for t in &plan.earlier {
                spoke.push(before.iter().any(|s| s.track_index == t.index));
                tracks.push(t.clone());
            }
        }
        for ((t, heard), _) in plan
            .tracks
            .iter()
            .zip(heard)
            .zip(&plan.new)
            .filter(|x| *x.1)
        {
            spoke.push(!heard.is_empty());
            tracks.push(t.clone());
        }
        Ok(Diarized::by_track(&tracks, &spoke))
    }

    fn reader(&self, track: u32) -> Result<TrackReader<'_>> {
        let blocks = self
            .store
            .blocks(&self.meeting.id, track)?
            .into_iter()
            .map(|b| Block {
                seq: b.seq,
                start_us: b.start_us,
                end_us: b.end_us,
                samples: b.samples as usize,
                gap_before: b.gap_before,
            })
            .collect();
        Ok(TrackReader::new(blocks, move |seq| {
            self.store.read_block(&self.meeting.id, track, seq)
        }))
    }

    /// Copies a chosen file into encrypted blocks. The source is only read.
    fn import_if_needed(&self, progress: &mut dyn Progress) -> Result<()> {
        let Some(raw) = self.store.checkpoint(&self.job.id, "import", "source")? else {
            return Ok(());
        };
        let source: ImportSource = serde_json::from_slice(&raw)
            .map_err(|_| AppError::internal("Import details are damaged."))?;
        let id = &self.meeting.id;
        let mut failed = None;
        let duration = md_audio::decode_file(
            Path::new(&source.path),
            source.separate_channels,
            |channels| {
                let tracks: Vec<NewTrack> = (0..channels.max(1))
                    .map(|c| NewTrack {
                        label: if channels > 1 {
                            format!("Channel {}", c + 1)
                        } else {
                            "Imported audio".into()
                        },
                        participant: None,
                    })
                    .collect();
                // A new key each attempt: block numbers restart, and a nonce
                // must never repeat under one key.
                let tracks = self
                    .store
                    .reset_audio(id, self.settings.recovery, &tracks)?;
                tracks
                    .iter()
                    .map(|t| self.store.block_writer(id, &t.id))
                    .collect()
            },
            |f| {
                if let Err(e) = progress.advance(f) {
                    failed = Some(e);
                    self.cancel.cancel();
                }
            },
            self.cancel,
        );
        if let Some(e) = failed {
            return Err(e);
        }
        self.store.set_meeting_duration(id, duration?)?;
        self.store.finish_audio(id)?;
        self.store.clear_checkpoints(&self.job.id)
    }

    /// Each line that was kept, on the track where it is loudest among those
    /// that can hold it.
    fn on_tracks(
        &self,
        plan: &Plan,
        readers: &mut [TrackReader],
        lines: &[Kept],
    ) -> Result<Vec<Vec<Heard>>> {
        let tracks = &plan.tracks;
        let mut out: Vec<Vec<Heard>> = tracks.iter().map(|_| vec![]).collect();
        for line in lines {
            self.cancel.check()?;
            let mut best: Option<(usize, f32)> = None;
            for (i, (t, r)) in tracks.iter().zip(readers.iter_mut()).enumerate() {
                if t.is_computer() != line.computer || !plan.new[i] {
                    continue;
                }
                let (from, to) = r.samples_for(line.start_ms, line.end_ms);
                let loud = level(&r.read(from, to)?);
                if best.is_none_or(|b| loud > b.1) {
                    best = Some((i, loud));
                }
            }
            if let Some((track, level_db)) = best {
                let language = kept::language(&line.text).map(str::to_owned);
                let segment = SpeechSegment {
                    start_ms: line.start_ms,
                    end_ms: line.end_ms,
                    text: line.text.clone(),
                    language: language.or_else(|| self.meeting.language.clone()),
                    words: vec![],
                    no_speech_probability: 0.0,
                    confidence: 1.0,
                };
                out[track].push(Heard { segment, level_db });
            }
        }
        Ok(out)
    }

    /// Writes what is not in `lines` yet: all of it, unless a service heard
    /// the recording live.
    fn transcribe(
        &self,
        track: &Track,
        reader: &mut TrackReader,
        played: &mut Playback,
        speech: &mut dyn SpeechToTextProvider,
        lines: &[Kept],
        meter: &mut Meter,
    ) -> Result<Vec<Heard>> {
        let mut vad = self.providers.vad()?;
        let own = !track.is_computer();
        let track = track.index;
        let dictionary = Dictionary::new(&self.settings.dictionary);
        let options = TranscribeOptions {
            language: self.meeting.language.clone(),
            candidate_languages: self.settings.candidate_languages.clone(),
            draft: false,
            hints: dictionary.hints(),
        };
        // Results from another model or language are never mixed in.
        let stage = format!(
            "speech:{}:{}:{}",
            speech.descriptor().id,
            options.language.as_deref().unwrap_or("auto"),
            options.candidate_languages.join("+"),
        );
        let mut out: Vec<Heard> = Vec::new();
        for (run_start, run_end) in reader.runs() {
            let mut at = run_start;
            while at < run_end {
                self.cancel.check()?;
                let limit = (at + ms_to_samples(STRETCH_MS)).min(run_end);
                let mut pcm = reader.read(at, limit)?;
                if own {
                    played.silence_in(reader, at, &mut pcm)?;
                }
                // Found once: a job that begins again does not listen to all
                // the sound before where it stopped.
                let found = format!("{track}:{at}-{limit}");
                let spans: Vec<Span> = match self.load(SPEECH_FOUND, &found)? {
                    Some(done) => done,
                    None => {
                        let spans = vad.detect(&pcm, self.cancel)?;
                        self.save_checkpoint(SPEECH_FOUND, &found, &spans)?;
                        spans
                    }
                };
                let len = if limit < run_end {
                    windows::stretch_end(&spans, &pcm)
                } else {
                    pcm.len()
                };
                let len = len.clamp(1, pcm.len());
                let pcm = &pcm[..len];
                let end_ms = samples_to_ms(len);
                let spans: Vec<Span> = spans
                    .into_iter()
                    .filter(|s| s.start_ms < end_ms)
                    .map(|s| Span {
                        end_ms: s.end_ms.min(end_ms),
                        ..s
                    })
                    .collect();
                let spans = if lines.is_empty() {
                    spans
                } else {
                    kept::missed(spans, lines, !own, |ms| {
                        reader.timeline_ms(at + ms_to_samples(ms))
                    })
                };
                let silences = pauses::silences(&spans);
                let place = format!("{track}:{at}");
                // Recognising the languages takes about as long as writing.
                let listening =
                    |done: f32| meter.reach(track, at + (len as f32 * done * LISTENING) as usize);
                let mut runs = self.languages(&spans, pcm, &place, &stage, speech, listening)?;
                let writing = if options.language.is_none() {
                    1.0 - LISTENING
                } else {
                    1.0
                };
                let model = speech.descriptor();
                if !model.word_timestamps || model.phrase_by_phrase {
                    // Without word times a window can only go to one person,
                    // so each phrase gets its own.
                    runs = languages::by_phrase(runs);
                }
                for w in windows::plan(&runs, pcm) {
                    self.cancel.check()?;
                    let from = ms_to_samples(w.span.start_ms).min(len);
                    let to = ms_to_samples(w.span.end_ms).min(len);
                    let key = format!("{track}:{}-{}", at + from, at + to);
                    // The end of a word that was cut in two comes with the
                    // window after it, so it is kept with that one.
                    let before = format!("{key}:before");
                    let segments: Vec<SpeechSegment> = match self.load(&stage, &key)? {
                        Some(done) => {
                            let rest = self.load::<String>(&stage, &before)?;
                            if let (Some(rest), Some(last)) = (rest, out.last_mut()) {
                                last.segment.text.push_str(&rest);
                            }
                            done
                        }
                        None => {
                            speech.load()?;
                            let options = TranscribeOptions {
                                language: w.language.clone(),
                                ..options.clone()
                            };
                            let found = speech.transcribe(&pcm[from..to], &options, self.cancel)?;
                            if let (Some(rest), Some(last)) =
                                (speech.rest_of_line(), out.last_mut())
                            {
                                self.save_checkpoint(&stage, &before, &rest)?;
                                let Heard { segment, .. } = last;
                                segment.text.push_str(&rest);
                            }
                            self.save_checkpoint(&stage, &key, &found)?;
                            found
                        }
                    };
                    for s in legible::readable(segments, &speech.descriptor().id) {
                        let s = pauses::restore(s, &silences, samples_to_ms(from));
                        out.push(self.place(s, at + from, &pcm[from..to], reader));
                    }
                    let left = ((len - to) as f32 * writing) as usize;
                    meter.reach(track, at + len - left)?;
                }
                at += len;
                meter.reach(track, at)?;
            }
        }
        vad.unload();
        Ok(out)
    }

    /// Splits speech where the language changes, unless the user chose one.
    fn languages(
        &self,
        speech: &[Span],
        pcm: &[i16],
        place: &str,
        stage: &str,
        model: &mut dyn SpeechToTextProvider,
        mut progress: impl FnMut(f32) -> Result<()>,
    ) -> Result<Vec<languages::LanguageRun>> {
        if self.meeting.language.is_some() || speech.is_empty() {
            return Ok(vec![languages::LanguageRun {
                language: self.meeting.language.clone(),
                speech: speech.to_vec(),
            }]);
        }
        let phrases = languages::phrases(speech);
        let stage = format!("language:{stage}");
        if let Some(done) = self.load::<Vec<Option<(String, f32)>>>(&stage, place)? {
            return Ok(languages::runs(phrases, &done));
        }
        model.load()?;
        let sound = phrase_sound(&phrases, pcm);
        let mut detect = |at: usize, among: &[String]| {
            let from = ms_to_samples(sound[at].start_ms).min(pcm.len());
            let to = ms_to_samples(sound[at].end_ms).min(pcm.len());
            model.detect_language(&pcm[from..to], among, self.cancel)
        };
        let length = |p: &[Span]| p[p.len() - 1].end_ms - p[0].start_ms;
        // The phrases that were recognised before it was interrupted.
        let part = format!("{place}:part");
        let begun = self.load::<Vec<Option<(String, f32)>>>(&stage, &part)?;
        let begun = begun.filter(|f| f.len() <= phrases.len());
        let mut found = begun.unwrap_or_default();
        let mut saved = Instant::now();
        for (i, p) in phrases.iter().enumerate().skip(found.len()) {
            found.push(if length(p) < languages::MIN_PHRASE_MS {
                None
            } else {
                detect(i, &self.settings.candidate_languages)?
            });
            progress((i + 1) as f32 / phrases.len() as f32)?;
            if saved.elapsed() >= SAVE_EVERY {
                self.save_checkpoint(&stage, &part, &found)?;
                saved = Instant::now();
            }
        }
        // A sentence that mixes languages often looks like a third one, and an
        // unclear one like any. Those really spoken here are the likely answers.
        let clear: Vec<(&str, f32, i64)> = phrases
            .iter()
            .zip(&found)
            .filter_map(|(p, f)| {
                let language = languages::certain(p, f)?;
                Some((language, f.as_ref().map_or(0.0, |f| f.1), length(p)))
            })
            .collect();
        let spoken = languages::spoken(&clear);
        for (i, p) in phrases.iter().enumerate() {
            if found[i].is_none() || spoken.usual.is_empty() {
                continue;
            }
            let heard = languages::certain(p, &found[i]).map(str::to_owned);
            found[i] = spoken.settle(heard.as_deref(), |among| detect(i, among))?;
        }
        self.save_checkpoint(&stage, place, &found)?;
        let detected = found;
        Ok(languages::runs(phrases, &detected))
    }

    /// Moves window-relative times onto the meeting timeline.
    fn place(&self, mut s: SpeechSegment, base: usize, pcm: &[i16], reader: &TrackReader) -> Heard {
        let a = ms_to_samples(s.start_ms).min(pcm.len());
        let b = ms_to_samples(s.end_ms).clamp(a, pcm.len());
        let level_db = level(&pcm[a..b]);
        let last = pcm.len().saturating_sub(1);
        let starts = |ms: i64| reader.timeline_ms(base + ms_to_samples(ms).min(last));
        let ends = |ms: i64| reader.end_ms(base + ms_to_samples(ms).min(pcm.len()));
        s.start_ms = starts(s.start_ms);
        s.end_ms = ends(s.end_ms).max(s.start_ms);
        for w in &mut s.words {
            w.start_ms = starts(w.start_ms);
            w.end_ms = ends(w.end_ms).max(w.start_ms);
        }
        Heard {
            segment: s,
            level_db,
        }
    }

    fn identify(
        &self,
        plan: &Plan,
        readers: &mut [TrackReader],
        played: &mut Playback,
        heard: &[Vec<Heard>],
        meter: &mut Meter,
    ) -> Result<Diarized> {
        let model = &self.settings.speaker_model;
        let mut diarizer = self.providers.diarizer(model)?;
        let mut embedder = self.providers.embedder(model)?;
        let knows_voices = self.providers.knows_voices(model);
        let scale = self.providers.voice_scale(model);
        let at_once = if knows_voices {
            DIARIZE_MS
        } else {
            DIARIZE_ALONE_MS
        };
        let tracks = &plan.tracks;
        let expected = self.meeting.expected_speakers;
        // The number of people on one track is known only when it is the one.
        let per_stretch = if plan.alone { expected } else { None };
        let mut stage = format!("speakers:{model}:{per_stretch:?}:{at_once}");
        if scale != VoiceScale::default() {
            // The voice prints may be borrowed from a model that is another
            // one when the work goes on.
            stage += &format!(":{}-{}", scale.strangers, scale.same);
        }

        // Voice embeddings live only in this function and in the job's
        // checkpoints, which are deleted when the job finishes.
        let mut locals: Vec<LocalSpeaker> = Vec::new();
        let mut found: Vec<(u32, i64, i64, usize)> = Vec::new();
        let mut sentences: Vec<(u32, Sentence)> = Vec::new();
        let mut stretch = 0;
        for ((t, reader), heard) in tracks.iter().zip(readers.iter_mut()).zip(heard) {
            let said = voices::sentences(heard);
            for (run_start, run_end) in reader.runs() {
                let mut at = run_start;
                while at < run_end {
                    self.cancel.check()?;
                    let mut end = (at + ms_to_samples(at_once)).min(run_end);
                    // Avoid a tail too short to tell voices apart.
                    if run_end - end < ms_to_samples(60_000) {
                        end = run_end;
                    }
                    let key = format!("{}:{at}-{end}", t.index);
                    let result: Stretch = match self.load(&stage, &key)? {
                        Some(done) => done,
                        None => {
                            let mut pcm = reader.read(at, end)?;
                            if !t.is_computer() {
                                played.silence_in(reader, at, &mut pcm)?;
                            }
                            // A stretch takes long, and a job may give way in
                            // the middle of it. Who spoke when is kept as soon
                            // as it is known, and the sentences as they come.
                            let turns_key = format!("{key}:turns");
                            let begun: Option<Begun> = self.load(&stage, &turns_key)?;
                            let (turns, voices) = match begun.flatten() {
                                Some(done) => done,
                                None => {
                                    let turns = diarizer.diarize(&pcm, per_stretch, self.cancel)?;
                                    let voices = self.voices(&turns, &pcm, embedder.as_mut())?;
                                    let done = (turns, voices);
                                    self.save_checkpoint(&stage, &turns_key, &Some(&done))?;
                                    done
                                }
                            };
                            let from = reader.timeline_ms(at);
                            let to = reader.end_ms(end);
                            let part_key = format!("{key}:sentences");
                            let part: Option<Voiced> = self.load(&stage, &part_key)?;
                            let (looked_at, mut sentences) = part.flatten().unwrap_or_default();
                            let mut saved = Instant::now();
                            let within = said.iter().filter(|s| s.0 >= from && s.1 <= to);
                            for (i, &(start_ms, end_ms)) in within.enumerate().skip(looked_at) {
                                self.cancel.check()?;
                                let (a, b) = reader.samples_for(start_ms, end_ms);
                                let clip = &pcm[a.clamp(at, end) - at..b.clamp(at, end) - at];
                                if let Some(voice) = embedder.embed(clip, self.cancel)? {
                                    sentences.push(Sentence {
                                        start_ms,
                                        end_ms,
                                        voice,
                                    });
                                }
                                if saved.elapsed() >= SAVE_EVERY {
                                    let so_far = Some((i + 1, &sentences));
                                    self.save_checkpoint(&stage, &part_key, &so_far)?;
                                    saved = Instant::now();
                                }
                            }
                            let result = Stretch {
                                turns,
                                voices,
                                sentences,
                            };
                            self.save_checkpoint(&stage, &key, &result)?;
                            // The whole is saved, so its parts are not needed.
                            self.save_checkpoint(&stage, &turns_key, &None::<()>)?;
                            self.save_checkpoint(&stage, &part_key, &None::<()>)?;
                            result
                        }
                    };
                    let first = locals.len();
                    for (speaker, v) in result.voices.iter().enumerate() {
                        let speech_ms = result
                            .turns
                            .iter()
                            .filter(|x| x.speaker as usize == speaker)
                            .map(|x| x.end_ms - x.start_ms)
                            .sum();
                        let clear = clean_excerpts(&result.turns, speaker as u32);
                        locals.push(LocalSpeaker {
                            track: t.index,
                            side: Side::of(t),
                            stretch,
                            speech_ms,
                            clear_ms: clear.iter().map(|(a, b)| b - a).collect(),
                            embedding: v.clone(),
                        });
                    }
                    for turn in &result.turns {
                        let from = reader.timeline_ms(at + ms_to_samples(turn.start_ms));
                        let to = reader.end_ms((at + ms_to_samples(turn.end_ms)).min(end));
                        let local = first + turn.speaker as usize;
                        found.push((t.index, from, to.max(from), local));
                    }
                    sentences.extend(result.sentences.into_iter().map(|s| (t.index, s)));
                    stretch += 1;
                    at = end;
                    meter.reach(t.index, at)?;
                }
            }
        }
        diarizer.unload();
        embedder.unload();

        let global = if knows_voices {
            reconcile(&locals, expected, scale)
        } else {
            (0..locals.len()).map(Some).collect()
        };
        let mut turns = vec![
            Vec::new();
            tracks
                .iter()
                .map(|t| t.index as usize + 1)
                .max()
                .unwrap_or(0)
        ];
        for (track, start_ms, end_ms, local) in found {
            turns[track as usize].push(Turn {
                start_ms,
                end_ms,
                speaker: global[local],
            });
        }
        for t in &mut turns {
            t.sort_by_key(|t| t.start_ms);
            voices::drop_echoes(t);
        }

        let known = |side| centroids(&locals, &global, side);
        let known = [known(Side::Room), known(Side::Call)];
        let side = |track: u32| plan.side(track);
        let mut doubtful = Vec::new();
        for (track, s) in &sentences {
            let turns = &mut turns[*track as usize];
            // Several voices at once is overlap, which alignment reports.
            let Some(assigned) = voices::sole_speaker(turns, s.start_ms, s.end_ms) else {
                continue;
            };
            match voices::judge(&s.voice, assigned, &known[side(*track) as usize], scale) {
                Verdict::Agrees => {}
                Verdict::Doubtful => doubtful.push((*track, s.start_ms, s.end_ms)),
                Verdict::Other(speaker) => voices::reassign(turns, s.start_ms, s.end_ms, speaker),
            }
        }
        Ok(Diarized { turns, doubtful })
    }

    fn voices(
        &self,
        turns: &[SpeakerTurn],
        pcm: &[i16],
        embedder: &mut dyn SpeakerEmbeddingProvider,
    ) -> Result<Vec<Option<Vec<f32>>>> {
        let count = turns.iter().map(|t| t.speaker + 1).max().unwrap_or(0);
        (0..count)
            .map(|speaker| {
                let mut clip = zeroize::Zeroizing::new(Vec::new());
                for (a, b) in clean_excerpts(turns, speaker) {
                    let a = ms_to_samples(a).min(pcm.len());
                    let b = ms_to_samples(b).min(pcm.len());
                    clip.extend_from_slice(&pcm[a..b]);
                }
                if clip.is_empty() {
                    return Ok(None);
                }
                embedder.embed(&clip, self.cancel)
            })
            .collect()
    }

    fn save(
        &self,
        tracks: &[Track],
        passages: &[Passage],
        duplicates: usize,
        models: &UsedModels,
    ) -> Result<Outcome> {
        // Only people who said something in the transcript, in order.
        let mut order: Vec<usize> = Vec::new();
        for s in passages.iter().filter_map(|p| p.speaker) {
            if !order.contains(&s) {
                order.push(s);
            }
        }
        let names = participant_names(tracks, passages);
        let speakers: Vec<NewSpeaker> = order
            .iter()
            .enumerate()
            .map(|(i, s)| NewSpeaker {
                name: names
                    .iter()
                    .find(|n| n.0 == *s)
                    .map_or_else(|| format!("Speaker {}", i + 1), |n| n.1.clone()),
            })
            .collect();
        let dictionary = Dictionary::new(&self.settings.dictionary);
        let segments: Vec<NewSegment> = passages
            .iter()
            .map(|p| NewSegment {
                track_index: p.track,
                start_ms: p.start_ms,
                end_ms: p.end_ms,
                speaker: p.speaker.and_then(|s| order.iter().position(|o| *o == s)),
                text: dictionary.apply(&p.text),
                language: p.language.clone(),
                review: p.review.clone(),
            })
            .collect();
        let id = &self.meeting.id;
        self.store
            .replace_transcript(id, &speakers, &segments, models)?;
        self.store.verify_transcript(id, segments.len())?;
        if duplicates > 0 {
            self.store
                .audit("duplicates_removed", Some(id), &duplicates.to_string())?;
        }
        Ok(Outcome {
            segments: segments.len(),
            // An empty transcript may mean the speech was missed.
            needs_review: segments.is_empty() || segments.iter().any(|s| !s.review.is_empty()),
        })
    }

    /// Adds the words of what was recorded since the transcript was written.
    /// A voice heard in the earlier parts is the speaker the transcript names
    /// there. Any other is someone new, and is never given to one of them.
    fn add(
        &self,
        plan: &Plan,
        diarized: &Diarized,
        mut passages: Vec<Passage>,
        duplicates: usize,
        models: &UsedModels,
    ) -> Result<Outcome> {
        let id = &self.meeting.id;
        let before = self.store.transcript(id)?;
        let earlier: Vec<u32> = plan.earlier.iter().map(|t| t.index).collect();
        let known = known_voices(&earlier, &diarized.turns, &before.segments);
        let mut order: Vec<usize> = Vec::new();
        for s in passages.iter().filter_map(|p| p.speaker) {
            if !order.contains(&s) {
                order.push(s);
            }
        }
        let new_tracks: Vec<Track> = plan.written().cloned().collect();
        let names = participant_names(&new_tracks, &passages);
        let mut taken: Vec<String> = before.speakers.iter().map(|s| s.name.clone()).collect();
        let mut speakers = Vec::with_capacity(order.len());
        for voice in &order {
            speakers.push(match known.get(voice) {
                Some(Voice::Known(speaker)) => PartSpeaker::Known(speaker.clone()),
                _ => {
                    let given = names.iter().find(|n| n.0 == *voice);
                    let name = given.map_or_else(|| next_name(&taken), |n| n.1.clone());
                    taken.push(name.clone());
                    PartSpeaker::New(name)
                }
            });
        }
        for p in &mut passages {
            let unclear = |voice| known.get(&voice) == Some(&Voice::Unclear);
            if p.speaker.is_some_and(unclear) {
                flag(p, ReviewReason::UncertainSpeaker);
            }
        }
        let dictionary = Dictionary::new(&self.settings.dictionary);
        let segments: Vec<NewSegment> = passages
            .iter()
            .map(|p| NewSegment {
                track_index: p.track,
                start_ms: p.start_ms,
                end_ms: p.end_ms,
                speaker: p.speaker.and_then(|s| order.iter().position(|o| *o == s)),
                text: dictionary.apply(&p.text),
                language: p.language.clone(),
                review: p.review.clone(),
            })
            .collect();
        self.store
            .append_transcript(&self.job.id, id, &speakers, &segments, models)?;
        let all = before.segments.len() + segments.len();
        self.store.verify_transcript(id, all)?;
        if duplicates > 0 {
            self.store
                .audit("duplicates_removed", Some(id), &duplicates.to_string())?;
        }
        let flagged = |review: &Vec<ReviewReason>| !review.is_empty();
        Ok(Outcome {
            segments: all,
            needs_review: all == 0
                || before.segments.iter().any(|s| flagged(&s.review))
                || segments.iter().any(|s| flagged(&s.review)),
        })
    }

    fn load<T: serde::de::DeserializeOwned>(&self, stage: &str, key: &str) -> Result<Option<T>> {
        let raw = self.store.checkpoint(&self.job.id, stage, key)?;
        Ok(raw.and_then(|r| serde_json::from_slice(&r).ok()))
    }

    fn save_checkpoint<T: serde::Serialize>(
        &self,
        stage: &str,
        key: &str,
        value: &T,
    ) -> Result<()> {
        let raw = zeroize::Zeroizing::new(
            serde_json::to_vec(value)
                .map_err(|_| AppError::internal("Progress could not be saved."))?,
        );
        self.store.save_checkpoint(&self.job.id, stage, key, &raw)
    }
}

/// Whose words a transcript holds that was heard live, and who added the rest.
fn heard_live(rest: Option<&ModelDescriptor>) -> UsedModel {
    let service = VoiceService::Codex;
    UsedModel {
        id: service.model_id().into(),
        name: Some(match rest {
            Some(rest) => format!("{} live, rest by {}", service.name(), rest.name),
            None => format!("{} live", service.name()),
        }),
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct ImportSource {
    pub path: String,
    pub separate_channels: bool,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Stretch {
    turns: Vec<SpeakerTurn>,
    voices: Vec<Option<Vec<f32>>>,
    sentences: Vec<Sentence>,
}

/// A stretch of which only this is known yet: who spoke when, and the voices.
/// None once the whole stretch is saved.
type Begun = Option<(Vec<SpeakerTurn>, Vec<Option<Vec<f32>>>)>;
/// How many sentences of a stretch were looked at, and the voices found.
type Voiced = Option<(usize, Vec<Sentence>)>;

/// A sentence's own voice, to check the diarizer's answer against.
#[derive(serde::Serialize, serde::Deserialize)]
struct Sentence {
    start_ms: i64,
    end_ms: i64,
    voice: Vec<f32>,
}

/// The tracks a job reads, in the order of their numbers.
struct Plan {
    tracks: Vec<Track>,
    /// Of each of them, whether its words are still to be written.
    new: Vec<bool>,
    /// The tracks the transcript was written from, with or without audio.
    /// Empty unless a part is added.
    earlier: Vec<Track>,
    /// Whether the words are added to a transcript, not written anew.
    adding: bool,
    /// Whether the meeting has one track and no more.
    alone: bool,
}

impl Plan {
    /// A track by its number, which is not its place among those read.
    fn track(&self, index: u32) -> Option<&Track> {
        self.tracks.iter().find(|t| t.index == index)
    }

    fn is_computer(&self, index: u32) -> bool {
        self.track(index).is_some_and(Track::is_computer)
    }

    fn side(&self, index: u32) -> Side {
        self.track(index).map_or(Side::Room, Side::of)
    }

    fn written(&self) -> impl Iterator<Item = &Track> {
        let both = self.tracks.iter().zip(&self.new);
        both.filter_map(|(track, new)| new.then_some(track))
    }
}

struct Diarized {
    /// By track index, on the meeting timeline.
    turns: Vec<Vec<Turn>>,
    /// Track and time of sentences whose voice fits two people.
    doubtful: Vec<(u32, i64, i64)>,
}

impl Diarized {
    /// Without a speaker model, a microphone assigned to a person says who is
    /// talking. So does a call: whoever it lets hear is not in the room.
    /// `spoke` says of each track whether anything was said on it.
    fn by_track(tracks: &[Track], spoke: &[bool]) -> Self {
        let count = tracks.iter().map(|t| t.index as usize + 1).max();
        let mut turns = vec![Vec::new(); count.unwrap_or(0)];
        let call = tracks
            .iter()
            .zip(spoke)
            .any(|(t, spoke)| t.is_computer() && *spoke);
        for t in tracks {
            let named = t.participant.as_ref().is_some_and(|p| !p.trim().is_empty());
            // One number per side, as microphones may change during a call.
            let speaker = match Side::of(t) {
                _ if named => Side::COUNT + t.index as usize,
                side if call => side as usize,
                _ => continue,
            };
            turns[t.index as usize].push(Turn {
                start_ms: 0,
                end_ms: i64::MAX / 4,
                speaker: Some(speaker),
            });
        }
        Self {
            turns,
            doubtful: vec![],
        }
    }
}

/// A microphone the user assigned to one participant names the voice heard
/// most on it. Other voices on that microphone stay separate speakers.
/// `passages` must be free of duplicates, so that a neighbour picked up by the
/// microphone is not counted.
fn participant_names(tracks: &[Track], passages: &[Passage]) -> Vec<(usize, String)> {
    let mut names: Vec<(usize, String)> = Vec::new();
    for t in tracks {
        let Some(name) = t.participant.as_ref().filter(|n| !n.trim().is_empty()) else {
            continue;
        };
        let mut speech: Vec<(usize, i64)> = Vec::new();
        for p in passages.iter().filter(|p| p.track == t.index) {
            let Some(s) = p.speaker else { continue };
            match speech.iter_mut().find(|x| x.0 == s) {
                Some(x) => x.1 += p.end_ms - p.start_ms,
                None => speech.push((s, p.end_ms - p.start_ms)),
            }
        }
        speech.sort_by_key(|x| -x.1);
        if let Some(&(s, _)) = speech.iter().find(|x| names.iter().all(|n| n.0 != x.0)) {
            names.push((s, name.trim().to_owned()));
        }
    }
    names
}

fn level(pcm: &[i16]) -> f32 {
    if pcm.is_empty() {
        return -90.0;
    }
    let power = pcm
        .iter()
        .map(|&s| (s as f64 / 32768.0).powi(2))
        .sum::<f64>()
        / pcm.len() as f64;
    (10.0 * power.max(1e-9).log10()) as f32
}

/// Progress as a share of audio across all tracks.
/// The sound of each phrase exactly as it will be transcribed, so that a model
/// that reads the text to learn its language need not read it twice.
fn phrase_sound(phrases: &[Vec<Span>], pcm: &[i16]) -> Vec<Span> {
    let alone: Vec<languages::LanguageRun> = phrases
        .iter()
        .map(|speech| languages::LanguageRun {
            language: None,
            speech: speech.clone(),
        })
        .collect();
    let windows = windows::plan(&alone, pcm);
    if windows.len() == phrases.len() {
        return windows.into_iter().map(|w| w.span).collect();
    }
    // A phrase longer than a window: its beginning is enough.
    phrases
        .iter()
        .map(|p| Span {
            start_ms: p[0].start_ms,
            end_ms: p[p.len() - 1]
                .end_ms
                .min(p[0].start_ms + windows::MAX_WINDOW_MS),
        })
        .collect()
}

/// The share of the progress shown for recognising the languages.
const LISTENING: f32 = 0.5;

struct Meter<'a> {
    /// The numbers of the tracks, in the order of the totals.
    tracks: Vec<u32>,
    totals: Vec<usize>,
    done: Vec<usize>,
    progress: &'a mut dyn Progress,
}

impl<'a> Meter<'a> {
    /// `totals` is how much of each track there is to do.
    fn new(tracks: &[Track], totals: Vec<usize>, progress: &'a mut dyn Progress) -> Self {
        Self {
            tracks: tracks.iter().map(|t| t.index).collect(),
            done: vec![0; totals.len()],
            totals,
            progress,
        }
    }

    fn reach(&mut self, track: u32, sample: usize) -> Result<()> {
        let place = self.tracks.iter().position(|t| *t == track);
        if let Some(d) = place.and_then(|place| self.done.get_mut(place)) {
            *d = sample;
        }
        let total: usize = self.totals.iter().sum();
        let done: usize = self.done.iter().sum();
        self.progress.advance(done as f32 / total.max(1) as f32)
    }
}
