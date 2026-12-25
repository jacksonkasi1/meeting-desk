//! Finds models that other apps on this Mac have downloaded. It looks
//! only in the folders those apps are known to use, reads headers, and
//! changes nothing there.

use super::{fluid, ggml, gguf};
use crate::catalogue::Entry;
use md_types::{LocalModel, LocalModels, MissingPart, ModelPurpose};
use md_worker_core::fluid::Kind;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const HANDY: &str = "Handy";
pub const FLUID_VOICE: &str = "FluidVoice";
const OTHER: &str = "another app";
/// Some apps sort their models into these folders inside "models".
const SORTED: [&str; 4] = ["asr", "llm", "embed", "voices"];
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

pub struct Scan {
    pub found: Vec<Found>,
    pub listed: LocalModels,
    /// Files that by their size may be parts of listed models.
    pub parts: Vec<PathBuf>,
}

pub fn scan(home: &Path, catalogue: &[Entry], have: &Have) -> Scan {
    // Follows the links of the shared cache; a broken one is skipped.
    let files: Vec<(String, PathBuf, u64)> = candidates(home)
        .into_iter()
        .filter_map(|(app, path)| {
            let bytes = fs::metadata(&path).ok()?.len();
            Some((app, path, bytes))
        })
        .collect();
    let mut here = have.sizes.clone();
    here.extend(files.iter().map(|(_, _, bytes)| bytes));
    let parts = files
        .iter()
        .filter(|(_, _, bytes)| {
            let mut listed = catalogue.iter().flat_map(|e| &e.descriptor.files);
            listed.any(|f| f.bytes == *bytes)
        })
        .map(|(_, path, _)| path.clone())
        .collect();

    let mut found: Vec<Found> = Vec::new();
    for (app, path, bytes) in files {
        let known = |f: &Found| f.model.bytes == bytes;
        if have.sizes.contains(&bytes) || found.iter().any(known) {
            continue;
        }
        let Some((name, purpose, missing)) = describe(&path, bytes, catalogue, &here) else {
            continue;
        };
        found.push(Found {
            model: LocalModel {
                id: id(&path),
                name,
                app,
                purpose,
                bytes,
                missing,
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
            missing: None,
        },
        source: Source::Fluid(package),
    }));
    let listed = LocalModels {
        models: found.iter().map(|f| f.model.clone()).collect(),
        unusable_from: if others {
            vec![FLUID_VOICE.into()]
        } else {
            vec![]
        },
    };
    Scan {
        found,
        listed,
        parts,
    }
}

fn id(path: &Path) -> String {
    let hash = Sha256::digest(path.as_os_str().as_encoded_bytes());
    hash.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Its name and use, and what is still missing, if this app can probably run
/// it. Adding it checks the contents. Of language models only listed ones are
/// offered: other apps keep many that are of no use for meetings. `here` are
/// the sizes of all files on this Mac.
fn describe(
    path: &Path,
    bytes: u64,
    catalogue: &[Entry],
    here: &[u64],
) -> Option<(String, ModelPurpose, Option<MissingPart>)> {
    for entry in catalogue.iter().filter(|e| !e.descriptor.bundled) {
        let d = &entry.descriptor;
        // The largest part is what one would call the model.
        let is_it = d.files.iter().map(|f| f.bytes).max() == Some(bytes);
        if is_it {
            let rest = d.files.iter().filter(|f| !here.contains(&f.bytes));
            let missing: u64 = rest.map(|f| f.bytes).sum();
            let missing = (missing > 0).then(|| MissingPart {
                model_id: d.id.clone(),
                bytes: missing,
            });
            return Some((d.name.clone(), d.purpose, missing));
        }
        if entry.other_file.as_ref().is_some_and(|o| o.bytes == bytes) {
            return Some((d.name.clone(), d.purpose, None));
        }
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
    Some((name?, ModelPurpose::SpeechToText, None))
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
        let model = |e: &std::ffi::OsStr| e == "gguf" || e == "bin" || e == "onnx";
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
        let Scan { listed: all, .. } = scan(home, &catalogue, &Have::default());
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
        let Scan { listed: rest, .. } = scan(home, &catalogue, &have);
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
        put(models.join("voices/unknown.onnx"), b"onnx");
        // One such folder alone says nothing.
        let plain = home.path().join("Library/Application Support/Game/models");
        put(plain.join("asr/ggml-tiny.bin"), &ggml::tests::sample());

        let Scan { listed: all, .. } = scan(
            home.path(),
            &catalogue::built_in().unwrap(),
            &Have::default(),
        );
        let seen: Vec<_> = all.models.iter().map(|m| (&*m.name, &*m.app)).collect();
        assert_eq!(seen, [("Whisper Base (compact)", "Notes")]);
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
        let Scan { listed: all, .. } = scan(home.path(), &catalogue, &Have::default());
        assert_eq!(all.models.len(), 1);
        assert_eq!(all.models[0].purpose, ModelPurpose::Summary);
    }

    #[test]
    fn the_search_model_of_another_app_is_offered() {
        let home = tempfile::tempdir().unwrap();
        let models = home.path().join("Library/Application Support/Notes/models");
        fs::create_dir_all(models.join("asr")).unwrap();
        fs::create_dir_all(models.join("embed")).unwrap();
        let catalogue = catalogue::built_in().unwrap();
        let listed = catalogue
            .iter()
            .find(|e| e.descriptor.purpose == ModelPurpose::Search)
            .unwrap();
        let bytes = listed.descriptor.files[0].bytes;
        // Only its length is looked at, so the test file has no contents.
        let file = fs::File::create(models.join("embed/any-name.gguf")).unwrap();
        file.set_len(bytes).unwrap();

        let Scan { listed: all, .. } = scan(home.path(), &catalogue, &Have::default());
        let [model] = &all.models[..] else {
            panic!("{} models", all.models.len());
        };
        assert_eq!(model.purpose, ModelPurpose::Search);
        assert_eq!(
            (&*model.name, &*model.app, model.bytes),
            (&*listed.descriptor.name, "Notes", bytes)
        );

        let have = Have {
            sizes: vec![bytes],
            ..Default::default()
        };
        assert!(scan(home.path(), &catalogue, &have)
            .listed
            .models
            .is_empty());
    }

    /// Only lengths are looked at, so the files have no contents.
    fn hollow(path: PathBuf, bytes: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::File::create(path).unwrap().set_len(bytes).unwrap();
    }

    #[test]
    fn a_model_of_two_files_says_which_part_is_missing() {
        let home = tempfile::tempdir().unwrap();
        let models = home.path().join("Library/Application Support/Notes/models");
        let catalogue = catalogue::built_in().unwrap();
        let speakers = |e: &&Entry| e.descriptor.purpose == ModelPurpose::SpeakerDiarization;
        let entry = catalogue.iter().rfind(speakers).unwrap();
        let [small, large] = &entry.descriptor.files[..] else {
            panic!("two files");
        };
        fs::create_dir_all(models.join("asr")).unwrap();
        hollow(models.join("voices/any.onnx"), large.bytes);
        let look = |have: &Have| scan(home.path(), &catalogue, have);

        let all = look(&Have::default());
        let [model] = &all.listed.models[..] else {
            panic!("{} models", all.listed.models.len());
        };
        assert_eq!(model.name, entry.descriptor.name);
        assert_eq!(model.purpose, ModelPurpose::SpeakerDiarization);
        let missing = MissingPart {
            model_id: entry.descriptor.id.clone(),
            bytes: small.bytes,
        };
        assert_eq!(model.missing, Some(missing));
        assert_eq!(all.parts, [models.join("voices/any.onnx")]);

        // The other speaker model has the same small part.
        let have = Have {
            sizes: vec![small.bytes],
            ..Default::default()
        };
        assert_eq!(look(&have).listed.models[0].missing, None);

        hollow(models.join("voices/segments.onnx"), small.bytes);
        let all = look(&Have::default());
        assert_eq!(all.listed.models.len(), 1, "a part is not a model");
        assert_eq!(all.listed.models[0].missing, None);
        assert_eq!(all.parts.len(), 2);
    }

    #[test]
    fn a_listed_model_in_another_format_is_offered() {
        let home = tempfile::tempdir().unwrap();
        let models = home.path().join("Library/Application Support/Notes/models");
        let catalogue = catalogue::built_in().unwrap();
        let entry = catalogue.iter().find(|e| e.other_file.is_some()).unwrap();
        fs::create_dir_all(models.join("voices")).unwrap();
        let bytes = entry.other_file.as_ref().unwrap().bytes;
        hollow(models.join("asr/any.bin"), bytes);
        let all = scan(home.path(), &catalogue, &Have::default());
        let [model] = &all.listed.models[..] else {
            panic!("{} models", all.listed.models.len());
        };
        assert_eq!(model.purpose, ModelPurpose::SpeechToText);
        assert_eq!((&model.name, model.bytes), (&entry.descriptor.name, bytes));
        assert_eq!(model.missing, None);
    }

    #[test]
    fn a_mac_without_other_apps_has_nothing_to_show() {
        let home = tempfile::tempdir().unwrap();
        let Scan { listed: all, .. } = scan(
            home.path(),
            &catalogue::built_in().unwrap(),
            &Have::default(),
        );
        assert!(all.models.is_empty() && all.unusable_from.is_empty());
    }
}
