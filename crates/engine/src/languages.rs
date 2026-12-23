//! Keeps each recognition window to one language. Given two, a speech model
//! may translate one into the other instead of writing what was said.

use md_types::{AppError, ErrorCode, ModelDescriptor, Result, Span};

/// Shorter phrases say too little to identify a language.
pub const MIN_PHRASE_MS: i64 = 800;
const MAX_PHRASE_MS: i64 = 10_000;
const PHRASE_PAUSE_MS: i64 = 350;
/// Below this, the language of the surrounding speech is more likely right.
const SURE: f32 = 0.8;
/// A full sentence needs less. Its probability is often split between close
/// relatives such as Hindi and Urdu, which says nothing against a change.
const SENTENCE_MS: i64 = 2_000;
const SURE_OF_SENTENCE: f32 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub struct LanguageRun {
    pub language: Option<String>,
    pub speech: Vec<Span>,
}

/// Groups speech into phrases separated by pauses.
pub fn phrases(speech: &[Span]) -> Vec<Vec<Span>> {
    let mut out: Vec<Vec<Span>> = Vec::new();
    for s in speech {
        match out.last_mut() {
            Some(p)
                if s.start_ms - p[p.len() - 1].end_ms < PHRASE_PAUSE_MS
                    && s.end_ms - p[0].start_ms <= MAX_PHRASE_MS =>
            {
                p.push(*s)
            }
            _ => out.push(vec![*s]),
        }
    }
    out
}

/// The language of a phrase, if it was recognised clearly enough.
pub fn certain<'a>(phrase: &[Span], found: &'a Option<(String, f32)>) -> Option<&'a str> {
    let long = phrase[phrase.len() - 1].end_ms - phrase[0].start_ms >= SENTENCE_MS;
    let needed = if long { SURE_OF_SENTENCE } else { SURE };
    let (language, probability) = found.as_ref()?;
    (*probability >= needed).then_some(language.as_str())
}

/// Joins neighbouring phrases in one language. Unsure phrases take the
/// language before them, or after them at the start.
pub fn runs(phrases: Vec<Vec<Span>>, detected: &[Option<(String, f32)>]) -> Vec<LanguageRun> {
    let sure: Vec<Option<String>> = phrases
        .iter()
        .zip(detected)
        .map(|(p, found)| certain(p, found).map(str::to_owned))
        .collect();
    let mut current = sure.iter().find_map(Clone::clone);
    let mut out: Vec<LanguageRun> = Vec::new();
    for (phrase, sure) in phrases.into_iter().zip(sure) {
        current = sure.or(current);
        match out.last_mut() {
            Some(run) if run.language == current => run.speech.extend(phrase),
            _ => out.push(LanguageRun {
                language: current.clone(),
                speech: phrase,
            }),
        }
    }
    out
}

/// One run per phrase.
pub fn by_phrase(runs: Vec<LanguageRun>) -> Vec<LanguageRun> {
    runs.into_iter()
        .flat_map(|run| {
            let language = run.language;
            phrases(&run.speech)
                .into_iter()
                .map(move |speech| LanguageRun {
                    language: language.clone(),
                    speech,
                })
        })
        .collect()
}

/// Refuses a language the model was not trained on: it would write something
/// plausible and wrong.
pub fn check(model: &ModelDescriptor, language: Option<&str>) -> Result<()> {
    let any = model.languages.is_empty() || model.languages.iter().any(|l| l == "multilingual");
    match language {
        Some(l) if !any && !model.languages.iter().any(|m| m == l) => Err(AppError::new(
            ErrorCode::InvalidInput,
            format!(
                "{} does not understand the language of this meeting.",
                model.name
            ),
        )
        .with_action("Choose another speech model in AI Models, then try again.")),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(a: i64, b: i64) -> Span {
        Span {
            start_ms: a,
            end_ms: b,
        }
    }

    fn heard(code: &str, p: f32) -> Option<(String, f32)> {
        Some((code.into(), p))
    }

    #[test]
    fn a_hindi_sentence_between_english_ones_gets_its_own_window() {
        let p = phrases(&[
            span(0, 2000),
            span(2100, 3000),
            span(4000, 7000),
            span(8000, 9000),
        ]);
        assert_eq!(p.len(), 3);
        let r = runs(
            p,
            &[heard("en", 0.99), heard("hi", 0.52), heard("en", 0.97)],
        );
        let languages: Vec<_> = r.iter().map(|r| r.language.as_deref()).collect();
        assert_eq!(languages, [Some("en"), Some("hi"), Some("en")]);
        assert_eq!(r[0].speech.len(), 2);
    }

    #[test]
    fn doubtful_phrases_follow_their_neighbours() {
        let p = phrases(&[
            span(0, 500),
            span(1000, 3000),
            span(4000, 4500),
            span(5000, 7000),
        ]);
        let r = runs(
            p,
            &[None, heard("ta", 0.9), heard("cy", 0.4), heard("ta", 0.9)],
        );
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].language.as_deref(), Some("ta"));
        assert_eq!(r[0].speech.len(), 4);
    }

    #[test]
    fn phrases_can_be_kept_apart() {
        let run = LanguageRun {
            language: Some("en".into()),
            speech: vec![span(0, 1000), span(1100, 2000), span(3000, 4000)],
        };
        let runs = by_phrase(vec![run]);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].speech.len(), 2);
    }

    #[test]
    fn nothing_detected_leaves_the_choice_to_the_model() {
        let r = runs(phrases(&[span(0, 500), span(1000, 1400)]), &[None, None]);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].language, None);
    }
}
