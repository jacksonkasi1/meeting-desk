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
fn codex(dir: &Path, start: &str) -> PathBuf {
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

const ANSWERS: &str = r#"printf '%s\n' "$line" > "$0.start"; mv "$0.start" "$0.offer"
  while [ ! -f "$0.answer" ]; do sleep 0.02; done
  cat "$0.answer"; rm "$0.answer""#;

/// Says one word for each 480 ms of sound that is not silence. What waited
/// arrives shortened.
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
            if let Some(id) = channel.filter(|_| said < words.len() && heard >= 24 * (said + 1)) {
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
    let said = voice.transcribe(&line, &options, &cancel).unwrap();
    assert_eq!(said[0].text, "Good morning");
    assert_eq!(said[0].end_ms, 1500);

    // The end of the sentence before does not open the next line.
    let said = voice.transcribe(&speech(700), &options, &cancel).unwrap();
    assert_eq!(said[0].text, "Thank");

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
fn a_line_that_ends_in_silence_is_known() {
    assert!(ends_quietly(
        &[speech(900), vec![3; 200 * HEARD_MS]].concat()
    ));
    assert!(!ends_quietly(&speech(900)));
}

#[test]
fn the_last_letters_of_a_word_stay_on_its_line() {
    let line = |before: &str, pieces: &[&str]| {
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
        drop(state);
        pieces.iter().for_each(|p| say(p));
        let state = wire.state();
        (state.rest.clone(), state.heard.clone())
    };
    let is = |rest: &str, next: &str| (rest.to_owned(), next.to_owned());
    assert_eq!(line(" பேசுற", &["து", " நான்"]), is("து", " நான்"));
    assert_eq!(
        line(" இருக்", &["க", "ு", "ம். Then"]),
        is("க\u{bc1}ம்.", " Then")
    );
    assert_eq!(line(" meet", &["ing", " நாளைக்கு"]), is("ing", " நாளைக்கு"));
    assert_eq!(
        line(" morning", &[". Thank", " you"]),
        is(".", " Thank you")
    );
    assert_eq!(line(" morning", &["Thank", " you"]), is("", "Thank you"));
    assert_eq!(line(" வேலை", &[" இருக்கு"]), is("", " இருக்கு"));
}
