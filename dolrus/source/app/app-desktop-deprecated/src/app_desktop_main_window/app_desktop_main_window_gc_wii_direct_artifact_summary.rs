use std::fs;
use std::path::Path;

use common_errors::DolrusError;
use serde_json::Value;

use super::app_desktop_main_window_gc_wii_direct_execution::AppDesktopMainWindowGcWiiDirectExecutionKind;

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct AppDesktopMainWindowGcWiiDirectArtifactRowSummary {
    pub(crate) primary_detail: String,
    pub(crate) secondary_detail: Option<String>,
    pub(crate) trailing_text: String,
    pub(crate) is_ok: bool,
}

pub(crate) fn build_gc_wii_direct_artifact_row_summary(
    artifact_file_path: &Path,
    direct_execution_kind: AppDesktopMainWindowGcWiiDirectExecutionKind,
) -> AppDesktopMainWindowGcWiiDirectArtifactRowSummary {
    if !artifact_file_path.is_file() {
        return AppDesktopMainWindowGcWiiDirectArtifactRowSummary {
            primary_detail: format!("Path: {}", artifact_file_path.display()),
            secondary_detail: direct_execution_kind
                .artifact_open_description()
                .map(str::to_owned),
            trailing_text: "Missing".to_owned(),
            is_ok: false,
        };
    }

    match load_gc_wii_direct_artifact_summary_details(artifact_file_path, direct_execution_kind) {
        Ok((primary_detail, summary_detail)) => {
            let secondary_detail = match summary_detail {
                Some(summary_detail) => Some(format!("{summary_detail} | Path: {}", artifact_file_path.display())),
                None => Some(format!("Path: {}", artifact_file_path.display())),
            };

            AppDesktopMainWindowGcWiiDirectArtifactRowSummary {
                primary_detail,
                secondary_detail,
                trailing_text: "Present".to_owned(),
                is_ok: true,
            }
        }
        Err(error) => AppDesktopMainWindowGcWiiDirectArtifactRowSummary {
            primary_detail: format!("Path: {}", artifact_file_path.display()),
            secondary_detail: Some(format!("Summary unavailable: {}", error.message())),
            trailing_text: "Unreadable".to_owned(),
            is_ok: false,
        },
    }
}

fn load_gc_wii_direct_artifact_summary_details(
    artifact_file_path: &Path,
    direct_execution_kind: AppDesktopMainWindowGcWiiDirectExecutionKind,
) -> Result<(String, Option<String>), DolrusError> {
    let artifact_json = load_gc_wii_direct_artifact_json(artifact_file_path, direct_execution_kind)?;

    match direct_execution_kind {
        AppDesktopMainWindowGcWiiDirectExecutionKind::Inspection => {
            Err(DolrusError::new("app-desktop does not produce a direct inspection JSON artifact summary"))
        }
        AppDesktopMainWindowGcWiiDirectExecutionKind::BootState => {
            let console_name = read_required_string_field(&artifact_json, &["consoleName"], "console name")?;
            let disc_id = read_required_string_field(&artifact_json, &["header", "discId"], "disc id")?;
            let entry_point_address_hex = read_required_string_field(&artifact_json, &["launch", "entryPointAddressHex"], "launch entry point")?;
            let program_counter_hex = read_required_string_field(&artifact_json, &["launch", "programCounterHex"], "launch program counter")?;
            let link_register_hex = read_required_string_field(&artifact_json, &["launch", "linkRegisterHex"], "launch link register")?;

            Ok((
                format!("{console_name} {disc_id} | Entry: {entry_point_address_hex} | PC: {program_counter_hex} | LR: {link_register_hex}"),
                None,
            ))
        }
        AppDesktopMainWindowGcWiiDirectExecutionKind::MainDolStep => {
            let console_name = read_required_string_field(&artifact_json, &["consoleName"], "console name")?;
            let disc_id = read_required_string_field(&artifact_json, &["header", "discId"], "disc id")?;
            let launch_program_counter_hex = read_required_string_field(&artifact_json, &["launch", "launchProgramCounterHex"], "launch program counter")?;
            let final_program_counter_hex =
                read_required_string_field(&artifact_json, &["launch", "finalState", "programCounterHex"], "final program counter")?;
            let executed_instruction_count = read_required_u64_field(
                &artifact_json,
                &["launch", "runOutcome", "executedInstructionCount"],
                "executed instruction count",
            )?;
            let stop_reason = read_required_string_field(&artifact_json, &["launch", "runOutcome", "stopReason"], "main-DOL stop reason")?;

            Ok((
                format!(
                    "{console_name} {disc_id} | Launch: {launch_program_counter_hex} | Final: {final_program_counter_hex} | Executed: {executed_instruction_count}"
                ),
                Some(format!("Stop: {stop_reason}")),
            ))
        }
    }
}

fn load_gc_wii_direct_artifact_json(
    artifact_file_path: &Path,
    direct_execution_kind: AppDesktopMainWindowGcWiiDirectExecutionKind,
) -> Result<Value, DolrusError> {
    let artifact_label = match direct_execution_kind {
        AppDesktopMainWindowGcWiiDirectExecutionKind::Inspection => "direct inspection artifact",
        AppDesktopMainWindowGcWiiDirectExecutionKind::BootState => "direct boot-state artifact",
        AppDesktopMainWindowGcWiiDirectExecutionKind::MainDolStep => "direct main-DOL artifact",
    };
    let artifact_json = fs::read_to_string(artifact_file_path).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not read the GC/Wii {artifact_label} '{}': {error}",
            artifact_file_path.display()
        ))
    })?;

    serde_json::from_str(&artifact_json).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not decode the GC/Wii {artifact_label} '{}': {error}",
            artifact_file_path.display()
        ))
    })
}

fn read_required_string_field(
    json_value: &Value,
    field_path: &[&str],
    field_label: &str,
) -> Result<String, DolrusError> {
    let current_value = read_required_field(json_value, field_path, field_label)?;

    current_value.as_str().map(str::to_owned).ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop expected the GC/Wii {field_label} field '{}' to be a string",
            field_path.join(".")
        ))
    })
}

fn read_required_u64_field(
    json_value: &Value,
    field_path: &[&str],
    field_label: &str,
) -> Result<u64, DolrusError> {
    let current_value = read_required_field(json_value, field_path, field_label)?;

    current_value.as_u64().ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop expected the GC/Wii {field_label} field '{}' to be an unsigned integer",
            field_path.join(".")
        ))
    })
}

fn read_required_field<'a>(
    json_value: &'a Value,
    field_path: &[&str],
    field_label: &str,
) -> Result<&'a Value, DolrusError> {
    let mut current_value = json_value;
    for field_name in field_path {
        current_value = current_value
            .get(*field_name)
            .ok_or_else(|| DolrusError::new(format!("app-desktop could not find the GC/Wii {field_label} field '{}'", field_path.join("."))))?;
    }

    Ok(current_value)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::app_desktop_main_window_gc_wii_direct_execution::AppDesktopMainWindowGcWiiDirectExecutionKind;
    use super::super::app_desktop_main_window_tests::create_temporary_repository_layout;
    use super::build_gc_wii_direct_artifact_row_summary;

    #[test]
    fn build_gc_wii_direct_artifact_row_summary_reads_boot_state_launch_fields() {
        let temporary_repository_root = create_temporary_repository_layout("direct-boot-summary");
        let artifact_file_path = temporary_repository_root
            .join("captures")
            .join("direct-boot-state.json");
        fs::create_dir_all(artifact_file_path.parent().unwrap()).unwrap();
        fs::write(
            &artifact_file_path,
            r#"{
  "consoleName": "GameCube",
  "header": {
    "discId": "GZLE01"
  },
  "launch": {
    "entryPointAddressHex": "0x80003100",
    "programCounterHex": "0x80003100",
    "linkRegisterHex": "0x00000000"
  }
}"#,
        )
        .unwrap();

        let summary = build_gc_wii_direct_artifact_row_summary(&artifact_file_path, AppDesktopMainWindowGcWiiDirectExecutionKind::BootState);

        assert_eq!(summary.primary_detail, "GameCube GZLE01 | Entry: 0x80003100 | PC: 0x80003100 | LR: 0x00000000");
        assert_eq!(summary.secondary_detail, Some(format!("Path: {}", artifact_file_path.display())));
        assert_eq!(summary.trailing_text, "Present");
        assert!(summary.is_ok);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_gc_wii_direct_artifact_row_summary_reads_main_dol_launch_fields() {
        let temporary_repository_root = create_temporary_repository_layout("direct-main-dol-summary");
        let artifact_file_path = temporary_repository_root
            .join("captures")
            .join("direct-main-dol-step.json");
        fs::create_dir_all(artifact_file_path.parent().unwrap()).unwrap();
        fs::write(
            &artifact_file_path,
            r#"{
  "consoleName": "Wii",
  "header": {
    "discId": "RMGE01"
  },
  "launch": {
    "launchProgramCounterHex": "0x80003100",
    "runOutcome": {
      "executedInstructionCount": 18,
      "stopReason": "reached instruction limit"
    },
    "finalState": {
      "programCounterHex": "0x80003148"
    }
  }
}"#,
        )
        .unwrap();

        let summary = build_gc_wii_direct_artifact_row_summary(&artifact_file_path, AppDesktopMainWindowGcWiiDirectExecutionKind::MainDolStep);

        assert_eq!(summary.primary_detail, "Wii RMGE01 | Launch: 0x80003100 | Final: 0x80003148 | Executed: 18");
        assert_eq!(
            summary.secondary_detail,
            Some(format!("Stop: reached instruction limit | Path: {}", artifact_file_path.display()))
        );
        assert_eq!(summary.trailing_text, "Present");
        assert!(summary.is_ok);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_gc_wii_direct_artifact_row_summary_marks_decode_failures_as_unreadable() {
        let temporary_repository_root = create_temporary_repository_layout("direct-artifact-decode-failure");
        let artifact_file_path = temporary_repository_root
            .join("captures")
            .join("direct-main-dol-step.json");
        fs::create_dir_all(artifact_file_path.parent().unwrap()).unwrap();
        fs::write(&artifact_file_path, "{").unwrap();

        let summary = build_gc_wii_direct_artifact_row_summary(&artifact_file_path, AppDesktopMainWindowGcWiiDirectExecutionKind::MainDolStep);

        assert_eq!(summary.primary_detail, format!("Path: {}", artifact_file_path.display()));
        assert!(
            summary
                .secondary_detail
                .unwrap()
                .contains("Summary unavailable: app-desktop could not decode the GC/Wii direct main-DOL artifact")
        );
        assert_eq!(summary.trailing_text, "Unreadable");
        assert!(!summary.is_ok);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }
}
