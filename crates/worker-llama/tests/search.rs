//! The real worker with a search model made here. What it finds close means
//! nothing, but everything around that is real.

mod support;

use md_inference::ModelManager;
use md_types::MeaningOf::{Passage, Question};
use md_types::*;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use support::*;

const ID: &str = "tiny-search";

/// A catalogue of one model, because a search model is accepted only when it
/// is listed.
fn installed(dir: &Path, width: u64) -> ModelManager {
    let file = search_model(dir, width);
    let sum = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .arg(&file)
        .output()
        .unwrap();
    let sum = String::from_utf8(sum.stdout).unwrap();
    let catalogue = format!(
        r#"[{{"id": "{ID}", "name": "Tiny search", "version": "1", "purpose": "search",
        "runtime": "llama.cpp", "languages": ["multilingual"], "platforms": ["macos-aarch64"],
        "memoryBytes": 1, "gpu": true, "wordTimestamps": false, "license": "none",
        "files": [{{"name": "search.gguf", "url": "https://localhost/search.gguf",
        "sha256": "{}", "bytes": {}}}]}}]"#,
        &sum[..64],
        std::fs::metadata(&file).unwrap().len(),
    );
    let application = Path::new(WORKER).with_file_name("md-worker");
    let manager =
        ModelManager::with_catalogue(dir.join("models"), application, &catalogue).unwrap();
    let info = manager.import(&file).unwrap();
    assert_eq!(info.descriptor.id, ID);
    assert!(!info.unverified);
    manager
}

fn one(model: &mut dyn MeaningProvider, text: &str, of: MeaningOf) -> Vec<f32> {
    let mut found = model.meanings(&[text.into()], of, &never()).unwrap();
    assert_eq!(found.len(), 1);
    found.remove(0)
}

#[test]
fn each_text_gets_its_own_vector_of_length_one() {
    let dir = tempfile::tempdir().unwrap();
    let manager = installed(dir.path(), 320);
    manager.validate_activation(ID).unwrap();
    assert_eq!(manager.installed(ModelPurpose::Search)[0].id, ID);
    for gpu in [true, false] {
        let mut model = manager.meaning(ID, gpu).unwrap();
        // More than fit in one request.
        let texts: Vec<String> = (0..40).map(|i| format!("text number {i} நேரம்")).collect();
        let found = model.meanings(&texts, Passage, &never()).unwrap();
        assert_eq!(found.len(), texts.len());
        for vector in &found {
            assert_eq!(vector.len(), MEANING_SIZE);
            let length: f32 = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
            assert!((length - 1.0).abs() < 1e-5, "{length}");
        }
        for (i, vector) in found.iter().enumerate() {
            assert!(!found[..i].contains(vector), "{i} is like one before it");
        }
        // Nothing of the texts before it is left.
        assert!(one(&mut *model, &texts[37], Passage) == found[37]);
        assert!(one(&mut *model, &texts[37], Question) != found[37]);
        assert_eq!(manager.workers().len(), 1);
    }
}

#[test]
fn the_end_of_a_long_text_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let manager = installed(dir.path(), 256);
    let mut model = manager.meaning(ID, true).unwrap();
    // A token for each byte, and the form around the text takes about 30.
    let start = "a".repeat(950);
    let whole = one(&mut *model, &start, Passage);
    assert!(one(&mut *model, &format!("{start}bc"), Passage) != whole);
    let start = "a".repeat(1024);
    let cut = one(&mut *model, &start, Passage);
    assert!(one(&mut *model, &format!("{start}bc"), Passage) == cut);
    // More than a message to the worker can hold.
    assert!(one(&mut *model, &"a".repeat(1 << 20), Passage) == cut);
}

#[test]
fn nothing_to_read_is_no_error() {
    let dir = tempfile::tempdir().unwrap();
    let manager = installed(dir.path(), 256);
    let mut model = manager.meaning(ID, true).unwrap();
    assert!(model.meanings(&[], Passage, &never()).unwrap().is_empty());
    assert!(manager.workers().is_empty(), "not loaded for nothing");
    let empty = one(&mut *model, "", Passage);
    assert_eq!(empty, one(&mut *model, " \n", Passage));
    assert_eq!(empty.len(), MEANING_SIZE);
}

#[test]
fn cancelling_stops_and_keeps_the_model() {
    let dir = tempfile::tempdir().unwrap();
    let manager = installed(dir.path(), 256);
    let mut model = manager.meaning(ID, false).unwrap();
    let before = one(&mut *model, "a", Question);
    let pid = manager.workers()[0].pid;
    let cancel = never();
    let stop = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        stop.cancel();
    });
    let started = Instant::now();
    let texts = vec!["secret ".repeat(140); 100_000];
    let error = model.meanings(&texts, Passage, &cancel).unwrap_err();
    assert_eq!(error.code, ErrorCode::Cancelled);
    assert!(started.elapsed() < Duration::from_millis(1500));
    assert_eq!(manager.workers()[0].pid, pid);
    assert_eq!(one(&mut *model, "a", Question), before);
}

#[test]
fn a_model_with_too_few_numbers_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let manager = installed(dir.path(), 128);
    let error = manager.validate_activation(ID).unwrap_err();
    assert_eq!(error.code, ErrorCode::ModelCorrupted);
    assert!(manager.workers().is_empty());
}

#[test]
fn a_search_model_does_not_write() {
    let dir = tempfile::tempdir().unwrap();
    let manager = installed(dir.path(), 256);
    let error = manager.text(ID, false).err().unwrap();
    assert_eq!(error.code, ErrorCode::ModelIncompatible);
}
