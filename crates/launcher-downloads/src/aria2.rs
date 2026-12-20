use launcher_domain::LauncherError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::io::Cursor;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const ARIA2_WIN64_ZIP_URL: &str =
    "https://github.com/aria2/aria2/releases/download/release-1.37.0/aria2-1.37.0-win-64bit-build1.zip";

const PUBLIC_BT_TRACKERS: &str = concat!(
    "udp://tracker.opentrackr.org:1337/announce,",
    "udp://open.stealth.si:80/announce,",
    "udp://tracker.torrent.eu.org:451/announce,",
    "udp://exodus.desync.com:6969/announce,",
    "https://tracker.tamersunion.org:443/announce"
);

/// Clean JSON-RPC 2.0 configuration for external or auto-bootstrapped `aria2c`
/// BitTorrent (`magnet:?`) and multi-connection HTTP engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Aria2RpcConfig {
    pub endpoint: String,
    pub secret_token: Option<String>,
    #[serde(default)]
    pub bin_dir: Option<PathBuf>,
}

impl Default for Aria2RpcConfig {
    fn default() -> Self {
        Self {
            endpoint: "http://127.0.0.1:6800/jsonrpc".into(),
            secret_token: None,
            bin_dir: None,
        }
    }
}

/// Snapshot returned by `aria2.tellStatus`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aria2Status {
    pub gid: String,
    pub status: String,
    pub completed_length: u64,
    pub total_length: u64,
    pub download_speed: u64,
    pub error_message: Option<String>,
    pub followed_by: Vec<String>,
}

impl Aria2RpcConfig {
    /// Builds a JSON-RPC `aria2.addUri` payload supporting magnet links, `.torrent`, and HTTP(S) mirrors.
    pub fn build_add_uri_request(&self, id: &str, uris: &[String], save_dir: &str) -> Value {
        let mut params = Vec::new();
        if let Some(tok) = &self.secret_token {
            params.push(json!(format!("token:{tok}")));
        }
        params.push(json!(uris));
        params.push(json!({
            "dir": save_dir,
            "continue": "true",
            "split": "8",
            "max-connection-per-server": "8",
            "seed-time": "0",
        }));
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "aria2.addUri",
            "params": params,
        })
    }

    pub fn build_control_request(&self, id: &str, method: &str, gid: &str) -> Value {
        let mut params = Vec::new();
        if let Some(tok) = &self.secret_token {
            params.push(json!(format!("token:{tok}")));
        }
        params.push(json!(gid));
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        })
    }

    pub fn build_version_request(&self, id: &str) -> Value {
        let mut params = Vec::new();
        if let Some(tok) = &self.secret_token {
            params.push(json!(format!("token:{tok}")));
        }
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "aria2.getVersion",
            "params": params,
        })
    }

    fn rpc_call(&self, payload: &Value) -> Result<Value, LauncherError> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(8))
            .build()
            .map_err(|e| LauncherError::Io(e.to_string()))?;
        let resp = client
            .post(&self.endpoint)
            .json(payload)
            .send()
            .map_err(|e| LauncherError::Io(format!("aria2c RPC request failed: {e}")))?;
        let status = resp.status();
        let body: Value = resp
            .json()
            .map_err(|e| LauncherError::Validation(format!("aria2c RPC invalid JSON: {e}")))?;
        if let Some(err) = body.get("error") {
            let msg = err
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("unknown aria2c RPC error");
            return Err(LauncherError::Io(format!("aria2c RPC error: {msg}")));
        }
        if !status.is_success() {
            return Err(LauncherError::Io(format!("aria2c RPC HTTP {status}")));
        }
        Ok(body.get("result").cloned().unwrap_or(Value::Null))
    }

    /// Checks whether an `aria2c` RPC daemon is reachable and returns its version string.
    pub fn ping(&self) -> Result<String, LauncherError> {
        let res = self.rpc_call(&self.build_version_request("atlas-ping"))?;
        Ok(res
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string())
    }

    fn find_existing_aria2c(&self) -> Option<PathBuf> {
        let exe_name = if cfg!(target_os = "windows") { "aria2c.exe" } else { "aria2c" };
        if let Some(dir) = &self.bin_dir {
            let local = dir.join(exe_name);
            if local.is_file() {
                return Some(local);
            }
        }
        // Check PATH first
        let mut probe = std::process::Command::new(exe_name);
        probe
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        probe.creation_flags(0x0800_0000);
        if probe.status().map(|s| s.success()).unwrap_or(false) {
            return Some(PathBuf::from(exe_name));
        }
        // Check common Windows package manager install locations
        #[cfg(target_os = "windows")]
        {
            let mut candidates: Vec<PathBuf> = vec![
                PathBuf::from(r"C:\ProgramData\chocolatey\bin\aria2c.exe"),
                PathBuf::from(r"C:\Program Files\aria2\aria2c.exe"),
            ];
            if let Some(profile) = std::env::var_os("USERPROFILE") {
                candidates.push(PathBuf::from(&profile).join(r"scoop\shims\aria2c.exe"));
            }
            if let Some(local_app) = std::env::var_os("LOCALAPPDATA") {
                let winget_root = PathBuf::from(local_app).join(r"Microsoft\WinGet\Packages");
                if let Ok(entries) = std::fs::read_dir(&winget_root) {
                    for ent in entries.flatten() {
                        let name = ent.file_name().to_string_lossy().to_ascii_lowercase();
                        if name.starts_with("aria2.aria2") {
                            if let Ok(sub) = std::fs::read_dir(ent.path()) {
                                for s in sub.flatten() {
                                    let p = s.path().join("aria2c.exe");
                                    if p.is_file() {
                                        candidates.push(p);
                                    }
                                }
                            }
                            let direct = ent.path().join("aria2c.exe");
                            if direct.is_file() {
                                candidates.push(direct);
                            }
                        }
                    }
                }
            }
            for c in candidates {
                if c.is_file() {
                    return Some(c);
                }
            }
        }
        None
    }

    #[cfg(target_os = "windows")]
    fn bootstrap_windows_aria2c(&self) -> Result<PathBuf, LauncherError> {
        let bin_dir = self
            .bin_dir
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("atlas-launcher-bin"));
        std::fs::create_dir_all(&bin_dir).map_err(|e| LauncherError::Io(e.to_string()))?;
        let dest = bin_dir.join("aria2c.exe");
        if dest.is_file() {
            return Ok(dest);
        }

        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(60))
            .user_agent("AtlasLauncher/0.2")
            .build()
            .map_err(|e| LauncherError::Io(e.to_string()))?;
        let resp = client
            .get(ARIA2_WIN64_ZIP_URL)
            .send()
            .map_err(|e| LauncherError::Io(format!("Failed to download aria2c for Windows: {e}")))?;
        if !resp.status().is_success() {
            return Err(LauncherError::Io(format!(
                "Failed to download aria2c (HTTP {})",
                resp.status()
            )));
        }
        let bytes = resp
            .bytes()
            .map_err(|e| LauncherError::Io(format!("Failed to read aria2c archive: {e}")))?;

        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| LauncherError::Io(format!("Invalid aria2c zip archive: {e}")))?;
        for idx in 0..archive.len() {
            let mut entry = archive
                .by_index(idx)
                .map_err(|e| LauncherError::Io(e.to_string()))?;
            let name = entry.name().to_ascii_lowercase();
            if name.ends_with("/aria2c.exe") || name == "aria2c.exe" {
                let tmp = bin_dir.join("aria2c.exe.part");
                let mut out = std::fs::File::create(&tmp)
                    .map_err(|e| LauncherError::Io(e.to_string()))?;
                std::io::copy(&mut entry, &mut out)
                    .map_err(|e| LauncherError::Io(e.to_string()))?;
                drop(out);
                std::fs::rename(&tmp, &dest)
                    .map_err(|e| LauncherError::Io(e.to_string()))?;
                return Ok(dest);
            }
        }
        Err(LauncherError::Io(
            "aria2c.exe was not found inside downloaded official aria2 release archive".into(),
        ))
    }

    fn resolve_or_bootstrap_aria2c(&self) -> Result<PathBuf, LauncherError> {
        if let Some(found) = self.find_existing_aria2c() {
            return Ok(found);
        }
        #[cfg(target_os = "windows")]
        {
            return self.bootstrap_windows_aria2c();
        }
        #[cfg(not(target_os = "windows"))]
        {
            Err(LauncherError::Io(
                "aria2c is not installed. Install it via your package manager (e.g. `sudo apt install aria2` or `brew install aria2`) and retry.".into(),
            ))
        }
    }

    /// Connects to an existing `aria2c` RPC daemon or auto-spawns a local loopback `aria2c`
    /// process when targeting `127.0.0.1` / `localhost` (auto-bootstrapping `aria2c.exe` on Windows).
    pub fn ensure_daemon_or_connect(&self) -> Result<String, LauncherError> {
        if let Ok(ver) = self.ping() {
            return Ok(ver);
        }

        let is_local = self.endpoint.starts_with("http://127.0.0.1:")
            || self.endpoint.starts_with("http://localhost:");
        if !is_local {
            return Err(LauncherError::Io(format!(
                "Cannot reach aria2c RPC at {}. Start aria2c --enable-rpc on that host.",
                self.endpoint
            )));
        }

        let port = self
            .endpoint
            .split(':')
            .nth(2)
            .and_then(|s| s.split('/').next())
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(6800);

        let aria2_bin = self.resolve_or_bootstrap_aria2c()?;

        let mut cmd = std::process::Command::new(&aria2_bin);
        cmd.args([
            "--enable-rpc=true",
            "--rpc-listen-all=false",
            &format!("--rpc-listen-port={port}"),
            "--seed-time=0",
            "--enable-dht=true",
            "--enable-dht6=true",
            "--bt-enable-lpd=true",
            "--enable-peer-exchange=true",
            "--bt-save-metadata=true",
            "--follow-torrent=mem",
            &format!("--bt-tracker={PUBLIC_BT_TRACKERS}"),
            "--quiet=true",
        ]);
        if let Some(tok) = &self.secret_token {
            cmd.arg(format!("--rpc-secret={tok}"));
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x0800_0000);

        cmd.spawn().map_err(|e| {
            LauncherError::Io(format!(
                "Failed to start aria2c ({}): {e}",
                aria2_bin.display()
            ))
        })?;

        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline {
            if let Ok(ver) = self.ping() {
                return Ok(ver);
            }
            std::thread::sleep(Duration::from_millis(150));
        }

        Err(LauncherError::Io(format!(
            "Spawned aria2c on port {port} but RPC did not respond at {}",
            self.endpoint
        )))
    }

    pub fn add_uri(&self, uris: &[String], save_dir: &str) -> Result<String, LauncherError> {
        let res = self.rpc_call(&self.build_add_uri_request("atlas-add", uris, save_dir))?;
        res.as_str()
            .map(ToString::to_string)
            .ok_or_else(|| LauncherError::Validation("aria2.addUri returned non-string GID".into()))
    }

    pub fn tell_status(&self, gid: &str) -> Result<Aria2Status, LauncherError> {
        let res = self.rpc_call(&self.build_control_request("atlas-status", "aria2.tellStatus", gid))?;
        let parse_u64 = |k: &str| {
            res.get(k)
                .and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| v.as_u64()))
                .unwrap_or(0)
        };
        let followed_by = res
            .get("followedBy")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(ToString::to_string))
                    .collect()
            })
            .unwrap_or_default();

        Ok(Aria2Status {
            gid: gid.to_string(),
            status: res
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("active")
                .to_string(),
            completed_length: parse_u64("completedLength"),
            total_length: parse_u64("totalLength"),
            download_speed: parse_u64("downloadSpeed"),
            error_message: res
                .get("errorMessage")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string),
            followed_by,
        })
    }

    pub fn pause(&self, gid: &str) -> Result<(), LauncherError> {
        let _ = self.rpc_call(&self.build_control_request("atlas-pause", "aria2.forcePause", gid))?;
        Ok(())
    }

    pub fn unpause(&self, gid: &str) -> Result<(), LauncherError> {
        let _ = self.rpc_call(&self.build_control_request("atlas-resume", "aria2.unpause", gid))?;
        Ok(())
    }

    pub fn remove(&self, gid: &str) -> Result<(), LauncherError> {
        let _ = self.rpc_call(&self.build_control_request("atlas-rm", "aria2.forceRemove", gid))?;
        Ok(())
    }
}
