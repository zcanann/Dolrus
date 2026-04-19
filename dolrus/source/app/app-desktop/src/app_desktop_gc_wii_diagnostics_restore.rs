use std::path::Path;

use common_errors::DolrusError;
use common_filesystem::GcWiiDiscDiagnosticsManifest;

use crate::AppDesktopGcWiiDiscDiagnosticsPlan;
use crate::app_desktop_gc_wii_diagnostics_plan::default_gc_wii_disc_diagnostics_directory_path;
use crate::app_desktop_gc_wii_path_recovery::{normalize_gc_wii_file_path, normalize_optional_gc_wii_file_path};
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};

pub fn load_gc_wii_disc_diagnostics_manifest_for_plan(
    working_directory: &Path,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
) -> Result<GcWiiDiscDiagnosticsManifest, DolrusError> {
    match GcWiiDiscDiagnosticsManifest::load_from_directory(diagnostics_plan.diagnostics_directory_path()) {
        Ok(diagnostics_manifest) => Ok(diagnostics_manifest),
        Err(original_error) => {
            let fallback_diagnostics_directory_path = default_gc_wii_disc_diagnostics_directory_path(working_directory);
            if fallback_diagnostics_directory_path == diagnostics_plan.diagnostics_directory_path() {
                return Err(original_error);
            }
            let repository_root = discover_repository_root(working_directory, current_executable_directory().as_deref());

            match GcWiiDiscDiagnosticsManifest::load_from_directory(&fallback_diagnostics_directory_path) {
                Ok(diagnostics_manifest) if manifest_matches_diagnostics_plan(&diagnostics_manifest, diagnostics_plan, repository_root.as_deref()) => {
                    Ok(diagnostics_manifest)
                }
                _ => Err(original_error),
            }
        }
    }
}

fn manifest_matches_diagnostics_plan(
    diagnostics_manifest: &GcWiiDiscDiagnosticsManifest,
    diagnostics_plan: &AppDesktopGcWiiDiscDiagnosticsPlan,
    repository_root: Option<&Path>,
) -> bool {
    normalize_gc_wii_file_path(Path::new(&diagnostics_manifest.disc_file_path), repository_root)
        == normalize_gc_wii_file_path(diagnostics_plan.disc_file_path(), repository_root)
        && normalize_optional_gc_wii_file_path(
            diagnostics_manifest
                .gamecube_ipl_file_path
                .as_deref()
                .map(Path::new),
            repository_root,
        ) == normalize_optional_gc_wii_file_path(diagnostics_plan.gamecube_ipl_file_path(), repository_root)
        && diagnostics_manifest.maximum_apploader_callback_instruction_count == diagnostics_plan.maximum_apploader_callback_instruction_count()
        && diagnostics_manifest.main_dol_instruction_count == diagnostics_plan.main_dol_instruction_count()
        && diagnostics_manifest.main_dol_trace_instruction_count == diagnostics_plan.main_dol_trace_instruction_count()
        && diagnostics_manifest.main_dol_read_capture_limit == diagnostics_plan.main_dol_read_capture_limit()
        && diagnostics_manifest.main_dol_write_capture_limit == diagnostics_plan.main_dol_write_capture_limit()
        && diagnostics_manifest
            .main_dol_capture_address_range_start_hex
            .as_deref()
            == diagnostics_plan
                .main_dol_capture_address_range()
                .map(|(start_address, _)| format!("{start_address:#010X}"))
                .as_deref()
        && diagnostics_manifest
            .main_dol_capture_address_range_end_exclusive_hex
            .as_deref()
            == diagnostics_plan
                .main_dol_capture_address_range()
                .map(|(_, end_address_exclusive)| format!("{end_address_exclusive:#010X}"))
                .as_deref()
        && diagnostics_manifest.wii_common_key_indexes
            == diagnostics_plan
                .wii_common_keys()
                .iter()
                .map(|(common_key_index, _)| *common_key_index)
                .collect::<Vec<_>>()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use common_filesystem::GcWiiDiscDiagnosticsManifest;

    use super::load_gc_wii_disc_diagnostics_manifest_for_plan;
    use crate::{AppDesktopGcWiiDiscDiagnosticsOptions, build_gc_wii_disc_diagnostics_plan};

    #[test]
    fn load_gc_wii_disc_diagnostics_manifest_for_plan_falls_back_to_the_current_repo_default_bundle_when_the_saved_path_is_stale() {
        let temporary_repository_root = create_temporary_repository_layout("fallback-default-bundle");
        let working_directory = temporary_repository_root.join("dolrus");
        let fallback_diagnostics_directory_path = temporary_repository_root
            .join("captures")
            .join("app-desktop-gc-wii-disc-diagnostics");
        write_diagnostics_bundle(
            &fallback_diagnostics_directory_path,
            &GcWiiDiscDiagnosticsManifest {
                capture_format_version: 1,
                disc_file_path: "X:/old-root/discs/Mario Galaxy.iso".to_owned(),
                diagnostics_directory_path: "X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics".to_owned(),
                gamecube_ipl_file_path: None,
                maximum_apploader_callback_instruction_count: 0x100,
                main_dol_instruction_count: 18,
                main_dol_trace_instruction_count: 4,
                main_dol_read_capture_limit: 3,
                main_dol_write_capture_limit: 2,
                main_dol_capture_address_range_start_hex: Some("0x80003200".to_owned()),
                main_dol_capture_address_range_end_exclusive_hex: Some("0x80003210".to_owned()),
                wii_common_key_indexes: vec![1],
                inspection_json_file_path: "inspection.json".to_owned(),
                boot_state_json_file_path: "boot-state.json".to_owned(),
                main_dol_step_json_file_path: "main-dol-step.json".to_owned(),
            },
        );
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            &working_directory,
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(temporary_repository_root.join("discs").join("Mario Galaxy.iso"))
                .with_diagnostics_directory_path(PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics"))
                .with_main_dol_instruction_count(18)
                .with_main_dol_trace_instruction_count(4)
                .with_main_dol_read_capture_limit(3)
                .with_main_dol_write_capture_limit(2)
                .with_main_dol_capture_address_range(0x8000_3200, 0x8000_3210)
                .with_wii_common_key(1, [0x42; 16]),
        )
        .unwrap();

        let diagnostics_manifest = load_gc_wii_disc_diagnostics_manifest_for_plan(&working_directory, &diagnostics_plan).unwrap();

        assert_eq!(diagnostics_manifest.diagnostics_directory_path(), fallback_diagnostics_directory_path.as_path());
        assert_eq!(
            diagnostics_manifest.manifest_json_path(),
            fallback_diagnostics_directory_path.join("manifest.json")
        );
        assert_eq!(
            diagnostics_manifest.inspection_json_path(),
            fallback_diagnostics_directory_path.join("inspection.json")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn load_gc_wii_disc_diagnostics_manifest_for_plan_keeps_the_original_error_when_the_default_bundle_does_not_match() {
        let temporary_repository_root = create_temporary_repository_layout("reject-mismatched-default-bundle");
        let working_directory = temporary_repository_root.join("dolrus");
        let fallback_diagnostics_directory_path = temporary_repository_root
            .join("captures")
            .join("app-desktop-gc-wii-disc-diagnostics");
        write_diagnostics_bundle(
            &fallback_diagnostics_directory_path,
            &GcWiiDiscDiagnosticsManifest {
                capture_format_version: 1,
                disc_file_path: "X:/old-root/discs/Metroid Prime.iso".to_owned(),
                diagnostics_directory_path: "X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics".to_owned(),
                gamecube_ipl_file_path: None,
                maximum_apploader_callback_instruction_count: 0x100,
                main_dol_instruction_count: 9,
                main_dol_trace_instruction_count: 0,
                main_dol_read_capture_limit: 0,
                main_dol_write_capture_limit: 0,
                main_dol_capture_address_range_start_hex: None,
                main_dol_capture_address_range_end_exclusive_hex: None,
                wii_common_key_indexes: Vec::new(),
                inspection_json_file_path: "inspection.json".to_owned(),
                boot_state_json_file_path: "boot-state.json".to_owned(),
                main_dol_step_json_file_path: "main-dol-step.json".to_owned(),
            },
        );
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            &working_directory,
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(temporary_repository_root.join("discs").join("Mario Galaxy.iso"))
                .with_diagnostics_directory_path(PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics"))
                .with_main_dol_instruction_count(18),
        )
        .unwrap();

        let error = load_gc_wii_disc_diagnostics_manifest_for_plan(&working_directory, &diagnostics_plan).unwrap_err();

        assert!(
            error
                .message()
                .contains("could not read the GC/Wii diagnostics manifest")
        );
        assert!(
            error
                .message()
                .contains("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn load_gc_wii_disc_diagnostics_manifest_for_plan_rejects_an_unrelated_same_name_disc_in_the_default_bundle() {
        let temporary_repository_root = create_temporary_repository_layout("reject-same-name-default-bundle");
        let working_directory = temporary_repository_root.join("dolrus");
        let fallback_diagnostics_directory_path = temporary_repository_root
            .join("captures")
            .join("app-desktop-gc-wii-disc-diagnostics");
        write_diagnostics_bundle(
            &fallback_diagnostics_directory_path,
            &GcWiiDiscDiagnosticsManifest {
                capture_format_version: 1,
                disc_file_path: "X:/archive/Mario Galaxy.iso".to_owned(),
                diagnostics_directory_path: "X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics".to_owned(),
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
            },
        );
        let diagnostics_plan = build_gc_wii_disc_diagnostics_plan(
            &working_directory,
            &AppDesktopGcWiiDiscDiagnosticsOptions::new(temporary_repository_root.join("discs").join("Mario Galaxy.iso"))
                .with_diagnostics_directory_path(PathBuf::from("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics"))
                .with_main_dol_instruction_count(18),
        )
        .unwrap();

        let error = load_gc_wii_disc_diagnostics_manifest_for_plan(&working_directory, &diagnostics_plan).unwrap_err();

        assert!(
            error
                .message()
                .contains("could not read the GC/Wii diagnostics manifest")
        );
        assert!(
            error
                .message()
                .contains("X:/old-root/captures/app-desktop-gc-wii-disc-diagnostics")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn write_diagnostics_bundle(
        diagnostics_directory_path: &Path,
        diagnostics_manifest: &GcWiiDiscDiagnosticsManifest,
    ) {
        fs::create_dir_all(diagnostics_directory_path).unwrap();
        fs::write(diagnostics_directory_path.join("inspection.json"), "{}").unwrap();
        fs::write(diagnostics_directory_path.join("boot-state.json"), "{}").unwrap();
        fs::write(diagnostics_directory_path.join("main-dol-step.json"), "{}").unwrap();
        fs::write(
            GcWiiDiscDiagnosticsManifest::manifest_json_file_path(diagnostics_directory_path),
            serde_json::to_string_pretty(diagnostics_manifest).unwrap(),
        )
        .unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root =
            std::env::temp_dir().join(format!("dolrus-app-desktop-gc-wii-restore-{test_name}-{}-{unique_suffix}", std::process::id()));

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
