use std::fs;
use std::path::{Path, PathBuf};

use common_errors::DolrusError;
use serde::{Deserialize, Serialize};

use super::app_desktop_gba_browse_shell_selection_state::AppDesktopGbaBrowseShellStagedSelectionSource;
use crate::AppDesktopGbaLaunchPlan;

const REPOSITORY_MARKER_FILE_NAME: &str = "AGENTS.md";
const GAME_LIBRARY_DIRECTORY_NAME: &str = "game_library";
const DOLRUS_WORKSPACE_DIRECTORY_NAME: &str = "dolrus";
const TARGET_DIRECTORY_NAME: &str = "target";
const BROWSE_SHELL_STATE_FILE_NAME: &str = "app-desktop-gba-browse-shell-state.json";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct AppDesktopGbaBrowseShellPersistedLaunchRecord {
    pub(crate) launch_plan: AppDesktopGbaLaunchPlan,
    pub(crate) headless_output: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct AppDesktopGbaBrowseShellPersistedFailedLaunchRecord {
    pub(crate) launch_plan: AppDesktopGbaLaunchPlan,
    pub(crate) error_message: String,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct AppDesktopGbaBrowseShellPersistedState {
    pub(crate) selected_repo_rom_file_paths: Vec<PathBuf>,
    pub(crate) selected_direct_rom_file_paths: Vec<PathBuf>,
    pub(crate) active_staged_selection_source: Option<AppDesktopGbaBrowseShellStagedSelectionSource>,
    pub(crate) last_incomplete_launch_plan: Option<AppDesktopGbaLaunchPlan>,
    pub(crate) last_successful_launch_record: Option<AppDesktopGbaBrowseShellPersistedLaunchRecord>,
    pub(crate) last_failed_launch_record: Option<AppDesktopGbaBrowseShellPersistedFailedLaunchRecord>,
}

pub(crate) fn build_browse_shell_state_file_path(working_directory: &Path) -> Option<PathBuf> {
    discover_repository_root(working_directory).map(|repository_root| {
        repository_root
            .join(DOLRUS_WORKSPACE_DIRECTORY_NAME)
            .join(TARGET_DIRECTORY_NAME)
            .join(BROWSE_SHELL_STATE_FILE_NAME)
    })
}

pub(crate) fn load_persisted_browse_shell_state(state_file_path: &Path) -> Result<Option<AppDesktopGbaBrowseShellPersistedState>, DolrusError> {
    if !state_file_path.is_file() {
        return Ok(None);
    }

    let state_bytes = fs::read(state_file_path).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not read the persisted GBA browse-shell state from '{}': {error}",
            state_file_path.display()
        ))
    })?;
    let persisted_state = serde_json::from_slice(&state_bytes).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not decode the persisted GBA browse-shell state from '{}': {error}",
            state_file_path.display()
        ))
    })?;

    Ok(Some(persisted_state))
}

pub(crate) fn save_persisted_browse_shell_state(
    state_file_path: &Path,
    persisted_state: &AppDesktopGbaBrowseShellPersistedState,
) -> Result<(), DolrusError> {
    if persisted_state.selected_repo_rom_file_paths.is_empty()
        && persisted_state.selected_direct_rom_file_paths.is_empty()
        && persisted_state.active_staged_selection_source.is_none()
        && persisted_state.last_incomplete_launch_plan.is_none()
        && persisted_state.last_successful_launch_record.is_none()
        && persisted_state.last_failed_launch_record.is_none()
    {
        if state_file_path.is_file() {
            fs::remove_file(state_file_path).map_err(|error| {
                DolrusError::new(format!(
                    "app-desktop could not clear the persisted GBA browse-shell state file '{}': {error}",
                    state_file_path.display()
                ))
            })?;
        }
        return Ok(());
    }

    let state_directory = state_file_path.parent().ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop could not persist GBA browse-shell state to '{}' because it has no parent directory",
            state_file_path.display()
        ))
    })?;
    fs::create_dir_all(state_directory).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not create the persisted GBA browse-shell state directory '{}': {error}",
            state_directory.display()
        ))
    })?;

    let state_bytes = serde_json::to_vec_pretty(persisted_state).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not encode the persisted GBA browse-shell state for '{}': {error}",
            state_file_path.display()
        ))
    })?;
    fs::write(state_file_path, state_bytes).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not write the persisted GBA browse-shell state to '{}': {error}",
            state_file_path.display()
        ))
    })
}

fn discover_repository_root(working_directory: &Path) -> Option<PathBuf> {
    for candidate_directory in working_directory.ancestors() {
        let agents_file_path = candidate_directory.join(REPOSITORY_MARKER_FILE_NAME);
        let game_library_directory = candidate_directory.join(GAME_LIBRARY_DIRECTORY_NAME);
        if agents_file_path.is_file() && game_library_directory.is_dir() {
            return Some(candidate_directory.to_path_buf());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        AppDesktopGbaBrowseShellPersistedFailedLaunchRecord, AppDesktopGbaBrowseShellPersistedLaunchRecord, AppDesktopGbaBrowseShellPersistedState,
        build_browse_shell_state_file_path, load_persisted_browse_shell_state, save_persisted_browse_shell_state,
    };
    use crate::app_desktop_gba_browse_shell::app_desktop_gba_browse_shell_selection_state::AppDesktopGbaBrowseShellStagedSelectionSource;
    use crate::{AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan};

    #[test]
    fn build_browse_shell_state_file_path_targets_the_workspace_target_directory() {
        let temporary_repository_root = create_temporary_repository_layout("state-file-path");
        let nested_working_directory = temporary_repository_root.join("dolrus").join("source");

        let state_file_path = build_browse_shell_state_file_path(&nested_working_directory).unwrap();

        assert_eq!(
            state_file_path,
            temporary_repository_root
                .join("dolrus")
                .join("target")
                .join("app-desktop-gba-browse-shell-state.json")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn save_and_load_persisted_browse_shell_state_round_trip_repo_and_direct_selections() {
        let temporary_repository_root = create_temporary_repository_layout("state-round-trip");
        let state_file_path = temporary_repository_root
            .join("dolrus")
            .join("target")
            .join("app-desktop-gba-browse-shell-state.json");
        let persisted_state = AppDesktopGbaBrowseShellPersistedState {
            selected_repo_rom_file_paths: vec![
                temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .join("Golden Sun.gba"),
            ],
            selected_direct_rom_file_paths: vec![
                temporary_repository_root
                    .join("external-roms")
                    .join("Metroid Fusion.gba"),
            ],
            active_staged_selection_source: Some(AppDesktopGbaBrowseShellStagedSelectionSource::PickedFiles),
            last_incomplete_launch_plan: Some(build_test_launch_plan(&temporary_repository_root)),
            last_successful_launch_record: Some(AppDesktopGbaBrowseShellPersistedLaunchRecord {
                launch_plan: build_test_launch_plan(&temporary_repository_root),
                headless_output: "Published frames: 2.".to_owned(),
            }),
            last_failed_launch_record: Some(AppDesktopGbaBrowseShellPersistedFailedLaunchRecord {
                launch_plan: build_test_launch_plan(&temporary_repository_root),
                error_message: "headless bridge failed".to_owned(),
            }),
        };

        save_persisted_browse_shell_state(&state_file_path, &persisted_state).unwrap();
        let loaded_state = load_persisted_browse_shell_state(&state_file_path)
            .unwrap()
            .unwrap();

        assert_eq!(loaded_state, persisted_state);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn save_persisted_browse_shell_state_removes_the_file_for_empty_state() {
        let temporary_repository_root = create_temporary_repository_layout("state-clear");
        let state_file_path = temporary_repository_root
            .join("dolrus")
            .join("target")
            .join("app-desktop-gba-browse-shell-state.json");
        let persisted_state = AppDesktopGbaBrowseShellPersistedState {
            selected_repo_rom_file_paths: vec![
                temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .join("Golden Sun.gba"),
            ],
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: Some(AppDesktopGbaBrowseShellStagedSelectionSource::RepoSelection),
            last_incomplete_launch_plan: None,
            last_successful_launch_record: None,
            last_failed_launch_record: None,
        };

        save_persisted_browse_shell_state(&state_file_path, &persisted_state).unwrap();
        save_persisted_browse_shell_state(&state_file_path, &AppDesktopGbaBrowseShellPersistedState::default()).unwrap();

        assert!(!state_file_path.exists());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-persistence-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();

        temporary_repository_root
    }

    fn build_test_launch_plan(temporary_repository_root: &Path) -> AppDesktopGbaLaunchPlan {
        AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: temporary_repository_root
                    .join("game_library")
                    .join("gba_bios.bin"),
                cartridge_rom_file_path: temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .join("Golden Sun.gba"),
                cartridge_save_output_file_path: temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .join("Golden Sun.sav"),
            }],
            bitmap_output_file_path: temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.bmp"),
        }
    }
}
