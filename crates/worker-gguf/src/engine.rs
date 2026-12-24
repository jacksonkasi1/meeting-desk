//! Any speech model transcribe.cpp can run. The file itself says which
//! languages and times the model offers.

use crate::stream::Line;
use crate::{script, text};
use md_types::{AppError, ErrorCode, ModelPurpose, Result, SpeechSegment, TranscribeOptions};
use md_worker_core::language::Languages;
use md_worker_core::protocol::{LoadSpec, Response, Task};
use md_worker_core::{audio, cancelled, gguf, hints, on_cancel, Engine};
use std::sync::OnceLock;
use transcribe_cpp::{
    Backend, CancelToken, Error, Feature, Model, ModelOptions, Role, RunOptions, Session,
    TimestampKind, Transcript,
};
use zeroize::Zeroizing;

/// No word is shorter, and some models fail on less.
pub const MIN_MS: i64 = 100;
/// Sound needed to set the volume of a live line, and to tell its language.
const OPENING: usize = md_types::SAMPLE_RATE as usize * 3 / 10;
const LANGUAGE_OPENING: usize = md_types::SAMPLE_RATE as usize * 7 / 10;

static STOP: OnceLock<CancelToken> = OnceLock::new();

struct Speech {
    session: Session,
    streams: bool,
    /// Quick enough to read a phrase only to learn its language, and it says
    /// which one that was.
    names_languages: bool,
    line: Option<Line>,
    /// What was recognised last was English.
    english_before: bool,
    /// The beginning of a live line that is not open yet.
    opening: Zeroizing<Vec<i16>>,
    languages: Languages,
    /// Whether it listens for given names, and those of this request.
    takes_hints: bool,
    hints: Vec<String>,
    timestamps: TimestampKind,
    /// The kind that also says how sure the model is of each piece.
    finest: TimestampKind,
    gpu: bool,
    file_bytes: u64,
    word_lag_ms: i64,
}

pub fn load(spec: &LoadSpec) -> Result<Box<dyn Engine>> {
    if spec.runtime != "transcribe.cpp" || spec.purpose != ModelPurpose::SpeechToText {
        return Err(unusable());
    }
    let settings = gguf::options(&spec.options, &spec.files)?;
    let path = spec.dir.join(spec.files.first().ok_or_else(unusable)?);
    let backend = if spec.gpu {
        Backend::Auto
    } else {
        Backend::Cpu
    };
    let options = ModelOptions {
        backend,
        ..Default::default()
    };
    // Library errors can contain paths, so none is passed on.
    let model = Model::load_with(&path, &options).map_err(|_| unusable())?;
    if !model.roles().contains(Role::Asr) {
        return Err(unusable());
    }
    let can = model.capabilities().map_err(|_| unusable())?;
    if model.arch() == "whisper" {
        drop(model);
        return crate::whisper::load(&path, spec.gpu, can.languages);
    }
    let mut session = model.session().map_err(|_| unusable())?;
    session.set_cancel_token(STOP.get_or_init(CancelToken::new));
    on_cancel(|| {
        if let (true, Some(stop)) = (cancelled(), STOP.get()) {
            stop.cancel();
        }
    });
    Ok(Box::new(Speech {
        takes_hints: model.supports(Feature::Vocabulary),
        hints: vec![],
        session,
        streams: can.supports_streaming,
        names_languages: can.supports_streaming,
        line: None,
        english_before: false,
        opening: Zeroizing::default(),
        languages: Languages::new(can.languages, can.supports_language_detect),
        finest: can.max_timestamp_kind,
        timestamps: match can.max_timestamp_kind {
            TimestampKind::Token | TimestampKind::Word => TimestampKind::Word,
            other => other,
        },
        gpu: !model.backend().to_lowercase().contains("cpu"),
        file_bytes: std::fs::metadata(&path).map_or(0, |m| m.len()),
        word_lag_ms: settings.word_lag_ms.into(),
    }))
}

/// Forgets an earlier cancellation, unless this request is cancelled already.
fn ready() -> Result<()> {
    if let Some(stop) = STOP.get() {
        stop.reset();
    }
    if cancelled() {
        return Err(AppError::cancelled());
    }
    Ok(())
}

pub fn unusable() -> AppError {
    AppError::new(
        ErrorCode::ModelCorrupted,
        "The speech model could not be loaded",
    )
    .with_action("Verify or reinstall the model")
}

impl Engine for Speech {
    fn run(&mut self, task: Task, pcm: &[i16]) -> Result<Response> {
        match task {
            Task::Listen { options, new_line } => {
                Ok(Response::Line(self.listen(pcm, &options, new_line)?))
            }
            Task::Transcribe(options) => Ok(Response::Segments(self.transcribe(pcm, &options)?)),
            Task::DetectLanguage(candidates) => {
                Ok(Response::Language(self.detect_language(pcm, candidates)?))
            }
            _ => Err(AppError::internal("This model cannot do that")),
        }
    }

    fn gpu(&self) -> bool {
        self.gpu
    }

    fn mapped_bytes(&self) -> u64 {
        self.file_bytes
    }
}

impl Speech {
    fn listen(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        new_line: bool,
    ) -> Result<Option<String>> {
        if !self.streams {
            return Ok(None);
        }
        ready()?;
        if new_line {
            self.line = None;
            self.opening = Zeroizing::default();
        }
        if let Some(line) = &mut self.line {
            return line.hear(pcm).map(Some);
        }
        let mut opening = Zeroizing::new(Vec::with_capacity(self.opening.len() + pcm.len()));
        opening.extend_from_slice(&self.opening);
        opening.extend_from_slice(pcm);
        self.opening = opening;

        // A line keeps the language it is opened with, so one that has to be
        // recognised is read once first.
        let mut language = self
            .languages
            .choose(options.language.as_deref(), &options.candidate_languages)?;
        let recognise = language.is_none() && self.languages.detects();
        let needed = if recognise { LANGUAGE_OPENING } else { OPENING };
        if self.opening.len() < needed {
            return Ok(Some(String::new()));
        }
        let opening = std::mem::take(&mut self.opening);
        if recognise {
            let said = self.transcribe(&opening, options)?;
            let Some(first) = said.into_iter().next() else {
                self.opening = opening;
                return Ok(Some(String::new()));
            };
            let heard = first.language.unwrap_or_default();
            language = self.languages.choose(Some(&heard), &[]).unwrap_or_default();
        }
        let stop = STOP.get_or_init(CancelToken::new).clone();
        let line = Line::open(self.session.model(), language, &opening, stop)?;
        self.line.insert(line).hear(&opening).map(Some)
    }

    fn transcribe(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
    ) -> Result<Vec<SpeechSegment>> {
        self.line = None;
        let length_ms = (pcm.len() * 1000 / md_types::SAMPLE_RATE as usize) as i64;
        let hint = self
            .languages
            .choose(options.language.as_deref(), &options.candidate_languages)?;
        if length_ms < MIN_MS || audio::is_silent(pcm, 0, length_ms) {
            return Ok(vec![]);
        }
        let samples = audio::normalised(pcm);
        let kind = if hint.is_none() {
            self.finest
        } else {
            self.timestamps
        };
        self.hints = if self.takes_hints {
            hints::usable(&options.hints)
        } else {
            vec![]
        };
        let mut found = self.run_once(&samples, hint.as_deref(), kind)?;
        if hint.is_none() {
            // It listened for every language it knows. One that nobody is
            // expected to speak means it misheard.
            let heard = found.language.as_deref().unwrap_or_default();
            if let Some(better) = self
                .languages
                .correction(heard, &options.candidate_languages)
            {
                found = self.run_once(&samples, Some(&better), self.timestamps)?;
                found.language = Some(better);
            } else if heard.is_empty() {
                found = self.name_language(&samples, found, options)?;
            }
            let heard = found.language.as_deref().unwrap_or_default();
            if !found.text.trim().is_empty() {
                self.english_before = self.languages.plain(heard) == "en";
            }
        }
        let language = hint
            .or_else(|| found.language.take())
            .or_else(|| self.languages.only());
        let language = language.map(|l| self.languages.plain(&l));
        let mut found = text::segments(found, language, length_ms, self.word_lag_ms);
        found.retain(|s| !hints::is_echo(&s.text, &self.hints));
        Ok(text::name_by_script(found, &options.candidate_languages))
    }

    /// These models name a language only after writing the whole text, so this
    /// is left to the quick ones. The others recognise the language of each
    /// window by themselves.
    fn detect_language(
        &mut self,
        pcm: &[i16],
        candidate_languages: Vec<String>,
    ) -> Result<Option<(String, f32)>> {
        /// Of a whole sentence only: they do not say how sure they are.
        const LIKELY: f32 = 0.6;
        if !self.names_languages || !self.languages.detects() {
            return Ok(None);
        }
        let options = TranscribeOptions {
            candidate_languages,
            ..Default::default()
        };
        let said = self.transcribe(pcm, &options)?;
        let language = said.into_iter().find_map(|s| s.language);
        Ok(language.map(|l| (l, LIKELY)))
    }

    /// Nemotron never says which language it heard, and tends to write English
    /// spoken with an Indian accent in Hindi letters or not at all. Reading the
    /// same sound as English settles both. Other languages stay unnamed.
    fn name_language(
        &mut self,
        samples: &[f32],
        mut found: Transcript,
        options: &TranscribeOptions,
    ) -> Result<Transcript> {
        let candidates = &options.candidate_languages;
        let hindi = text::is_devanagari(&found.text);
        if !hindi && script::main(&found.text).is_some() {
            // Its letters say more than reading it as English would.
            return Ok(found);
        }
        if let Some(english) = self.languages.find_allowed("en", candidates) {
            let mut read = self.run_once(samples, Some(&english), self.finest)?;
            read.language = Some(english);
            // Some models listen to no wish: the same again proves nothing.
            let ignored = hindi && read.text == found.text;
            if ignored {
                found.language = self.languages.find_allowed("hi", candidates);
                return Ok(found);
            }
            if hindi || found.text.trim().is_empty() {
                if text::is_really_english(&read, &found, self.english_before) {
                    return Ok(read);
                }
            } else if text::same_words(&read.text, &found.text) {
                found.language = read.language;
            }
        }
        if hindi {
            found.language = self.languages.find_allowed("hi", candidates);
        }
        Ok(found)
    }

    fn run_once(
        &mut self,
        samples: &[f32],
        language: Option<&str>,
        timestamps: TimestampKind,
    ) -> Result<Transcript> {
        let options = RunOptions {
            timestamps,
            language: language.map(String::from),
            vocabulary: self.hints.clone(),
            ..Default::default()
        };
        ready()?;
        match self.session.run(samples, &options) {
            Ok(found) => Ok(found),
            // What came before a loop or the length limit is still right.
            Err(
                Error::OutputTruncated {
                    partial: Some(found),
                    ..
                }
                | Error::OutputRepetition {
                    partial: Some(found),
                    ..
                },
            ) => Ok(*found),
            Err(Error::InputTooShort(_)) => Ok(Transcript::default()),
            Err(Error::OutOfMemory(_)) => Err(AppError::new(
                ErrorCode::InsufficientMemory,
                "There is not enough memory for this model",
            )
            .with_action("Close other apps, or choose a smaller model")),
            Err(_) if cancelled() => Err(AppError::cancelled()),
            Err(_) => Err(
                AppError::internal("The speech model could not transcribe this part")
                    .with_action("Try again, or choose another model"),
            ),
        }
    }
}
