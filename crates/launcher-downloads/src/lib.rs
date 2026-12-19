use launcher_domain::LauncherError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransferProtocol {
    Https,
    Torrent,
    Aria2,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferRequest {
    pub id: String,
    pub game_id: String,
    pub protocol: TransferProtocol,
    pub uri: String,
    pub destination_dir: PathBuf,
    pub expected_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgress {
    pub id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bytes_per_sec: u64,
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
    use std::io::Write;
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
}
