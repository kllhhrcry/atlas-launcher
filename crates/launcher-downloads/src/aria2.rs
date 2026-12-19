use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Clean JSON-RPC 2.0 request builder for optional external `aria2c` BitTorrent / multi-connection HTTP engine.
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
}
