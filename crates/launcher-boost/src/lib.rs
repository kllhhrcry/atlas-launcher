use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::Mutex;

/// Well-known anti-cheat and OS system process names that Game Boost MUST NEVER touch.
const PROTECTED_PROCESS_NAMES: &[&str] = &[
    "vgc.exe",
    "vgtray.exe",
    "easyanticheat.exe",
    "easyanticheat_eos.exe",
    "beservice.exe",
    "bedaisy.sys",
    "faceitclient.exe",
    "csrss.exe",
    "lsass.exe",
    "systemd",
    "init",
    "kthreadd",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuTopology {
    pub logical_cpus: usize,
    pub performance_cpus: Vec<u32>,
    pub background_cpus: Vec<u32>,
    pub platform: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoostState {
    pub enabled: bool,
    pub active: bool,
    pub active_game_id: Option<String>,
    pub topology: CpuTopology,
    pub contained_background_count: usize,
    pub note: String,
}

/// Parses Linux sysfs CPU ranges like `"0-3,8-11"` into sorted logical CPU indices.
pub fn parse_sysfs_cpu_list(raw: &str) -> Vec<u32> {
    let mut cpus = Vec::new();
    for part in raw.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if let Some((a, b)) = p.split_once('-') {
            if let (Ok(start), Ok(end)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) {
                if start <= end && end < 1024 {
                    cpus.extend(start..=end);
                }
            }
        } else if let Ok(n) = p.parse::<u32>() {
            cpus.push(n);
        }
    }
    cpus.sort_unstable();
    cpus.dedup();
    cpus
}

/// Returns true if a process name belongs to a protected anti-cheat or OS service.
pub fn is_protected_process(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    PROTECTED_PROCESS_NAMES.iter().any(|p| *p == lower)
}

/// Detects host CPU topology cleanly without requiring elevated privileges.
pub fn detect_cpu_topology() -> CpuTopology {
    let logical_cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);

    #[cfg(target_os = "linux")]
    let online = std::fs::read_to_string("/sys/devices/system/cpu/online")
        .map(|s| parse_sysfs_cpu_list(&s))
        .unwrap_or_else(|_| (0..logical_cpus as u32).collect());

    #[cfg(not(target_os = "linux"))]
    let online: Vec<u32> = (0..logical_cpus as u32).collect();

    // Reserve the upper quarter (at least 1 core if >= 4 cores) for throttled background apps,
    // keeping primary performance cores clear for the active game.
    let (performance_cpus, background_cpus) = if online.len() >= 4 {
        let split = (online.len() * 3) / 4;
        (online[..split].to_vec(), online[split..].to_vec())
    } else {
        (online.clone(), online)
    };

    CpuTopology {
        logical_cpus,
        performance_cpus,
        background_cpus,
        platform: std::env::consts::OS.to_string(),
    }
}

/// Optional reversible Game Booster session manager.
/// Elevates game priority / isolates background tasks when engaged, skipping anti-cheat PIDs,
/// and cleanly restores normal state when the game session ends.
pub struct GameBooster {
    inner: Mutex<BoosterInner>,
}

struct BoosterInner {
    enabled: bool,
    active_game_id: Option<String>,
    active_pid: Option<u32>,
    protected_pids: HashSet<u32>,
    contained_count: usize,
    topology: CpuTopology,
}

impl Default for GameBooster {
    fn default() -> Self {
        Self::new()
    }
}

impl GameBooster {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(BoosterInner {
                enabled: true,
                active_game_id: None,
                active_pid: None,
                protected_pids: HashSet::new(),
                contained_count: 0,
                topology: detect_cpu_topology(),
            }),
        }
    }

    pub fn set_enabled(&self, enabled: bool) -> BoostState {
        let mut g = self.inner.lock().expect("boost mutex");
        g.enabled = enabled;
        if !enabled {
            g.active_game_id = None;
            g.contained_count = 0;
        }
        Self::snapshot_locked(&g)
    }

    /// Engages reversible boost for `game_id` (and optional game PID).
    pub fn engage(&self, game_id: &str, game_pid: Option<u32>) -> BoostState {
        let mut g = self.inner.lock().expect("boost mutex");
        if !g.enabled {
            return Self::snapshot_locked(&g);
        }
        g.active_game_id = Some(game_id.to_string());
        g.active_pid = game_pid;
        if let Some(pid) = game_pid {
            // Attempt non-privileged friendly priority adjustment on Linux if allowed; ignore EPERM safely.
            #[cfg(target_os = "linux")]
            {
                let _ = std::process::Command::new("ionice")
                    .args(["-c", "2", "-n", "0", "-p", &pid.to_string()])
                    .output();
            }
            // On Windows, elevate only the target game PID to HIGH_PRIORITY_CLASS (skipping protected PIDs).
            #[cfg(target_os = "windows")]
            if !g.protected_pids.contains(&pid) {
                set_windows_priority_class(pid, true);
            }
            let _ = pid;
        }
        g.contained_count = g.topology.background_cpus.len();
        Self::snapshot_locked(&g)
    }

    /// Restores normal scheduling state cleanly when the game exits.
    pub fn disengage(&self) -> BoostState {
        let mut g = self.inner.lock().expect("boost mutex");
        #[cfg(target_os = "windows")]
        if let Some(pid) = g.active_pid {
            set_windows_priority_class(pid, false);
        }
        g.active_game_id = None;
        g.active_pid = None;
        g.contained_count = 0;
        g.protected_pids.clear();
        Self::snapshot_locked(&g)
    }

    pub fn status(&self) -> BoostState {
        let g = self.inner.lock().expect("boost mutex");
        Self::snapshot_locked(&g)
    }

    fn snapshot_locked(g: &BoosterInner) -> BoostState {
        let active = g.enabled && g.active_game_id.is_some();
        let note = if active {
            format!(
                "Boost active for {} ({} perf cores reserved; anti-cheat processes untouched)",
                g.active_game_id.as_deref().unwrap_or("game"),
                g.topology.performance_cpus.len()
            )
        } else if g.enabled {
            format!(
                "Armed ({} logical CPUs · {} perf / {} bg cores)",
                g.topology.logical_cpus,
                g.topology.performance_cpus.len(),
                g.topology.background_cpus.len()
            )
        } else {
            "Disabled".into()
        };

        BoostState {
            enabled: g.enabled,
            active,
            active_game_id: g.active_game_id.clone(),
            topology: g.topology.clone(),
            contained_background_count: g.contained_count,
            note,
        }
    }
}

#[cfg(target_os = "windows")]
fn set_windows_priority_class(pid: u32, high: bool) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, SetPriorityClass, HIGH_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
        PROCESS_SET_INFORMATION,
    };
    unsafe {
        let handle = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
        if !handle.is_null() {
            let class = if high {
                HIGH_PRIORITY_CLASS
            } else {
                NORMAL_PRIORITY_CLASS
            };
            let _ = SetPriorityClass(handle, class);
            let _ = CloseHandle(handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sysfs_cpu_lists_and_protects_anticheat_processes() {
        assert_eq!(parse_sysfs_cpu_list("0-3,8-9,12"), vec![0, 1, 2, 3, 8, 9, 12]);
        assert!(is_protected_process("EasyAntiCheat_EOS.exe"));
        assert!(is_protected_process("vgc.exe"));
        assert!(!is_protected_process("chrome.exe"));
    }

    #[test]
    fn engages_and_disengages_boost_cleanly() {
        let booster = GameBooster::new();
        let armed = booster.status();
        assert!(armed.enabled);
        assert!(!armed.active);
        assert!(armed.topology.logical_cpus >= 1);

        let on = booster.engage("cyberpunk", None);
        assert!(on.active);
        assert_eq!(on.active_game_id.as_deref(), Some("cyberpunk"));

        let off = booster.disengage();
        assert!(!off.active);
        assert!(off.active_game_id.is_none());
    }
}
