use std::path::Path;

use common_errors::DolrusError;

use crate::AppDesktopGcWiiDiscDiagnosticsPlan;
use crate::app_desktop_gc_wii_headless_bridge::execute_gc_wii_disc_inspection_through_headless_bridge;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AppDesktopMainWindowGcWiiDirectExecutionKind {
    Inspect,
}

impl AppDesktopMainWindowGcWiiDirectExecutionKind {
    pub(crate) const fn pending_status_line(self) -> &'static str {
        match self {
            Self::Inspect => "Running GC/Wii inspection through app-headless...",
        }
    }

    pub(crate) const fn pending_output_message(self) -> &'static str {
        match self {
            Self::Inspect => "Running GC/Wii inspection...",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AppDesktopMainWindowGcWiiDirectExecutionOutput {
    pub(crate) kind: AppDesktopMainWindowGcWiiDirectExecutionKind,
    pub(crate) formatted_output: String,
}

pub(crate) fn execute_gc_wii_disc_inspection_plan_for_native_main_window(
    working_directory: &Path,
    diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
) -> Result<AppDesktopMainWindowGcWiiDirectExecutionOutput, DolrusError> {
    execute_gc_wii_disc_inspection_plan_for_native_main_window_with_executor(
        working_directory,
        diagnostics_plan,
        execute_gc_wii_disc_inspection_through_headless_bridge,
    )
}

pub(crate) fn execute_gc_wii_disc_inspection_plan_for_native_main_window_with_executor<InspectionExecutor>(
    working_directory: &Path,
    diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    inspection_executor: InspectionExecutor,
) -> Result<AppDesktopMainWindowGcWiiDirectExecutionOutput, DolrusError>
where
    InspectionExecutor: FnOnce(&Path, &AppDesktopGcWiiDiscDiagnosticsPlan) -> Result<String, DolrusError>,
{
    let headless_output = inspection_executor(working_directory, &diagnostics_plan)?;

    Ok(AppDesktopMainWindowGcWiiDirectExecutionOutput {
        kind: AppDesktopMainWindowGcWiiDirectExecutionKind::Inspect,
        formatted_output: headless_output,
    })
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{AppDesktopMainWindowGcWiiDirectExecutionKind, execute_gc_wii_disc_inspection_plan_for_native_main_window_with_executor};
    use crate::{AppDesktopGcWiiDiscDiagnosticsOptions, build_gc_wii_disc_diagnostics_plan};

    #[test]
    fn execute_gc_wii_disc_inspection_plan_for_native_main_window_returns_the_direct_inspection_output() {
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            Path::new("C:/Projects/Dolrus/dolrus"),
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso")).with_game_library_gc_wii_disc_query("Mario Galaxy.iso"),
        )
        .unwrap();

        let direct_execution_output = execute_gc_wii_disc_inspection_plan_for_native_main_window_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            diagnostics_plan.clone(),
            |working_directory, received_diagnostics_plan| {
                assert_eq!(working_directory, Path::new("C:/Projects/Dolrus/dolrus"));
                assert_eq!(received_diagnostics_plan, &diagnostics_plan);
                Ok("Dolrus headless GC/Wii disc inspection completed.".to_owned())
            },
        )
        .unwrap();

        assert_eq!(direct_execution_output.kind, AppDesktopMainWindowGcWiiDirectExecutionKind::Inspect);
        assert_eq!(direct_execution_output.formatted_output, "Dolrus headless GC/Wii disc inspection completed.");
    }
}
