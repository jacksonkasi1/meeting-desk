//! Finds speech models that other apps on this Mac have downloaded. It looks
//! only in the folders those apps are known to use, reads headers, and
//! changes nothing there.

use super::{ggml, gguf};
use crate::catalogue::Entry;
use md_types::{LocalModel, LocalModels};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const HANDY: &str = "Handy";
const FLUID_VOICE: &str = "FluidVoice";
const OTHER: &str = "another app";
/// A folder with more than this is not a folder of models.
const MAX_FILES: usize = 500;

pub struct Found {
    pub model: LocalModel,
    pub path: PathBuf,
}

/// `skip` holds what this app has already, by size in bytes.
pub fn scan(home: &Path, catalogue: &[Entry], skip: &[u64]) -> (Vec<Found>, LocalModels) {
    let mut found: Vec<Found> = Vec::new();
    for (app, path) in candidates(home) {
        // Follows the links of the shared cache; a broken one is skipped.
        let Ok(bytes) = fs::metadata(&path).map(|m| m.len()) else {
            continue;
        };
        let known = |f: &Found| f.model.bytes == bytes;
        if skip.contains(&bytes) || found.iter().any(known) {
            continue;
        }
        let Some(name) = name(&path, bytes, catalogue) else {
            continue;
        };
        let id = Sha256::digest(path.as_os_str().as_encoded_bytes());
        let id = id.iter().take(8).map(|b| format!("{b:02x}")).collect();
        found.push(Found {
            model: LocalModel {
                id,
                name,
                app: app.into(),
                bytes,
            },
            path,
        });
    }
    let listed = LocalModels {
        models: found.iter().map(|f| f.model.clone()).collect(),
        unusable_from: unusable(home),
    };
    (found, listed)
}

/// Its name, if this app can probably run it. Adding it checks the contents.
fn name(path: &Path, bytes: u64, catalogue: &[Entry]) -> Option<String> {
    let listed = catalogue
        .iter()
        .filter(|e| !e.descriptor.bundled && e.descriptor.files.len() == 1)
        .find(|e| e.descriptor.files[0].bytes == bytes);
    if let Some(entry) = listed {
        return Some(entry.descriptor.name.clone());
    }
    if let Ok(Some(speech)) = gguf::inspect(path) {
        return Some(speech.name).filter(|n| !n.is_empty()).or(stem(path));
    }
    ggml::inspect(path).ok().flatten().and(stem(path))
}

fn stem(path: &Path) -> Option<String> {
    Some(path.file_stem()?.to_str()?.to_owned())
}

fn candidates(home: &Path) -> Vec<(&'static str, PathBuf)> {
    let support = home.join("Library/Application Support");
    let mut all = Vec::new();
    let mut add = |app, folder: PathBuf| all.extend(files(&folder).map(|path| (app, path)));
    add(HANDY, support.join("com.pais.handy/models"));
    add(FLUID_VOICE, home.join("Library/Caches/WhisperModels"));
    // Shared by many tools; Handy keeps its newer models here.
    for repository in children(&home.join(".cache/huggingface/hub")) {
        let folder = repository.file_name().unwrap_or_default().to_string_lossy();
        if !folder.starts_with("models--") {
            continue;
        }
        let handy = folder.starts_with("models--handy-computer--");
        for snapshot in children(&repository.join("snapshots")) {
            add(if handy { HANDY } else { OTHER }, snapshot);
        }
    }
    all
}

/// Apps whose other models are in a format only they can run.
fn unusable(home: &Path) -> Vec<String> {
    let fluid = home.join("Library/Application Support/FluidAudio/Models");
    let speech = |p: &PathBuf| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        p.is_dir() && !name.contains("vad")
    };
    if children(&fluid).iter().any(speech) {
        vec![FLUID_VOICE.into()]
    } else {
        vec![]
    }
}

fn children(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return vec![];
    };
    let mut all: Vec<PathBuf> = entries
        .take(MAX_FILES)
        .flatten()
        .map(|e| e.path())
        .collect();
    all.sort();
    all
}

fn files(folder: &Path) -> impl Iterator<Item = PathBuf> {
    children(folder).into_iter().filter(|path| {
        let model = |e: &std::ffi::OsStr| e == "gguf" || e == "bin";
        path.extension().is_some_and(model) && path.is_file()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue;

    fn put(path: PathBuf, data: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }

    #[test]
    fn finds_the_models_of_other_apps_once() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let support = home.join("Library/Application Support");
        let sample = gguf::tests::sample;
        put(
            support.join("com.pais.handy/models/ggml-mine.bin"),
            &ggml::tests::sample(),
        );
        put(support.join("com.pais.handy/models/half.gguf"), b"GGUF");
        put(support.join("com.pais.handy/models/notes.txt"), b"hello");
        put(
            home.join("Library/Caches/WhisperModels/whisper-small-Q8_0.gguf"),
            &sample("whisper", "Whisper Small", &["en"]),
        );
        let cache = home.join(".cache/huggingface/hub");
        let shared = sample("parakeet", "Parakeet Shared", &["en", "de"]);
        let blob = cache.join("models--handy-computer--p-gguf/blobs/abc");
        put(blob.clone(), &shared);
        for revision in ["one", "two"] {
            let snapshot = cache
                .join("models--handy-computer--p-gguf/snapshots")
                .join(revision);
            fs::create_dir_all(&snapshot).unwrap();
            std::os::unix::fs::symlink(&blob, snapshot.join("p-Q8_0.gguf")).unwrap();
        }
        put(
            cache.join("models--someone--chat/snapshots/one/chat.gguf"),
            &sample("llama", "Chat", &["en"]),
        );
        fs::create_dir_all(support.join("FluidAudio/Models/parakeet-coreml")).unwrap();

        let catalogue = catalogue::built_in().unwrap();
        let (_, all) = scan(home, &catalogue, &[]);
        let seen: Vec<_> = all
            .models
            .iter()
            .map(|m| (m.name.as_str(), m.app.as_str()))
            .collect();
        assert_eq!(
            seen,
            [
                ("ggml-mine", HANDY),
                ("Whisper Small", FLUID_VOICE),
                ("Parakeet Shared", HANDY),
            ]
        );
        assert_eq!(all.unusable_from, [FLUID_VOICE]);

        let (_, rest) = scan(home, &catalogue, &[shared.len() as u64]);
        assert_eq!(rest.models.len(), 2, "what is installed is not offered");
    }

    #[test]
    fn a_mac_without_other_apps_has_nothing_to_show() {
        let home = tempfile::tempdir().unwrap();
        let (_, all) = scan(home.path(), &catalogue::built_in().unwrap(), &[]);
        assert!(all.models.is_empty() && all.unusable_from.is_empty());
    }
}
