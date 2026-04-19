use std::fs;
use std::path::{Path, PathBuf};

use common_errors::DolrusError;
use serde::{Deserialize, Serialize};

use super::app_desktop_main_window_launch_failure::AppDesktopMainWindowLaunchFailure;
use super::app_desktop_main_window_selection_state::AppDesktopMainWindowStagedSelectionSource;
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};
use crate::{AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind};

const DOLRUS_WORKSPACE_DIRECTORY_NAME: &str = "dolrus";
const TARGET_DIRECTORY_NAME: &str = "target";
const MAIN_WINDOW_STATE_FILE_NAME: &str = "app-desktop-main-window-state.json";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct AppDesktopMainWindowPersistedLaunchRecord {
    pub(crate) launch_plan: AppDesktopGbaLaunchPlan,
    pub(crate) headless_output: String,
    #[serde(default)]
    pub(crate) opened_html_viewer_file_path: Option<PathBuf>,
    #[serde(default)]
    pub(crate) html_viewer_open_error_message: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct AppDesktopMainWindowPersistedState {
    pub(crate) selected_repo_rom_file_paths: Vec<PathBuf>,
    pub(crate) selected_direct_rom_file_paths: Vec<PathBuf>,
    pub(crate) active_staged_selection_source: Option<AppDesktopMainWindowStagedSelectionSource>,
    #[serde(default)]
    pub(crate) preferred_render_output_kind: AppDesktopGbaRenderOutputKind,
    #[serde(default)]
    pub(crate) use_repo_gba_bios: bool,
    #[serde(default)]
    pub(crate) last_successful_launch_record: Option<AppDesktopMainWindowPersistedLaunchRecord>,
    #[serde(default)]
    pub(crate) last_launch_failure: Option<AppDesktopMainWindowLaunchFailure>,
}

pub(crate) fn build_main_window_state_file_path(working_directory: &Path) -> Option<PathBuf> {
    build_main_window_state_file_path_with_search_root(working_directory, current_executable_directory().as_deref())
}

fn build_main_window_state_file_path_with_search_root(
    working_directory: &Path,
    additional_search_root: Option<&Path>,
) -> Option<PathBuf> {
    discover_repository_root(working_directory, additional_search_root).map(|repository_root| {
        repository_root
            .join(DOLRUS_WORKSPACE_DIRECTORY_NAME)
            .join(TARGET_DIRECTORY_NAME)
            .join(MAIN_WINDOW_STATE_FILE_NAME)
    })
}

pub(crate) fn load_persisted_main_window_state(state_file_path: &Path) -> Result<Option<AppDesktopMainWindowPersistedState>, DolrusError> {
    if !state_file_path.is_file() {
        return Ok(None);
    }

    let state_bytes = fs::read(state_file_path).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not read the persisted main window state from '{}': {error}",
            state_file_path.display()
        ))
    })?;
    let persisted_state = match serde_json::from_slice(&state_bytes) {
        Ok(persisted_state) => persisted_state,
        Err(error) => {
            quarantine_invalid_state_file(state_file_path);
            log::warn!(
                "app-desktop ignored an invalid persisted main window state at '{}': {}",
                state_file_path.display(),
                error
            );
            return Ok(None);
        }
    };

    Ok(Some(persisted_state))
}

pub(crate) fn save_persisted_main_window_state(
    state_file_path: &Path,
    persisted_state: &AppDesktopMainWindowPersistedState,
) -> Result<(), DolrusError> {
    if persisted_state.selected_repo_rom_file_paths.is_empty()
        && persisted_state.selected_direct_rom_file_paths.is_empty()
        && persisted_state.active_staged_selection_source.is_none()
        && persisted_state.preferred_render_output_kind == AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture
        && !persisted_state.use_repo_gba_bios
        && persisted_state.last_successful_launch_record.is_none()
        && persisted_state.last_launch_failure.is_none()
    {
        if state_file_path.is_file() {
            fs::remove_file(state_file_path).map_err(|error| {
                DolrusError::new(format!(
                    "app-desktop could not clear the persisted main window state file '{}': {error}",
                    state_file_path.display()
                ))
            })?;
        }
        return Ok(());
    }

    let state_directory = state_file_path.parent().ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop could not persist the main window state to '{}' because it has no parent directory",
            state_file_path.display()
        ))
    })?;
    fs::create_dir_all(state_directory).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not create the persisted main window state directory '{}': {error}",
            state_directory.display()
        ))
    })?;

    let state_bytes = serde_json::to_vec_pretty(persisted_state).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not encode the persisted main window state for '{}': {error}",
            state_file_path.display()
        ))
    })?;
    let temporary_state_file_path = state_file_path.with_extension("json.tmp");
    fs::write(&temporary_state_file_path, state_bytes).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not write the persisted main window state to '{}': {error}",
            temporary_state_file_path.display()
        ))
    })?;
    fs::rename(&temporary_state_file_path, state_file_path).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not finalize the persisted main window state at '{}': {error}",
            state_file_path.display()
        ))
    })
}

fn quarantine_invalid_state_file(state_file_path: &Path) {
    let invalid_state_file_path = state_file_path.with_extension("json.invalid");
    if invalid_state_file_path.exists() {
        let _ = fs::remove_file(&invalid_state_file_path);
    }

    if fs::rename(state_file_path, &invalid_state_file_path).is_err() {
        let _ = fs::remove_file(state_file_path);
    }
}
