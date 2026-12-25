//! Deepgram's model for recorded speech.
//! <https://developers.deepgram.com/reference/speech-to-text/listen-pre-recorded>

use super::http::{refused, unreadable, wrong_key, Http, Post};
use md_types::*;
use serde_json::Value;
use zeroize::Zeroizing;

/// The one Deepgram recommends for meetings. Always named, because without a
/// name an old one answers.
const MODEL: &str = "nova-3";

/// Deepgram takes up to 500 tokens of names. None is shorter than one byte.
const HINT_BYTES: usize = 500;

/// Languages it tells apart by itself, also within one sentence.
const TOLD_APART: &str = "af ar be bn bs bg ca zh hr cs da nl en et fi fr gl de el gu he hi hu id it ja kn ko lv lt mk ms mr no fa pl pt ro ru sr sk sl es sv tl ta te th tr uk vi";
/// Further ones, which have to be chosen.
const ONLY_CHOSEN: &str = "sq am hy as az eu ka ha is kk ml mn ne ps pa sd si sw ur uz cy yo";

/// Its name for a language of ours, among `known`.
fn code(language: &str, known: &[&str]) -> Option<String> {
    let ours = match language {
        "yue" => return Some("zh-HK".into()),
        "nn" => "no",
        other => other,
    };
    let mut all = known.iter().flat_map(|list| list.split(' '));
    all.find(|code| *code == ours).map(Into::into)
}

/// English would be assumed without one of these.
fn language(options: &TranscribeOptions) -> Result<Vec<(&'static str, String)>> {
    let one = match (&options.language, options.candidate_languages.as_slice()) {
        (Some(language), _) => Some(language),
        (None, [only]) => Some(only),
        _ => None,
    };
    if let Some(language) = one {
        let code = code(language, &[TOLD_APART, ONLY_CHOSEN]).ok_or_else(|| {
            AppError::new(
                ErrorCode::InvalidInput,
                "Deepgram does not know this language.",
            )
            .with_action("Choose another language, or On this Mac in AI Models, under Speech.")
        })?;
        return Ok(vec![("language", code)]);
    }
    let mut out = vec![("language", "multi".into())];
    // An unknown name would fail the whole request.
    let expected = options.candidate_languages.iter();
    out.extend(
        expected
            .filter_map(|l| code(l, &[TOLD_APART]))
            .map(|code| ("language_hint", code)),
    );
    Ok(out)
}

fn query(options: &TranscribeOptions) -> Result<Vec<(&'static str, String)>> {
    let yes = || "true".to_owned();
    let mut query = vec![
        ("model", MODEL.to_owned()),
        ("smart_format", yes()),
        // The sound is not kept to train models, and the names below not in
        // the list of past requests.
        ("mip_opt_out", yes()),
        ("redact_usage", yes()),
    ];
    query.extend(language(options)?);
    let mut left = HINT_BYTES;
    for hint in &options.hints {
        let Some(rest) = left.checked_sub(hint.len()) else {
            break;
        };
        left = rest;
        query.push(("keyterm", hint.clone()));
    }
    Ok(query)
}

pub fn transcribe(
    http: &Http,
    wav: &Zeroizing<Vec<u8>>,
    length_ms: i64,
    options: &TranscribeOptions,
    cancel: &CancelToken,
) -> Result<Option<SpeechSegment>> {
    let post = Post {
        path: "/v1/listen",
        query: query(options)?,
        content_type: "audio/wav".into(),
        body: wav.clone(),
    };
    let answer = http.post(post, cancel)?;
    if answer.status != 200 {
        return Err(refused(http.service, answer.status));
    }
    let heard = &answer.body["results"]["channels"][0]["alternatives"][0];
    let Some(text) = heard["transcript"].as_str() else {
        return Err(unreadable(http.service));
    };
    // Its paragraphs are of one phrase only.
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Ok(None);
    }
    let confidence = share(&heard["confidence"]);
    let words = words(&text, &heard["words"], length_ms, confidence);
    let main = heard["languages"][0].as_str();
    let language = main.map(str::to_owned).or(options.language.clone());
    Ok(Some(SpeechSegment {
        start_ms: words.first().map_or(0, |w| w.start_ms),
        end_ms: words.last().map_or(length_ms, |w| w.end_ms),
        text,
        // "en-GB" is "en" here.
        language: language.and_then(|l| l.split('-').next().map(str::to_owned)),
        words,
        no_speech_probability: 0.0,
        confidence,
    }))
}

fn share(value: &Value) -> f32 {
    value.as_f64().unwrap_or(1.0).clamp(0.0, 1.0) as f32
}

/// The words with their times. Put together they are exactly `text`, spaces
/// included. Empty if they do not fit it, so that nothing gets lost.
fn words(text: &str, given: &Value, length_ms: i64, usual: f32) -> Vec<Word> {
    let mut out: Vec<Word> = vec![];
    let mut rest = text;
    for word in given.as_array().into_iter().flatten() {
        let written = word["punctuated_word"].as_str().or(word["word"].as_str());
        let Some(written) = written.map(str::trim).filter(|w| !w.is_empty()) else {
            continue;
        };
        let Some(at) = rest.find(written) else {
            return vec![];
        };
        // Only spaces may lie between two words.
        if !rest[..at].trim().is_empty() {
            return vec![];
        }
        let (this, after) = rest.split_at(at + written.len());
        rest = after;
        let (Some(start), Some(end)) = (word["start"].as_f64(), word["end"].as_f64()) else {
            return vec![];
        };
        let ms = |seconds: f64| ((seconds * 1000.0).round() as i64).clamp(0, length_ms);
        let start_ms = ms(start).max(out.last().map_or(0, |w| w.start_ms));
        out.push(Word {
            start_ms,
            end_ms: ms(end).max(start_ms),
            text: this.to_owned(),
            probability: word["confidence"]
                .as_f64()
                .map_or(usual, |p| p.clamp(0.0, 1.0) as f32),
        });
    }
    if rest.trim().is_empty() {
        out
    } else {
        vec![]
    }
}

/// Lists the person's projects, which is not kept or shown.
pub fn check_key(http: &Http) -> Result<()> {
    let answer = http.get("/v1/projects")?;
    // A real key that may only transcribe is refused here, and says so.
    let limited = answer.body["err_code"] == "INSUFFICIENT_PERMISSIONS";
    match answer.status {
        200 => Ok(()),
        401 | 403 if limited => Ok(()),
        401 | 403 => Err(wrong_key(http.service)),
        status => Err(refused(http.service, status)),
    }
}
