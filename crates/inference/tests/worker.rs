//! The real worker process, using only the bundled speech detector.

mod support;

use md_inference::ModelManager;
use md_types::*;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use support::*;

fn manager(dir: &tempfile::TempDir) -> ModelManager {
    ModelManager::new(dir.path().join("models"), WORKER.into()).unwrap()
}

#[test]
fn bundled_detector_runs_in_its_own_process() {
    let dir = tempfile::tempdir().unwrap();
    let manager = manager(&dir);
    let mut vad = manager.vad().unwrap();
    assert_eq!(vad.health(), Health::Unloaded);
    assert_eq!(vad.detect(&silence(3000), &never()).unwrap(), vec![]);
    assert_eq!(vad.detect(&[], &never()).unwrap(), vec![]);
    assert_eq!(vad.health(), Health::Loaded);
    let workers = manager.workers();
    assert_eq!(workers.len(), 1);
    assert_ne!(workers[0].pid, std::process::id());
    assert!(workers[0].peak_memory_bytes > 0);

    // A second provider uses the same process.
    let mut other = manager.vad().unwrap();
    other.load().unwrap();
    assert_eq!(manager.workers(), workers);
    vad.unload();
    assert_eq!(manager.workers().len(), 1);
    other.unload();
    assert!(manager.workers().is_empty());
}

#[test]
fn a_killed_worker_is_replaced_by_the_next_call() {
    let dir = tempfile::tempdir().unwrap();
    let manager = manager(&dir);
    let mut vad = manager.vad().unwrap();
    vad.load().unwrap();
    let pid = manager.workers()[0].pid;
    assert!(Command::new("/bin/kill")
        .args(["-9", &pid.to_string()])
        .status()
        .unwrap()
        .success());
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(vad.health(), Health::Failed);
    vad.detect(&silence(500), &never()).unwrap();
    assert_ne!(manager.workers()[0].pid, pid);
}

#[test]
fn cancelling_stops_quickly() {
    let dir = tempfile::tempdir().unwrap();
    let manager = manager(&dir);
    let mut vad = manager.vad().unwrap();
    vad.load().unwrap();
    let cancel = never();
    let stop = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        stop.cancel();
    });
    let noise: Vec<i16> = (0..RATE * 1200)
        .map(|i| (i * 7919 % 4001) as i16 - 2000)
        .collect();
    let started = Instant::now();
    assert_eq!(
        vad.detect(&noise, &cancel).unwrap_err().code,
        ErrorCode::Cancelled
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn the_sandbox_denies_network_and_writes() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    assert!(
        std::net::TcpStream::connect(address).is_ok(),
        "reachable without the sandbox"
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("written");
    let output = Command::new(WORKER)
        .args(["--sandbox-probe", &address.to_string()])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "network=false write=false"
    );
    assert!(!file.exists());
}

#[test]
fn the_worker_exits_when_its_input_closes_or_is_nonsense() {
    for input in [&b""[..], b"this is not a message"] {
        let mut child = Command::new(WORKER)
            .arg("--inference-worker")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        std::io::Write::write_all(child.stdin.as_mut().unwrap(), input).unwrap();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.success(), input.is_empty());
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn missing_models_are_reported_with_an_action() {
    let dir = tempfile::tempdir().unwrap();
    let manager = manager(&dir);
    let settings = Settings::default();
    let listed = manager.models(&settings);
    assert!(listed
        .iter()
        .all(|m| m.status == ModelStatus::NotInstalled && !m.loaded));
    assert!(listed.iter().all(|m| !m.descriptor.bundled));
    // One each for speech, speakers, summaries and search.
    assert_eq!(listed.iter().filter(|m| m.active).count(), 4);

    let errors = [
        manager.speech_to_text(&settings.speech_model, true).err(),
        manager.diarizer(&settings.speaker_model).err(),
        manager.embedder(&settings.speaker_model).err(),
        manager.validate_activation(&settings.speech_model).err(),
        manager.speech_to_text("nonsense", true).err(),
        manager.text(&settings.summary_model, true).err(),
        manager.meaning(&settings.search_model, true).err(),
    ];
    for error in errors {
        let error = error.unwrap();
        assert_eq!(error.code, ErrorCode::ModelMissing);
        assert!(error.action.is_some());
    }
    let wrong = manager
        .speech_to_text(&settings.speaker_model, true)
        .err()
        .unwrap();
    assert_eq!(wrong.code, ErrorCode::ModelIncompatible);
    let wrong = manager.text(&settings.speech_model, true).err().unwrap();
    assert_eq!(wrong.code, ErrorCode::ModelIncompatible);
    assert!(manager.installed(ModelPurpose::Summary).is_empty());
}

#[test]
fn downloads_need_permission() {
    let dir = tempfile::tempdir().unwrap();
    let error = manager(&dir)
        .download(
            "whisper-large-v3",
            false,
            std::sync::Arc::new(|| panic!("nothing changed")),
        )
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Network);
    assert!(!dir.path().join("models/.partial").exists());
}
