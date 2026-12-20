use launcher_domain::LauncherError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::process::Stdio;
use std::time::{Duration, Instant};

/// Clean JSON-RPC 2.0 configuration for optional external/auto-spawned `aria2c`
/// BitTorrent (`magnet:?`) and multi-connection HTTP engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Aria2RpcConfig {
    pub endpoint: String,
    pub secret_token: Option<String>,
}

impl Default for Aria2RpcConfig {
    fn default() -> Self {
        Self {
            endpoint: "http://127.0.0.1:6800/jsonrpc".into(),
            secret_token: None,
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

    /// Connects to an existing `aria2c` RPC daemon or auto-spawns a local loopback `aria2c`
    /// process when targeting `127.0.0.1` / `localhost`.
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

        let mut cmd = std::process::Command::new("aria2c");
        cmd.args([
            "--enable-rpc=true",
            "--rpc-listen-all=false",
            &format!("--rpc-listen-port={port}"),
            "--seed-time=0",
            "--enable-dht=true",
            "--bt-enable-lpd=true",
            "--follow-torrent=mem",
            "--quiet=true",
        ]);
        if let Some(tok) = &self.secret_token {
            cmd.arg(format!("--rpc-secret={tok}"));
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        cmd.spawn().map_err(|_| {
            LauncherError::Io(
                "aria2c is not installed or not running. Install aria2 (e.g. `winget install aria2.aria2` or `apt install aria2`) or start `aria2c --enable-rpc` to execute magnet/BitTorrent transfers.".into(),
            )
        })?;

        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Ok(ver) = self.ping() {
                return Ok(ver);
            }
            std::thread::sleep(Duration::from_millis(120));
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
