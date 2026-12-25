//! Fetches catalogue files. The only network code in the application.

use super::files::{corrupted, matches, storage};
use md_types::{AppError, CancelToken, ErrorCode, ModelFile, Result};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig};
use ureq::Agent;

/// Tries in a row that brought no new data.
const MAX_IDLE_TRIES: u32 = 5;

pub struct Downloader {
    agent: Agent,
    first_wait: Duration,
}

impl Downloader {
    pub fn new() -> Self {
        Self::with(true, Duration::from_secs(1))
    }

    fn with(https_only: bool, first_wait: Duration) -> Self {
        // The system's certificates allow a company TLS proxy. That is safe
        // because a file is accepted only if its pinned checksum matches.
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        let agent = Agent::config_builder()
            .https_only(https_only)
            .tls_config(tls)
            .user_agent("model-downloader")
            .accept_encoding("identity")
            .timeout_resolve(Some(Duration::from_secs(20)))
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_per_read(Some(Duration::from_secs(20)))
            .build()
            .new_agent();
        Self { agent, first_wait }
    }

    /// Leaves a verified `dir/<name>`. Interrupted work stays in a `.part`
    /// file and continues next time. `progress` gets the bytes of this file.
    pub fn fetch(
        &self,
        file: &ModelFile,
        dir: &Path,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(u64),
    ) -> Result<()> {
        let target = dir.join(&file.name);
        if target.exists() {
            if matches(&target, file, cancel).is_ok() {
                progress(file.bytes);
                return Ok(());
            }
            cancel.check()?;
            fs::remove_file(&target).map_err(storage)?;
        }
        let part = dir.join(format!("{}.part", file.name));
        let mut idle = 0;
        let mut have = size(&part);
        while have != file.bytes {
            cancel.check()?;
            if have > file.bytes {
                fs::remove_file(&part).map_err(storage)?;
                have = 0;
            }
            let result = self.receive(file, &part, have, cancel, progress);
            let now = size(&part);
            idle = if now > have { 0 } else { idle + 1 };
            have = now;
            match result {
                Ok(()) => {}
                Err(Stop::Final(error)) => return Err(error),
                Err(Stop::Retry(error)) if idle >= MAX_IDLE_TRIES => return Err(error),
                Err(Stop::Retry(_)) => {
                    pause(self.first_wait * 2u32.pow(idle.saturating_sub(1)), cancel)?
                }
            }
            if idle >= MAX_IDLE_TRIES {
                return Err(network());
            }
        }
        progress(have);
        if let Err(error) = matches(&part, file, cancel) {
            if error.code == ErrorCode::ModelCorrupted {
                fs::remove_file(&part).map_err(storage)?;
            }
            return Err(error);
        }
        fs::rename(&part, &target).map_err(storage)
    }

    fn receive(
        &self,
        file: &ModelFile,
        part: &Path,
        have: u64,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), Stop> {
        let mut request = self.agent.get(&file.url);
        if have > 0 {
            request = request.header("Range", format!("bytes={have}-"));
        }
        let mut response = request.call().map_err(|error| match error {
            ureq::Error::StatusCode(416) => {
                let _ = fs::remove_file(part);
                Stop::Retry(network())
            }
            ureq::Error::StatusCode(code)
                if (400..500).contains(&code) && code != 429 && code != 408 =>
            {
                Stop::Final(
                    AppError::new(
                        ErrorCode::Network,
                        "The model is not available from its source",
                    )
                    .with_action("Import the model from a file instead"),
                )
            }
            ureq::Error::RequireHttpsOnly(_) => Stop::Final(AppError::new(
                ErrorCode::Network,
                "The model source tried an insecure connection",
            )),
            _ => Stop::Retry(network()),
        })?;
        let expected = format!("bytes {have}-");
        let continues = response.status() == 206
            && response
                .headers()
                .get("content-range")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.starts_with(&expected));
        // Something else than the file from its beginning: the page of a
        // proxy, or another part. Writing it would lose what has arrived.
        let whole = response.status() == 200
            && response
                .body()
                .content_length()
                .is_none_or(|length| length == file.bytes);
        if !continues && !whole {
            return Err(Stop::Retry(network()));
        }
        let fail = |e| Stop::Final(storage(e));
        let mut at = if continues { have } else { 0 };
        let mut out = if continues {
            OpenOptions::new().append(true).open(part).map_err(fail)?
        } else {
            File::create(part).map_err(fail)?
        };
        // One byte more than expected is enough to notice a wrong file.
        let mut body = response.body_mut().as_reader().take(file.bytes + 1 - at);
        let mut buffer = vec![0u8; 256 * 1024];
        loop {
            cancel.check().map_err(Stop::Final)?;
            match body.read(&mut buffer) {
                Ok(0) if at < file.bytes => return Err(Stop::Retry(network())),
                Ok(0) => return Ok(()),
                Ok(n) => {
                    out.write_all(&buffer[..n]).map_err(fail)?;
                    at += n as u64;
                    if at > file.bytes {
                        drop(out);
                        let _ = fs::remove_file(part);
                        return Err(Stop::Final(corrupted()));
                    }
                    progress(at);
                }
                Err(_) => return Err(Stop::Retry(network())),
            }
        }
    }
}

enum Stop {
    Retry(AppError),
    Final(AppError),
}

fn network() -> AppError {
    AppError::new(ErrorCode::Network, "The download was interrupted")
        .with_action("Check the connection and try again. It continues where it stopped")
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |m| m.len())
}

fn pause(time: Duration, cancel: &CancelToken) -> Result<()> {
    let end = std::time::Instant::now() + time;
    while std::time::Instant::now() < end {
        cancel.check()?;
        std::thread::sleep(Duration::from_millis(50).min(time));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// Serves `data`. `cut` closes each connection after that many body bytes.
    fn serve(data: Vec<u8>, cut: usize, ranges: bool) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut range = String::new();
                for line in BufReader::new(stream.try_clone().unwrap()).lines() {
                    let line = line.unwrap().to_ascii_lowercase();
                    if let Some(value) = line.strip_prefix("range: ") {
                        range = value.to_string();
                    }
                    if line.is_empty() {
                        break;
                    }
                }
                let from = range
                    .strip_prefix("bytes=")
                    .and_then(|r| r.trim_end_matches('-').parse::<usize>().ok())
                    .filter(|_| ranges);
                log.lock().unwrap().push(range);
                let body = &data[from.unwrap_or(0)..];
                let head = match from {
                    Some(from) => format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {from}-{}/{}\r\n",
                        data.len() - 1,
                        data.len()
                    ),
                    None => "HTTP/1.1 200 OK\r\n".to_string(),
                };
                let head = format!(
                    "{head}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body[..body.len().min(cut)]);
            }
        });
        (url, seen)
    }

    fn model(url: String, data: &[u8]) -> ModelFile {
        let sha256 = Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        ModelFile {
            name: "m.bin".into(),
            url,
            sha256,
            bytes: data.len() as u64,
        }
    }

    fn data() -> Vec<u8> {
        (0..100_000u32).map(|i| (i * 7 % 251) as u8).collect()
    }

    fn local() -> Downloader {
        Downloader::with(false, Duration::from_millis(1))
    }

    #[test]
    fn resumes_after_every_dropped_connection() {
        let dir = tempfile::tempdir().unwrap();
        let (url, seen) = serve(data(), 30_000, true);
        let file = model(url, &data());
        let mut last = 0;
        local()
            .fetch(&file, dir.path(), &CancelToken::default(), &mut |n| {
                assert!(n >= last, "progress never goes back");
                last = n;
            })
            .unwrap();
        assert_eq!(last, file.bytes);
        assert_eq!(fs::read(dir.path().join("m.bin")).unwrap(), data());
        let seen = seen.lock().unwrap();
        assert_eq!(*seen, ["", "bytes=30000-", "bytes=60000-", "bytes=90000-"]);
        assert!(!dir.path().join("m.bin.part").exists());
    }

    #[test]
    fn continues_a_part_file_from_an_earlier_run() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("m.bin.part"), &data()[..70_000]).unwrap();
        let (url, seen) = serve(data(), usize::MAX, true);
        let file = model(url, &data());
        local()
            .fetch(&file, dir.path(), &CancelToken::default(), &mut |_| ())
            .unwrap();
        assert_eq!(*seen.lock().unwrap(), ["bytes=70000-"]);
    }

    #[test]
    fn starts_over_when_the_server_ignores_ranges() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("m.bin.part"), b"old").unwrap();
        let (url, _) = serve(data(), usize::MAX, false);
        let file = model(url, &data());
        local()
            .fetch(&file, dir.path(), &CancelToken::default(), &mut |_| ())
            .unwrap();
        assert_eq!(fs::read(dir.path().join("m.bin")).unwrap(), data());
    }

    /// A company proxy may answer with a page of its own, and says "200".
    #[test]
    fn a_page_that_is_not_the_file_leaves_what_has_arrived() {
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("m.bin.part");
        fs::write(&part, &data()[..70_000]).unwrap();
        let (url, seen) = serve(
            b"<html>Sign in to continue</html>".to_vec(),
            usize::MAX,
            false,
        );
        let file = model(url, &data());
        let error = local()
            .fetch(&file, dir.path(), &CancelToken::default(), &mut |_| ())
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::Network);
        assert_eq!(seen.lock().unwrap().len(), MAX_IDLE_TRIES as usize);
        assert_eq!(fs::read(&part).unwrap(), &data()[..70_000]);

        // The next try, on a connection that reaches the source, goes on.
        let (url, seen) = serve(data(), usize::MAX, true);
        local()
            .fetch(
                &model(url, &data()),
                dir.path(),
                &CancelToken::default(),
                &mut |_| (),
            )
            .unwrap();
        assert_eq!(*seen.lock().unwrap(), ["bytes=70000-"]);
    }

    #[test]
    fn a_wrong_checksum_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let (url, _) = serve(data(), usize::MAX, true);
        let mut file = model(url, &data());
        file.sha256 = "0".repeat(64);
        let error = local()
            .fetch(&file, dir.path(), &CancelToken::default(), &mut |_| ())
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::ModelCorrupted);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn gives_up_when_nothing_arrives_and_stops_when_cancelled() {
        let dir = tempfile::tempdir().unwrap();
        let (url, seen) = serve(data(), 0, true);
        let file = model(url, &data());
        let error = local()
            .fetch(&file, dir.path(), &CancelToken::default(), &mut |_| ())
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::Network);
        assert_eq!(seen.lock().unwrap().len(), MAX_IDLE_TRIES as usize);

        let (url, _) = serve(data(), usize::MAX, true);
        let cancel = CancelToken::default();
        let stop = cancel.clone();
        let error = local()
            .fetch(&model(url, &data()), dir.path(), &cancel, &mut |_| {
                stop.cancel()
            })
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::Cancelled);
        assert!(dir.path().join("m.bin.part").exists(), "kept for next time");
    }

    #[test]
    fn plain_http_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let (url, seen) = serve(data(), usize::MAX, true);
        let error = Downloader::new()
            .fetch(
                &model(url, &data()),
                dir.path(),
                &CancelToken::default(),
                &mut |_| (),
            )
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::Network);
        assert!(seen.lock().unwrap().is_empty());
    }
}
