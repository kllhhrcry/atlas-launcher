pub mod runner;
pub mod storage;

use launcher_domain::LauncherError;
use runner::LaunchSpec;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub game_id: String,
    pub pid: u32,
    pub elapsed_seconds: u64,
}

struct ActiveSession {
    child: Option<Child>,
    pid: u32,
    started_at: Instant,
}

/// Tracks active game child processes and computes exact elapsed session playtime.
#[derive(Default)]
pub struct ProcessTracker {
    sessions: Mutex<HashMap<String, ActiveSession>>,
}

impl ProcessTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Spawns a real OS process according to `LaunchSpec` and begins tracking its playtime.
    pub fn launch(&self, game_id: &str, spec: &LaunchSpec) -> Result<u32, LauncherError> {
        let mut sessions = self.sessions.lock().expect("tracker mutex poisoned");
        if sessions.contains_key(game_id) {
            return Err(LauncherError::Validation(format!(
                "game '{game_id}' is already running"
            )));
        }

        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args)
            .envs(&spec.env)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(cwd) = &spec.working_dir {
            cmd.current_dir(cwd);
        }

        let child = cmd
            .spawn()
            .map_err(|e| LauncherError::Io(format!("failed to spawn '{}': {e}", spec.program)))?;
        let pid = child.id();

        sessions.insert(
            game_id.to_string(),
            ActiveSession {
                child: Some(child),
                pid,
                started_at: Instant::now(),
            },
        );
        Ok(pid)
    }

    /// Stops a tracked process (if still alive) and returns exact elapsed session seconds.
    pub fn stop(&self, game_id: &str) -> Result<SessionSummary, LauncherError> {
        let mut sessions = self.sessions.lock().expect("tracker mutex poisoned");
        let Some(mut sess) = sessions.remove(game_id) else {
            return Err(LauncherError::NotFound(format!(
                "no active session for '{game_id}'"
            )));
        };

        if let Some(mut child) = sess.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let elapsed_seconds = sess.started_at.elapsed().as_secs();
        Ok(SessionSummary {
            game_id: game_id.to_string(),
            pid: sess.pid,
            elapsed_seconds,
        })
    }

    /// Polls all tracked children, reaping any exited game processes and returning their sessions.
    pub fn poll_exited(&self) -> Vec<SessionSummary> {
        let mut sessions = self.sessions.lock().expect("tracker mutex poisoned");
        let mut exited_ids = Vec::new();
        for (id, sess) in sessions.iter_mut() {
            if let Some(child) = sess.child.as_mut() {
                if let Ok(Some(_status)) = child.try_wait() {
                    exited_ids.push(id.clone());
                }
            }
        }
        let mut summaries = Vec::new();
        for id in exited_ids {
            if let Some(sess) = sessions.remove(&id) {
                summaries.push(SessionSummary {
                    game_id: id,
                    pid: sess.pid,
                    elapsed_seconds: sess.started_at.elapsed().as_secs(),
                });
            }
        }
        summaries
    }

    pub fn running_game_ids(&self) -> Vec<String> {
        self.sessions
            .lock()
            .expect("tracker mutex poisoned")
            .keys()
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use runner::{build_launch_spec, RunnerKind};
    use storage::{prepare_managed_game_dir, safe_uninstall_game_dir};

    #[test]
    fn builds_umu_proton_launch_spec_for_linux() {
        let spec = build_launch_spec(
            "/games/hades/Hades.exe",
            &["-vulkan".into()],
            None,
            &RunnerKind::UmuProton {
                proton_path: "/opt/GE-Proton9-22".into(),
                prefix_dir: "/home/user/.prefixes/hades".into(),
                umu_game_id: Some("umu-1145360".into()),
            },
        );
        assert_eq!(spec.program, "umu-run");
        assert_eq!(spec.args, vec!["/games/hades/Hades.exe", "-vulkan"]);
        assert_eq!(spec.env.get("PROTONPATH").map(String::as_str), Some("/opt/GE-Proton9-22"));
        assert_eq!(spec.env.get("GAMEID").map(String::as_str), Some("umu-1145360"));
    }

    #[test]
    fn safe_uninstall_requires_marker_and_containment() {
        let base = std::env::temp_dir().join(format!("atlas-storage-test-{}", std::process::id()));
        let managed_root = base.join("managed");
        let unmanaged_dir = base.join("user-docs");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&managed_root).unwrap();
        std::fs::create_dir_all(&unmanaged_dir).unwrap();

        // Refuses directory outside managed root
        assert!(safe_uninstall_game_dir(&managed_root, &unmanaged_dir).is_err());

        // Refuses directory inside managed root lacking marker
        let unmarked = managed_root.join("no-marker");
        std::fs::create_dir_all(&unmarked).unwrap();
        assert!(safe_uninstall_game_dir(&managed_root, &unmarked).is_err());

        // Succeeds on stamped managed game directory
        let stamped = prepare_managed_game_dir(&managed_root, "hollow-knight").unwrap();
        assert!(stamped.exists());
        safe_uninstall_game_dir(&managed_root, &stamped).unwrap();
        assert!(!stamped.exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn spawns_and_stops_real_process_session() {
        let tracker = ProcessTracker::new();
        let spec = build_launch_spec("sleep", &["5".into()], None, &RunnerKind::Native);
        let pid = tracker.launch("test-game", &spec).expect("spawn sleep");
        assert!(pid > 0);
        assert_eq!(tracker.running_game_ids(), vec!["test-game"]);

        let summary = tracker.stop("test-game").expect("stop session");
        assert_eq!(summary.game_id, "test-game");
        assert!(tracker.running_game_ids().is_empty());
    }
}
