use std::path::{Path, PathBuf};

use common_errors::DolrusError;

use super::app_desktop_main_window_gc_wii_direct_output_formatter::format_gc_wii_direct_execution_output;
use crate::AppDesktopGcWiiDiscDiagnosticsPlan;
use crate::app_desktop_gc_wii_headless_bridge::{
    execute_gc_wii_disc_boot_state_through_headless_bridge, execute_gc_wii_disc_inspection_through_headless_bridge,
    execute_gc_wii_disc_main_dol_step_through_headless_bridge,
};
use crate::app_desktop_gc_wii_path_recovery::normalize_gc_wii_directory_path;
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};

const DIRECT_BOOT_STATE_ARTIFACT_FILE_NAME: &str = "direct-boot-state.json";
const DIRECT_MAIN_DOL_STEP_ARTIFACT_FILE_NAME: &str = "direct-main-dol-step.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AppDesktopMainWindowGcWiiDirectArtifactKind {
    BootState,
    MainDolStep,
}

impl AppDesktopMainWindowGcWiiDirectArtifactKind {
    pub(crate) const fn file_name(self) -> &'static str {
        match self {
            Self::BootState => DIRECT_BOOT_STATE_ARTIFACT_FILE_NAME,
            Self::MainDolStep => DIRECT_MAIN_DOL_STEP_ARTIFACT_FILE_NAME,
        }
    }

    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::BootState => "Direct Boot State Artifact",
            Self::MainDolStep => "Direct Main-DOL Artifact",
        }
    }

    pub(crate) const fn open_description(self) -> &'static str {
        match self {
            Self::BootState => {
                "Open the JSON launch-capture artifact written by the latest direct GC/Wii boot-state action without replacing the shared diagnostics bundle."
            }
            Self::MainDolStep => {
                "Open the JSON launch-capture artifact written by the latest direct GC/Wii main-DOL step action without replacing the shared diagnostics bundle."
            }
        }
    }

    pub(crate) const fn missing_error(self) -> &'static str {
        match self {
            Self::BootState => {
                "app-desktop could not open the GC/Wii direct boot-state artifact because no successful direct boot-state capture is available yet."
            }
            Self::MainDolStep => "app-desktop could not open the GC/Wii direct main-DOL artifact because no successful direct main-DOL step is available yet.",
        }
    }

    pub(crate) const fn open_error_prefix(self) -> &'static str {
        match self {
            Self::BootState => "app-desktop could not open the GC/Wii direct boot-state artifact",
            Self::MainDolStep => "app-desktop could not open the GC/Wii direct main-DOL artifact",
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::BootState => "direct boot-state artifact",
            Self::MainDolStep => "direct main-DOL artifact",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AppDesktopMainWindowGcWiiDirectExecutionKind {
    Inspection,
    BootState,
    MainDolStep,
}

impl AppDesktopMainWindowGcWiiDirectExecutionKind {
    pub(crate) const fn pending_status_line(self) -> &'static str {
        match self {
            Self::Inspection => "Running GC/Wii inspection through app-headless...",
            Self::BootState => "Running GC/Wii boot-state capture through app-headless...",
            Self::MainDolStep => "Running GC/Wii main-DOL step through app-headless...",
        }
    }

    pub(crate) const fn pending_output_message(self) -> &'static str {
        match self {
            Self::Inspection => "Running GC/Wii inspection...",
            Self::BootState => "Running GC/Wii boot-state capture...",
            Self::MainDolStep => "Running GC/Wii main-DOL step...",
        }
    }

    pub(crate) const fn output_source_label(self) -> &'static str {
        match self {
            Self::Inspection => "Latest output source: GC/Wii direct inspection.",
            Self::BootState => "Latest output source: GC/Wii direct boot-state capture.",
            Self::MainDolStep => "Latest output source: GC/Wii direct main-DOL step.",
        }
    }

    pub(crate) const fn missing_selection_error(self) -> &'static str {
        match self {
            Self::Inspection => "Pick a GC/Wii disc file before running inspection.",
            Self::BootState => "Pick a GC/Wii disc file before running boot-state capture.",
            Self::MainDolStep => "Pick a GC/Wii disc file before running main-DOL step.",
        }
    }

    pub(crate) const fn worker_disconnect_error(self) -> &'static str {
        match self {
            Self::Inspection => "The native main window lost its background GC/Wii inspection worker.",
            Self::BootState => "The native main window lost its background GC/Wii boot-state worker.",
            Self::MainDolStep => "The native main window lost its background GC/Wii main-DOL step worker.",
        }
    }

    pub(crate) const fn artifact_kind(self) -> Option<AppDesktopMainWindowGcWiiDirectArtifactKind> {
        match self {
            Self::Inspection => None,
            Self::BootState => Some(AppDesktopMainWindowGcWiiDirectArtifactKind::BootState),
            Self::MainDolStep => Some(AppDesktopMainWindowGcWiiDirectArtifactKind::MainDolStep),
        }
    }

    pub(crate) const fn desktop_completion_heading(self) -> &'static str {
        match self {
            Self::Inspection => "Dolrus desktop GC/Wii direct inspection completed.",
            Self::BootState => "Dolrus desktop GC/Wii direct boot-state capture completed.",
            Self::MainDolStep => "Dolrus desktop GC/Wii direct main-DOL step completed.",
        }
    }

    pub(crate) const fn copy_ready_command_label(self) -> &'static str {
        match self {
            Self::Inspection => "headless-inspect",
            Self::BootState => "headless-boot-state",
            Self::MainDolStep => "headless-main-dol-step",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AppDesktopMainWindowGcWiiDirectExecutionResult {
    pub(crate) headless_output: String,
    pub(crate) formatted_output: String,
    pub(crate) launch_capture_json_file_path: Option<PathBuf>,
}

pub(crate) fn gc_wii_direct_boot_state_artifact_file_path(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
) -> PathBuf {
    gc_wii_direct_artifact_file_path(working_directory, diagnostics_plan, AppDesktopMainWindowGcWiiDirectArtifactKind::BootState)
}

pub(crate) fn gc_wii_direct_main_dol_step_artifact_file_path(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
) -> PathBuf {
    gc_wii_direct_artifact_file_path(working_directory, diagnostics_plan, AppDesktopMainWindowGcWiiDirectArtifactKind::MainDolStep)
}

pub(crate) fn gc_wii_direct_artifact_file_path(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    artifact_kind: AppDesktopMainWindowGcWiiDirectArtifactKind,
) -> PathBuf {
    let repository_root = discover_repository_root(working_directory, current_executable_directory().as_deref());
    let diagnostics_directory_path = normalize_gc_wii_directory_path(diagnostics_plan.diagnostics_directory_path(), repository_root.as_deref());

    diagnostics_directory_path.join(artifact_kind.file_name())
}

pub(crate) fn execute_gc_wii_disc_direct_plan_for_native_main_window(
    working_directory: &Path,
    diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    direct_execution_kind: AppDesktopMainWindowGcWiiDirectExecutionKind,
) -> Result<AppDesktopMainWindowGcWiiDirectExecutionResult, DolrusError> {
    execute_gc_wii_disc_direct_plan_for_native_main_window_with_executor(
        working_directory,
        diagnostics_plan,
        direct_execution_kind,
        |working_directory, diagnostics_plan, direct_execution_kind| match direct_execution_kind {
            AppDesktopMainWindowGcWiiDirectExecutionKind::Inspection => {
                execute_gc_wii_disc_inspection_through_headless_bridge(working_directory, diagnostics_plan).map(|headless_output| {
                    let formatted_output =
                        format_gc_wii_direct_execution_output(working_directory, diagnostics_plan, direct_execution_kind, None, &headless_output);
                    AppDesktopMainWindowGcWiiDirectExecutionResult {
                        headless_output,
                        formatted_output,
                        launch_capture_json_file_path: None,
                    }
                })
            }
            AppDesktopMainWindowGcWiiDirectExecutionKind::BootState => {
                let launch_capture_json_file_path = gc_wii_direct_boot_state_artifact_file_path(working_directory, diagnostics_plan);
                execute_gc_wii_disc_boot_state_through_headless_bridge(working_directory, diagnostics_plan, launch_capture_json_file_path.as_path()).map(
                    |headless_output| {
                        let formatted_output = format_gc_wii_direct_execution_output(
                            working_directory,
                            diagnostics_plan,
                            direct_execution_kind,
                            Some(launch_capture_json_file_path.as_path()),
                            &headless_output,
                        );
                        AppDesktopMainWindowGcWiiDirectExecutionResult {
                            headless_output,
                            formatted_output,
                            launch_capture_json_file_path: Some(launch_capture_json_file_path),
                        }
                    },
                )
            }
            AppDesktopMainWindowGcWiiDirectExecutionKind::MainDolStep => {
                let launch_capture_json_file_path = gc_wii_direct_main_dol_step_artifact_file_path(working_directory, diagnostics_plan);
                execute_gc_wii_disc_main_dol_step_through_headless_bridge(working_directory, diagnostics_plan, launch_capture_json_file_path.as_path()).map(
                    |headless_output| {
                        let formatted_output = format_gc_wii_direct_execution_output(
                            working_directory,
                            diagnostics_plan,
                            direct_execution_kind,
                            Some(launch_capture_json_file_path.as_path()),
                            &headless_output,
                        );
                        AppDesktopMainWindowGcWiiDirectExecutionResult {
                            headless_output,
                            formatted_output,
                            launch_capture_json_file_path: Some(launch_capture_json_file_path),
                        }
                    },
                )
            }
        },
    )
}

pub(crate) fn execute_gc_wii_disc_direct_plan_for_native_main_window_with_executor<DirectExecutionExecutor>(
    working_directory: &Path,
    diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    direct_execution_kind: AppDesktopMainWindowGcWiiDirectExecutionKind,
    direct_execution_executor: DirectExecutionExecutor,
) -> Result<AppDesktopMainWindowGcWiiDirectExecutionResult, DolrusError>
where
    DirectExecutionExecutor: FnOnce(
        &Path,
        &AppDesktopGcWiiDiscDiagnosticsPlan,
        AppDesktopMainWindowGcWiiDirectExecutionKind,
    ) -> Result<AppDesktopMainWindowGcWiiDirectExecutionResult, DolrusError>,
{
    direct_execution_executor(working_directory, &diagnostics_plan, direct_execution_kind)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{
        AppDesktopMainWindowGcWiiDirectExecutionKind, AppDesktopMainWindowGcWiiDirectExecutionResult,
        execute_gc_wii_disc_direct_plan_for_native_main_window_with_executor, gc_wii_direct_boot_state_artifact_file_path,
        gc_wii_direct_main_dol_step_artifact_file_path,
    };
    use crate::{AppDesktopGcWiiDiscDiagnosticsOptions, build_gc_wii_disc_diagnostics_plan};

    #[test]
    fn execute_gc_wii_disc_direct_plan_for_native_main_window_returns_the_direct_inspection_output() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso")).with_game_library_gc_wii_disc_query("Mario Galaxy.iso"),
        )
        .unwrap();

        let direct_execution_output = execute_gc_wii_disc_direct_plan_for_native_main_window_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            diagnostics_plan.clone(),
            AppDesktopMainWindowGcWiiDirectExecutionKind::Inspection,
            |working_directory, received_diagnostics_plan, direct_execution_kind| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_diagnostics_plan, &diagnostics_plan);
                assert_eq!(direct_execution_kind, AppDesktopMainWindowGcWiiDirectExecutionKind::Inspection);
                Ok(AppDesktopMainWindowGcWiiDirectExecutionResult {
                    headless_output: "Dolrus headless GC/Wii disc inspection completed.".to_owned(),
                    formatted_output: "Dolrus desktop GC/Wii direct inspection completed.".to_owned(),
                    launch_capture_json_file_path: None,
                })
            },
        )
        .unwrap();

        assert_eq!(
            direct_execution_output,
            AppDesktopMainWindowGcWiiDirectExecutionResult {
                headless_output: "Dolrus headless GC/Wii disc inspection completed.".to_owned(),
                formatted_output: "Dolrus desktop GC/Wii direct inspection completed.".to_owned(),
                launch_capture_json_file_path: None,
            }
        );
    }

    #[test]
    fn execute_gc_wii_disc_direct_plan_for_native_main_window_returns_the_direct_boot_state_output_and_artifact_path() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso")).with_game_library_gc_wii_disc_query("Mario Galaxy.iso"),
        )
        .unwrap();
        let expected_artifact_file_path = gc_wii_direct_boot_state_artifact_file_path(Path::new("C:/Projects/Dolrus/dolrus"), &diagnostics_plan);

        let direct_execution_output = execute_gc_wii_disc_direct_plan_for_native_main_window_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            diagnostics_plan.clone(),
            AppDesktopMainWindowGcWiiDirectExecutionKind::BootState,
            |working_directory, received_diagnostics_plan, direct_execution_kind| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_diagnostics_plan, &diagnostics_plan);
                assert_eq!(direct_execution_kind, AppDesktopMainWindowGcWiiDirectExecutionKind::BootState);
                Ok(AppDesktopMainWindowGcWiiDirectExecutionResult {
                    headless_output: "Dolrus headless GC/Wii disc boot-state capture completed.".to_owned(),
                    formatted_output: "Dolrus desktop GC/Wii direct boot-state capture completed.".to_owned(),
                    launch_capture_json_file_path: Some(expected_artifact_file_path.clone()),
                })
            },
        )
        .unwrap();

        assert_eq!(
            direct_execution_output,
            AppDesktopMainWindowGcWiiDirectExecutionResult {
                headless_output: "Dolrus headless GC/Wii disc boot-state capture completed.".to_owned(),
                formatted_output: "Dolrus desktop GC/Wii direct boot-state capture completed.".to_owned(),
                launch_capture_json_file_path: Some(expected_artifact_file_path),
            }
        );
    }

    #[test]
    fn execute_gc_wii_disc_direct_plan_for_native_main_window_returns_the_direct_main_dol_output_and_artifact_path() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso")).with_game_library_gc_wii_disc_query("Mario Galaxy.iso"),
        )
        .unwrap();
        let expected_artifact_file_path = gc_wii_direct_main_dol_step_artifact_file_path(Path::new("C:/Projects/Dolrus/dolrus"), &diagnostics_plan);

        let direct_execution_output = execute_gc_wii_disc_direct_plan_for_native_main_window_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            diagnostics_plan.clone(),
            AppDesktopMainWindowGcWiiDirectExecutionKind::MainDolStep,
            |working_directory, received_diagnostics_plan, direct_execution_kind| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_diagnostics_plan, &diagnostics_plan);
                assert_eq!(direct_execution_kind, AppDesktopMainWindowGcWiiDirectExecutionKind::MainDolStep);
                Ok(AppDesktopMainWindowGcWiiDirectExecutionResult {
                    headless_output: "Dolrus headless GC/Wii disc main-DOL step completed.".to_owned(),
                    formatted_output: "Dolrus desktop GC/Wii direct main-DOL step completed.".to_owned(),
                    launch_capture_json_file_path: Some(expected_artifact_file_path.clone()),
                })
            },
        )
        .unwrap();

        assert_eq!(
            direct_execution_output,
            AppDesktopMainWindowGcWiiDirectExecutionResult {
                headless_output: "Dolrus headless GC/Wii disc main-DOL step completed.".to_owned(),
                formatted_output: "Dolrus desktop GC/Wii direct main-DOL step completed.".to_owned(),
                launch_capture_json_file_path: Some(expected_artifact_file_path),
            }
        );
    }
}
