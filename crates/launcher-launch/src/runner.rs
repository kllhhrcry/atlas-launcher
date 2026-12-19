use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Cross-platform execution strategy for a game installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RunnerKind {
    Native,
    UmuProton {
        proton_path: String,
        prefix_dir: String,
        umu_game_id: Option<String>,
    },
    Wine {
        wine_binary: String,
        prefix_dir: String,
    },
}

/// Concrete OS command produced by `build_launch_spec`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchSpec {
    pub program: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub working_dir: Option<PathBuf>,
}

/// Builds a platform-ready launch specification for Native, Linux UMU-Proton, or Wine execution.
pub fn build_launch_spec(
    executable: &str,
    extra_args: &[String],
    working_dir: Option<PathBuf>,
    runner: &RunnerKind,
) -> LaunchSpec {
    let mut env = BTreeMap::new();
    match runner {
        RunnerKind::Native => LaunchSpec {
            program: executable.to_string(),
            args: extra_args.to_vec(),
            env,
            working_dir,
        },
        RunnerKind::UmuProton {
            proton_path,
            prefix_dir,
            umu_game_id,
        } => {
            env.insert("PROTONPATH".into(), proton_path.clone());
            env.insert("WINEPREFIX".into(), prefix_dir.clone());
            if let Some(id) = umu_game_id {
                env.insert("GAMEID".into(), id.clone());
            }
            let mut args = vec![executable.to_string()];
            args.extend(extra_args.iter().cloned());
            LaunchSpec {
                program: "umu-run".into(),
                args,
                env,
                working_dir,
            }
        }
        RunnerKind::Wine {
            wine_binary,
            prefix_dir,
        } => {
            env.insert("WINEPREFIX".into(), prefix_dir.clone());
            let mut args = vec![executable.to_string()];
            args.extend(extra_args.iter().cloned());
            LaunchSpec {
                program: wine_binary.clone(),
                args,
                env,
                working_dir,
            }
        }
    }
}
