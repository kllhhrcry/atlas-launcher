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
    aria2_cfg: Option<Aria2RpcConfig>,
    aria2_gid: Option<String>,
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
                aria2_cfg: None,
                aria2_gid: None,
            },
        );
        snap
    }

    /// Starts a real background BitTorrent / `magnet:?` transfer via `aria2c` JSON-RPC
    /// (connecting to an existing daemon or auto-spawning a local loopback `aria2c`).
    pub fn start_torrent_download(
        &self,
        req: TransferRequest,
        rpc: Aria2RpcConfig,
        on_event: ProgressCallback,
    ) -> TransferSnapshot {
        let snap = TransferSnapshot {
            id: req.id.clone(),
            game_id: req.game_id.clone(),
            title: req.title.clone(),
            protocol: TransferProtocol::Torrent,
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
                    aria2_cfg: Some(rpc.clone()),
                    aria2_gid: None,
                },
            );
        }
        on_event(snap.clone());
        Self::spawn_aria2_worker(Arc::clone(&self.items), req, rpc, stop_flag, on_event);
        snap
    }

    fn spawn_aria2_worker(
        items: Arc<Mutex<HashMap<String, ManagedTransfer>>>,
        req: TransferRequest,
        rpc: Aria2RpcConfig,
        stop_flag: Arc<AtomicBool>,
        on_event: ProgressCallback,
    ) {
        std::thread::spawn(move || {
            let id = req.id.clone();
            let update_and_emit = |mutate: &dyn Fn(&mut TransferSnapshot)| {
                let maybe_snap = {
                    let mut guard = items.lock().expect("dl manager mutex");
                    if let Some(m) = guard.get_mut(&id) {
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

            if let Err(err) = std::fs::create_dir_all(&req.destination_dir) {
                update_and_emit(&|s| {
                    s.state = TransferState::Failed;
                    s.error = Some(err.to_string());
                });
                return;
            }

            if let Err(err) = rpc.ensure_daemon_or_connect() {
                update_and_emit(&|s| {
                    s.state = TransferState::Failed;
                    s.error = Some(err.to_string());
                });
                return;
            }

            let save_dir = req.destination_dir.to_string_lossy().into_owned();
            let mut active_gid = match rpc.add_uri(&[req.uri.clone()], &save_dir) {
                Ok(g) => g,
                Err(err) => {
                    update_and_emit(&|s| {
                        s.state = TransferState::Failed;
                        s.error = Some(err.to_string());
                    });
                    return;
                }
            };
            {
                let mut guard = items.lock().expect("dl manager mutex");
                if let Some(m) = guard.get_mut(&id) {
                    m.aria2_gid = Some(active_gid.clone());
                }
            }

            loop {
                if stop_flag.load(Ordering::Relaxed) {
                    return;
                }
                match rpc.tell_status(&active_gid) {
                    Ok(st) => {
                        // Follow magnet metadata -> payload GID transition automatically.
                        if let Some(next_gid) = st.followed_by.first() {
                            if !next_gid.is_empty() && next_gid != &active_gid {
                                active_gid = next_gid.clone();
                                let mut guard = items.lock().expect("dl manager mutex");
                                if let Some(m) = guard.get_mut(&id) {
                                    m.aria2_gid = Some(active_gid.clone());
                                }
                                continue;
                            }
                        }

                        let pct = if st.total_length > 0 {
                            ((st.completed_length.saturating_mul(100)) / st.total_length).min(100)
                                as u8
                        } else {
                            0
                        };

                        match st.status.as_str() {
                            "complete" => {
                                let _ = std::fs::write(
                                    req.destination_dir.join(".atlas-managed"),
                                    format!("atlas-managed:{}\n", req.game_id),
                                );
                                update_and_emit(&|s| {
                                    s.state = TransferState::Completed;
                                    s.downloaded_bytes = st.completed_length;
                                    s.total_bytes = Some(st.total_length.max(st.completed_length));
                                    s.progress_pct = 100;
                                    s.speed_bytes_per_sec = 0;
                                    s.error = None;
                                });
                                return;
                            }
                            "error" => {
                                update_and_emit(&|s| {
                                    s.state = TransferState::Failed;
                                    s.speed_bytes_per_sec = 0;
                                    s.error = Some(
                                        st.error_message
                                            .clone()
                                            .unwrap_or_else(|| "aria2c transfer failed".into()),
                                    );
                                });
                                return;
                            }
                            "removed" => {
                                return;
                            }
                            "paused" => {
                                update_and_emit(&|s| {
                                    s.state = TransferState::Paused;
                                    s.downloaded_bytes = st.completed_length;
                                    s.total_bytes = (st.total_length > 0).then_some(st.total_length);
                                    s.progress_pct = pct;
                                    s.speed_bytes_per_sec = 0;
                                });
                            }
                            _ => {
                                update_and_emit(&|s| {
                                    s.state = TransferState::Downloading;
                                    s.downloaded_bytes = st.completed_length;
                                    s.total_bytes = (st.total_length > 0).then_some(st.total_length);
                                    s.progress_pct = pct;
                                    s.speed_bytes_per_sec = st.download_speed;
                                    s.error = None;
                                });
                            }
                        }
                    }
                    Err(err) => {
                        update_and_emit(&|s| {
                            s.state = TransferState::Failed;
                            s.speed_bytes_per_sec = 0;
                            s.error = Some(err.to_string());
                        });
                        return;
                    }
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        });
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
                    aria2_cfg: None,
                    aria2_gid: None,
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
                    if is_supported_archive(&filename) {
                        update_and_emit(&items, &id, &|s| {
                            s.state = TransferState::Extracting;
                            s.downloaded_bytes = total_written;
                            s.total_bytes = Some(total_written);
                            s.progress_pct = 100;
                            s.speed_bytes_per_sec = 0;
                        });
                        if let Err(err) = extract_archive_safely(&archive_path, &dest_dir) {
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
        let (snap, aria2_target, cb) = {
            let mut guard = self.items.lock().expect("dl manager mutex");
            let item = guard
                .get_mut(id)
                .ok_or_else(|| LauncherError::NotFound(id.into()))?;
            let aria2_target = match (&item.aria2_cfg, &item.aria2_gid) {
                (Some(cfg), Some(gid)) => Some((cfg.clone(), gid.clone())),
                _ => {
                    item.stop_flag.store(true, Ordering::Relaxed);
                    None
                }
            };
            item.snapshot.state = TransferState::Paused;
            item.snapshot.speed_bytes_per_sec = 0;
            (item.snapshot.clone(), aria2_target, item.callback.clone())
        };
        if let Some((cfg, gid)) = aria2_target {
            let _ = cfg.pause(&gid);
        }
        if let Some(cb) = cb {
            cb(snap.clone());
        }
        Ok(snap)
    }

    pub fn resume(&self, id: &str) -> Result<TransferSnapshot, LauncherError> {
        let (snap, aria2_target, respawn) = {
            let mut guard = self.items.lock().expect("dl manager mutex");
            let item = guard
                .get_mut(id)
                .ok_or_else(|| LauncherError::NotFound(id.into()))?;
            item.snapshot.state = TransferState::Downloading;
            item.snapshot.error = None;
            if let (Some(cfg), Some(gid)) = (&item.aria2_cfg, &item.aria2_gid) {
                (
                    item.snapshot.clone(),
                    Some((cfg.clone(), gid.clone(), item.callback.clone())),
                    None,
                )
            } else {
                let new_stop = Arc::new(AtomicBool::new(false));
                item.stop_flag = Arc::clone(&new_stop);
                let respawn = item.callback.as_ref().map(|cb| {
                    (item.request.clone(), new_stop, Arc::clone(cb))
                });
                (item.snapshot.clone(), None, respawn)
            }
        };
        if let Some((cfg, gid, cb)) = aria2_target {
            let _ = cfg.unpause(&gid);
            if let Some(cb) = cb {
                cb(snap.clone());
            }
        } else if let Some((req, stop_flag, cb)) = respawn {
            cb(snap.clone());
            Self::spawn_http_worker(Arc::clone(&self.items), req, stop_flag, cb);
        }
        Ok(snap)
    }

    pub fn cancel(&self, id: &str) -> Result<(), LauncherError> {
        let (stop_flag, aria2_target) = {
            let mut guard = self.items.lock().expect("dl manager mutex");
            let item = guard
                .remove(id)
                .ok_or_else(|| LauncherError::NotFound(id.into()))?;
            let aria2_target = match (item.aria2_cfg, item.aria2_gid) {
                (Some(cfg), Some(gid)) => Some((cfg, gid)),
                _ => None,
            };
            (item.stop_flag, aria2_target)
        };
        stop_flag.store(true, Ordering::Relaxed);
        if let Some((cfg, gid)) = aria2_target {
            let _ = cfg.remove(&gid);
        }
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

/// Returns true if a filename uses a supported archive format (`.zip`, `.tar.gz`, `.tgz`, `.tar.zst`, `.tar`, `.7z`).
pub fn is_supported_archive(filename: &str) -> bool {
    let lower = filename.to_ascii_lowercase();
    lower.ends_with(".zip")
        || lower.ends_with(".tar.gz")
        || lower.ends_with(".tgz")
        || lower.ends_with(".tar.zst")
        || lower.ends_with(".tzst")
        || lower.ends_with(".tar")
        || lower.ends_with(".7z")
}

/// Validates an archive entry relative path against Zip-Slip / Tar-Slip directory traversal.
fn sanitize_archive_rel_path(rel: &Path) -> Result<PathBuf, LauncherError> {
    let mut clean = PathBuf::new();
    for comp in rel.components() {
        match comp {
            std::path::Component::Normal(seg) => clean.push(seg),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => {
                return Err(LauncherError::Validation(format!(
                    "blocked archive traversal path: {}",
                    rel.display()
                )));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(LauncherError::Validation("empty archive entry path".into()));
    }
    Ok(clean)
}

/// Extracts `.zip`, `.tar.gz`/`.tgz`, `.tar.zst`/`.tzst`, `.tar`, or `.7z` archives safely into `dest_dir`.
pub fn extract_archive_safely(archive_path: &Path, dest_dir: &Path) -> Result<usize, LauncherError> {
    let name = archive_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if name.ends_with(".zip") {
        extract_zip_safely(archive_path, dest_dir)
    } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        let file = File::open(archive_path).map_err(|e| LauncherError::Io(e.to_string()))?;
        let dec = flate2::read::GzDecoder::new(file);
        extract_tar_reader_safely(dec, dest_dir)
    } else if name.ends_with(".tar.zst") || name.ends_with(".tzst") {
        let file = File::open(archive_path).map_err(|e| LauncherError::Io(e.to_string()))?;
        let dec = zstd::stream::read::Decoder::new(file)
            .map_err(|e| LauncherError::Validation(format!("bad zstd archive: {e}")))?;
        extract_tar_reader_safely(dec, dest_dir)
    } else if name.ends_with(".tar") {
        let file = File::open(archive_path).map_err(|e| LauncherError::Io(e.to_string()))?;
        extract_tar_reader_safely(file, dest_dir)
    } else if name.ends_with(".7z") {
        extract_7z_safely(archive_path, dest_dir)
    } else {
        Err(LauncherError::Validation(format!(
            "unsupported archive format: {name}"
        )))
    }
}

fn extract_tar_reader_safely<R: Read>(reader: R, dest_dir: &Path) -> Result<usize, LauncherError> {
    std::fs::create_dir_all(dest_dir).map_err(|e| LauncherError::Io(e.to_string()))?;
    let mut archive = tar::Archive::new(reader);
    let entries = archive
        .entries()
        .map_err(|e| LauncherError::Validation(format!("bad tar archive: {e}")))?;
    let mut extracted = 0usize;
    for entry_res in entries {
        let mut entry =
            entry_res.map_err(|e| LauncherError::Validation(format!("tar entry error: {e}")))?;
        let raw_path = entry
            .path()
            .map_err(|e| LauncherError::Validation(format!("tar path error: {e}")))?;
        let rel = sanitize_archive_rel_path(&raw_path)?;
        let out_path = dest_dir.join(rel);
        let entry_type = entry.header().entry_type();
        if entry_type.is_dir() {
            std::fs::create_dir_all(&out_path).map_err(|e| LauncherError::Io(e.to_string()))?;
        } else if entry_type.is_file() {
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

fn extract_7z_safely(archive_path: &Path, dest_dir: &Path) -> Result<usize, LauncherError> {
    std::fs::create_dir_all(dest_dir).map_err(|e| LauncherError::Io(e.to_string()))?;
    let mut extracted = 0usize;
    let file = File::open(archive_path).map_err(|e| LauncherError::Io(e.to_string()))?;
    let len = file
        .metadata()
        .map_err(|e| LauncherError::Io(e.to_string()))?
        .len();
    let mut reader = sevenz_rust::SevenZReader::new(file, len, sevenz_rust::Password::empty())
        .map_err(|e| LauncherError::Validation(format!("bad 7z archive: {e}")))?;
    reader
        .for_each_entries(|entry, data_reader| {
            let rel = sanitize_archive_rel_path(Path::new(entry.name()))
                .map_err(|e| sevenz_rust::Error::other(e.to_string()))?;
            let out_path = dest_dir.join(rel);
            if entry.is_directory() {
                std::fs::create_dir_all(&out_path)?;
            } else {
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut out_file = File::create(&out_path)?;
                io::copy(data_reader, &mut out_file)?;
                extracted += 1;
            }
            Ok(true)
        })
        .map_err(|e| LauncherError::Validation(format!("7z extract error: {e}")))?;
    Ok(extracted)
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
            bin_dir: None,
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

    #[test]
    fn extracts_tar_gz_and_tar_zst_and_blocks_traversal() {
        let dir = std::env::temp_dir().join(format!("atlas-tar-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // Valid .tar.gz
        let tgz = dir.join("game.tar.gz");
        {
            let f = File::create(&tgz).unwrap();
            let enc = flate2::write::GzEncoder::new(f, flate2::Compression::fast());
            let mut b = tar::Builder::new(enc);
            let mut hdr = tar::Header::new_gnu();
            let payload = b"hello-tgz";
            hdr.set_size(payload.len() as u64);
            hdr.set_cksum();
            b.append_data(&mut hdr, "bin/run.sh", &payload[..]).unwrap();
            b.into_inner().unwrap().finish().unwrap();
        }
        let out_tgz = dir.join("out_tgz");
        assert_eq!(extract_archive_safely(&tgz, &out_tgz).unwrap(), 1);
        assert_eq!(
            std::fs::read_to_string(out_tgz.join("bin/run.sh")).unwrap(),
            "hello-tgz"
        );

        // Valid .tar.zst
        let tzst = dir.join("game.tar.zst");
        {
            let f = File::create(&tzst).unwrap();
            let enc = zstd::stream::write::Encoder::new(f, 1).unwrap().auto_finish();
            let mut b = tar::Builder::new(enc);
            let mut hdr = tar::Header::new_gnu();
            let payload = b"hello-zst";
            hdr.set_size(payload.len() as u64);
            hdr.set_cksum();
            b.append_data(&mut hdr, "data/game.pak", &payload[..]).unwrap();
            b.finish().unwrap();
        }
        let out_zst = dir.join("out_zst");
        assert_eq!(extract_archive_safely(&tzst, &out_zst).unwrap(), 1);
        assert_eq!(
            std::fs::read_to_string(out_zst.join("data/game.pak")).unwrap(),
            "hello-zst"
        );

        // Path traversal guard check
        assert!(sanitize_archive_rel_path(Path::new("../evil.sh")).is_err());
        assert!(sanitize_archive_rel_path(Path::new("/etc/passwd")).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn executes_live_aria2_magnet_transfer_with_followed_by_handoff() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock aria2");
        let port = listener.local_addr().unwrap().port();

        let server = std::thread::spawn(move || {
            let mut status_polls = 0u32;
            for stream_res in listener.incoming().take(5) {
                let mut stream = stream_res.expect("accept");
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut content_len = 0usize;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        content_len = v.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0u8; content_len];
                reader.read_exact(&mut body).unwrap();
                let req: serde_json::Value = serde_json::from_slice(&body).unwrap();
                let method = req["method"].as_str().unwrap_or("");
                let resp_json = match method {
                    "aria2.getVersion" => r#"{"id":"1","jsonrpc":"2.0","result":{"version":"1.37.0"}}"#.to_string(),
                    "aria2.addUri" => r#"{"id":"2","jsonrpc":"2.0","result":"gid-meta"}"#.to_string(),
                    "aria2.tellStatus" => {
                        status_polls += 1;
                        let gid = req["params"].as_array().unwrap().last().unwrap().as_str().unwrap();
                        if gid == "gid-meta" {
                            r#"{"id":"3","jsonrpc":"2.0","result":{"status":"complete","completedLength":"1024","totalLength":"1024","downloadSpeed":"0","followedBy":["gid-data"]}}"#.to_string()
                        } else if status_polls <= 2 {
                            r#"{"id":"3","jsonrpc":"2.0","result":{"status":"active","completedLength":"5000000","totalLength":"10000000","downloadSpeed":"2500000"}}"#.to_string()
                        } else {
                            r#"{"id":"3","jsonrpc":"2.0","result":{"status":"complete","completedLength":"10000000","totalLength":"10000000","downloadSpeed":"0"}}"#.to_string()
                        }
                    }
                    _ => r#"{"id":"x","jsonrpc":"2.0","result":"OK"}"#.to_string(),
                };
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    resp_json.len()
                );
                stream.write_all(hdr.as_bytes()).unwrap();
                stream.write_all(resp_json.as_bytes()).unwrap();
            }
        });

        let dest = std::env::temp_dir().join(format!("atlas-aria2-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dest);

        let mgr = DownloadManager::new();
        let (tx, rx) = mpsc::channel::<TransferSnapshot>();
        mgr.start_torrent_download(
            TransferRequest {
                id: "mag1".into(),
                game_id: "veloren".into(),
                title: "Veloren Magnet".into(),
                protocol: TransferProtocol::Torrent,
                uri: "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567".into(),
                destination_dir: dest.clone(),
                expected_sha256: None,
            },
            Aria2RpcConfig {
                endpoint: format!("http://127.0.0.1:{port}/jsonrpc"),
                secret_token: None,
                bin_dir: None,
            },
            Arc::new(move |snap| {
                let _ = tx.send(snap);
            }),
        );

        let mut saw_mid = false;
        let mut saw_done = false;
        for _ in 0..16 {
            let snap = rx.recv_timeout(Duration::from_secs(5)).expect("event");
            if snap.progress_pct == 50 {
                saw_mid = true;
            }
            if snap.state == TransferState::Completed {
                saw_done = true;
                break;
            }
        }
        server.join().unwrap();

        assert!(saw_mid);
        assert!(saw_done);
        assert!(dest.join(".atlas-managed").is_file());
        let _ = std::fs::remove_dir_all(&dest);
    }
}
