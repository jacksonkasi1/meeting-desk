//! Installs models from local files, for computers without a connection.
//! Files are matched by content, so their names do not matter, and nothing in
//! them is ever run by the application.

use super::files::{matches, sha256, storage, Files, IMPORTED_PREFIX};
use super::{ggml, gguf, parakeet};
use crate::catalogue::{self, Entry};
use crate::worker::LANGUAGE_RUNTIME;
use md_types::{
    AppError, CancelToken, ErrorCode, ModelDescriptor, ModelFile, ModelPurpose, Result,
};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 1000;

/// The installed entry and whether it is in the catalogue.
/// `origin` is the app it was found in, to tell it from the listed model of
/// the same name. `spare` finds a file that is on this Mac already, for models
/// of several files of which not all were given.
pub fn import(
    files: &Files,
    catalogue: &[Entry],
    source: &Path,
    origin: Option<&str>,
    spare: &dyn Fn(&ModelFile) -> Option<PathBuf>,
) -> Result<(Entry, bool)> {
    let cancel = CancelToken::default();
    let sources = list(source)?;
    let mut known = identify(&sources, catalogue, &cancel)?;
    if sources.iter().any(|path| path == source) {
        beside(source, catalogue, &mut known, &cancel)?;
    }

    let mut first = None;
    let mut incomplete = None;
    for entry in catalogue.iter().filter(|e| !e.descriptor.bundled) {
        let wanted = &entry.descriptor.files;
        if !wanted.iter().any(|f| known.contains_key(&f.sha256)) {
            continue;
        }
        // Only the main part says that this model is meant. A small one may be
        // shared with others.
        let main = wanted.iter().max_by_key(|f| f.bytes);
        let meant = main.is_some_and(|f| known.contains_key(&f.sha256));
        let find = |f: &ModelFile| {
            let given = known.get(&f.sha256).cloned();
            given.or_else(|| meant.then(|| spare(f)).flatten())
        };
        let paths: Option<Vec<PathBuf>> = wanted.iter().map(find).collect();
        if let Some(paths) = paths {
            let paths: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
            install(files, entry, &paths, false, &cancel)?;
            first.get_or_insert_with(|| entry.clone());
        } else {
            incomplete.get_or_insert(entry);
        }
    }
    if let Some(entry) = first {
        return Ok((entry, true));
    }
    if let Some(entry) = incomplete {
        let total = entry.descriptor.files.len();
        return Err(
            refused(format!("{} needs {total} files", entry.descriptor.name))
                .with_action("Put all of them in one folder and choose one of them"),
        );
    }
    for entry in catalogue {
        let other = entry.other_file.as_ref();
        if let Some(path) = other.and_then(|o| known.get(&o.sha256)) {
            let converted = convert(files, entry, path, origin, &cancel)?;
            return Ok((converted, false));
        }
    }
    for path in &sources {
        if let Some(found) = inspect(path)? {
            let entry = unverified(path, found, origin, &cancel)?;
            install(files, &entry, &[path], true, &cancel)?;
            return Ok((entry, false));
        }
    }
    Err(refused("This is not a model Meeting Desk can use".into())
        .with_action("Choose a listed model, or a speech or language model in GGUF or GGML format"))
}

fn refused(message: String) -> AppError {
    AppError::new(ErrorCode::ModelIncompatible, message)
}

/// The file itself, or the regular files directly inside a folder.
fn list(source: &Path) -> Result<Vec<PathBuf>> {
    if fs::metadata(source).map_err(storage)?.is_file() {
        return Ok(vec![source.to_path_buf()]);
    }
    let mut found: Vec<PathBuf> = fs::read_dir(source)
        .map_err(storage)?
        .take(MAX_FILES)
        .flatten()
        .filter(|item| item.file_type().is_ok_and(|t| t.is_file()))
        .map(|item| item.path())
        .collect();
    found.sort();
    Ok(found)
}

/// Checksums only files whose size is in the catalogue.
fn identify(
    sources: &[PathBuf],
    catalogue: &[Entry],
    cancel: &CancelToken,
) -> Result<HashMap<String, PathBuf>> {
    let own = catalogue.iter().flat_map(|e| &e.descriptor.files);
    let other = catalogue.iter().filter_map(|e| e.other_file.as_ref());
    let listed: Vec<(u64, &str)> = own
        .map(|f| (f.bytes, f.sha256.as_str()))
        .chain(other.map(|o| (o.bytes, o.sha256.as_str())))
        .collect();
    let mut known = HashMap::new();
    for path in sources {
        let size = fs::metadata(path).map_err(storage)?.len();
        if listed.iter().any(|(bytes, _)| *bytes == size) {
            let hash = sha256(path, cancel)?;
            if listed.iter().any(|(_, sha256)| *sha256 == hash) {
                known.entry(hash).or_insert_with(|| path.clone());
            }
        }
    }
    Ok(known)
}

/// The open panel gives one file, so the other parts of the models it belongs
/// to are looked for in its folder. Nothing else there is read.
fn beside(
    given: &Path,
    catalogue: &[Entry],
    known: &mut HashMap<String, PathBuf>,
    cancel: &CancelToken,
) -> Result<()> {
    let mut wanted = Vec::new();
    for entry in catalogue.iter().filter(|e| !e.descriptor.bundled) {
        let parts = &entry.descriptor.files;
        if parts.iter().any(|f| known.contains_key(&f.sha256)) {
            wanted.extend(parts.iter().filter(|f| !known.contains_key(&f.sha256)));
        }
    }
    let folder = given.parent().filter(|_| !wanted.is_empty());
    // A folder that cannot be listed leaves the file as it was given.
    for path in folder.and_then(|f| list(f).ok()).unwrap_or_default() {
        let size = fs::metadata(&path).map_or(0, |m| m.len());
        if path != given && wanted.iter().any(|f| f.bytes == size) {
            let hash = sha256(&path, cancel)?;
            if wanted.iter().any(|f| f.sha256 == hash) {
                known.entry(hash).or_insert(path);
            }
        }
    }
    Ok(())
}

pub fn install(
    files: &Files,
    entry: &Entry,
    sources: &[&Path],
    imported: bool,
    cancel: &CancelToken,
) -> Result<()> {
    let id = &entry.descriptor.id;
    // Apart from a download of the same model that can still be resumed.
    let staged = files.partial(&format!("{id}.import"));
    let _ = fs::remove_dir_all(&staged);
    let result = (|| {
        files.ensure_space(entry.total_bytes())?;
        fs::create_dir_all(&staged).map_err(storage)?;
        for (source, file) in sources.iter().zip(&entry.descriptor.files) {
            let copy = staged.join(&file.name);
            if let Some(folder) = copy.parent() {
                fs::create_dir_all(folder).map_err(storage)?;
            }
            // Instant and free on the same APFS volume.
            fs::copy(source, &copy).map_err(storage)?;
            // The copy counts, not the original, which others may change.
            matches(&copy, file, cancel)?;
        }
        files.install(entry, &staged, imported)
    })();
    let _ = fs::remove_dir_all(&staged);
    result
}

/// Writes a listed model anew from the file of another app, which stays as it
/// is. The weights are the same, so what is known about the model still holds.
fn convert(
    files: &Files,
    listed: &Entry,
    source: &Path,
    origin: Option<&str>,
    cancel: &CancelToken,
) -> Result<Entry> {
    let staged = files.partial(&format!("{}.converted.import", listed.descriptor.id));
    let _ = fs::remove_dir_all(&staged);
    let result = (|| {
        let size = fs::metadata(source).map_err(storage)?.len();
        files.ensure_space(size)?;
        fs::create_dir_all(&staged).map_err(storage)?;
        let mut entry = listed.clone();
        let d = &mut entry.descriptor;
        // Known by its one file, as every model of this runtime.
        let name = d.files[0].name.clone();
        let target = staged.join(&name);
        parakeet::convert(source, &target, &d.name, &d.languages, cancel)?;
        let sha256 = sha256(&target, cancel)?;
        d.id = format!("{IMPORTED_PREFIX}{}", &sha256[..16]);
        d.name = match origin {
            Some(app) => format!("{} (from {app})", d.name),
            None => format!("{} (converted)", d.name),
        };
        d.recommended = false;
        d.files = vec![ModelFile {
            name,
            url: String::new(),
            sha256,
            bytes: fs::metadata(&target).map_err(storage)?.len(),
        }];
        catalogue::check(&entry)?;
        files.install(&entry, &staged, true)?;
        Ok(entry)
    })();
    let _ = fs::remove_dir_all(&staged);
    result
}

/// What a file says about itself.
struct Described {
    runtime: &'static str,
    file: &'static str,
    model: gguf::Model,
}

fn inspect(path: &Path) -> Result<Option<Described>> {
    if let Some(mut model) = gguf::inspect(path).map_err(storage)? {
        let writes = model.kind == gguf::Kind::Language;
        // Whisper knows about a hundred, which the app calls multilingual.
        // Language models often do not say.
        if model.languages.len() > 90 || writes && model.languages.is_empty() {
            model.languages = vec!["multilingual".into()];
        }
        return Ok(Some(Described {
            runtime: if writes {
                LANGUAGE_RUNTIME
            } else {
                "transcribe.cpp"
            },
            file: "model.gguf",
            model,
        }));
    }
    let whisper = ggml::inspect(path).map_err(storage)?;
    Ok(whisper.map(|found| Described {
        runtime: "whisper.cpp",
        file: "model.bin",
        model: gguf::Model {
            languages: vec![if found.multilingual {
                "multilingual"
            } else {
                "en"
            }
            .into()],
            ..Default::default()
        },
    }))
}

fn unverified(
    path: &Path,
    found: Described,
    origin: Option<&str>,
    cancel: &CancelToken,
) -> Result<Entry> {
    let bytes = fs::metadata(path).map_err(storage)?.len();
    let sha256 = sha256(path, cancel)?;
    let model = found.model;
    let writes = model.kind == gguf::Kind::Language;
    let stem = path.file_stem().and_then(|s| s.to_str());
    let published = stem.and_then(ggml::title);
    let own = Some(model.name.as_str())
        .filter(|n| !n.trim().is_empty())
        .or(published.as_deref());
    let plain =
        |text: &str| -> String { text.chars().filter(|c| !c.is_control()).take(60).collect() };
    let mut name = plain(own.or(stem).unwrap_or(if writes {
        "Language model"
    } else {
        "Speech model"
    }));
    if let Some(app) = origin {
        name = format!("{name} (from {app})");
    }
    let entry = Entry {
        descriptor: ModelDescriptor {
            id: format!("{IMPORTED_PREFIX}{}", &sha256[..16]),
            name,
            version: "unknown".into(),
            purpose: if writes {
                ModelPurpose::Summary
            } else {
                ModelPurpose::SpeechToText
            },
            runtime: found.runtime.into(),
            languages: model.languages,
            platforms: vec![catalogue::platform()],
            memory_bytes: if writes {
                // The context comes on top. Its size follows the model's.
                bytes + bytes / 5 + 1_000_000_000
            } else {
                // The weights plus what large-v3 was measured to need on top.
                bytes + bytes / 5 + 600_000_000
            },
            gpu: true,
            word_timestamps: !writes,
            phrase_by_phrase: false,
            license: Some(plain(&model.license))
                .filter(|l| !l.is_empty())
                .unwrap_or_else(|| "Unknown. Check with the source of the file".into()),
            files: vec![ModelFile {
                name: found.file.into(),
                url: String::new(),
                sha256,
                bytes,
            }],
            bundled: false,
            recommended: false,
            maker: maker(&plain(&model.maker)),
            summary: String::new(),
            speed: None,
            accuracy: Default::default(),
            live: false,
        },
        options: serde_json::Value::Null,
        other_file: None,
    };
    catalogue::check(&entry)?;
    Ok(entry)
}

/// Some conversions name the account instead of the maker.
fn maker(name: &str) -> String {
    match name {
        "openai" => "OpenAI",
        "nvidia" => "NVIDIA",
        "CohereLabs" => "Cohere",
        other => other,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::super::files::OnDisk;
    use super::super::ggml::tests::sample;
    use super::*;
    use sha2::{Digest, Sha256};

    struct Setup {
        _dir: tempfile::TempDir,
        source: PathBuf,
        files: Files,
        catalogue: Vec<Entry>,
    }

    const PARTS: [(&str, &[u8]); 2] = [
        ("segmentation.onnx", b"first"),
        ("embedding.onnx", b"second!"),
    ];

    fn nothing(_: &ModelFile) -> Option<PathBuf> {
        None
    }

    fn setup() -> Setup {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("usb");
        fs::create_dir(&source).unwrap();
        let mut catalogue = catalogue::built_in().unwrap();
        let entry = catalogue
            .iter_mut()
            .find(|e| e.descriptor.files.len() == 2)
            .unwrap();
        for (file, (name, data)) in entry.descriptor.files.iter_mut().zip(PARTS) {
            assert_eq!(file.name, name);
            file.bytes = data.len() as u64;
            file.sha256 = Sha256::digest(data)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
        }
        let files = Files::new(dir.path().join("models")).unwrap();
        Setup {
            source,
            files,
            catalogue,
            _dir: dir,
        }
    }

    #[test]
    fn a_folder_is_matched_by_content_not_by_name() {
        let s = setup();
        fs::write(s.source.join("renamed-a"), PARTS[1].1).unwrap();
        fs::write(s.source.join("renamed-b"), PARTS[0].1).unwrap();
        fs::write(s.source.join("readme.txt"), "hello").unwrap();
        let (entry, trusted) = import(&s.files, &s.catalogue, &s.source, None, &nothing).unwrap();
        assert!(trusted);
        assert_eq!(s.files.state(&entry), OnDisk::Installed);
        s.files.verify(&entry, &CancelToken::default()).unwrap();
    }

    /// The open panel cannot choose a folder.
    #[test]
    fn one_chosen_file_brings_the_parts_beside_it() {
        for chosen in [0, 1] {
            let s = setup();
            fs::write(s.source.join("a.onnx"), PARTS[0].1).unwrap();
            fs::write(s.source.join("b.onnx"), PARTS[1].1).unwrap();
            fs::write(s.source.join("notes.txt"), "frist").unwrap();
            let picked = s.source.join(["a.onnx", "b.onnx"][chosen]);
            let (entry, trusted) = import(&s.files, &s.catalogue, &picked, None, &nothing).unwrap();
            assert!(trusted);
            assert_eq!(entry.descriptor.files.len(), 2);
            s.files.verify(&entry, &CancelToken::default()).unwrap();
        }
    }

    #[test]
    fn a_part_that_is_here_already_is_used() {
        let s = setup();
        let picked = s.source.join("voices.onnx");
        fs::write(&picked, PARTS[1].1).unwrap();
        let elsewhere = s._dir.path().join("a");
        fs::write(&elsewhere, PARTS[0].1).unwrap();
        let spare = |f: &ModelFile| (f.name == PARTS[0].0).then(|| elsewhere.clone());
        let (entry, trusted) = import(&s.files, &s.catalogue, &picked, None, &spare).unwrap();
        assert!(trusted);
        s.files.verify(&entry, &CancelToken::default()).unwrap();
        assert!(picked.exists() && elsewhere.exists());

        // Nothing was given that belongs to it.
        fs::write(&picked, "other").unwrap();
        import(&s.files, &s.catalogue, &picked, None, &spare).unwrap_err();
    }

    #[test]
    fn a_listed_model_in_another_format_is_converted_once() {
        let mut s = setup();
        let path = s.source.join("any.bin");
        let data = parakeet::tests::sample();
        fs::write(&path, &data).unwrap();
        import(&s.files, &s.catalogue, &path, None, &nothing).unwrap_err();

        let listed = s.catalogue.iter_mut().find(|e| e.other_file.is_some());
        let listed = listed.unwrap();
        let other = listed.other_file.as_mut().unwrap();
        other.bytes = data.len() as u64;
        other.sha256 = sha256(&path, &CancelToken::default()).unwrap();
        let listed = listed.clone();
        let (entry, trusted) =
            import(&s.files, &s.catalogue, &path, Some("Notes"), &nothing).unwrap();
        assert!(!trusted);
        assert_eq!(s.files.state(&entry), OnDisk::Installed);
        assert_eq!(s.files.imported().len(), 1);
        let d = &entry.descriptor;
        assert_eq!(d.name, format!("{} (from Notes)", listed.descriptor.name));
        assert_eq!(d.runtime, "transcribe.cpp");
        assert_eq!(d.languages, listed.descriptor.languages);
        assert_eq!(entry.other_file, listed.other_file);
        assert_eq!(
            fs::read(&path).unwrap(),
            data,
            "the other app keeps its file"
        );
    }

    #[test]
    fn a_failed_conversion_leaves_nothing() {
        let s = setup();
        let listed = s.catalogue.iter().find(|e| e.other_file.is_some()).unwrap();
        let path = s.source.join("any.bin");
        fs::write(&path, parakeet::tests::sample()).unwrap();
        let left = |s: &Setup| s.files.disk_bytes();
        let cancel = CancelToken::default();
        cancel.cancel();
        let error = convert(&s.files, listed, &path, None, &cancel).unwrap_err();
        assert_eq!((error.code, left(&s)), (ErrorCode::Cancelled, 0));
        fs::write(&path, &parakeet::tests::sample()[..9_000]).unwrap();
        let error = convert(&s.files, listed, &path, None, &CancelToken::default()).unwrap_err();
        assert_eq!((error.code, left(&s)), (ErrorCode::ModelIncompatible, 0));
        assert!(s.files.imported().is_empty());
    }

    #[test]
    fn incomplete_or_foreign_files_are_refused() {
        let s = setup();
        let one = s.source.join("segmentation.onnx");
        fs::write(&one, PARTS[0].1).unwrap();
        let error = import(&s.files, &s.catalogue, &one, None, &nothing).unwrap_err();
        assert!(error.message.contains("needs 2 files"), "{}", error.message);

        for (name, data) in [
            ("run.sh", &b"#!/bin/sh"[..]),
            ("other.onnx", b"frist"),
            ("empty", b""),
        ] {
            let path = s.source.join(name);
            fs::write(&path, data).unwrap();
            let error = import(&s.files, &s.catalogue, &path, None, &nothing).unwrap_err();
            assert_eq!(error.code, ErrorCode::ModelIncompatible, "{name}");
            assert!(
                !error.message.contains(name),
                "errors do not carry file names"
            );
        }
        assert!(import(
            &s.files,
            &s.catalogue,
            &s.source.join("absent"),
            None,
            &nothing
        )
        .is_err());
    }

    #[test]
    fn a_speech_model_of_another_app_is_named_after_it() {
        let s = setup();
        let path = s.source.join("whisper-large-v3-Q8_0.gguf");
        let data = super::super::gguf::tests::sample("whisper", "Whisper Large v3", &["en", "hi"]);
        fs::write(&path, data).unwrap();
        let (entry, trusted) =
            import(&s.files, &s.catalogue, &path, Some("Handy"), &nothing).unwrap();
        assert!(!trusted);
        let d = &entry.descriptor;
        assert_eq!(d.name, "Whisper Large v3 (from Handy)");
        assert_eq!(d.runtime, "transcribe.cpp");
        assert_eq!(d.languages, ["en", "hi"]);
        assert_eq!(s.files.state(&entry), OnDisk::Installed);
        assert!(path.exists(), "the other app keeps its file");
    }

    #[test]
    fn a_language_model_is_recognised_by_its_contents() {
        let s = setup();
        let path = s.source.join("whisper-or-so.gguf");
        fs::write(
            &path,
            super::super::gguf::tests::language_model("gemma4", ""),
        )
        .unwrap();
        let (entry, trusted) = import(&s.files, &s.catalogue, &path, None, &nothing).unwrap();
        assert!(!trusted);
        let d = &entry.descriptor;
        assert_eq!(d.purpose, ModelPurpose::Summary);
        assert_eq!(
            (d.runtime.as_str(), d.word_timestamps),
            ("llama.cpp", false)
        );
        assert_eq!(d.name, "whisper-or-so");
        assert_eq!(s.files.imported().len(), 1);
    }

    #[test]
    fn a_search_model_is_accepted_only_when_it_is_listed() {
        let mut s = setup();
        let path = s.source.join("any.gguf");
        let data = super::super::gguf::tests::language_model("gemma-embedding", "Search");
        fs::write(&path, &data).unwrap();
        let error = import(&s.files, &s.catalogue, &path, None, &nothing).unwrap_err();
        assert_eq!(error.code, ErrorCode::ModelIncompatible);

        let listed = s
            .catalogue
            .iter_mut()
            .find(|e| e.descriptor.purpose == ModelPurpose::Search)
            .unwrap();
        listed.descriptor.files[0].bytes = data.len() as u64;
        listed.descriptor.files[0].sha256 = sha256(&path, &CancelToken::default()).unwrap();
        let (entry, trusted) =
            import(&s.files, &s.catalogue, &path, Some("Notes"), &nothing).unwrap();
        assert!(trusted);
        assert_eq!(entry.descriptor.purpose, ModelPurpose::Search);
        assert_eq!(s.files.state(&entry), OnDisk::Installed);
    }

    #[test]
    fn an_unknown_whisper_file_is_accepted_as_unverified() {
        let s = setup();
        let path = s.source.join("my-finetune.bin");
        fs::write(&path, sample()).unwrap();
        let (entry, trusted) = import(&s.files, &s.catalogue, &path, None, &nothing).unwrap();
        assert!(!trusted);
        assert_eq!(entry.descriptor.name, "my-finetune");
        let listed = s.files.imported();
        assert_eq!(listed.len(), 1);
        assert_eq!(s.files.state(&listed[0]), OnDisk::Installed);

        fs::write(&path, &sample()[..500]).unwrap();
        assert!(
            import(&s.files, &s.catalogue, &path, None, &nothing).is_err(),
            "damaged"
        );
    }

    #[test]
    fn a_changed_file_is_noticed_and_fails_verification() {
        let s = setup();
        for (name, data) in PARTS {
            fs::write(s.source.join(name), data).unwrap();
        }
        let (entry, _) = import(&s.files, &s.catalogue, &s.source, None, &nothing).unwrap();
        let path = s.files.dir(&entry.descriptor.id).join("segmentation.onnx");
        fs::write(path, b"FIRST").unwrap();
        assert_eq!(s.files.state(&entry), OnDisk::Changed);
        let error = s.files.verify(&entry, &CancelToken::default()).unwrap_err();
        assert_eq!(error.code, ErrorCode::ModelCorrupted);
        s.files.remove(&entry.descriptor.id).unwrap();
        assert_eq!(s.files.state(&entry), OnDisk::Missing);
    }
}
