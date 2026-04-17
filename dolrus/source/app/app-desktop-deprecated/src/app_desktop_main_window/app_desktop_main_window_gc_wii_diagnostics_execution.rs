use std::path::Path;

use common_errors::DolrusError;
use common_filesystem::GcWiiDiscDiagnosticsManifest;

use crate::app_desktop_gc_wii_path_recovery::restore_first_gc_wii_file_path;
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};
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
    let repository_root = discover_repository_root(working_directory, current_executable_directory().as_deref());
    let restored_disc_file_path = restore_first_gc_wii_file_path(
        [
            diagnostics_plan.disc_file_path(),
            Path::new(&diagnostics_manifest.disc_file_path),
        ],
        repository_root.as_deref(),
    )
    .unwrap_or_else(|| diagnostics_plan.disc_file_path().to_path_buf());
    let restored_gamecube_ipl_file_path = restore_first_gc_wii_file_path(
        diagnostics_plan.gamecube_ipl_file_path().into_iter().chain(
            diagnostics_manifest
                .gamecube_ipl_file_path
                .as_deref()
                .map(Path::new)
                .into_iter(),
        ),
        repository_root.as_deref(),
    )
    .or_else(|| diagnostics_plan.gamecube_ipl_file_path().map(Path::to_path_buf));
    let diagnostics_plan = diagnostics_plan.with_restored_media_file_paths(restored_disc_file_path, restored_gamecube_ipl_file_path);
    let diagnostics_plan = if diagnostics_manifest.diagnostics_directory_path() != diagnostics_plan.diagnostics_directory_path() {
        diagnostics_plan.with_restored_diagnostics_directory_path(diagnostics_manifest.diagnostics_directory_path().to_path_buf())
    } else {
        diagnostics_plan
    };
    let diagnostics_summary = load_gc_wii_disc_diagnostics_summary(working_directory, &diagnostics_manifest)?;
    let formatted_output = format_gc_wii_disc_diagnostics_execution(
        working_directory,
        &diagnostics_plan,
        &diagnostics_manifest,
        &diagnostics_summary,
        &headless_output,
    );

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
            None,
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
    fn restore_gc_wii_disc_diagnostics_result_from_plan_and_output_recovers_drifted_media_paths_from_the_current_repo_root() {
        let temporary_repository_root = create_temporary_repository_layout("restore-drifted-media-paths");
        let working_directory = temporary_repository_root.join("dolrus");
        let diagnostics_directory_path = temporary_repository_root
            .join("captures")
            .join("app-desktop-gc-wii-disc-diagnostics");
        let recovered_disc_file_path = temporary_repository_root.join("discs").join("Mario Galaxy.iso");
        let recovered_gamecube_ipl_file_path = temporary_repository_root.join("bios").join("gc-ipl.bin");
        fs::create_dir_all(recovered_gamecube_ipl_file_path.parent().unwrap()).unwrap();
        fs::write(&recovered_gamecube_ipl_file_path, [0x11; 32]).unwrap();
        write_diagnostics_bundle_with_manifest_and_ipl(
            &diagnostics_directory_path,
            "X:/old-root/discs/Mario Galaxy.iso",
            "X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics",
            Some("X:/old-root/bios/gc-ipl.bin"),
            "Wii",
            "RMGE01",
            "Mario Galaxy",
        );
        let diagnostics_plan = AppDesktopGcWiiDiscDiagnosticsOptions::new(PathBuf::from("X:/old-root/discs/Mario Galaxy.iso"))
            .with_diagnostics_directory_path(PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics"))
            .with_gamecube_ipl_file_path(PathBuf::from("X:/old-root/bios/gc-ipl.bin"))
            .with_main_dol_instruction_count(18);
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(&working_directory, &diagnostics_plan).unwrap();

        let diagnostics_result = restore_gc_wii_disc_diagnostics_result_from_plan_and_output(
            &working_directory,
            diagnostics_plan,
            "Dolrus headless GC/Wii disc diagnostics bundle completed.".to_owned(),
        )
        .unwrap();

        assert_eq!(diagnostics_result.diagnostics_plan.disc_file_path(), recovered_disc_file_path.as_path());
        assert_eq!(
            diagnostics_result.diagnostics_plan.gamecube_ipl_file_path(),
            Some(recovered_gamecube_ipl_file_path.as_path())
        );
        assert!(
            diagnostics_result
                .formatted_output
                .contains(&format!("disc path={}", recovered_disc_file_path.display()))
        );
        assert!(
            diagnostics_result
                .formatted_output
                .contains(&recovered_gamecube_ipl_file_path.display().to_string())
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
        write_diagnostics_bundle_with_manifest_and_ipl(
            diagnostics_directory_path,
            "C:/roms/disc.iso",
            &diagnostics_directory_path.display().to_string(),
            None,
            console_name,
            disc_id,
            game_title,
        );
    }

    fn write_diagnostics_bundle_with_manifest_and_ipl(
        diagnostics_directory_path: &Path,
        disc_file_path: &str,
        manifest_diagnostics_directory_path: &str,
        gamecube_ipl_file_path: Option<&str>,
        console_name: &str,
        disc_id: &str,
        game_title: &str,
    ) {
        write_diagnostics_bundle_with_manifest(
            diagnostics_directory_path,
            disc_file_path,
            manifest_diagnostics_directory_path,
            gamecube_ipl_file_path,
            console_name,
            disc_id,
            game_title,
        );
    }

    fn write_diagnostics_bundle_with_manifest(
        diagnostics_directory_path: &Path,
        disc_file_path: &str,
        manifest_diagnostics_directory_path: &str,
        gamecube_ipl_file_path: Option<&str>,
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
            gamecube_ipl_file_path: gamecube_ipl_file_path.map(str::to_owned),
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
