//! The real worker, confined as in the application, with a model made here.

mod support;

use md_inference::ModelManager;
use md_types::*;
use md_worker_core::protocol::{read_frame, write_frame, Envelope, LoadSpec, Request, Response};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use support::*;

const LIST: &str = r#"root ::= "{\"points\":[" [1-9] ("," [1-9]){2} "]}""#;

fn installed(dir: &tempfile::TempDir) -> (ModelManager, String) {
    let manager = manager(dir.path());
    let info = manager.import(&tiny_model(dir.path())).unwrap();
    assert_eq!(info.descriptor.purpose, ModelPurpose::Summary);
    assert_eq!(info.descriptor.license, "mit");
    (manager, info.descriptor.id)
}

#[test]
fn a_model_writes_within_the_grammar() {
    let dir = tempfile::tempdir().unwrap();
    let (manager, id) = installed(&dir);
    assert_eq!(manager.installed(ModelPurpose::Summary)[0].id, id);
    manager.validate_activation(&id).unwrap();
    for gpu in [true, false] {
        let mut text = manager.text(&id, gpu).unwrap();
        assert_eq!(text.context_tokens(), 0, "not known before loading");
        text.load().unwrap();
        assert_eq!(text.context_tokens(), 32_768);

        let request = prompt("one two three", Some(LIST), 200);
        let first = text.generate(&request, &never()).unwrap();
        assert!(first.starts_with("{\"points\":["), "{first}");
        assert!(first.ends_with("]}") && first.len() == 18, "{first}");
        // Nothing of the first request is left, and chance is fixed.
        assert_eq!(text.generate(&request, &never()).unwrap(), first);

        // Several parts of 512 tokens, and letters of more than one byte.
        let long = prompt(&"நேரம் ".repeat(300), Some(LIST), 200);
        assert_eq!(text.generate(&long, &never()).unwrap().len(), 18);
        assert_eq!(manager.workers().len(), 1);
    }
}

#[test]
#[ignore = "takes an eighth of this Mac's memory for a moment"]
fn a_costly_context_is_made_smaller() {
    let dir = tempfile::tempdir().unwrap();
    let manager = manager(dir.path());
    let info = manager.import(&model(dir.path(), 16_384)).unwrap();
    let asked = Command::new("/usr/sbin/sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .unwrap();
    let memory: u64 = String::from_utf8_lossy(&asked.stdout)
        .trim()
        .parse()
        .unwrap();
    for gpu in [true, false] {
        let mut text = manager.text(&info.descriptor.id, gpu).unwrap();
        text.load().unwrap();
        let expected = memory as f64 / 8.0 / (16.0 * 16_384.0);
        let found = f64::from(text.context_tokens());
        println!("{found} tokens, {expected:.0} expected");
        assert!((found / expected - 1.0).abs() < 0.1);
    }
}

#[test]
fn what_was_said_cannot_become_a_control_token() {
    let dir = tempfile::tempdir().unwrap();
    let (manager, id) = installed(&dir);
    let mut text = manager.text(&id, true).unwrap();
    let count = text.count_tokens("<|end|>", &never()).unwrap();
    assert!(count >= 7, "one per letter, not one for all: {count}");
    assert_eq!(text.count_tokens("", &never()).unwrap(), 0);
}

#[test]
fn requests_that_cannot_be_answered_are_errors() {
    let dir = tempfile::tempdir().unwrap();
    let (manager, id) = installed(&dir);
    let mut text = manager.text(&id, true).unwrap();
    let secret = "secret ".repeat(5000);
    let cases = [
        (prompt(&secret, None, 100), ErrorCode::InvalidInput),
        (prompt("a", None, 40_000), ErrorCode::InvalidInput),
        (
            prompt(&"a".repeat(1 << 20), None, 1),
            ErrorCode::InvalidInput,
        ),
        (prompt("a", Some("root ::= <<<"), 10), ErrorCode::Internal),
        // Nonsense that does not end within three tokens.
        (prompt("a", None, 3), ErrorCode::Internal),
    ];
    for (request, code) in cases {
        let error = text.generate(&request, &never()).unwrap_err();
        assert_eq!(error.code, code, "{error}");
        assert!(!error.message.contains("secret"));
    }
    assert!(text.count_tokens(&"a".repeat(1 << 20), &never()).is_err());
    // The caller sees that this one has no end.
    let cut = text.generate(&prompt("a", Some(LIST), 5), &never());
    assert_eq!(cut.unwrap(), "{\"poi");
    // None of that harmed the worker.
    assert!(text
        .generate(&prompt("a", Some(LIST), 99), &never())
        .is_ok());
    assert_eq!(manager.workers().len(), 1);
}

#[test]
fn cancelling_stops_the_answer_and_keeps_the_model() {
    let dir = tempfile::tempdir().unwrap();
    let (manager, id) = installed(&dir);
    let mut text = manager.text(&id, true).unwrap();
    text.load().unwrap();
    let pid = manager.workers()[0].pid;
    let cancel = never();
    let stop = cancel.clone();
    let started = Instant::now();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        stop.cancel();
    });
    // Long enough to be stopped while it writes.
    let endless = "root ::= [a-z]{9} rest\nrest ::= [a-z] rest";
    let request = prompt("a", Some(endless), 30_000);
    let error = text.generate(&request, &cancel).unwrap_err();
    assert_eq!(error.code, ErrorCode::Cancelled);
    assert!(started.elapsed() < Duration::from_millis(1500));
    assert_eq!(manager.workers()[0].pid, pid);
    text.generate(&prompt("a", Some(LIST), 99), &never())
        .unwrap();
}

#[test]
fn the_text_so_far_arrives_while_it_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let (manager, id) = installed(&dir);
    let mut text = manager.text(&id, true).unwrap();
    // Letters of three bytes, each byte a token of its own.
    let tamil = "root ::= part part part\npart ::= [க-ஹ]{1000}";
    let request = prompt("a", Some(tamil), 20_000);
    let mut seen: Vec<String> = vec![];
    let started = Instant::now();
    let answer = text
        .generate_live(&request, &mut |t| seen.push(t.into()), &never())
        .unwrap();
    let most = started.elapsed().as_millis() / 60 + 2;
    println!("{} times, at most {most}", seen.len());
    assert!(seen.len() > 1 && seen.len() as u128 <= most);
    assert!(seen.iter().all(|t| answer.starts_with(t.as_str())));
    assert!(seen.windows(2).all(|w| w[0].len() < w[1].len()));
    assert_eq!(text.generate(&request, &never()).unwrap(), answer);

    // Stopped by whoever reads along.
    let cancel = never();
    let stop = cancel.clone();
    let started = Instant::now();
    let mut calls = 0;
    let read = &mut |_: &str| {
        calls += 1;
        stop.cancel();
    };
    let error = text.generate_live(&request, read, &cancel).unwrap_err();
    assert_eq!(error.code, ErrorCode::Cancelled);
    assert!(started.elapsed() < Duration::from_millis(1500));
    assert_eq!(calls, 1);
    assert_eq!(manager.workers().len(), 1);
    assert_eq!(text.generate(&request, &never()).unwrap(), answer);
}

#[test]
fn a_wrong_file_is_refused_by_the_worker() {
    let dir = tempfile::tempdir().unwrap();
    let mut data = std::fs::read(tiny_model(dir.path())).unwrap();
    // The outside is right and a weight is missing.
    let at = data.windows(10).position(|w| w == b"blk.0.attn").unwrap();
    data[at] = b'x';
    let path = dir.path().join("wrong.gguf");
    std::fs::write(&path, data).unwrap();
    let manager = manager(dir.path());
    let id = manager.import(&path).unwrap().descriptor.id;
    let error = manager.validate_activation(&id).unwrap_err();
    assert_eq!(error.code, ErrorCode::ModelCorrupted);
    assert!(manager.workers().is_empty());
    manager.remove(&id).unwrap();
    assert!(manager.installed(ModelPurpose::Summary).is_empty());

    // Nothing like a model at all, given to the worker directly.
    std::fs::write(&path, "not a model").unwrap();
    let Response::Failed(error) = ask(load(dir.path(), "wrong.gguf", true)) else {
        panic!("it was loaded");
    };
    assert_eq!(error.code, ErrorCode::ModelCorrupted);
    assert!(!error.message.contains("wrong"));
}

#[test]
fn it_warms_up_without_a_model() {
    assert!(matches!(ask(Request::Warm), Response::Warmed));
}

#[test]
fn the_gpu_stays_unused_when_it_is_turned_off() {
    let dir = tempfile::tempdir().unwrap();
    tiny_model(dir.path());
    for wanted in [true, false] {
        let Response::Loaded { gpu, .. } = ask(load(dir.path(), "tiny.gguf", wanted)) else {
            panic!("not loaded");
        };
        println!("wanted {wanted}, used {gpu}");
        assert!(wanted || !gpu);
    }
}

fn load(dir: &Path, file: &str, gpu: bool) -> Request {
    Request::Load(LoadSpec {
        runtime: "llama.cpp".into(),
        purpose: ModelPurpose::Summary,
        dir: dir.into(),
        files: vec![file.into()],
        options: Default::default(),
        gpu,
    })
}

fn ask(request: Request) -> Response {
    let mut child = Command::new(WORKER)
        .arg("--inference-worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let envelope = Envelope {
        id: 1,
        body: request,
        peak_bytes: 0,
    };
    write_frame(child.stdin.as_mut().unwrap(), &envelope, &[]).unwrap();
    let reply = read_frame::<Response>(child.stdout.as_mut().unwrap());
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
    reply.unwrap().unwrap().envelope.body
}
