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

/// Other languages of a meeting are believed from this share of the speech.
const SHARE: f32 = 0.15;
/// Or from one sentence that leaves no doubt.
const BEYOND_DOUBT: f32 = 0.9;
/// Commonly spoken together in one meeting, often in one sentence.
const TOGETHER: [&str; 9] = ["en", "hi", "ta", "te", "kn", "ml", "mr", "bn", "gu"];

/// A rare language has to be this much likelier than the usual ones.
const CLEARLY: f32 = 0.6;

/// The languages really spoken in a meeting.
#[derive(Debug, Default, PartialEq)]
pub struct Spoken {
    /// Beyond question, the main one first.
    pub usual: Vec<String>,
    /// Heard now and then, and at home beside the main one.
    pub rare: Vec<String>,
}

/// Works out the languages from what each phrase sounded like, how sure that
/// was and how long it was. A short or unclear phrase can sound like any of a
/// hundred languages; one that turns up once, far from the others, was
/// misheard.
pub fn spoken(heard: &[(&str, f32, i64)]) -> Spoken {
    let mut totals: Vec<(&str, i64, bool)> = Vec::new();
    for &(language, probability, ms) in heard {
        let clear = probability >= BEYOND_DOUBT && ms >= SENTENCE_MS;
        match totals.iter_mut().find(|t| t.0 == language) {
            Some(t) => {
                t.1 += ms;
                t.2 |= clear;
            }
            None => totals.push((language, ms, clear)),
        }
    }
    totals.sort_by_key(|t| std::cmp::Reverse(t.1));
    let all: i64 = totals.iter().map(|t| t.1).sum();
    let mut spoken = Spoken::default();
    for (language, ms, clear) in totals {
        let main = spoken.usual.first().map_or(language, String::as_str);
        let share = ms as f32 / all.max(1) as f32;
        if language == main || language == "en" || clear || share >= SHARE {
            spoken.usual.push(language.to_owned());
        } else if TOGETHER.contains(&language) && TOGETHER.contains(&main) {
            spoken.rare.push(language.to_owned());
        }
    }
    spoken
}

impl Spoken {
    /// Settles a phrase that sounded like `heard`. `detect` listens to it
    /// again, among the languages given.
    pub fn settle(
        &self,
        heard: Option<&str>,
        detect: impl FnOnce(&[String]) -> Result<Option<(String, f32)>>,
    ) -> Result<Option<(String, f32)>> {
        let is = |list: &[String]| heard.is_some_and(|h| list.iter().any(|l| l == h));
        let Some(main) = self.usual.first() else {
            return Ok(None);
        };
        if let (true, Some(heard)) = (is(&self.usual), heard) {
            return Ok(Some((heard.to_owned(), 1.0)));
        }
        let mut among = self.usual.clone();
        if let (true, Some(heard)) = (is(&self.rare), heard) {
            // Few enough to be compared one by one.
            among.truncate(2);
            among.push(heard.to_owned());
        }
        if among.len() == 1 {
            return Ok(Some((main.clone(), 1.0)));
        }
        let found = detect(&among)?;
        Ok(match found {
            Some((l, p)) if self.rare.contains(&l) && p < CLEARLY => Some((main.clone(), 1.0)),
            other => other,
        })
    }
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
    fn languages_heard_once_by_mistake_are_not_spoken() {
        let call = [
            ("ta", 0.7, 60_000),
            ("en", 0.7, 8_000),
            ("no", 0.6, 2_500),
            ("pa", 0.6, 3_000),
            ("ko", 0.6, 1_000),
            ("ta", 0.8, 20_000),
        ];
        let found = spoken(&call);
        assert_eq!(found.usual, ["ta", "en"]);
        assert!(found.rare.is_empty());
    }

    #[test]
    fn a_language_really_spoken_is_kept() {
        let usual = |heard: &[(&str, f32, i64)]| spoken(heard).usual;
        let french = [("en", 0.9, 40_000), ("fr", 0.97, 3_000)];
        assert_eq!(usual(&french), ["en", "fr"]);
        let half = [("de", 0.6, 10_000), ("fr", 0.6, 9_000)];
        assert_eq!(usual(&half), ["de", "fr"]);
        assert!(usual(&[]).is_empty());
    }

    #[test]
    fn a_rare_language_has_to_be_clearly_likelier() {
        let call = spoken(&[("ta", 0.8, 40_000), ("en", 0.8, 9_000), ("mr", 0.8, 3_000)]);
        assert_eq!(call.rare, ["mr"]);
        let again = |p: f32| {
            let settled = call.settle(Some("mr"), |among| {
                assert_eq!(among, ["ta", "en", "mr"]);
                Ok(heard("mr", p))
            });
            settled.unwrap().unwrap().0
        };
        assert_eq!(again(0.5), "ta");
        assert_eq!(again(0.9), "mr");
        let usual = call.settle(Some("en"), |_| panic!("already known"));
        assert_eq!(usual.unwrap().unwrap().0, "en");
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
