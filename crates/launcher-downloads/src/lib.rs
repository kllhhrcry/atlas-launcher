pub mod aria2;
pub mod http;

use launcher_domain::LauncherError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use zip::ZipArchive;

pub use aria2::Aria2RpcConfig;
pub use http::download_file_resumable;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransferProtocol {
    Https,
    Torrent,
    Aria2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransferState {
    Queued,
    Downloading,
    Paused,
    Verifying,
    Completed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferRequest {
    pub id: String,
    pub game_id: String,
    pub title: String,
    pub protocol: TransferProtocol,
    pub uri: String,
    pub destination_dir: PathBuf,
    pub expected_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferSnapshot {
    pub id: String,
    pub game_id: String,
    pub title: String,
    pub protocol: TransferProtocol,
    pub state: TransferState,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bytes_per_sec: u64,
    pub error: Option<String>,
}

/// Pluggable transfer provider contract so segmented HTTP, BitTorrent (`librqbit`),
/// and optional `aria2c` implementations drop in cleanly behind one queue interface.
pub trait TransferProvider: Send + Sync {
    fn protocol(&self) -> TransferProtocol;
    fn enqueue(&self, req: TransferRequest) -> Result<(), LauncherError>;
    fn pause(&self, transfer_id: &str) -> Result<(), LauncherError>;
    fn resume(&self, transfer_id: &str) -> Result<(), LauncherError>;
    fn cancel(&self, transfer_id: &str) -> Result<(), LauncherError>;
}

struct ManagedTransfer {
    snapshot: TransferSnapshot,
    stop_flag: Arc<AtomicBool>,
}

/// Thread-safe download queue manager coordinating active transfers and state snapshots.
#[derive(Default)]
pub struct DownloadManager {
    items: Mutex<HashMap<String, ManagedTransfer>>,
}

impl DownloadManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&self, req: TransferRequest) -> TransferSnapshot {
        let snap = TransferSnapshot {
            id: req.id.clone(),
            game_id: req.game_id,
            title: req.title,
            protocol: req.protocol,
            state: TransferState::Downloading,
            downloaded_bytes: 0,
            total_bytes: None,
            speed_bytes_per_sec: 0,
            error: None,
        };
        let mut guard = self.items.lock().expect("dl manager mutex");
        guard.insert(
            req.id,
            ManagedTransfer {
                snapshot: snap.clone(),
                stop_flag: Arc::new(AtomicBool::new(false)),
            },
        );
        snap
    }

    pub fn pause(&self, id: &str) -> Result<TransferSnapshot, LauncherError> {
        let mut guard = self.items.lock().expect("dl manager mutex");
        let item = guard
            .get_mut(id)
            .ok_or_else(|| LauncherError::NotFound(id.into()))?;
        item.stop_flag.store(true, Ordering::Relaxed);
        item.snapshot.state = TransferState::Paused;
        item.snapshot.speed_bytes_per_sec = 0;
        Ok(item.snapshot.clone())
    }

    pub fn resume(&self, id: &str) -> Result<TransferSnapshot, LauncherError> {
        let mut guard = self.items.lock().expect("dl manager mutex");
        let item = guard
            .get_mut(id)
            .ok_or_else(|| LauncherError::NotFound(id.into()))?;
        item.stop_flag.store(false, Ordering::Relaxed);
        item.snapshot.state = TransferState::Downloading;
        Ok(item.snapshot.clone())
    }

    pub fn cancel(&self, id: &str) -> Result<(), LauncherError> {
        let mut guard = self.items.lock().expect("dl manager mutex");
        let item = guard
            .remove(id)
            .ok_or_else(|| LauncherError::NotFound(id.into()))?;
        item.stop_flag.store(true, Ordering::Relaxed);
        Ok(())
    }

    pub fn list(&self) -> Vec<TransferSnapshot> {
        self.items
            .lock()
            .expect("dl manager mutex")
            .values()
            .map(|m| m.snapshot.clone())
            .collect()
    }
}

/// Computes lowercase hex SHA-256 of any file on disk using streaming buffered reads.
pub fn compute_file_sha256(path: &Path) -> Result<String, LauncherError> {
    let mut file = File::open(path).map_err(|e| LauncherError::Io(e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| LauncherError::Io(e.to_string()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// Verifies a downloaded archive against its expected SHA-256 checksum before extraction.
pub fn verify_file_sha256(path: &Path, expected_hex: &str) -> Result<bool, LauncherError> {
    let actual = compute_file_sha256(path)?;
    Ok(actual.eq_ignore_ascii_case(expected_hex.trim()))
}

/// Extracts a `.zip` archive into `dest_dir` with strict Zip-Slip path traversal protection.
pub fn extract_zip_safely(zip_path: &Path, dest_dir: &Path) -> Result<usize, LauncherError> {
    std::fs::create_dir_all(dest_dir).map_err(|e| LauncherError::Io(e.to_string()))?;
    let file = File::open(zip_path).map_err(|e| LauncherError::Io(e.to_string()))?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| LauncherError::Validation(format!("bad zip: {e}")))?;

    let mut extracted = 0usize;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| LauncherError::Validation(e.to_string()))?;
        let Some(rel_path) = entry.enclosed_name() else {
            return Err(LauncherError::Validation(format!(
                "blocked Zip-Slip path: {}",
                entry.name()
            )));
        };
        let out_path = dest_dir.join(rel_path);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path).map_err(|e| LauncherError::Io(e.to_string()))?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| LauncherError::Io(e.to_string()))?;
            }
            let mut out_file =
                File::create(&out_path).map_err(|e| LauncherError::Io(e.to_string()))?;
            io::copy(&mut entry, &mut out_file).map_err(|e| LauncherError::Io(e.to_string()))?;
            extracted += 1;
        }
    }
    Ok(extracted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    #[test]
    fn verifies_sha256_and_extracts_zip_safely() {
        let dir = std::env::temp_dir().join(format!("atlas-dl-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let payload = dir.join("hello.txt");
        std::fs::write(&payload, b"atlas").unwrap();
        let digest = compute_file_sha256(&payload).unwrap();
        assert!(verify_file_sha256(&payload, &digest).unwrap());
        assert!(!verify_file_sha256(&payload, "0000").unwrap());

        let zip_file = dir.join("bundle.zip");
        {
            let f = File::create(&zip_file).unwrap();
            let mut z = ZipWriter::new(f);
            z.start_file("bin/game.txt", SimpleFileOptions::default()).unwrap();
            z.write_all(b"ok").unwrap();
            z.finish().unwrap();
        }
        let out_dir = dir.join("out");
        let count = extract_zip_safely(&zip_file, &out_dir).unwrap();
        assert_eq!(count, 1);
        assert_eq!(std::fs::read_to_string(out_dir.join("bin/game.txt")).unwrap(), "ok");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resumes_http_download_via_range_header_and_verifies_sha256() {
        let full_body = b"atlas-launcher-resumable-http-payload-2026";
        let expected_sha = {
            let mut h = Sha256::new();
            h.update(full_body);
            h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>()
        };

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut start = 0usize;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some(rest) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                    if let Some(num) = rest.split('-').next() {
                        start = num.trim().parse().unwrap_or(0);
                    }
                }
            }
            let slice = &full_body[start..];
            let resp = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                slice.len()
            );
            stream.write_all(resp.as_bytes()).unwrap();
            stream.write_all(slice).unwrap();
        });

        let dir = std::env::temp_dir().join(format!("atlas-http-resume-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("release.bin");
        let part = dir.join("release.bin.part");
        // Seed first 10 bytes to force Range: bytes=10- resume!
        std::fs::write(&part, &full_body[..10]).unwrap();

        let stop = AtomicBool::new(false);
        let total = download_file_resumable(
            &format!("http://127.0.0.1:{port}/release.bin"),
            &dest,
            Some(&expected_sha),
            &stop,
            |_, _| {},
        )
        .expect("resumed download");

        server.join().unwrap();
        assert_eq!(total as usize, full_body.len());
        assert_eq!(std::fs::read(&dest).unwrap(), full_body);
        assert!(!part.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn builds_aria2_magnet_jsonrpc_and_manages_queue() {
        let cfg = Aria2RpcConfig {
            endpoint: "http://127.0.0.1:6800/jsonrpc".into(),
            secret_token: Some("sec".into()),
        };
        let req = cfg.build_add_uri_request(
            "q1",
            &["magnet:?xt=urn:btih:abcdef".into()],
            "/games",
        );
        assert_eq!(req["method"], "aria2.addUri");
        assert_eq!(req["params"][0], "token:sec");

        let mgr = DownloadManager::new();
        let snap = mgr.enqueue(TransferRequest {
            id: "t1".into(),
            game_id: "cyberpunk".into(),
            title: "Cyberpunk 2077".into(),
            protocol: TransferProtocol::Torrent,
            uri: "magnet:?xt=urn:btih:abcdef".into(),
            destination_dir: PathBuf::from("/games"),
            expected_sha256: None,
        });
        assert_eq!(snap.state, TransferState::Downloading);
        assert_eq!(mgr.pause("t1").unwrap().state, TransferState::Paused);
        assert_eq!(mgr.resume("t1").unwrap().state, TransferState::Downloading);
        mgr.cancel("t1").unwrap();
        assert!(mgr.list().is_empty());
    }
}
