use std::path::Path;

use common_errors::DolrusError;

use crate::AppDesktopGcWiiDiscDiagnosticsPlan;
use crate::app_desktop_gc_wii_headless_bridge::{
    execute_gc_wii_disc_boot_state_through_headless_bridge, execute_gc_wii_disc_inspection_through_headless_bridge,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AppDesktopMainWindowGcWiiDirectExecutionKind {
    Inspection,
    BootState,
}

impl AppDesktopMainWindowGcWiiDirectExecutionKind {
    pub(crate) const fn pending_status_line(self) -> &'static str {
        match self {
            Self::Inspection => "Running GC/Wii inspection through app-headless...",
            Self::BootState => "Running GC/Wii boot-state capture through app-headless...",
        }
    }

    pub(crate) const fn pending_output_message(self) -> &'static str {
        match self {
            Self::Inspection => "Running GC/Wii inspection...",
            Self::BootState => "Running GC/Wii boot-state capture...",
        }
    }

    pub(crate) const fn output_source_label(self) -> &'static str {
        match self {
            Self::Inspection => "Latest output source: GC/Wii direct inspection.",
            Self::BootState => "Latest output source: GC/Wii direct boot-state capture.",
        }
    }

    pub(crate) const fn missing_selection_error(self) -> &'static str {
        match self {
            Self::Inspection => "Pick a GC/Wii disc file before running inspection.",
            Self::BootState => "Pick a GC/Wii disc file before running boot-state capture.",
        }
    }

    pub(crate) const fn worker_disconnect_error(self) -> &'static str {
        match self {
            Self::Inspection => "The native main window lost its background GC/Wii inspection worker.",
            Self::BootState => "The native main window lost its background GC/Wii boot-state worker.",
        }
    }
}

pub(crate) fn execute_gc_wii_disc_direct_plan_for_native_main_window(
    working_directory: &Path,
    diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    direct_execution_kind: AppDesktopMainWindowGcWiiDirectExecutionKind,
) -> Result<String, DolrusError> {
    execute_gc_wii_disc_direct_plan_for_native_main_window_with_executor(
        working_directory,
        diagnostics_plan,
        direct_execution_kind,
        |working_directory, diagnostics_plan, direct_execution_kind| match direct_execution_kind {
            AppDesktopMainWindowGcWiiDirectExecutionKind::Inspection => {
                execute_gc_wii_disc_inspection_through_headless_bridge(working_directory, diagnostics_plan)
            }
            AppDesktopMainWindowGcWiiDirectExecutionKind::BootState => {
                execute_gc_wii_disc_boot_state_through_headless_bridge(working_directory, diagnostics_plan)
            }
        },
    )
}

pub(crate) fn execute_gc_wii_disc_direct_plan_for_native_main_window_with_executor<DirectExecutionExecutor>(
    working_directory: &Path,
    diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    direct_execution_kind: AppDesktopMainWindowGcWiiDirectExecutionKind,
    direct_execution_executor: DirectExecutionExecutor,
) -> Result<String, DolrusError>
where
    DirectExecutionExecutor: FnOnce(&Path, &AppDesktopGcWiiDiscDiagnosticsPlan, AppDesktopMainWindowGcWiiDirectExecutionKind) -> Result<String, DolrusError>,
{
    direct_execution_executor(working_directory, &diagnostics_plan, direct_execution_kind)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{AppDesktopMainWindowGcWiiDirectExecutionKind, execute_gc_wii_disc_direct_plan_for_native_main_window_with_executor};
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
                Ok("Dolrus headless GC/Wii disc inspection completed.".to_owned())
            },
        )
        .unwrap();

        assert_eq!(direct_execution_output, "Dolrus headless GC/Wii disc inspection completed.");
    }

    #[test]
    fn execute_gc_wii_disc_direct_plan_for_native_main_window_returns_the_direct_boot_state_output() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso")).with_game_library_gc_wii_disc_query("Mario Galaxy.iso"),
        )
        .unwrap();

        let direct_execution_output = execute_gc_wii_disc_direct_plan_for_native_main_window_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            diagnostics_plan.clone(),
            AppDesktopMainWindowGcWiiDirectExecutionKind::BootState,
            |working_directory, received_diagnostics_plan, direct_execution_kind| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_diagnostics_plan, &diagnostics_plan);
                assert_eq!(direct_execution_kind, AppDesktopMainWindowGcWiiDirectExecutionKind::BootState);
                Ok("Dolrus headless GC/Wii disc boot-state capture completed.".to_owned())
            },
        )
        .unwrap();

        assert_eq!(direct_execution_output, "Dolrus headless GC/Wii disc boot-state capture completed.");
    }
}
