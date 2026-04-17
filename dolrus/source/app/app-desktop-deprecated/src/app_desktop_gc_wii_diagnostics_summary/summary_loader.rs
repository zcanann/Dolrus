use std::fs;
use std::path::Path;

use common_errors::DolrusError;
use common_filesystem::GcWiiDiscDiagnosticsManifest;
use serde_json::Value;

use super::summary_data::AppDesktopGcWiiDiscDiagnosticsSummary;
use crate::app_desktop_gc_wii_path_recovery::normalize_gc_wii_file_path;
use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};

pub fn load_gc_wii_disc_diagnostics_summary(
    working_directory: &Path,
    diagnostics_manifest: &GcWiiDiscDiagnosticsManifest,
) -> Result<AppDesktopGcWiiDiscDiagnosticsSummary, DolrusError> {
    let repository_root = discover_repository_root(working_directory, current_executable_directory().as_deref());
    let inspection_json = load_gc_wii_artifact_json(
        &normalize_gc_wii_file_path(&diagnostics_manifest.inspection_json_path(), repository_root.as_deref()),
        "inspection artifact",
    )?;
    let boot_state_json = load_gc_wii_artifact_json(
        &normalize_gc_wii_file_path(&diagnostics_manifest.boot_state_json_path(), repository_root.as_deref()),
        "boot-state artifact",
    )?;
    let main_dol_step_json = load_gc_wii_artifact_json(
        &normalize_gc_wii_file_path(&diagnostics_manifest.main_dol_step_json_path(), repository_root.as_deref()),
        "main-DOL-step artifact",
    )?;

    Ok(AppDesktopGcWiiDiscDiagnosticsSummary::new(
        read_required_string_field(&inspection_json, &["consoleName"], "inspection console name")?,
        read_required_string_field(&inspection_json, &["header", "discId"], "inspection disc id")?,
        read_required_string_field(&inspection_json, &["header", "gameTitle"], "inspection game title")?,
        read_required_string_field(&boot_state_json, &["launch", "programCounterHex"], "boot-state launch program counter")?,
        read_required_string_field(&main_dol_step_json, &["launch", "runOutcome", "stopReason"], "main-DOL stop reason")?,
    ))
}

fn load_gc_wii_artifact_json(
    artifact_file_path: &Path,
    artifact_label: &str,
) -> Result<Value, DolrusError> {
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
    let mut current_value = json_value;
    for field_name in field_path {
        current_value = current_value
            .get(*field_name)
            .ok_or_else(|| DolrusError::new(format!("app-desktop could not find the GC/Wii {field_label} field '{}'", field_path.join("."))))?;
    }

    current_value.as_str().map(str::to_owned).ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop expected the GC/Wii {field_label} field '{}' to be a string",
            field_path.join(".")
        ))
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::load_gc_wii_disc_diagnostics_summary;
    use crate::app_desktop_gc_wii_diagnostics_summary::AppDesktopGcWiiDiscDiagnosticsSummary;
    use crate::app_desktop_gc_wii_diagnostics_summary::test_support::{create_temporary_diagnostics_directory, write_diagnostics_bundle};

    #[test]
    fn load_gc_wii_disc_diagnostics_summary_reads_core_fields_from_the_bundle_artifacts() {
        let temporary_directory = create_temporary_diagnostics_directory("summary");
        let diagnostics_manifest = write_diagnostics_bundle(&temporary_directory, "GameCube", "GZLE01", "The Wind Waker");

        let diagnostics_summary = load_gc_wii_disc_diagnostics_summary(temporary_directory.as_path(), &diagnostics_manifest).unwrap();

        assert_eq!(
            diagnostics_summary,
            AppDesktopGcWiiDiscDiagnosticsSummary::new(
                "GameCube".to_owned(),
                "GZLE01".to_owned(),
                "The Wind Waker".to_owned(),
                "0x80003100".to_owned(),
                "reached instruction limit".to_owned(),
            )
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }
}
