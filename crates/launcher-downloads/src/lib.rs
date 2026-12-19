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
use std::time::{Duration, Instant};
use zip::ZipArchive;

pub use aria2::Aria2RpcConfig;
pub use http::download_file_resumable;

pub type ProgressCallback = Arc<dyn Fn(TransferSnapshot) + Send + Sync>;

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
    Extracting,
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
    pub progress_pct: u8,
    pub speed_bytes_per_sec: u64,
    pub destination_dir: String,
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
    request: TransferRequest,
    snapshot: TransferSnapshot,
    stop_flag: Arc<AtomicBool>,
    callback: Option<ProgressCallback>,
}

/// Thread-safe download queue manager coordinating real background HTTP(S) downloads,
/// SHA-256 verification, Zip-Slip-safe `.zip` extraction, pause/resume, and live progress events.
#[derive(Default)]
pub struct DownloadManager {
    items: Arc<Mutex<HashMap<String, ManagedTransfer>>>,
}

impl DownloadManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a transfer without immediately spawning a worker (used for queued/external jobs).
    pub fn enqueue(&self, req: TransferRequest) -> TransferSnapshot {
        let snap = TransferSnapshot {
            id: req.id.clone(),
            game_id: req.game_id.clone(),
            title: req.title.clone(),
            protocol: req.protocol,
            state: TransferState::Downloading,
            downloaded_bytes: 0,
            total_bytes: None,
            progress_pct: 0,
            speed_bytes_per_sec: 0,
            destination_dir: req.destination_dir.to_string_lossy().into_owned(),
            error: None,
        };
        let mut guard = self.items.lock().expect("dl manager mutex");
        guard.insert(
            req.id.clone(),
            ManagedTransfer {
                request: req,
                snapshot: snap.clone(),
                stop_flag: Arc::new(AtomicBool::new(false)),
                callback: None,
            },
        );
        snap
    }

    /// Starts a real background OS thread that downloads `req.uri` via resumable HTTP(S),
    /// emits throttled live `TransferSnapshot` updates via `on_event`, verifies SHA-256,
    /// extracts `.zip` archives safely, and stamps `.atlas-managed`.
    pub fn start_http_download(
        &self,
        req: TransferRequest,
        on_event: ProgressCallback,
    ) -> TransferSnapshot {
        let snap = TransferSnapshot {
            id: req.id.clone(),
            game_id: req.game_id.clone(),
            title: req.title.clone(),
            protocol: req.protocol,
            state: TransferState::Downloading,
            downloaded_bytes: 0,
            total_bytes: None,
            progress_pct: 0,
            speed_bytes_per_sec: 0,
            destination_dir: req.destination_dir.to_string_lossy().into_owned(),
            error: None,
        };
        let stop_flag = Arc::new(AtomicBool::new(false));
        {
            let mut guard = self.items.lock().expect("dl manager mutex");
            guard.insert(
                req.id.clone(),
                ManagedTransfer {
                    request: req.clone(),
                    snapshot: snap.clone(),
                    stop_flag: Arc::clone(&stop_flag),
                    callback: Some(Arc::clone(&on_event)),
                },
            );
        }
        on_event(snap.clone());
        Self::spawn_http_worker(Arc::clone(&self.items), req, stop_flag, on_event);
        snap
    }

    fn spawn_http_worker(
        items: Arc<Mutex<HashMap<String, ManagedTransfer>>>,
        req: TransferRequest,
        stop_flag: Arc<AtomicBool>,
        on_event: ProgressCallback,
    ) {
        std::thread::spawn(move || {
            let id = req.id.clone();
            let dest_dir = req.destination_dir.clone();
            let filename = filename_from_url(&req.uri);
            let archive_path = dest_dir.join(&filename);

            let mut last_tick = Instant::now();
            let mut last_bytes = 0u64;

            let update_and_emit = |items: &Arc<Mutex<HashMap<String, ManagedTransfer>>>,
                                   id: &str,
                                   mutate: &dyn Fn(&mut TransferSnapshot)| {
                let maybe_snap = {
                    let mut guard = items.lock().expect("dl manager mutex");
                    if let Some(m) = guard.get_mut(id) {
                        mutate(&mut m.snapshot);
                        Some(m.snapshot.clone())
                    } else {
                        None
                    }
                };
                if let Some(snap) = maybe_snap {
                    on_event(snap);
                }
            };

            let dl_res = download_file_resumable(
                &req.uri,
                &archive_path,
                req.expected_sha256.as_deref(),
                &stop_flag,
                |downloaded, total| {
                    let now = Instant::now();
                    let elapsed = now.duration_since(last_tick);
                    if elapsed >= Duration::from_millis(120) || Some(downloaded) == total {
                        let secs = elapsed.as_secs_f64().max(0.001);
                        let delta = downloaded.saturating_sub(last_bytes);
                        let speed = (delta as f64 / secs).round() as u64;
                        let pct = total
                            .filter(|&t| t > 0)
                            .map(|t| ((downloaded.saturating_mul(100)) / t).min(100) as u8)
                            .unwrap_or(0);
                        last_tick = now;
                        last_bytes = downloaded;
                        update_and_emit(&items, &id, &|s| {
                            s.state = TransferState::Downloading;
                            s.downloaded_bytes = downloaded;
                            s.total_bytes = total;
                            s.progress_pct = pct;
                            s.speed_bytes_per_sec = speed;
                        });
                    }
                },
            );

            match dl_res {
                Ok(total_written) => {
                    if filename.to_ascii_lowercase().ends_with(".zip") {
                        update_and_emit(&items, &id, &|s| {
                            s.state = TransferState::Extracting;
                            s.downloaded_bytes = total_written;
                            s.total_bytes = Some(total_written);
                            s.progress_pct = 100;
                            s.speed_bytes_per_sec = 0;
                        });
                        if let Err(err) = extract_zip_safely(&archive_path, &dest_dir) {
                            update_and_emit(&items, &id, &|s| {
                                s.state = TransferState::Failed;
                                s.error = Some(err.to_string());
                            });
                            return;
                        }
                        let _ = std::fs::remove_file(&archive_path);
                    }
                    // Stamp `.atlas-managed` marker inside the completed install folder for Safe Uninstall.
                    let _ = std::fs::write(
                        dest_dir.join(".atlas-managed"),
                        format!("atlas-managed:{}\n", req.game_id),
                    );
                    update_and_emit(&items, &id, &|s| {
                        s.state = TransferState::Completed;
                        s.downloaded_bytes = total_written;
                        s.total_bytes = Some(total_written);
                        s.progress_pct = 100;
                        s.speed_bytes_per_sec = 0;
                        s.error = None;
                    });
                }
                Err(err) => {
                    if stop_flag.load(Ordering::Relaxed) {
                        update_and_emit(&items, &id, &|s| {
                            s.state = TransferState::Paused;
                            s.speed_bytes_per_sec = 0;
                        });
                    } else {
                        update_and_emit(&items, &id, &|s| {
                            s.state = TransferState::Failed;
                            s.speed_bytes_per_sec = 0;
                            s.error = Some(err.to_string());
                        });
                    }
                }
            }
        });
    }

    pub fn pause(&self, id: &str) -> Result<TransferSnapshot, LauncherError> {
        let mut guard = self.items.lock().expect("dl manager mutex");
        let item = guard
            .get_mut(id)
            .ok_or_else(|| LauncherError::NotFound(id.into()))?;
        item.stop_flag.store(true, Ordering::Relaxed);
        item.snapshot.state = TransferState::Paused;
        item.snapshot.speed_bytes_per_sec = 0;
        let snap = item.snapshot.clone();
        if let Some(cb) = &item.callback {
            cb(snap.clone());
        }
        Ok(snap)
    }

    pub fn resume(&self, id: &str) -> Result<TransferSnapshot, LauncherError> {
        let (snap, respawn) = {
            let mut guard = self.items.lock().expect("dl manager mutex");
            let item = guard
                .get_mut(id)
                .ok_or_else(|| LauncherError::NotFound(id.into()))?;
            let new_stop = Arc::new(AtomicBool::new(false));
            item.stop_flag = Arc::clone(&new_stop);
            item.snapshot.state = TransferState::Downloading;
            item.snapshot.error = None;
            let respawn = item.callback.as_ref().map(|cb| {
                (item.request.clone(), new_stop, Arc::clone(cb))
            });
            (item.snapshot.clone(), respawn)
        };
        if let Some((req, stop_flag, cb)) = respawn {
            cb(snap.clone());
            Self::spawn_http_worker(Arc::clone(&self.items), req, stop_flag, cb);
        }
        Ok(snap)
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

fn filename_from_url(url: &str) -> String {
    let without_query = url.split('?').next().unwrap_or(url);
    let seg = without_query.rsplit('/').next().unwrap_or("download.bin");
    let clean: String = seg
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if clean.is_empty() || clean == "." || clean == ".." {
        "download.bin".into()
    } else {
        clean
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
    use std::io::{BufRead, BufReader, Cursor, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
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
    fn background_worker_downloads_verifies_extracts_zip_and_stamps_marker() {
        let mut zip_buf = Cursor::new(Vec::new());
        {
            let mut z = ZipWriter::new(&mut zip_buf);
            z.start_file("game/launch.sh", SimpleFileOptions::default()).unwrap();
            z.write_all(b"#!/bin/sh\necho atlas\n").unwrap();
            z.finish().unwrap();
        }
        let zip_bytes = zip_buf.into_inner();
        let expected_sha: String = Sha256::digest(&zip_bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().unwrap().port();
        let body_clone = zip_bytes.clone();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
            }
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body_clone.len()
            );
            stream.write_all(hdr.as_bytes()).unwrap();
            stream.write_all(&body_clone).unwrap();
        });

        let dest = std::env::temp_dir().join(format!("atlas-bg-zip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dest);

        let mgr = DownloadManager::new();
        let (tx, rx) = mpsc::channel::<TransferSnapshot>();
        mgr.start_http_download(
            TransferRequest {
                id: "bg1".into(),
                game_id: "veloren".into(),
                title: "Veloren".into(),
                protocol: TransferProtocol::Https,
                uri: format!("http://127.0.0.1:{port}/veloren.zip"),
                destination_dir: dest.clone(),
                expected_sha256: Some(expected_sha),
            },
            Arc::new(move |snap| {
                let _ = tx.send(snap);
            }),
        );

        let mut saw_extracting = false;
        let mut saw_completed = false;
        for _ in 0..32 {
            let snap = rx.recv_timeout(Duration::from_secs(5)).expect("progress event");
            if snap.state == TransferState::Extracting {
                saw_extracting = true;
            }
            if snap.state == TransferState::Completed {
                saw_completed = true;
                break;
            }
        }
        server.join().unwrap();

        assert!(saw_extracting);
        assert!(saw_completed);
        assert!(dest.join("game/launch.sh").is_file());
        assert!(dest.join(".atlas-managed").is_file());

        let _ = std::fs::remove_dir_all(&dest);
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
