use std::path::Path;

use common_errors::DolrusError;

use super::result_data::AppDesktopMainWindowGcWiiDiagnosticsResult;
use super::result_restore::restore_gc_wii_disc_diagnostics_result_from_plan_and_output;
use crate::{
    AppDesktopGcWiiDiscDiagnosticsOptions, AppDesktopGcWiiDiscDiagnosticsPlan, build_gc_wii_disc_diagnostics_plan,
    execute_gc_wii_disc_diagnostics_through_headless_bridge,
};

pub(crate) fn execute_gc_wii_disc_diagnostics_for_native_main_window(
    working_directory: &Path,
    diagnostics_options: AppDesktopGcWiiDiscDiagnosticsOptions,
) -> Result<AppDesktopMainWindowGcWiiDiagnosticsResult, DolrusError> {
    execute_gc_wii_disc_diagnostics_for_native_main_window_with_executor(
        working_directory,
        diagnostics_options,
        execute_gc_wii_disc_diagnostics_through_headless_bridge,
    )
}

pub(crate) fn execute_gc_wii_disc_diagnostics_for_native_main_window_with_executor<DiagnosticsExecutor>(
    working_directory: &Path,
    diagnostics_options: AppDesktopGcWiiDiscDiagnosticsOptions,
    diagnostics_executor: DiagnosticsExecutor,
) -> Result<AppDesktopMainWindowGcWiiDiagnosticsResult, DolrusError>
where
    DiagnosticsExecutor: FnOnce(&Path, &AppDesktopGcWiiDiscDiagnosticsPlan) -> Result<String, DolrusError>,
{
    let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(working_directory, &diagnostics_options)?;
    execute_gc_wii_disc_diagnostics_plan_for_native_main_window_with_executor(working_directory, diagnostics_plan, diagnostics_executor)
}

pub(crate) fn execute_gc_wii_disc_diagnostics_plan_for_native_main_window(
    working_directory: &Path,
    diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
) -> Result<AppDesktopMainWindowGcWiiDiagnosticsResult, DolrusError> {
    execute_gc_wii_disc_diagnostics_plan_for_native_main_window_with_executor(
        working_directory,
        diagnostics_plan,
        execute_gc_wii_disc_diagnostics_through_headless_bridge,
    )
}

pub(crate) fn execute_gc_wii_disc_diagnostics_plan_for_native_main_window_with_executor<DiagnosticsExecutor>(
    working_directory: &Path,
    diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    diagnostics_executor: DiagnosticsExecutor,
) -> Result<AppDesktopMainWindowGcWiiDiagnosticsResult, DolrusError>
where
    DiagnosticsExecutor: FnOnce(&Path, &AppDesktopGcWiiDiscDiagnosticsPlan) -> Result<String, DolrusError>,
{
    let headless_output = diagnostics_executor(working_directory, &diagnostics_plan)?;
    restore_gc_wii_disc_diagnostics_result_from_plan_and_output(working_directory, diagnostics_plan, headless_output)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::super::test_support::{create_temporary_diagnostics_directory, write_diagnostics_bundle};
    use super::{
        execute_gc_wii_disc_diagnostics_for_native_main_window_with_executor, execute_gc_wii_disc_diagnostics_plan_for_native_main_window_with_executor,
    };
    use crate::{AppDesktopGcWiiDiscDiagnosticsOptions, build_gc_wii_disc_diagnostics_plan};

    #[test]
    fn execute_gc_wii_disc_diagnostics_for_native_main_window_loads_the_manifest_back_into_a_structured_result() {
        let temporary_directory = create_temporary_diagnostics_directory("native-main-window-result");
        let diagnostics_directory_path = temporary_directory.join("captures");
        let diagnostics_options = AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Wind Waker.gcm"))
            .with_gamecube_ipl_file_path(PathBuf::from("C:/roms/gc-ipl.bin"))
            .with_diagnostics_directory_path(diagnostics_directory_path.clone())
            .with_main_dol_instruction_count(18);

        let diagnostics_result = execute_gc_wii_disc_diagnostics_for_native_main_window_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            diagnostics_options,
            |_working_directory, diagnostics_plan| {
                write_diagnostics_bundle(diagnostics_plan.diagnostics_directory_path(), "GameCube", "GZLE01", "The Wind Waker");
                Ok("Dolrus headless GC/Wii disc diagnostics bundle completed.".to_owned())
            },
        )
        .unwrap();

        assert_eq!(diagnostics_result.diagnostics_summary.console_name(), "GameCube");
        assert_eq!(diagnostics_result.diagnostics_summary.disc_id(), "GZLE01");
        assert_eq!(diagnostics_result.diagnostics_summary.game_title(), "The Wind Waker");
        assert_eq!(diagnostics_result.headless_output, "Dolrus headless GC/Wii disc diagnostics bundle completed.");
        assert_eq!(
            diagnostics_result
                .diagnostics_manifest
                .main_dol_instruction_count,
            18
        );
        assert_eq!(
            diagnostics_result.diagnostics_plan.gamecube_ipl_file_path(),
            Some(Path::new("C:/roms/gc-ipl.bin"))
        );
        assert!(
            diagnostics_result
                .formatted_output
                .contains("Dolrus desktop GC/Wii diagnostics completed.")
        );
        assert!(
            diagnostics_result
                .formatted_output
                .contains("copy-ready-command label=headless-launch")
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn execute_gc_wii_disc_diagnostics_plan_for_native_main_window_reuses_the_provided_plan() {
        let temporary_directory = create_temporary_diagnostics_directory("native-main-window-plan-rerun");
        let diagnostics_directory_path = temporary_directory.join("captures");
        let diagnostics_plan = AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso"))
            .with_diagnostics_directory_path(diagnostics_directory_path.clone())
            .with_main_dol_instruction_count(27)
            .with_main_dol_trace_instruction_count(5);
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(Path::new("C:/Projects/Dolrus/dolrus"), &diagnostics_plan).unwrap();

        let diagnostics_result = execute_gc_wii_disc_diagnostics_plan_for_native_main_window_with_executor(
            Path::new("C:/Projects/Dolrus/dolrus"),
            diagnostics_plan.clone(),
            |_working_directory, rerun_plan| {
                assert_eq!(rerun_plan, &diagnostics_plan);
                write_diagnostics_bundle(rerun_plan.diagnostics_directory_path(), "Wii", "RMGE01", "Mario Galaxy");
                Ok("Dolrus headless GC/Wii disc diagnostics bundle reran.".to_owned())
            },
        )
        .unwrap();

        assert_eq!(diagnostics_result.diagnostics_plan, diagnostics_plan);
        assert_eq!(diagnostics_result.diagnostics_summary.console_name(), "Wii");
        assert_eq!(diagnostics_result.diagnostics_summary.disc_id(), "RMGE01");
        assert_eq!(diagnostics_result.headless_output, "Dolrus headless GC/Wii disc diagnostics bundle reran.");
        assert!(
            diagnostics_result
                .formatted_output
                .contains("copy-ready-command label=desktop-retry")
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }
}
