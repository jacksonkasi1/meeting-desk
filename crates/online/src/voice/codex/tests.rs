//! With a script in place of Codex and a second connection on this Mac in
//! place of the service: nothing is sent anywhere.

use super::*;
use std::net::UdpSocket;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use str0m::change::SdpOffer;
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, Input, Output, Rtc};

/// Hands the offer to the test in a file, and takes the answer from another.
pub(super) fn codex(dir: &Path, start: &str) -> PathBuf {
    let path = dir.join("program");
    let script = format!(
        r#"#!/bin/sh
while IFS= read -r line; do
  printf '%s\n' "$line" >> "$0.log"
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case "$line" in
    *'"initialize"'*) echo "{{\"id\":$id,\"result\":{{}}}}";;
    *account/read*) echo "{{\"id\":$id,\"result\":{{\"account\":{{\"type\":\"chatgpt\"}}}}}}";;
    *config/read*) echo "{{\"id\":$id,\"result\":{{\"config\":{{}}}}}}";;
    *thread/start*) echo "{{\"id\":$id,\"result\":{{\"thread\":{{\"id\":\"t\"}}}}}}";;
    *thread/realtime/start*) {start};;
    *thread/realtime/stop*) echo "{{\"id\":$id,\"result\":{{}}}}";;
  esac
done
"#
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, PermissionsExt::from_mode(0o700)).unwrap();
    path
}

pub(super) const ANSWERS: &str = r#"printf '%s\n' "$line" > "$0.start"; mv "$0.start" "$0.offer"
  while [ ! -f "$0.answer" ]; do sleep 0.02; done
  cat "$0.answer"; rm "$0.answer""#;

/// Packets of sound, not silence, after which each word is said. What waited
/// arrives shortened. The third comes well into the next line, since nothing is
/// understood at once.
const AFTER: [usize; 3] = [24, 48, 100];

/// Says one word after the other while it hears sound.
fn service(program: &Path, words: &[&str], calls: usize) {
    for _ in 0..calls {
        let offer = program.with_extension("offer");
        while !offer.exists() {
            std::thread::sleep(Duration::from_millis(10));
        }
        let start: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&offer).unwrap()).unwrap();
        std::fs::remove_file(&offer).unwrap();
        let sdp = start["params"]["transport"]["sdp"].as_str().unwrap();

        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let address = socket.local_addr().unwrap();
        let mut rtc = Rtc::builder()
            .set_crypto_provider(std::sync::Arc::new(str0m::crypto::from_feature_flags()))
            .build(Instant::now());
        rtc.add_local_candidate(Candidate::host(address, Protocol::Udp).unwrap());
        let offer = SdpOffer::from_sdp_string(sdp).unwrap();
        let answer = rtc.sdp_api().accept_offer(offer).unwrap();
        let answer = serde_json::json!({
            "method": "thread/realtime/sdp",
            "params": {"threadId": "t", "sdp": answer.to_sdp_string()},
        });
        let draft = program.with_extension("draft");
        std::fs::write(&draft, format!("{answer}\n")).unwrap();
        std::fs::rename(draft, program.with_extension("answer")).unwrap();

        let (mut channel, mut heard, mut said) = (None, 0, 0);
        let mut last = Instant::now();
        let mut buffer = vec![0; 2000];
        // Until the caller has hung up.
        while last.elapsed() < Duration::from_millis(500) {
            loop {
                match rtc.poll_output().unwrap() {
                    Output::Timeout(_) => break,
                    Output::Transmit(out) => {
                        let _ = socket.send_to(&out.contents, out.destination);
                    }
                    Output::Event(Event::ChannelOpen(id, label)) => {
                        assert_eq!(label, "oai-events");
                        channel = Some(id);
                    }
                    // Silence makes smaller packets.
                    Output::Event(Event::MediaData(data)) if data.data.len() > 90 => heard += 1,
                    Output::Event(_) => {}
                }
            }
            if let Some(id) = channel.filter(|_| said < words.len() && heard >= AFTER[said]) {
                for (kind, text) in [("output", "Yes."), ("input", words[said])] {
                    let message = serde_json::json!({
                        "type": format!("{kind}_transcript.added"), "item": {"text": text},
                    });
                    let mut channel = rtc.channel(id).unwrap();
                    channel
                        .write(false, message.to_string().as_bytes())
                        .unwrap();
                }
                said += 1;
            }
            let wait = Some(Duration::from_millis(5));
            socket.set_read_timeout(wait).unwrap();
            if let Ok((size, source)) = socket.recv_from(&mut buffer) {
                last = Instant::now();
                let receive = Receive {
                    proto: Protocol::Udp,
                    source,
                    destination: address,
                    contents: buffer[..size].try_into().unwrap(),
                };
                rtc.handle_input(Input::Receive(Instant::now(), receive))
                    .unwrap();
            }
            rtc.handle_input(Input::Timeout(Instant::now())).unwrap();
        }
    }
}

fn speech(ms: usize) -> Vec<i16> {
    (0..ms * HEARD_MS)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            ((t * 300.0 * std::f32::consts::TAU).sin() * 9000.0) as i16
        })
        .collect()
}

#[test]
fn words_arrive_while_somebody_speaks_and_again_after_a_new_call() {
    let dir = tempfile::tempdir().unwrap();
    let program = codex(dir.path(), ANSWERS);
    let other = program.clone();
    let service = std::thread::spawn(move || service(&other, &[" Good", " morning", ". Thank"], 2));

    let mut voice = LiveVoice::new(program.clone());
    let cancel = CancelToken::default();
    let options = TranscribeOptions {
        candidate_languages: vec!["en".into(), "ta".into()],
        hints: vec!["Nila".into()],
        ..Default::default()
    };
    // What the engine sends first, to see whether it works.
    let nothing = voice.transcribe(&[0; 16_000], &options, &cancel).unwrap();
    assert!(nothing.is_empty());

    let line = [speech(1300), vec![0; 200 * HEARD_MS]].concat();
    let (first, rest) = line.split_at(800 * HEARD_MS);
    let so_far = voice.listen(first, &options, true, &cancel).unwrap();
    assert_eq!(so_far.as_deref(), Some(""));
    std::thread::sleep(Duration::from_millis(1000));
    let so_far = voice.listen(rest, &options, false, &cancel).unwrap();
    assert_eq!(so_far.as_deref(), Some("Good"), "its own voice is left out");
    let ending = Instant::now();
    let said = voice.transcribe(&line, &options, &cancel).unwrap();
    assert!(ending.elapsed() < Duration::from_millis(300), "no waiting");
    voice.finish_words(&cancel).unwrap();
    let rest = voice.rest_of_line().unwrap_or_default();
    assert_eq!(format!("{}{rest}", said[0].text), "Good morning");
    assert_eq!(said[0].end_ms, 1500);

    // The end of the sentence before does not open the next line.
    let said = voice.transcribe(&speech(1500), &options, &cancel).unwrap();
    assert_eq!(said[0].text, "Thank");

    // A word that came once its line had been taken belongs to that line,
    // whether or not the line had words by then.
    assert_eq!(voice.rest_of_line().as_deref(), Some("."), "of the first");
    voice.call.as_ref().unwrap().wire.state().heard = " you".into();
    voice.finish_words(&cancel).unwrap();
    assert_eq!(voice.rest_of_line().as_deref(), Some(" you"));

    // A word that came after everything had ended.
    voice.call.as_ref().unwrap().wire.state().heard = " late".into();
    voice.call.as_ref().unwrap().wire.state().rest = "r".into();
    voice.forget_words();
    assert_eq!(voice.so_far(), "");
    assert_eq!(voice.rest_of_line(), None);

    voice.call.as_ref().unwrap().wire.end();
    let said = voice.transcribe(&speech(700), &options, &cancel).unwrap();
    assert_eq!(said[0].text, "Good", "a call that ended is made again");
    voice.unload();
    service.join().unwrap();

    let log = std::fs::read_to_string(program.with_extension("log")).unwrap();
    assert_eq!(log.matches("\"initialize\"").count(), 1, "Codex stays");
    assert_eq!(log.matches("thread/realtime/stop").count(), 2);
    for part in [
        r#""ephemeral":true"#,
        r#""clientManagedHandoffs":true"#,
        r#""includeStartupContext":false"#,
        "Languages spoken: en, ta.",
        "Nila",
    ] {
        assert!(log.contains(part), "{part}");
    }
}

#[test]
fn a_call_that_is_refused_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let refuses = r#"echo "{\"id\":$id,\"error\":{\"message\":\"no\"}}""#;
    let mut voice = LiveVoice::new(codex(dir.path(), refuses));
    let options = TranscribeOptions::default();
    let failed = voice
        .transcribe(&speech(500), &options, &CancelToken::default())
        .unwrap_err();
    assert_eq!(failed.code, ErrorCode::Network);
    assert!(failed.action.is_some());
}

#[test]
fn without_a_plan_no_sound_is_given() {
    let dir = tempfile::tempdir().unwrap();
    let program = codex(dir.path(), ANSWERS);
    let script = std::fs::read_to_string(&program).unwrap();
    std::fs::write(&program, script.replace("chatgpt", "apiKey")).unwrap();
    let other = program.clone();
    let service = std::thread::spawn(move || service(&other, &[], 1));
    let mut voice = LiveVoice::new(program);
    let options = TranscribeOptions::default();
    let failed = voice
        .transcribe(&speech(500), &options, &CancelToken::default())
        .unwrap_err();
    assert_eq!(failed.code, crate::provider::signed_out(APP).code);
    assert!(voice.call.is_none() && voice.codex.is_none());
    service.join().unwrap();
}

#[test]
fn a_line_that_ends_in_silence_is_known() {
    assert!(ends_quietly(
        &[speech(900), vec![3; 200 * HEARD_MS]].concat()
    ));
    assert!(!ends_quietly(&speech(900)));
}

#[test]
fn nobody_waits_longer_than_for_the_last_word() {
    // Speech ended `quiet` ms ago, 5 s into the call; the last word came
    // `word` ms ago and was placed at `at`.
    let complete = |quiet: u64, word: Option<u64>, at: u64, text: &str| {
        let ago = |ms| Instant::now().checked_sub(Duration::from_millis(ms));
        let wire = link::Wire::default();
        let mut state = wire.state();
        state.spoke = ago(quiet).map(|t| (t, 5000));
        state.last_word = word.and_then(ago);
        state.set_placed(at);
        state.heard = text.into();
        state.is_complete()
    };
    assert!(
        complete(1300, Some(100), 5600, " on Tuesday"),
        "it is there"
    );
    assert!(!complete(1200, Some(100), 5400, " on"), "one may follow");
    assert!(
        !complete(1300, Some(100), 5600, " பேசுற"),
        "or its last letter"
    );
    assert!(complete(1500, Some(300), 5600, " பேசுறது"));
    assert!(
        !complete(900, Some(500), 5000, " on"),
        "too soon for the last"
    );
    assert!(complete(1400, Some(600), 5200, " on"), "nothing came");
    assert!(
        complete(3000, Some(1800), 5600, " பேசுறது"),
        "a pause before"
    );
    assert!(complete(1400, None, 0, ""));
}

#[test]
fn the_last_letters_of_a_word_stay_on_its_line() {
    let line = |before: &str, begun_ms: Option<u64>, pieces: &[&str]| {
        let wire = link::Wire::default();
        let say = |text: &str| {
            let message = serde_json::json!({
                "type": "input_transcript.added", "item": {"text": text},
            });
            wire.message(message.to_string().as_bytes());
        };
        say(before);
        let mut state = wire.state();
        state.heard.clear();
        state.cut = true;
        state.began = begun_ms.and_then(|ms| Instant::now().checked_sub(Duration::from_millis(ms)));
        drop(state);
        pieces.iter().for_each(|p| say(p));
        let state = wire.state();
        (state.rest.clone(), state.heard.clone())
    };
    let is = |rest: &str, next: &str| (rest.to_owned(), next.to_owned());
    assert_eq!(line(" பேசுற", Some(800), &["து", " நான்"]), is("து", " நான்"));
    assert_eq!(
        line(" இருக்", Some(800), &["க", "ு", "ம். Then"]),
        is("க\u{bc1}ம்.", " Then")
    );
    assert_eq!(
        line(" meet", Some(800), &["ing", " நாளைக்கு"]),
        is("ing", " நாளைக்கு")
    );
    assert_eq!(
        line(" morning", Some(800), &[". Thank", " you"]),
        is(".", " Thank you")
    );
    assert_eq!(
        line(" morning", Some(800), &["Thank", " you"]),
        is("", "Thank you")
    );
    assert_eq!(line(" வேலை", Some(800), &[" இருக்கு"]), is("", " இருக்கு"));

    // Before the next line could have been understood, all of it is late.
    for begun in [None, Some(100)] {
        let late = line(" I can talk in Tamil", begun, &[" also", "."]);
        assert_eq!(late, is(" also.", ""));
    }
}

#[test]
fn a_word_that_comes_later_without_a_space_is_not_glued_to_the_one_before() {
    let wire = link::Wire::default();
    let say = |text: &str, ago_ms: u64| {
        // When the piece before it came.
        let before = Instant::now().checked_sub(Duration::from_millis(ago_ms));
        let mut state = wire.state();
        state.last_word = state.last_word.and(before);
        drop(state);
        let message = serde_json::json!({
            "type": "input_transcript.added", "item": {"text": text},
        });
        wire.message(message.to_string().as_bytes());
    };
    // After a short pause the service begins anew, without a space.
    say(" OK,", 0);
    say(" exactly", 0);
    say("at", 400);
    say(" 12", 0);
    assert_eq!(wire.state().heard, " OK, exactly at 12");
    // The pieces of one word come together and stay one word, with a capital
    // letter inside too. So does what is no Latin letter, however late.
    say(" Git", 0);
    say("Hub", 0);
    say(" meet", 0);
    say("ing", 100);
    say("'s", 400);
    say(" பேசுற", 0);
    say("து", 400);
    say(" 12", 0);
    say("30", 400);
    assert_eq!(
        wire.state().heard,
        " OK, exactly at 12 GitHub meeting's பேசுறது 1230"
    );
    // A line was taken: the late word is its own, not the end of its last.
    let mut state = wire.state();
    state.heard = String::new();
    state.cut = true;
    state.line_ends(true);
    drop(state);
    say("at", 400);
    say(" noon", 0);
    let state = wire.state();
    assert_eq!(format!("{}{}", state.rest, state.heard), " at noon");
}
