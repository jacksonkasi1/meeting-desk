//! OpenAI's model for recorded speech.
//! <https://developers.openai.com/api/docs/guides/speech-to-text>

use super::http::{no_credit, not_allowed, refused, unreadable, wrong_key, Answer, Http, Post};
use md_types::*;
use serde_json::Value;
use zeroize::Zeroizing;

/// The one OpenAI recommends for recorded speech in its own language. Only
/// `whisper-1` tells when each word was said, but it is switched off in
/// February 2027, and Whisper already runs on this Mac.
const MODEL: &str = "gpt-transcribe";

/// Reasons to refuse for which waiting does not help.
const NO_CREDIT: [&str; 7] = [
    "credit_balance_exhausted",
    "billing_not_active",
    "project_spend_limit_exceeded",
    "api_key_spend_limit_exceeded",
    "organization_spend_limit_exceeded",
    "organization_usage_limit_exceeded",
    "insufficient_quota",
];

/// What was learnt from earlier requests.
#[derive(Default)]
pub struct Memory {
    /// Languages it did not accept, so that they are not tried each time.
    refused: Option<Vec<String>>,
}

/// The languages to expect. The model finds out by itself which it is.
fn languages(options: &TranscribeOptions) -> Vec<String> {
    let all = match &options.language {
        Some(one) => std::slice::from_ref(one),
        None => &options.candidate_languages,
    };
    let code = |l: &String| if l == "jw" { "jv".into() } else { l.clone() };
    all.iter().map(code).collect()
}

/// One of these signs would make it refuse everything.
fn is_plain(hint: &str) -> bool {
    !hint.trim().is_empty() && !hint.contains(|c: char| c.is_control() || c == '<' || c == '>')
}

fn post(wav: &[u8], languages: &[String], hints: &[String]) -> Post {
    // Random, so nothing in a name or in the sound can end a part early.
    let line = uuid::Uuid::new_v4().simple().to_string();
    let mut fields = vec![
        ("model", MODEL),
        ("response_format", "json"),
        ("include[]", "logprobs"),
    ];
    fields.extend(languages.iter().map(|l| ("languages[]", l.as_str())));
    let plain = hints.iter().filter(|h| is_plain(h));
    fields.extend(plain.map(|h| ("keywords[]", h.as_str())));
    let mut head = String::new();
    for (name, value) in fields {
        head += &format!(
            "--{line}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        );
    }
    head += &format!(
        "--{line}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
    );
    let tail = format!("\r\n--{line}--\r\n");
    let mut body = Zeroizing::new(Vec::with_capacity(head.len() + wav.len() + tail.len()));
    body.extend_from_slice(head.as_bytes());
    body.extend_from_slice(wav);
    body.extend_from_slice(tail.as_bytes());
    Post {
        path: "/v1/audio/transcriptions",
        query: vec![],
        content_type: format!("multipart/form-data; boundary={line}"),
        body,
    }
}

pub fn transcribe(
    http: &Http,
    memory: &mut Memory,
    wav: &[u8],
    length_ms: i64,
    options: &TranscribeOptions,
    cancel: &CancelToken,
) -> Result<Option<SpeechSegment>> {
    let mut languages = languages(options);
    if memory.refused.as_ref() == Some(&languages) {
        languages.clear();
    }
    let mut answer = http.post(post(wav, &languages, &options.hints), cancel)?;
    // It has no public list of the languages it takes a hint for. Without one
    // it still hears them, and a refused request is not paid.
    if answer.status == 400 && !languages.is_empty() && is_about_languages(&answer.body) {
        answer = http.post(post(wav, &[], &options.hints), cancel)?;
        memory.refused = Some(languages);
    }
    if answer.status != 200 {
        return Err(reason(http.service, &answer));
    }
    let Some(text) = answer.body["text"].as_str().map(str::trim) else {
        return Err(unreadable(http.service));
    };
    if text.is_empty() {
        return Ok(None);
    }
    let found = answer.body["languages"][0]["code"].as_str();
    Ok(Some(SpeechSegment {
        start_ms: 0,
        end_ms: length_ms,
        text: text.to_owned(),
        language: found.map(str::to_owned).or(options.language.clone()),
        // This model does not say when each word was said.
        words: vec![],
        no_speech_probability: 0.0,
        confidence: confidence(&answer.body["logprobs"]),
    }))
}

fn is_about_languages(body: &Value) -> bool {
    let param = body["error"]["param"].as_str();
    param.is_some_and(|p| p.starts_with("language"))
}

/// The mean probability of its tokens, as local models give it.
fn confidence(given: &Value) -> f32 {
    let all: Vec<f64> = given
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|token| token["logprob"].as_f64())
        .map(|log| log.exp().clamp(0.0, 1.0))
        .collect();
    if all.is_empty() {
        return 1.0;
    }
    (all.iter().sum::<f64>() / all.len() as f64) as f32
}

fn reason(service: VoiceService, answer: &Answer) -> AppError {
    let error = &answer.body["error"];
    let says = |value: &Value| value.as_str().is_some_and(|v| NO_CREDIT.contains(&v));
    if answer.status == 429 && (says(&error["code"]) || says(&error["type"])) {
        return no_credit(service);
    }
    if answer.status == 404 {
        return not_allowed(service);
    }
    refused(service, answer.status)
}

/// Asks for the description of the model, which costs nothing.
pub fn check_key(http: &Http) -> Result<()> {
    let answer = http.get(&format!("/v1/models/{MODEL}"))?;
    match answer.status {
        200 => Ok(()),
        // A key limited to some work may not look at models, and can still be
        // allowed to transcribe. A wrong key is a 401.
        403 => Ok(()),
        401 => Err(wrong_key(http.service)),
        _ => Err(reason(http.service, &answer)),
    }
}
