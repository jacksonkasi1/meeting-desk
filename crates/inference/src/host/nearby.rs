//! Finds models that other apps on this Mac have downloaded. It looks
//! only in the folders those apps are known to use, reads headers, and
//! changes nothing there.

use super::{fluid, ggml, gguf};
use crate::catalogue::Entry;
use md_types::{LocalModel, LocalModels, ModelPurpose, NotUsed, OtherModel};
use md_worker_core::fluid::Kind;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const HANDY: &str = "Handy";
pub const FLUID_VOICE: &str = "FluidVoice";
const OTHER: &str = "another app";
/// Some apps sort their models into these folders inside "models".
const SORTED: [&str; 4] = ["asr", "llm", "embed", "voices"];
/// Models worth naming although they cannot be used here: file, size, name.
const NOT_USED: [(&str, u64, &str, NotUsed); 3] = [
    (
        "ggml-parakeet-tdt-0.6b-v3-q8_0.bin",
        668_757_119,
        "Parakeet TDT 0.6B v3",
        NotUsed::Format,
    ),
    (
        "embeddinggemma-300M-Q8_0.gguf",
        333_590_944,
        "EmbeddingGemma 300M",
        NotUsed::Search,
    ),
    (
        "nemo_en_titanet_large.onnx",
        101_405_493,
        "TitaNet Large",
        NotUsed::Voices,
    ),
];
/// A folder with more than this is not a folder of models.
const MAX_FILES: usize = 500;

pub struct Found {
    pub model: LocalModel,
    pub source: Source,
}

pub enum Source {
    File(PathBuf),
    /// A folder in a format of FluidVoice.
    Fluid(fluid::Package),
}

/// What this app has already.
#[derive(Default)]
pub struct Have {
    /// Sizes of single files in bytes.
    pub sizes: Vec<u64>,
    pub kinds: Vec<Kind>,
}

pub fn scan(home: &Path, catalogue: &[Entry], have: &Have) -> (Vec<Found>, LocalModels) {
    let mut found: Vec<Found> = Vec::new();
    for (app, path) in candidates(home) {
        // Follows the links of the shared cache; a broken one is skipped.
        let Ok(bytes) = fs::metadata(&path).map(|m| m.len()) else {
            continue;
        };
        let known = |f: &Found| f.model.bytes == bytes;
        if have.sizes.contains(&bytes) || found.iter().any(known) {
            continue;
        }
        let Some((name, purpose)) = describe(&path, bytes, catalogue) else {
            continue;
        };
        found.push(Found {
            model: LocalModel {
                id: id(&path),
                name,
                app,
                purpose,
                bytes,
            },
            source: Source::File(path),
        });
    }
    let (packages, others) = fluid::find(home);
    let new = packages
        .into_iter()
        .filter(|p| !have.kinds.contains(&p.kind));
    found.extend(new.map(|package| Found {
        model: LocalModel {
            id: id(&package.folder),
            name: package.name.into(),
            app: FLUID_VOICE.into(),
            purpose: package.kind.purpose(),
            bytes: package.bytes,
        },
        source: Source::Fluid(package),
    }));
    let listed = LocalModels {
        models: found.iter().map(|f| f.model.clone()).collect(),
        others: not_used(home),
        unusable_from: if others {
            vec![FLUID_VOICE.into()]
        } else {
            vec![]
        },
    };
    (found, listed)
}

fn id(path: &Path) -> String {
    let hash = Sha256::digest(path.as_os_str().as_encoded_bytes());
    hash.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Its name and use, if this app can probably run it. Adding it checks the
/// contents. Of language models only listed ones are offered: other apps keep
/// many that are of no use for meetings.
fn describe(path: &Path, bytes: u64, catalogue: &[Entry]) -> Option<(String, ModelPurpose)> {
    let listed = catalogue
        .iter()
        .filter(|e| !e.descriptor.bundled && e.descriptor.files.len() == 1)
        .find(|e| e.descriptor.files[0].bytes == bytes);
    if let Some(entry) = listed {
        let d = &entry.descriptor;
        return Some((d.name.clone(), d.purpose));
    }
    let name = match gguf::inspect(path) {
        Ok(Some(model)) if model.kind == gguf::Kind::Language => None,
        Ok(Some(speech)) => Some(speech.name).filter(|n| !n.is_empty()).or(stem(path)),
        _ => ggml::inspect(path)
            .ok()
            .flatten()
            .and(stem(path))
            .map(|stem| ggml::title(&stem).unwrap_or(stem)),
    };
    Some((name?, ModelPurpose::SpeechToText))
}

fn stem(path: &Path) -> Option<String> {
    Some(path.file_stem()?.to_str()?.to_owned())
}

/// Apps that sort their models by use, called by the name of their folder.
fn sorted(home: &Path) -> Vec<(String, PathBuf)> {
    children(&home.join("Library/Application Support"))
        .into_iter()
        .filter_map(|app| {
            let models = app.join("models");
            let sorts = SORTED.iter().filter(|f| models.join(f).is_dir()).count() > 1;
            let name = app.file_name()?.to_str()?.to_owned();
            sorts.then_some((name, models))
        })
        .collect()
}

fn not_used(home: &Path) -> Vec<OtherModel> {
    let mut all = Vec::new();
    for (app, models) in sorted(home) {
        for (file, bytes, name, reason) in NOT_USED {
            let is_it = |folder: &&str| {
                fs::metadata(models.join(folder).join(file)).is_ok_and(|m| m.len() == bytes)
            };
            if SORTED.iter().any(is_it) {
                all.push(OtherModel {
                    name: name.into(),
                    app: app.clone(),
                    bytes,
                    reason,
                });
            }
        }
    }
    all
}

fn candidates(home: &Path) -> Vec<(String, PathBuf)> {
    let support = home.join("Library/Application Support");
    let mut all = Vec::new();
    let mut add = |app: &str, folder: PathBuf| {
        all.extend(files(&folder).map(|path| (app.to_owned(), path)));
    };
    add(HANDY, support.join("com.pais.handy/models"));
    add(FLUID_VOICE, home.join("Library/Caches/WhisperModels"));
    for (app, models) in sorted(home) {
        for folder in SORTED {
            add(&app, models.join(folder));
        }
    }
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

pub fn children(folder: &Path) -> Vec<PathBuf> {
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
        put(
            cache.join("models--someone--chat/snapshots/two/other.gguf"),
            &gguf::tests::language_model("llama", "Another chat"),
        );
        fs::create_dir_all(support.join("FluidAudio/Models/parakeet-coreml")).unwrap();

        let catalogue = catalogue::built_in().unwrap();
        let (_, all) = scan(home, &catalogue, &Have::default());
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

        let have = Have {
            sizes: vec![shared.len() as u64],
            ..Default::default()
        };
        let (_, rest) = scan(home, &catalogue, &have);
        assert_eq!(rest.models.len(), 2, "what is installed is not offered");
    }

    #[test]
    fn finds_apps_that_sort_their_models_by_use() {
        let home = tempfile::tempdir().unwrap();
        let models = home.path().join("Library/Application Support/Notes/models");
        put(
            models.join("asr/ggml-base-q5_1.bin"),
            &ggml::tests::sample(),
        );
        put(models.join("voices/nemo_en_titanet_large.onnx"), b"");
        let (file, bytes, name, reason) = NOT_USED[2];
        // Only its length is looked at, so the test file has no contents.
        let voices = fs::File::create(models.join("voices").join(file)).unwrap();
        voices.set_len(bytes).unwrap();
        // One such folder alone says nothing.
        let plain = home.path().join("Library/Application Support/Game/models");
        put(plain.join("asr/ggml-tiny.bin"), &ggml::tests::sample());

        let (_, all) = scan(
            home.path(),
            &catalogue::built_in().unwrap(),
            &Have::default(),
        );
        let seen: Vec<_> = all.models.iter().map(|m| (&*m.name, &*m.app)).collect();
        assert_eq!(seen, [("Whisper Base (compact)", "Notes")]);
        let other = OtherModel {
            name: name.into(),
            app: "Notes".into(),
            bytes,
            reason,
        };
        assert_eq!(all.others, [other]);
    }

    #[test]
    fn a_listed_language_model_is_offered_as_one() {
        let home = tempfile::tempdir().unwrap();
        let data = gguf::tests::language_model("gemma4", "Any");
        let folder = ".cache/huggingface/hub/models--google--g/snapshots/one/g.gguf";
        put(home.path().join(folder), &data);
        let mut catalogue = catalogue::built_in().unwrap();
        let listed = catalogue
            .iter_mut()
            .find(|e| e.descriptor.purpose == ModelPurpose::Summary)
            .unwrap();
        listed.descriptor.files[0].bytes = data.len() as u64;
        let (_, all) = scan(home.path(), &catalogue, &Have::default());
        assert_eq!(all.models.len(), 1);
        assert_eq!(all.models[0].purpose, ModelPurpose::Summary);
    }

    #[test]
    fn a_mac_without_other_apps_has_nothing_to_show() {
        let home = tempfile::tempdir().unwrap();
        let (_, all) = scan(
            home.path(),
            &catalogue::built_in().unwrap(),
            &Have::default(),
        );
        assert!(all.models.is_empty() && all.others.is_empty() && all.unusable_from.is_empty());
    }
}
