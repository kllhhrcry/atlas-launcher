use crate::verify_file_sha256;
use launcher_domain::LauncherError;
use reqwest::header::{CONTENT_LENGTH, RANGE};
use reqwest::StatusCode;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Downloads `url` into `dest_path` using a `.part` file with automatic HTTP `Range` resume,
/// optional SHA-256 verification, live byte progress callbacks, and cooperative pause/cancel.
pub fn download_file_resumable<F>(
    url: &str,
    dest_path: &Path,
    expected_sha256: Option<&str>,
    stop_flag: &AtomicBool,
    mut on_progress: F,
) -> Result<u64, LauncherError>
where
    F: FnMut(u64, Option<u64>),
{
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(LauncherError::Validation(format!(
            "unsupported download url scheme: {url}"
        )));
    }
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| LauncherError::Io(e.to_string()))?;
    }

    let part_path = dest_path.with_extension(format!(
        "{}.part",
        dest_path.extension().and_then(|e| e.to_str()).unwrap_or("bin")
    ));
    let existing = std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent("AtlasLauncher/0.1")
        .build()
        .map_err(|e| LauncherError::Io(e.to_string()))?;

    let mut req = client.get(url);
    if existing > 0 {
        req = req.header(RANGE, format!("bytes={existing}-"));
    }

    let mut resp = req.send().map_err(|e| LauncherError::Io(e.to_string()))?;
    let status = resp.status();

    let (mut file, mut downloaded, total) = if status == StatusCode::PARTIAL_CONTENT && existing > 0 {
        let remaining = resp
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let f = OpenOptions::new()
            .append(true)
            .open(&part_path)
            .map_err(|e| LauncherError::Io(e.to_string()))?;
        (f, existing, remaining.map(|r| existing + r))
    } else if status.is_success() {
        let total = resp
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let f = File::create(&part_path).map_err(|e| LauncherError::Io(e.to_string()))?;
        (f, 0u64, total)
    } else {
        return Err(LauncherError::Io(format!("HTTP {status} downloading {url}")));
    };

    let mut buf = [0u8; 32 * 1024];
    loop {
        if stop_flag.load(Ordering::Relaxed) {
            return Err(LauncherError::Validation("download paused or cancelled".into()));
        }
        let n = resp.read(&mut buf).map_err(|e| LauncherError::Io(e.to_string()))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| LauncherError::Io(e.to_string()))?;
        downloaded += n as u64;
        on_progress(downloaded, total);
    }
    file.flush().map_err(|e| LauncherError::Io(e.to_string()))?;
    drop(file);

    if let Some(expected) = expected_sha256 {
        let ok = verify_file_sha256(&part_path, expected)?;
        if !ok {
            return Err(LauncherError::Validation(
                "SHA-256 checksum mismatch after download".into(),
            ));
        }
    }

    std::fs::rename(&part_path, dest_path).map_err(|e| LauncherError::Io(e.to_string()))?;
    Ok(downloaded)
}
