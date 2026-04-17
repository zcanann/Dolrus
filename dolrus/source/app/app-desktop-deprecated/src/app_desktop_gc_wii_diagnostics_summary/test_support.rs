use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use common_filesystem::GcWiiDiscDiagnosticsManifest;

pub(crate) fn create_temporary_diagnostics_directory(test_name: &str) -> PathBuf {
    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temporary_directory = std::env::temp_dir().join(format!("dolrus-app-desktop-gc-wii-summary-{test_name}-{}-{unique_suffix}", std::process::id()));

    if temporary_directory.exists() {
        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    fs::create_dir_all(&temporary_directory).unwrap();
    temporary_directory
}

pub(crate) fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temporary_repository_root = std::env::temp_dir().join(format!(
        "dolrus-app-desktop-gc-wii-summary-repo-{test_name}-{}-{unique_suffix}",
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

pub(crate) fn write_diagnostics_bundle(
    temporary_directory: &Path,
    console_name: &str,
    disc_id: &str,
    game_title: &str,
) -> GcWiiDiscDiagnosticsManifest {
    let diagnostics_directory_path = temporary_directory.join("captures");
    let inspection_json_file_path = diagnostics_directory_path.join("inspection.json");
    let boot_state_json_file_path = diagnostics_directory_path.join("boot-state.json");
    let main_dol_step_json_file_path = diagnostics_directory_path.join("main-dol-step.json");

    write_diagnostics_bundle_with_manifest(
        &diagnostics_directory_path,
        "C:/roms/disc.iso",
        &diagnostics_directory_path.display().to_string(),
        &inspection_json_file_path.display().to_string(),
        &boot_state_json_file_path.display().to_string(),
        &main_dol_step_json_file_path.display().to_string(),
        console_name,
        disc_id,
        game_title,
    )
}

pub(crate) fn write_diagnostics_bundle_with_manifest(
    diagnostics_directory_path: &Path,
    disc_file_path: &str,
    manifest_diagnostics_directory_path: &str,
    inspection_json_file_path: &str,
    boot_state_json_file_path: &str,
    main_dol_step_json_file_path: &str,
    console_name: &str,
    disc_id: &str,
    game_title: &str,
) -> GcWiiDiscDiagnosticsManifest {
    fs::create_dir_all(diagnostics_directory_path).unwrap();
    let bundle_inspection_json_file_path = diagnostics_directory_path.join("inspection.json");
    let bundle_boot_state_json_file_path = diagnostics_directory_path.join("boot-state.json");
    let bundle_main_dol_step_json_file_path = diagnostics_directory_path.join("main-dol-step.json");

    fs::write(
        &bundle_inspection_json_file_path,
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
        &bundle_boot_state_json_file_path,
        r#"{
  "launch": {
    "programCounterHex": "0x80003100"
  }
}"#,
    )
    .unwrap();
    fs::write(
        &bundle_main_dol_step_json_file_path,
        r#"{
  "launch": {
    "runOutcome": {
      "stopReason": "reached instruction limit"
    }
  }
}"#,
    )
    .unwrap();

    let diagnostics_manifest = GcWiiDiscDiagnosticsManifest {
        capture_format_version: 1,
        disc_file_path: disc_file_path.to_owned(),
        diagnostics_directory_path: manifest_diagnostics_directory_path.to_owned(),
        gamecube_ipl_file_path: None,
        maximum_apploader_callback_instruction_count: 0x100,
        main_dol_instruction_count: 18,
        main_dol_trace_instruction_count: 4,
        main_dol_read_capture_limit: 3,
        main_dol_write_capture_limit: 2,
        main_dol_capture_address_range_start_hex: Some("0x80003200".to_owned()),
        main_dol_capture_address_range_end_exclusive_hex: Some("0x80003210".to_owned()),
        wii_common_key_indexes: vec![1],
        inspection_json_file_path: inspection_json_file_path.to_owned(),
        boot_state_json_file_path: boot_state_json_file_path.to_owned(),
        main_dol_step_json_file_path: main_dol_step_json_file_path.to_owned(),
    };
    let manifest_json_file_path = GcWiiDiscDiagnosticsManifest::manifest_json_file_path(diagnostics_directory_path);
    fs::write(&manifest_json_file_path, serde_json::to_string_pretty(&diagnostics_manifest).unwrap()).unwrap();

    diagnostics_manifest
}
