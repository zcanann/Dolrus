use std::path::Path;

use common_errors::DolrusError;
use common_filesystem::GcWiiDiscDiagnosticsManifest;

use crate::{
    AppDesktopGcWiiDiscDiagnosticsOptions, AppDesktopGcWiiDiscDiagnosticsPlan, AppDesktopGcWiiDiscDiagnosticsSummary, build_gc_wii_disc_diagnostics_plan,
    execute_gc_wii_disc_diagnostics_through_headless_bridge, format_gc_wii_disc_diagnostics_execution, load_gc_wii_disc_diagnostics_manifest_for_plan,
    load_gc_wii_disc_diagnostics_summary,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AppDesktopMainWindowGcWiiDiagnosticsResult {
    pub(crate) diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    pub(crate) diagnostics_manifest: GcWiiDiscDiagnosticsManifest,
    pub(crate) diagnostics_summary: AppDesktopGcWiiDiscDiagnosticsSummary,
    pub(crate) headless_output: String,
    pub(crate) formatted_output: String,
}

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

pub(crate) fn restore_gc_wii_disc_diagnostics_result_from_plan_and_output(
    working_directory: &Path,
    diagnostics_plan: AppDesktopGcWiiDiscDiagnosticsPlan,
    headless_output: String,
) -> Result<AppDesktopMainWindowGcWiiDiagnosticsResult, DolrusError> {
    let diagnostics_manifest = load_gc_wii_disc_diagnostics_manifest_for_plan(working_directory, &diagnostics_plan)?;
    let diagnostics_plan = if diagnostics_manifest.diagnostics_directory_path() != diagnostics_plan.diagnostics_directory_path() {
        diagnostics_plan.with_restored_diagnostics_directory_path(diagnostics_manifest.diagnostics_directory_path().to_path_buf())
    } else {
        diagnostics_plan
    };
    let diagnostics_summary = load_gc_wii_disc_diagnostics_summary(&diagnostics_manifest)?;
    let formatted_output = format_gc_wii_disc_diagnostics_execution(&diagnostics_plan, &diagnostics_manifest, &diagnostics_summary, &headless_output);

    Ok(AppDesktopMainWindowGcWiiDiagnosticsResult {
        diagnostics_plan,
        diagnostics_manifest,
        diagnostics_summary,
        headless_output,
        formatted_output,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use common_filesystem::GcWiiDiscDiagnosticsManifest;

    use super::{
        execute_gc_wii_disc_diagnostics_for_native_main_window_with_executor, execute_gc_wii_disc_diagnostics_plan_for_native_main_window_with_executor,
        restore_gc_wii_disc_diagnostics_result_from_plan_and_output,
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
    fn restore_gc_wii_disc_diagnostics_result_from_plan_and_output_reloads_the_bundle_from_disk() {
        let temporary_directory = create_temporary_diagnostics_directory("restore-native-main-window-result");
        let diagnostics_directory_path = temporary_directory.join("captures");
        write_diagnostics_bundle(&diagnostics_directory_path, "Wii", "RMGE01", "Mario Galaxy");
        let diagnostics_plan = AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("C:/roms/Mario Galaxy.iso"))
            .with_diagnostics_directory_path(diagnostics_directory_path.clone())
            .with_main_dol_instruction_count(18);
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(Path::new("C:/Projects/Dolrus/dolrus"), &diagnostics_plan).unwrap();

        let diagnostics_result = restore_gc_wii_disc_diagnostics_result_from_plan_and_output(
            Path::new("C:/Projects/Dolrus/dolrus"),
            diagnostics_plan,
            "Dolrus headless GC/Wii disc diagnostics bundle completed.".to_owned(),
        )
        .unwrap();

        assert_eq!(diagnostics_result.diagnostics_summary.console_name(), "Wii");
        assert_eq!(diagnostics_result.diagnostics_summary.disc_id(), "RMGE01");
        assert_eq!(diagnostics_result.diagnostics_summary.game_title(), "Mario Galaxy");
        assert!(
            diagnostics_result
                .formatted_output
                .contains("copy-ready-command label=headless-launch")
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn restore_gc_wii_disc_diagnostics_result_from_plan_and_output_recovers_from_a_drifted_default_bundle_path() {
        let temporary_repository_root = create_temporary_repository_layout("restore-drifted-default-bundle");
        let working_directory = temporary_repository_root.join("dolrus");
        let diagnostics_directory_path = temporary_repository_root
            .join("captures")
            .join("app-desktop-gc-wii-disc-diagnostics");
        write_diagnostics_bundle_with_manifest(
            &diagnostics_directory_path,
            "X:/old-root/discs/Mario Galaxy.iso",
            "X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics",
            "Wii",
            "RMGE01",
            "Mario Galaxy",
        );
        let diagnostics_plan = AppDesktopGcWiiDiscDiagnosticsOptions::new(temporary_repository_root.join("discs").join("Mario Galaxy.iso"))
            .with_diagnostics_directory_path(PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics"))
            .with_main_dol_instruction_count(18);
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(&working_directory, &diagnostics_plan).unwrap();

        let diagnostics_result = restore_gc_wii_disc_diagnostics_result_from_plan_and_output(
            &working_directory,
            diagnostics_plan,
            "Dolrus headless GC/Wii disc diagnostics bundle completed.".to_owned(),
        )
        .unwrap();

        assert_eq!(diagnostics_result.diagnostics_summary.console_name(), "Wii");
        assert_eq!(
            diagnostics_result.diagnostics_plan.diagnostics_directory_path(),
            diagnostics_directory_path.as_path()
        );
        assert_eq!(
            diagnostics_result
                .diagnostics_manifest
                .diagnostics_directory_path(),
            diagnostics_directory_path.as_path()
        );
        assert!(
            diagnostics_result
                .formatted_output
                .contains(&format!("diagnostics-directory path={}", diagnostics_directory_path.display()))
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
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

    fn write_diagnostics_bundle(
        diagnostics_directory_path: &Path,
        console_name: &str,
        disc_id: &str,
        game_title: &str,
    ) {
        write_diagnostics_bundle_with_manifest(
            diagnostics_directory_path,
            "C:/roms/disc.iso",
            &diagnostics_directory_path.display().to_string(),
            console_name,
            disc_id,
            game_title,
        );
    }

    fn write_diagnostics_bundle_with_manifest(
        diagnostics_directory_path: &Path,
        disc_file_path: &str,
        manifest_diagnostics_directory_path: &str,
        console_name: &str,
        disc_id: &str,
        game_title: &str,
    ) {
        fs::create_dir_all(diagnostics_directory_path).unwrap();
        let inspection_json_file_path = diagnostics_directory_path.join("inspection.json");
        let boot_state_json_file_path = diagnostics_directory_path.join("boot-state.json");
        let main_dol_step_json_file_path = diagnostics_directory_path.join("main-dol-step.json");

        fs::write(
            &inspection_json_file_path,
            format!(
                r#"{{
  "consoleName": "{console_name}",
  "header": {{
    "discId": "{disc_id}",
    "gameTitle": "{game_title}"
  }}
}}"#
            ),
        )
        .unwrap();
        fs::write(
            &boot_state_json_file_path,
            r#"{
  "launch": {
    "programCounterHex": "0x80003100"
  }
}"#,
        )
        .unwrap();
        fs::write(
            &main_dol_step_json_file_path,
            r#"{
  "launch": {
    "runOutcome": {
      "stopReason": "reached instruction limit"
    }
  }
}"#,
        )
        .unwrap();

        let manifest = GcWiiDiscDiagnosticsManifest {
            capture_format_version: 1,
            disc_file_path: disc_file_path.to_owned(),
            diagnostics_directory_path: manifest_diagnostics_directory_path.to_owned(),
            gamecube_ipl_file_path: None,
            maximum_apploader_callback_instruction_count: 0x100,
            main_dol_instruction_count: 18,
            main_dol_trace_instruction_count: 0,
            main_dol_read_capture_limit: 0,
            main_dol_write_capture_limit: 0,
            main_dol_capture_address_range_start_hex: None,
            main_dol_capture_address_range_end_exclusive_hex: None,
            wii_common_key_indexes: Vec::new(),
            inspection_json_file_path: "inspection.json".to_owned(),
            boot_state_json_file_path: "boot-state.json".to_owned(),
            main_dol_step_json_file_path: "main-dol-step.json".to_owned(),
        };
        let manifest_json_file_path = GcWiiDiscDiagnosticsManifest::manifest_json_file_path(diagnostics_directory_path);
        fs::write(&manifest_json_file_path, serde_json::to_string_pretty(&manifest).unwrap()).unwrap();
    }

    fn create_temporary_diagnostics_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!(
            "dolrus-app-desktop-native-gc-wii-diagnostics-{test_name}-{}-{unique_suffix}",
            std::process::id()
        ));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }

        fs::create_dir_all(&temporary_directory).unwrap();
        temporary_directory
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!(
            "dolrus-app-desktop-native-gc-wii-restore-{test_name}-{}-{unique_suffix}",
            std::process::id()
        ));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("captures")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("discs")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();
        fs::write(temporary_repository_root.join("discs").join("Mario Galaxy.iso"), [0u8; 32]).unwrap();

        temporary_repository_root
    }
}
