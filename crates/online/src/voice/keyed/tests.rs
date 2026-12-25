//! Against a small server on this Mac. Nothing here reaches a real service.

use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const KEY: &str = "made-up-key";

struct Asked {
    /// With its address.
    line: String,
    headers: String,
    body: Vec<u8>,
}

impl Asked {
    fn has(&self, name: &str, value: &str) -> bool {
        let part = format!("name=\"{name}\"\r\n\r\n{value}\r\n");
        self.body.windows(part.len()).any(|w| w == part.as_bytes())
    }
}

fn read(stream: &TcpStream) -> Option<Asked> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok().filter(|n| *n > 0)?;
    let (mut headers, mut length) = (String::new(), 0);
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        if header.trim().is_empty() {
            break;
        }
        if let Some(n) = header.to_lowercase().strip_prefix("content-length:") {
            length = n.trim().parse().unwrap();
        }
        headers += &header;
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some(Asked {
        line,
        headers,
        body,
    })
}

/// Gives one of these answers to each request. A status of 0 hangs up.
fn server(answers: &[(u16, &str)]) -> (String, Receiver<Asked>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let home = format!("http://{}", listener.local_addr().unwrap());
    let answers: Vec<(u16, String)> = answers.iter().map(|(s, b)| (*s, b.to_string())).collect();
    let (tell, asked) = channel();
    std::thread::spawn(move || {
        for (status, body) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let Some(request) = read(&stream) else { return };
            let _ = tell.send(request);
            if status == 0 {
                continue;
            }
            let length = body.len();
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            );
        }
    });
    (home, asked)
}

fn service(which: VoiceService, home: &str) -> Keyed {
    Keyed::new(which, Zeroizing::new(KEY.into()), home).unwrap()
}

fn speech() -> Vec<i16> {
    (0..32_000).map(|i| (i % 200) as i16 * 50).collect()
}

fn ask(
    which: VoiceService,
    answers: &[(u16, &str)],
    options: &TranscribeOptions,
) -> (Result<Vec<SpeechSegment>>, Vec<Asked>) {
    let (home, asked) = server(answers);
    let result = service(which, &home).transcribe(&speech(), options, &CancelToken::default());
    (result, asked.try_iter().collect())
}

fn auto(languages: &[&str]) -> TranscribeOptions {
    TranscribeOptions {
        candidate_languages: languages.iter().map(|l| l.to_string()).collect(),
        ..Default::default()
    }
}

const MIXED: &str = r#"{"results":{"channels":[{"alternatives":[{
    "transcript":"Hello, வணக்கம்\nRavi.","confidence":0.9,"languages":["en","ta"],
    "words":[
        {"word":"hello","punctuated_word":"Hello,","start":0.1,"end":0.4,"confidence":0.98},
        {"word":"வணக்கம்","punctuated_word":"வணக்கம்","start":0.5,"end":1.0,"confidence":0.8},
        {"word":"ravi","punctuated_word":"Ravi.","start":1.1,"end":9.0,"confidence":0.6}]}]}]}}"#;

#[test]
fn deepgram_gives_words_with_their_times() {
    let mut options = auto(&["en", "ta", "sa"]);
    options.hints = vec!["Ravi & Co".into()];
    let (found, asked) = ask(VoiceService::Deepgram, &[(200, MIXED)], &options);
    let found = found.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].text, "Hello, வணக்கம் Ravi.");
    assert_eq!(found[0].language.as_deref(), Some("en"));
    let words: Vec<_> = found[0].words.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(words, ["Hello,", " வணக்கம்", " Ravi."]);
    let times: Vec<_> = found[0]
        .words
        .iter()
        .map(|w| (w.start_ms, w.end_ms))
        .collect();
    assert_eq!(times, [(100, 400), (500, 1000), (1100, 2000)]);
    assert_eq!((found[0].start_ms, found[0].end_ms), (100, 2000));

    let [asked] = asked.as_slice() else { panic!() };
    assert!(asked.line.starts_with("POST /v1/listen?model=nova-3&"));
    for part in [
        "&mip_opt_out=true&redact_usage=true&language=multi&language_hint=en&language_hint=ta&",
        "keyterm=Ravi%20%26%20Co ",
    ] {
        assert!(asked.line.contains(part), "{part} in {}", asked.line);
    }
    let headers = asked.headers.to_lowercase();
    assert!(headers.contains("authorization: token made-up-key"));
    assert!(headers.contains("content-type: audio/wav"));
    assert_eq!(&asked.body[..4], b"RIFF");
    assert_eq!(asked.body.len(), 44 + 64_000);
}

#[test]
fn deepgram_is_told_the_language_a_person_chose() {
    let chosen = |language: &str| TranscribeOptions {
        language: Some(language.into()),
        ..auto(&["en", "hi"])
    };
    for (options, code) in [
        (chosen("ta"), "&language=ta "),
        (chosen("ml"), "&language=ml "),
        (chosen("yue"), "&language=zh-HK "),
        (auto(&["hi"]), "&language=hi "),
        (auto(&[]), "&language=multi "),
    ] {
        let (_, asked) = ask(VoiceService::Deepgram, &[(200, "{}")], &options);
        assert!(asked[0].line.contains(code), "{}", asked[0].line);
    }
    let (found, asked) = ask(VoiceService::Deepgram, &[], &chosen("sa"));
    assert_eq!(found.unwrap_err().code, ErrorCode::InvalidInput);
    assert!(asked.is_empty(), "nothing is sent in vain");
}

#[test]
fn words_that_do_not_fit_the_text_are_left_out() {
    let body = r#"{"results":{"channels":[{"alternatives":[{"transcript":"One two three",
        "confidence":0.9,"words":[{"word":"one","punctuated_word":"One","start":0,"end":1}]}]}]}}"#;
    let (found, _) = ask(VoiceService::Deepgram, &[(200, body)], &auto(&[]));
    let found = found.unwrap();
    assert_eq!(found[0].text, "One two three");
    assert!(found[0].words.is_empty());
    assert_eq!((found[0].start_ms, found[0].end_ms), (0, 2000));
}

#[test]
fn openai_gets_a_form_and_gives_text() {
    let body = r#"{"text":" नमस्ते Ravi ","languages":[{"code":"hi"}],
        "logprobs":[{"token":"a","logprob":0.0},{"token":"b","logprob":-0.693147}]}"#;
    let options = TranscribeOptions {
        hints: vec!["Ravi".into(), "a<b".into(), "two\r\nlines".into()],
        ..auto(&["en", "hi"])
    };
    let (found, asked) = ask(VoiceService::OpenAi, &[(200, body)], &options);
    let found = found.unwrap();
    assert_eq!(found[0].text, "नमस्ते Ravi");
    assert_eq!(found[0].language.as_deref(), Some("hi"));
    assert!((found[0].confidence - 0.75).abs() < 0.01);
    assert!(found[0].words.is_empty());
    assert_eq!((found[0].start_ms, found[0].end_ms), (0, 2000));

    let [asked] = asked.as_slice() else { panic!() };
    assert!(asked.line.starts_with("POST /v1/audio/transcriptions "));
    let headers = asked.headers.to_lowercase();
    assert!(headers.contains("authorization: bearer made-up-key"));
    assert!(headers.contains("content-type: multipart/form-data; boundary="));
    for (name, value) in [
        ("model", "gpt-transcribe"),
        ("languages[]", "en"),
        ("languages[]", "hi"),
        ("keywords[]", "Ravi"),
    ] {
        assert!(asked.has(name, value), "{name}: {value}");
    }
    let text = String::from_utf8_lossy(&asked.body);
    assert_eq!(text.matches("keywords[]").count(), 1);
    assert!(text.contains("filename=\"speech.wav\""));
}

#[test]
fn openai_goes_on_without_a_language_it_does_not_know() {
    let refusal = r#"{"error":{"code":"invalid_value","param":"languages[0]"}}"#;
    let text = r#"{"text":"Hello"}"#;
    let (home, asked) = server(&[(400, refusal), (200, text), (200, text)]);
    let mut openai = service(VoiceService::OpenAi, &home);
    let options = auto(&["bo"]);
    for _ in 0..2 {
        let found = openai.transcribe(&speech(), &options, &CancelToken::default());
        assert_eq!(found.unwrap()[0].text, "Hello");
    }
    let hinted: Vec<bool> = asked.iter().map(|a| a.has("languages[]", "bo")).collect();
    assert_eq!(hinted, [true, false, false], "asked in vain only once");
}

#[test]
fn silence_costs_nothing() {
    for which in [VoiceService::Deepgram, VoiceService::OpenAi] {
        // Nobody listens there, so a request would fail.
        let mut service = service(which, "http://127.0.0.1:9");
        let none = CancelToken::default();
        let found = service.transcribe(&[0; 16_000], &auto(&[]), &none);
        assert_eq!(found.unwrap(), vec![]);
        assert!(!service.may_repeat());
        assert_eq!(service.descriptor().id, which.model_id());
    }
}

#[test]
fn a_moment_of_speech_is_long_enough() {
    let wav = sound::wav(&[900; 160]);
    assert_eq!(wav.len(), 44 + 16_000);
    assert_eq!(&wav[40..44], 16_000u32.to_le_bytes());
    assert_eq!(&wav[44..46], 900i16.to_le_bytes());
}

#[test]
fn a_broken_connection_is_tried_once_more() {
    let (found, asked) = ask(VoiceService::Deepgram, &[(0, ""), (200, MIXED)], &auto(&[]));
    assert_eq!(found.unwrap().len(), 1);
    assert_eq!(asked.len(), 2);
    let (found, asked) = ask(
        VoiceService::OpenAi,
        &[(0, ""), (0, ""), (200, "{}")],
        &auto(&[]),
    );
    assert_eq!(found.unwrap_err().code, ErrorCode::Network);
    assert_eq!(asked.len(), 2);
}

#[test]
fn refusals_say_what_to_do_and_are_not_repeated() {
    let spent = r#"{"error":{"type":"insufficient_quota","code":"credit_balance_exhausted"}}"#;
    let busy = r#"{"error":{"code":"rate_limit_exceeded"}}"#;
    let (deepgram, openai) = (VoiceService::Deepgram, VoiceService::OpenAi);
    for (which, status, body, code, says) in [
        (
            deepgram,
            401,
            "{}",
            ErrorCode::PermissionDenied,
            "did not accept your key",
        ),
        (deepgram, 402, "{}", ErrorCode::InvalidState, "no credit"),
        (deepgram, 429, "{}", ErrorCode::Network, "too many requests"),
        (deepgram, 503, "no JSON", ErrorCode::Network, "not working"),
        (deepgram, 302, "", ErrorCode::Internal, "could not use"),
        (
            deepgram,
            200,
            "no JSON",
            ErrorCode::Internal,
            "can't be read",
        ),
        (
            openai,
            401,
            "{}",
            ErrorCode::PermissionDenied,
            "did not accept your key",
        ),
        (openai, 429, spent, ErrorCode::InvalidState, "no credit"),
        (openai, 429, busy, ErrorCode::Network, "too many requests"),
        (
            openai,
            404,
            "{}",
            ErrorCode::PermissionDenied,
            "does not let this key",
        ),
    ] {
        let (found, asked) = ask(which, &[(status, body), (200, "{}")], &auto(&[]));
        let error = found.unwrap_err();
        assert_eq!(error.code, code, "{status}");
        assert!(error.message.contains(says), "{}", error.message);
        assert!(error.action.is_some());
        assert!(!format!("{error:?}").contains(KEY));
        assert_eq!(asked.len(), 1);
    }
}

#[test]
fn cancelling_does_not_wait_for_the_answer() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let home = format!("http://{}", listener.local_addr().unwrap());
    let cancel = CancelToken::default();
    let later = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        later.cancel();
    });
    let began = Instant::now();
    let mut openai = service(VoiceService::OpenAi, &home);
    let found = openai.transcribe(&speech(), &auto(&[]), &cancel);
    assert_eq!(found.unwrap_err().code, ErrorCode::Cancelled);
    assert!(began.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_key_is_checked_without_sound() {
    let limited = r#"{"err_code":"INSUFFICIENT_PERMISSIONS"}"#;
    let (deepgram, openai) = (VoiceService::Deepgram, VoiceService::OpenAi);
    for (which, status, body, good) in [
        (deepgram, 200, "{}", true),
        (deepgram, 401, r#"{"err_code":"INVALID_AUTH"}"#, false),
        (deepgram, 401, limited, true),
        (deepgram, 500, "{}", false),
        (openai, 200, "{}", true),
        (openai, 401, "{}", false),
        (openai, 403, "{}", true),
        (openai, 404, "{}", false),
    ] {
        let (home, asked) = server(&[(status, body)]);
        let result = check_key_at(&home, which, &format!(" {KEY}\n"));
        assert_eq!(result.is_ok(), good, "{which:?} {status} {body}");
        let asked = asked.recv().unwrap();
        assert!(asked.line.starts_with("GET /v1/"));
        assert!(asked.body.is_empty());
    }
}

#[test]
fn what_cannot_be_a_key_is_not_sent() {
    let long = "k".repeat(LONGEST_KEY + 1);
    for key in ["", "  ", "two words", "a\nb", "kéy", &long] {
        let error = check_key(VoiceService::Deepgram, key).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput);
    }
    assert!(check_key(VoiceService::Codex, KEY).is_err());
}
