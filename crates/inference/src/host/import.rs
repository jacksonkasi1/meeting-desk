//! Installs models from local files, for computers without a connection.
//! Files are matched by content, so their names do not matter, and nothing in
//! them is ever run by the application.

use super::files::{matches, sha256, storage, Files, IMPORTED_PREFIX};
use super::ggml;
use crate::catalogue::{self, Entry};
use md_types::{
    AppError, CancelToken, ErrorCode, ModelDescriptor, ModelFile, ModelPurpose, Result,
};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 1000;

/// The installed entry and whether it is in the catalogue.
pub fn import(files: &Files, catalogue: &[Entry], source: &Path) -> Result<(Entry, bool)> {
    let cancel = CancelToken::default();
    let sources = list(source)?;
    let known = identify(&sources, catalogue, &cancel)?;

    let mut first = None;
    let mut incomplete = None;
    for entry in catalogue.iter().filter(|e| !e.descriptor.bundled) {
        let wanted = &entry.descriptor.files;
        let have = wanted
            .iter()
            .filter(|f| known.contains_key(&f.sha256))
            .count();
        if have == wanted.len() {
            let paths: Vec<&Path> = wanted.iter().map(|f| known[&f.sha256].as_path()).collect();
            install(files, entry, &paths, false, &cancel)?;
            first.get_or_insert_with(|| entry.clone());
        } else if have > 0 {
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
                .with_action("Choose the folder that holds all of them"),
        );
    }
    for path in &sources {
        if let Some(found) = ggml::inspect(path).map_err(storage)? {
            let entry = unverified(path, found.multilingual, &cancel)?;
            install(files, &entry, &[path], true, &cancel)?;
            return Ok((entry, false));
        }
    }
    Err(refused("This is not a model Meeting Desk can use".into())
        .with_action("Choose a listed model, or a Whisper model in GGML format"))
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
    let listed: Vec<&ModelFile> = catalogue.iter().flat_map(|e| &e.descriptor.files).collect();
    let mut known = HashMap::new();
    for path in sources {
        let size = fs::metadata(path).map_err(storage)?.len();
        if listed.iter().any(|f| f.bytes == size) {
            let hash = sha256(path, cancel)?;
            if listed.iter().any(|f| f.sha256 == hash) {
                known.entry(hash).or_insert_with(|| path.clone());
            }
        }
    }
    Ok(known)
}

fn install(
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

fn unverified(path: &Path, multilingual: bool, cancel: &CancelToken) -> Result<Entry> {
    let bytes = fs::metadata(path).map_err(storage)?.len();
    let sha256 = sha256(path, cancel)?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Whisper model");
    let name: String = stem.chars().filter(|c| !c.is_control()).take(60).collect();
    let entry = Entry {
        descriptor: ModelDescriptor {
            id: format!("{IMPORTED_PREFIX}{}", &sha256[..16]),
            name,
            version: "unknown".into(),
            purpose: ModelPurpose::SpeechToText,
            runtime: "whisper.cpp".into(),
            languages: vec![if multilingual { "multilingual" } else { "en" }.into()],
            platforms: vec![catalogue::platform()],
            // The weights plus what large-v3 was measured to need on top.
            memory_bytes: bytes + bytes / 5 + 600_000_000,
            gpu: true,
            word_timestamps: true,
            license: "Unknown. Check with the source of the file".into(),
            files: vec![ModelFile {
                name: "model.bin".into(),
                url: String::new(),
                sha256,
                bytes,
            }],
            bundled: false,
            recommended: false,
            maker: String::new(),
            summary: String::new(),
            speed: None,
            accuracy: Default::default(),
            live: false,
        },
        options: serde_json::Value::Null,
    };
    catalogue::check(&entry)?;
    Ok(entry)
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
        let (entry, trusted) = import(&s.files, &s.catalogue, &s.source).unwrap();
        assert!(trusted);
        assert_eq!(s.files.state(&entry), OnDisk::Installed);
        s.files.verify(&entry, &CancelToken::default()).unwrap();
    }

    #[test]
    fn incomplete_or_foreign_files_are_refused() {
        let s = setup();
        let one = s.source.join("segmentation.onnx");
        fs::write(&one, PARTS[0].1).unwrap();
        let error = import(&s.files, &s.catalogue, &one).unwrap_err();
        assert!(error.message.contains("needs 2 files"), "{}", error.message);

        for (name, data) in [
            ("run.sh", &b"#!/bin/sh"[..]),
            ("other.onnx", b"frist"),
            ("empty", b""),
        ] {
            let path = s.source.join(name);
            fs::write(&path, data).unwrap();
            let error = import(&s.files, &s.catalogue, &path).unwrap_err();
            assert_eq!(error.code, ErrorCode::ModelIncompatible, "{name}");
            assert!(
                !error.message.contains(name),
                "errors do not carry file names"
            );
        }
        assert!(import(&s.files, &s.catalogue, &s.source.join("absent")).is_err());
    }

    #[test]
    fn an_unknown_whisper_file_is_accepted_as_unverified() {
        let s = setup();
        let path = s.source.join("my-finetune.bin");
        fs::write(&path, sample()).unwrap();
        let (entry, trusted) = import(&s.files, &s.catalogue, &path).unwrap();
        assert!(!trusted);
        assert_eq!(entry.descriptor.name, "my-finetune");
        let listed = s.files.imported();
        assert_eq!(listed.len(), 1);
        assert_eq!(s.files.state(&listed[0]), OnDisk::Installed);

        fs::write(&path, &sample()[..500]).unwrap();
        assert!(import(&s.files, &s.catalogue, &path).is_err(), "damaged");
    }

    #[test]
    fn a_changed_file_is_noticed_and_fails_verification() {
        let s = setup();
        for (name, data) in PARTS {
            fs::write(s.source.join(name), data).unwrap();
        }
        let (entry, _) = import(&s.files, &s.catalogue, &s.source).unwrap();
        let path = s.files.dir(&entry.descriptor.id).join("segmentation.onnx");
        fs::write(path, b"FIRST").unwrap();
        assert_eq!(s.files.state(&entry), OnDisk::Changed);
        let error = s.files.verify(&entry, &CancelToken::default()).unwrap_err();
        assert_eq!(error.code, ErrorCode::ModelCorrupted);
        s.files.remove(&entry.descriptor.id).unwrap();
        assert_eq!(s.files.state(&entry), OnDisk::Missing);
    }
}
