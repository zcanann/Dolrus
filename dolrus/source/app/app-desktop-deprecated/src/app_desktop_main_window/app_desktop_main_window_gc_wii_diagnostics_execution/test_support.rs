use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use common_filesystem::GcWiiDiscDiagnosticsManifest;

pub(crate) fn create_temporary_diagnostics_directory(test_name: &str) -> PathBuf {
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

pub(crate) fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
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

pub(crate) fn write_diagnostics_bundle(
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

pub(crate) fn write_diagnostics_bundle_with_manifest_and_ipl(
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
