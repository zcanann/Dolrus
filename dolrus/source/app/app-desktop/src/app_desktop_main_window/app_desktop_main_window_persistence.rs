use std::fs;
use std::path::{Path, PathBuf};

use common_errors::DolrusError;
use serde::{Deserialize, Serialize};

use super::app_desktop_main_window_gc_wii_diagnostics_selection::AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection;
use super::app_desktop_main_window_launch_failure::AppDesktopMainWindowLaunchFailure;
use super::app_desktop_main_window_selection_state::AppDesktopMainWindowStagedSelectionSource;
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};
use crate::{AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind, AppDesktopGcWiiDiscDiagnosticsPlan};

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

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct AppDesktopMainWindowPersistedGcWiiDiagnosticsRecord {
    pub(crate) diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    pub(crate) headless_output: String,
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
    pub(crate) gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection,
    pub(crate) last_successful_launch_record: Option<AppDesktopMainWindowPersistedLaunchRecord>,
    #[serde(default)]
    pub(crate) last_launch_failure: Option<AppDesktopMainWindowLaunchFailure>,
    #[serde(default)]
    pub(crate) last_successful_gc_wii_diagnostics_record: Option<AppDesktopMainWindowPersistedGcWiiDiagnosticsRecord>,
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
        && persisted_state.gc_wii_diagnostics_selection == AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection::default()
        && persisted_state.last_successful_launch_record.is_none()
        && persisted_state.last_launch_failure.is_none()
        && persisted_state
            .last_successful_gc_wii_diagnostics_record
            .is_none()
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::super::app_desktop_main_window_gc_wii_diagnostics_selection::AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection;
    use super::super::app_desktop_main_window_launch_failure::AppDesktopMainWindowLaunchFailure;
    use super::super::app_desktop_main_window_selection_state::AppDesktopMainWindowStagedSelectionSource;
    use super::{
        AppDesktopMainWindowPersistedGcWiiDiagnosticsRecord, AppDesktopMainWindowPersistedLaunchRecord, AppDesktopMainWindowPersistedState,
        build_main_window_state_file_path, build_main_window_state_file_path_with_search_root, load_persisted_main_window_state,
        save_persisted_main_window_state,
    };
    use crate::{
        AppDesktopGbaConsoleLaunchPlan, AppDesktopGbaLaunchPlan, AppDesktopGbaRenderOutputKind, AppDesktopGcWiiDiscDiagnosticsOptions,
        AppDesktopGcWiiDiscDiagnosticsPlan, build_gc_wii_disc_diagnostics_plan,
    };

    #[test]
    fn build_main_window_state_file_path_targets_the_workspace_target_directory() {
        let temporary_repository_root = create_temporary_repository_layout("state-file-path");
        let nested_working_directory = temporary_repository_root.join("dolrus").join("source");

        let state_file_path = build_main_window_state_file_path(&nested_working_directory).unwrap();

        assert_eq!(
            state_file_path,
            temporary_repository_root
                .join("dolrus")
                .join("target")
                .join("app-desktop-main-window-state.json")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_main_window_state_file_path_falls_back_to_the_executable_repo_root() {
        let temporary_repository_root = create_temporary_repository_layout("state-file-path-fallback");
        let isolated_working_directory = temporary_repository_root
            .parent()
            .unwrap()
            .join("dolrus-app-desktop-persistence-outside-repo");

        fs::create_dir_all(&isolated_working_directory).unwrap();

        let state_file_path = build_main_window_state_file_path_with_search_root(
            &isolated_working_directory,
            Some(
                temporary_repository_root
                    .join("dolrus")
                    .join("target")
                    .join("debug")
                    .as_path(),
            ),
        )
        .unwrap();

        assert_eq!(
            state_file_path,
            temporary_repository_root
                .join("dolrus")
                .join("target")
                .join("app-desktop-main-window-state.json")
        );

        fs::remove_dir_all(&isolated_working_directory).unwrap();
        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn save_and_load_persisted_main_window_state_round_trip_repo_and_direct_selections() {
        let temporary_repository_root = create_temporary_repository_layout("state-round-trip");
        let state_file_path = temporary_repository_root
            .join("dolrus")
            .join("target")
            .join("app-desktop-main-window-state.json");
        let persisted_state = AppDesktopMainWindowPersistedState {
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
            active_staged_selection_source: Some(AppDesktopMainWindowStagedSelectionSource::PickedFiles),
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewer,
            use_repo_gba_bios: true,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection {
                selected_disc_file_path: Some(temporary_repository_root.join("discs").join("Mario Galaxy.iso")),
                selected_gamecube_ipl_file_path: Some(temporary_repository_root.join("bios").join("gc-ipl.bin")),
                maximum_apploader_callback_instruction_count: 144,
                main_dol_instruction_count: 27,
                main_dol_trace_instruction_count: 5,
                main_dol_read_capture_limit: 9,
                main_dol_write_capture_limit: 7,
                main_dol_capture_address_range: Some((0x8000_3204, 0x8000_3214)),
                wii_common_keys: vec![(0, [0x11; 16]), (1, [0x42; 16])],
            },
            last_successful_launch_record: Some(AppDesktopMainWindowPersistedLaunchRecord {
                launch_plan: build_test_launch_plan(&temporary_repository_root),
                headless_output: "Published frames: 2.".to_owned(),
                opened_html_viewer_file_path: Some(
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gba-session.html"),
                ),
                html_viewer_open_error_message: None,
            }),
            last_launch_failure: Some(AppDesktopMainWindowLaunchFailure::new(
                "headless bridge failed",
                vec![
                    temporary_repository_root
                        .join("game_library")
                        .join("gba")
                        .join("Golden Sun.gba"),
                ],
                Some(build_test_launch_plan(&temporary_repository_root)),
            )),
            last_successful_gc_wii_diagnostics_record: Some(AppDesktopMainWindowPersistedGcWiiDiagnosticsRecord {
                diagnostics_plan: build_gc_wii_diagnostics_plan(&temporary_repository_root),
                headless_output: "Dolrus headless GC/Wii disc diagnostics bundle completed.".to_owned(),
            }),
        };

        save_persisted_main_window_state(&state_file_path, &persisted_state).unwrap();
        let loaded_state = load_persisted_main_window_state(&state_file_path)
            .unwrap()
            .unwrap();

        assert_eq!(loaded_state, persisted_state);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn save_persisted_main_window_state_removes_the_file_for_empty_state() {
        let temporary_repository_root = create_temporary_repository_layout("state-clear");
        let state_file_path = temporary_repository_root
            .join("dolrus")
            .join("target")
            .join("app-desktop-main-window-state.json");
        let persisted_state = AppDesktopMainWindowPersistedState {
            selected_repo_rom_file_paths: vec![
                temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .join("Golden Sun.gba"),
            ],
            selected_direct_rom_file_paths: Vec::new(),
            active_staged_selection_source: Some(AppDesktopMainWindowStagedSelectionSource::RepoSelection),
            preferred_render_output_kind: AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture,
            use_repo_gba_bios: false,
            gc_wii_diagnostics_selection: AppDesktopMainWindowPersistedGcWiiDiagnosticsSelection::default(),
            last_successful_launch_record: None,
            last_launch_failure: None,
            last_successful_gc_wii_diagnostics_record: None,
        };

        save_persisted_main_window_state(&state_file_path, &persisted_state).unwrap();
        save_persisted_main_window_state(&state_file_path, &AppDesktopMainWindowPersistedState::default()).unwrap();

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
        fs::create_dir_all(
            temporary_repository_root
                .join("dolrus")
                .join("target")
                .join("debug"),
        )
        .unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();

        temporary_repository_root
    }

    fn build_test_launch_plan(temporary_repository_root: &Path) -> AppDesktopGbaLaunchPlan {
        AppDesktopGbaLaunchPlan {
            console_launch_plans: vec![AppDesktopGbaConsoleLaunchPlan {
                console_index: 0,
                bios_file_path: Some(
                    temporary_repository_root
                        .join("game_library")
                        .join("gba_bios.bin"),
                ),
                cartridge_rom_file_path: temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .join("Golden Sun.gba"),
                cartridge_save_file_path: None,
                cartridge_save_output_file_path: temporary_repository_root
                    .join("game_library")
                    .join("gba")
                    .join("Golden Sun.sav"),
            }],
            render_output_kind: AppDesktopGbaRenderOutputKind::BitmapCapture,
            render_output_file_path: temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.bmp"),
            bitmap_output_file_path: None,
        }
    }

    fn build_gc_wii_diagnostics_plan(temporary_repository_root: &Path) -> AppDesktopGcWiiDiscDiagnosticsPlan {
        build_gc_wii_disc_diagnostics_plan(
            &temporary_repository_root.join("dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(temporary_repository_root.join("discs").join("Mario Galaxy.iso"))
                .with_diagnostics_directory_path(
                    temporary_repository_root
                        .join("captures")
                        .join("app-desktop-gc-wii-disc-diagnostics"),
                )
                .with_main_dol_instruction_count(18),
        )
        .unwrap()
    }
}
