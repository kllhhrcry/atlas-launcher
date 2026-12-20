use launcher_domain::LauncherError;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use wasmtime::{Config, Engine, Linker, Module, Store};

/// Explicit, least-privilege capabilities a plugin must declare in `plugin.json`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PluginCapability {
    LibraryRead,
    StorageKv,
    NetworkDomain { host: String },
    UiSlot { slot: String },
}

/// Declarative plugin manifest (`plugin.json`) audited before any WASM module runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub entry_wasm: String,
    pub capabilities: Vec<PluginCapability>,
    #[serde(default = "default_fuel_limit")]
    pub max_fuel: u64,
}

fn default_fuel_limit() -> u64 {
    2_000_000
}

/// Enforces declared domain allowlists and blocks SSRF targets (localhost, loopback, private IPs).
pub fn check_network_capability(
    capabilities: &[PluginCapability],
    url: &str,
) -> Result<(), LauncherError> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| LauncherError::Validation("plugins may only request https:// URLs".into()))?;
    let authority = rest.split('/').next().unwrap_or("");
    let host = authority.split(':').next().unwrap_or("").to_ascii_lowercase();

    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".local")
        || host == "127.0.0.1"
        || host == "0.0.0.0"
        || host.starts_with("10.")
        || host.starts_with("192.168.")
        || host.starts_with("169.254.")
        || host.starts_with('[')
    {
        return Err(LauncherError::Validation(format!(
            "blocked private/loopback network host '{host}'"
        )));
    }

    let allowed: HashSet<String> = capabilities
        .iter()
        .filter_map(|c| match c {
            PluginCapability::NetworkDomain { host } => Some(host.to_ascii_lowercase()),
            _ => None,
        })
        .collect();

    if !allowed.contains(&host) {
        return Err(LauncherError::Validation(format!(
            "plugin lacks NetworkDomain capability for '{host}'"
        )));
    }
    Ok(())
}

/// Validates plugin manifest fields and rejects invalid IDs or empty entrypoints.
pub fn validate_plugin_manifest(m: &PluginManifest) -> Result<(), LauncherError> {
    let valid_id = !m.id.is_empty()
        && m.id.len() <= 64
        && m.id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.');
    if !valid_id {
        return Err(LauncherError::Validation(format!(
            "invalid plugin id '{}'",
            m.id
        )));
    }
    if m.entry_wasm.trim().is_empty() || m.entry_wasm.contains("..") {
        return Err(LauncherError::Validation("invalid entryWasm path".into()));
    }
    if m.max_fuel == 0 || m.max_fuel > 100_000_000 {
        return Err(LauncherError::Validation(
            "maxFuel must be between 1 and 100_000_000".into(),
        ));
    }
    Ok(())
}

/// Zero-RCE Wasmtime sandbox host with instruction fuel metering and zero ambient OS access.
pub struct PluginSandbox {
    engine: Engine,
}

impl PluginSandbox {
    pub fn new() -> Result<Self, LauncherError> {
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine =
            Engine::new(&config).map_err(|e| LauncherError::Validation(e.to_string()))?;
        Ok(Self { engine })
    }

    /// Compiles and validates a WASM module inside the fuel-metered engine without executing it.
    pub fn validate_wasm_module(&self, wasm_bytes: &[u8]) -> Result<(), LauncherError> {
        Module::new(&self.engine, wasm_bytes)
            .map(|_| ())
            .map_err(|e| LauncherError::Validation(format!("wasm compile error: {e}")))
    }

    /// Compiles and executes an exported `fn() -> i32` inside a fuel-metered WASM sandbox
    /// with zero filesystem, process, network, or environment access.
    pub fn run_sandboxed_i32(
        &self,
        wasm_bytes: &[u8],
        export_name: &str,
        fuel_limit: u64,
    ) -> Result<i32, LauncherError> {
        let module = Module::new(&self.engine, wasm_bytes)
            .map_err(|e| LauncherError::Validation(format!("wasm compile error: {e}")))?;
        let linker = Linker::new(&self.engine);
        let mut store = Store::new(&self.engine, ());
        store
            .set_fuel(fuel_limit)
            .map_err(|e| LauncherError::Validation(e.to_string()))?;

        let instance = linker
            .instantiate(&mut store, &module)
            .map_err(|e| LauncherError::Validation(format!("wasm instantiate error: {e}")))?;
        let func = instance
            .get_typed_func::<(), i32>(&mut store, export_name)
            .map_err(|e| LauncherError::Validation(format!("missing export '{export_name}': {e}")))?;

        func.call(&mut store, ())
            .map_err(|e| LauncherError::Validation(format!("sandbox trap: {e}")))
    }
}

/// Unpacks, validates, and installs an `.lpkg` plugin zip bundle into `plugins_dir/<id>/`.
/// If a detached `signature.json` is provided inside the archive, it verifies the Ed25519
/// signature over the compiled `entryWasm` bytes before installing.
pub fn install_lpkg_bytes(
    plugins_dir: &std::path::Path,
    lpkg_bytes: &[u8],
    sandbox: &PluginSandbox,
) -> Result<PluginManifest, LauncherError> {
    use std::io::Read;
    let cursor = std::io::Cursor::new(lpkg_bytes);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|e| LauncherError::Validation(format!("invalid .lpkg zip archive: {e}")))?;

    let mut manifest_raw = String::new();
    {
        let mut mf = archive
            .by_name("plugin.json")
            .map_err(|_| LauncherError::Validation("missing plugin.json inside .lpkg".into()))?;
        mf.read_to_string(&mut manifest_raw)
            .map_err(|e| LauncherError::Io(e.to_string()))?;
    }
    let manifest: PluginManifest = serde_json::from_str(&manifest_raw)
        .map_err(|e| LauncherError::Validation(format!("invalid plugin.json: {e}")))?;
    validate_plugin_manifest(&manifest)?;

    let mut wasm_bytes = Vec::new();
    {
        let mut wf = archive.by_name(&manifest.entry_wasm).map_err(|_| {
            LauncherError::Validation(format!(
                "missing entryWasm '{}' inside .lpkg",
                manifest.entry_wasm
            ))
        })?;
        wf.read_to_end(&mut wasm_bytes)
            .map_err(|e| LauncherError::Io(e.to_string()))?;
    }

    // Optional cryptographic Ed25519 verification when signature.json is bundled.
    if let Ok(mut sig_file) = archive.by_name("signature.json") {
        let mut sig_raw = String::new();
        sig_file
            .read_to_string(&mut sig_raw)
            .map_err(|e| LauncherError::Io(e.to_string()))?;
        let sig: launcher_pkg_cli::BundleSignature = serde_json::from_str(&sig_raw)
            .map_err(|e| LauncherError::Validation(format!("invalid signature.json: {e}")))?;
        launcher_pkg_cli::verify_bundle_bytes(&wasm_bytes, &sig)?;
    }

    // Verify WASM compiles cleanly inside the fuel-metered Wasmtime engine before persisting.
    sandbox.validate_wasm_module(&wasm_bytes)?;

    let install_dir = plugins_dir.join(&manifest.id);
    std::fs::create_dir_all(&install_dir).map_err(|e| LauncherError::Io(e.to_string()))?;
    std::fs::write(install_dir.join("plugin.json"), &manifest_raw)
        .map_err(|e| LauncherError::Io(e.to_string()))?;
    let wasm_filename = std::path::Path::new(&manifest.entry_wasm)
        .file_name()
        .ok_or_else(|| LauncherError::Validation("invalid entryWasm filename".into()))?;
    std::fs::write(install_dir.join(wasm_filename), &wasm_bytes)
        .map_err(|e| LauncherError::Io(e.to_string()))?;

    Ok(manifest)
}

/// Scans `plugins_dir` for installed `.lpkg` plugin directories (`<id>/plugin.json`)
/// and merges them with built-in community manifests (disk plugins override by ID).
pub fn load_plugins_from_dir(plugins_dir: &std::path::Path) -> Vec<PluginManifest> {
    let mut by_id: std::collections::BTreeMap<String, PluginManifest> = default_plugin_manifests()
        .into_iter()
        .map(|m| (m.id.clone(), m))
        .collect();

    if let Ok(entries) = std::fs::read_dir(plugins_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let mf_path = p.join("plugin.json");
                if let Ok(raw) = std::fs::read_to_string(&mf_path) {
                    if let Ok(m) = serde_json::from_str::<PluginManifest>(&raw) {
                        if validate_plugin_manifest(&m).is_ok() {
                            by_id.insert(m.id.clone(), m);
                        }
                    }
                }
            }
        }
    }

    by_id.into_values().collect()
}

/// Returns built-in demo plugin manifests surfaced in the Extensions UI.
pub fn default_plugin_manifests() -> Vec<PluginManifest> {
    vec![
        PluginManifest {
            id: "atlas.hltb".into(),
            name: "HowLongToBeat".into(),
            version: "1.0.0".into(),
            author: "Atlas Community".into(),
            description: "Contributes Main, Extras, and Completionist times via declarative Tier-1 UI cards.".into(),
            entry_wasm: "hltb.wasm".into(),
            capabilities: vec![
                PluginCapability::LibraryRead,
                PluginCapability::NetworkDomain {
                    host: "howlongtobeat.com".into(),
                },
                PluginCapability::UiSlot {
                    slot: "game-detail-rail".into(),
                },
            ],
            max_fuel: 2_000_000,
        },
        PluginManifest {
            id: "atlas.pcgw".into(),
            name: "PCGamingWiki Save Paths".into(),
            version: "1.0.0".into(),
            author: "Atlas Community".into(),
            description: "Adds verified local save path notes and Linux Proton tweaks inside Properties.".into(),
            entry_wasm: "pcgw.wasm".into(),
            capabilities: vec![
                PluginCapability::LibraryRead,
                PluginCapability::StorageKv,
                PluginCapability::NetworkDomain {
                    host: "www.pcgamingwiki.com".into(),
                },
            ],
            max_fuel: 2_000_000,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_domain_allowlist_and_blocks_ssrf() {
        let caps = vec![PluginCapability::NetworkDomain {
            host: "howlongtobeat.com".into(),
        }];
        assert!(check_network_capability(&caps, "https://howlongtobeat.com/api/search").is_ok());
        assert!(check_network_capability(&caps, "http://howlongtobeat.com/api").is_err());
        assert!(check_network_capability(&caps, "https://evil.example/steal").is_err());
        assert!(check_network_capability(&caps, "https://127.0.0.1:8080/admin").is_err());
        assert!(check_network_capability(&caps, "https://localhost/secret").is_err());
    }

    #[test]
    fn executes_valid_wasm_and_halts_infinite_loop_via_fuel() {
        let sandbox = PluginSandbox::new().expect("wasmtime engine");

        let ok_wat = br#"(module (func (export "answer") (result i32) i32.const 42))"#;
        let val = sandbox
            .run_sandboxed_i32(ok_wat, "answer", 50_000)
            .expect("valid wasm runs");
        assert_eq!(val, 42);

        let dos_wat = br#"(module (func (export "spin") (result i32) (loop $l br $l) i32.const 0))"#;
        let trapped = sandbox.run_sandboxed_i32(dos_wat, "spin", 10_000);
        assert!(trapped.is_err(), "infinite loop must trap on fuel exhaustion");
    }

    #[test]
    fn installs_signed_lpkg_bundle_and_loads_from_disk() {
        use std::io::Write;
        use zip::write::SimpleFileOptions;
        use zip::ZipWriter;

        let sandbox = PluginSandbox::new().expect("wasmtime");
        let wasm = br#"(module (func (export "answer") (result i32) i32.const 7))"#;
        let manifest = PluginManifest {
            id: "community.sample".into(),
            name: "Sample Plugin".into(),
            version: "0.2.0".into(),
            author: "Atlas".into(),
            description: "Signed test plugin".into(),
            entry_wasm: "sample.wasm".into(),
            capabilities: vec![PluginCapability::LibraryRead],
            max_fuel: 500_000,
        };
        let sig = launcher_pkg_cli::sign_bundle_bytes("lpkg", wasm, &[9u8; 32]);

        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = ZipWriter::new(&mut buf);
            z.start_file("plugin.json", SimpleFileOptions::default()).unwrap();
            z.write_all(serde_json::to_string(&manifest).unwrap().as_bytes()).unwrap();
            z.start_file("sample.wasm", SimpleFileOptions::default()).unwrap();
            z.write_all(wasm).unwrap();
            z.start_file("signature.json", SimpleFileOptions::default()).unwrap();
            z.write_all(serde_json::to_string(&sig).unwrap().as_bytes()).unwrap();
            z.finish().unwrap();
        }

        let dir = std::env::temp_dir().join(format!("atlas-lpkg-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let installed = install_lpkg_bytes(&dir, buf.get_ref(), &sandbox).expect("install lpkg");
        assert_eq!(installed.id, "community.sample");

        let loaded = load_plugins_from_dir(&dir);
        assert!(loaded.iter().any(|p| p.id == "community.sample"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
