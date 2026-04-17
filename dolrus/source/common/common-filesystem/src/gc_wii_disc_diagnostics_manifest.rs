use std::fs;
use std::path::{Path, PathBuf};

use common_errors::DolrusError;
use serde::{Deserialize, Serialize};

const DIAGNOSTICS_MANIFEST_FILE_NAME: &str = "manifest.json";
const INSPECTION_JSON_FILE_NAME: &str = "inspection.json";
const BOOT_STATE_JSON_FILE_NAME: &str = "boot-state.json";
const MAIN_DOL_STEP_JSON_FILE_NAME: &str = "main-dol-step.json";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GcWiiDiscDiagnosticsManifest {
    pub capture_format_version: u32,
    pub disc_file_path: String,
    pub diagnostics_directory_path: String,
    pub gamecube_ipl_file_path: Option<String>,
    pub maximum_apploader_callback_instruction_count: u64,
    pub main_dol_instruction_count: u64,
    pub main_dol_trace_instruction_count: u64,
    pub main_dol_read_capture_limit: u64,
    pub main_dol_write_capture_limit: u64,
    pub main_dol_capture_address_range_start_hex: Option<String>,
    pub main_dol_capture_address_range_end_exclusive_hex: Option<String>,
    pub wii_common_key_indexes: Vec<u8>,
    pub inspection_json_file_path: String,
    pub boot_state_json_file_path: String,
    pub main_dol_step_json_file_path: String,
}

impl GcWiiDiscDiagnosticsManifest {
    pub fn manifest_json_file_path(diagnostics_directory_path: &Path) -> PathBuf {
        diagnostics_directory_path.join(DIAGNOSTICS_MANIFEST_FILE_NAME)
    }

    pub fn load_from_directory(diagnostics_directory_path: &Path) -> Result<Self, DolrusError> {
        Self::load_from_path(&Self::manifest_json_file_path(diagnostics_directory_path))
    }

    pub fn load_from_path(manifest_json_file_path: &Path) -> Result<Self, DolrusError> {
        let manifest_json = fs::read_to_string(manifest_json_file_path).map_err(|error| {
            DolrusError::new(format!(
                "common-filesystem could not read the GC/Wii diagnostics manifest '{}': {error}",
                manifest_json_file_path.display()
            ))
        })?;

        let mut manifest: Self = serde_json::from_str(&manifest_json).map_err(|error| {
            DolrusError::new(format!(
                "common-filesystem could not decode the GC/Wii diagnostics manifest '{}': {error}",
                manifest_json_file_path.display()
            ))
        })?;

        normalize_loaded_artifact_paths(&mut manifest, manifest_json_file_path);
        if let Some(diagnostics_directory_path) = manifest_json_file_path.parent() {
            manifest.diagnostics_directory_path = diagnostics_directory_path.display().to_string();
        }

        Ok(manifest)
    }

    pub fn diagnostics_directory_path(&self) -> &Path {
        Path::new(&self.diagnostics_directory_path)
    }

    pub fn manifest_json_path(&self) -> PathBuf {
        Self::manifest_json_file_path(self.diagnostics_directory_path())
    }

    pub fn inspection_json_path(&self) -> PathBuf {
        PathBuf::from(&self.inspection_json_file_path)
    }

    pub fn boot_state_json_path(&self) -> PathBuf {
        PathBuf::from(&self.boot_state_json_file_path)
    }

    pub fn main_dol_step_json_path(&self) -> PathBuf {
        PathBuf::from(&self.main_dol_step_json_file_path)
    }
}

fn normalize_loaded_artifact_paths(
    manifest: &mut GcWiiDiscDiagnosticsManifest,
    manifest_json_file_path: &Path,
) {
    let diagnostics_directory_path = manifest_json_file_path
        .parent()
        .unwrap_or_else(|| Path::new(""));
    normalize_loaded_artifact_path(&mut manifest.inspection_json_file_path, diagnostics_directory_path, INSPECTION_JSON_FILE_NAME);
    normalize_loaded_artifact_path(&mut manifest.boot_state_json_file_path, diagnostics_directory_path, BOOT_STATE_JSON_FILE_NAME);
    normalize_loaded_artifact_path(
        &mut manifest.main_dol_step_json_file_path,
        diagnostics_directory_path,
        MAIN_DOL_STEP_JSON_FILE_NAME,
    );
}

fn normalize_loaded_artifact_path(
    artifact_file_path: &mut String,
    diagnostics_directory_path: &Path,
    fallback_file_name: &str,
) {
    let stored_artifact_path = Path::new(artifact_file_path);
    if stored_artifact_path.is_relative() {
        *artifact_file_path = diagnostics_directory_path
            .join(stored_artifact_path)
            .display()
            .to_string();
        return;
    }

    if stored_artifact_path.is_file() {
        return;
    }

    let bundle_local_fallback_path = diagnostics_directory_path.join(fallback_file_name);
    if bundle_local_fallback_path.is_file() {
        *artifact_file_path = bundle_local_fallback_path.display().to_string();
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::GcWiiDiscDiagnosticsManifest;

    #[test]
    fn load_from_directory_resolves_relative_artifact_paths_against_the_bundle_directory() {
        let temporary_directory = create_temporary_manifest_directory("load-from-directory");
        let diagnostics_directory_path = temporary_directory.join("captures");
        let manifest_file_path = GcWiiDiscDiagnosticsManifest::manifest_json_file_path(&diagnostics_directory_path);
        fs::create_dir_all(&diagnostics_directory_path).unwrap();
        fs::write(diagnostics_directory_path.join("inspection.json"), "{}").unwrap();
        fs::write(diagnostics_directory_path.join("boot-state.json"), "{}").unwrap();
        fs::write(diagnostics_directory_path.join("main-dol-step.json"), "{}").unwrap();
        fs::write(
            &manifest_file_path,
            r#"{
  "captureFormatVersion": 1,
  "discFilePath": "C:/roms/Wind Waker.gcm",
  "diagnosticsDirectoryPath": "C:/captures/gc-wii",
  "gamecubeIplFilePath": "C:/roms/gc-ipl.bin",
  "maximumApploaderCallbackInstructionCount": 256,
  "mainDolInstructionCount": 18,
  "mainDolTraceInstructionCount": 4,
  "mainDolReadCaptureLimit": 3,
  "mainDolWriteCaptureLimit": 2,
  "mainDolCaptureAddressRangeStartHex": "0x80003200",
  "mainDolCaptureAddressRangeEndExclusiveHex": "0x80003208",
  "wiiCommonKeyIndexes": [1],
  "inspectionJsonFilePath": "inspection.json",
  "bootStateJsonFilePath": "boot-state.json",
  "mainDolStepJsonFilePath": "main-dol-step.json"
}"#,
        )
        .unwrap();

        let manifest = GcWiiDiscDiagnosticsManifest::load_from_directory(&diagnostics_directory_path).unwrap();

        assert_eq!(manifest.capture_format_version, 1);
        assert_eq!(manifest.disc_file_path, "C:/roms/Wind Waker.gcm");
        assert_eq!(manifest.diagnostics_directory_path(), diagnostics_directory_path.as_path());
        assert_eq!(manifest.manifest_json_path(), manifest_file_path);
        assert_eq!(manifest.inspection_json_path(), diagnostics_directory_path.join("inspection.json"));
        assert_eq!(manifest.boot_state_json_path(), diagnostics_directory_path.join("boot-state.json"));
        assert_eq!(manifest.main_dol_step_json_path(), diagnostics_directory_path.join("main-dol-step.json"));

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn load_from_path_falls_back_to_bundle_local_artifacts_when_absolute_manifest_paths_are_stale() {
        let temporary_directory = create_temporary_manifest_directory("bundle-local-fallback");
        let diagnostics_directory_path = temporary_directory.join("captures");
        let manifest_file_path = GcWiiDiscDiagnosticsManifest::manifest_json_file_path(&diagnostics_directory_path);
        fs::create_dir_all(&diagnostics_directory_path).unwrap();
        fs::write(diagnostics_directory_path.join("inspection.json"), "{}").unwrap();
        fs::write(diagnostics_directory_path.join("boot-state.json"), "{}").unwrap();
        fs::write(diagnostics_directory_path.join("main-dol-step.json"), "{}").unwrap();
        fs::write(
            &manifest_file_path,
            r#"{
  "captureFormatVersion": 1,
  "discFilePath": "C:/roms/Wind Waker.gcm",
  "diagnosticsDirectoryPath": "C:/captures/gc-wii",
  "gamecubeIplFilePath": null,
  "maximumApploaderCallbackInstructionCount": 256,
  "mainDolInstructionCount": 18,
  "mainDolTraceInstructionCount": 4,
  "mainDolReadCaptureLimit": 3,
  "mainDolWriteCaptureLimit": 2,
  "mainDolCaptureAddressRangeStartHex": null,
  "mainDolCaptureAddressRangeEndExclusiveHex": null,
  "wiiCommonKeyIndexes": [],
  "inspectionJsonFilePath": "Z:/stale/inspection.json",
  "bootStateJsonFilePath": "Z:/stale/boot-state.json",
  "mainDolStepJsonFilePath": "Z:/stale/main-dol-step.json"
}"#,
        )
        .unwrap();

        let manifest = GcWiiDiscDiagnosticsManifest::load_from_path(&manifest_file_path).unwrap();

        assert_eq!(manifest.diagnostics_directory_path(), diagnostics_directory_path.as_path());
        assert_eq!(manifest.manifest_json_path(), manifest_file_path);
        assert_eq!(manifest.inspection_json_path(), diagnostics_directory_path.join("inspection.json"));
        assert_eq!(manifest.boot_state_json_path(), diagnostics_directory_path.join("boot-state.json"));
        assert_eq!(manifest.main_dol_step_json_path(), diagnostics_directory_path.join("main-dol-step.json"));

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn load_from_path_reports_invalid_json() {
        let temporary_directory = create_temporary_manifest_directory("invalid-json");
        let manifest_file_path = temporary_directory.join("manifest.json");
        fs::write(&manifest_file_path, "{not-json").unwrap();

        let error = GcWiiDiscDiagnosticsManifest::load_from_path(&manifest_file_path).unwrap_err();

        assert!(
            error
                .message()
                .contains("could not decode the GC/Wii diagnostics manifest")
        );
        assert!(error.message().contains("manifest.json"));

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    fn create_temporary_manifest_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!(
            "dolrus-common-filesystem-gc-wii-diagnostics-manifest-{test_name}-{}-{unique_suffix}",
            std::process::id()
        ));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }

        fs::create_dir_all(&temporary_directory).unwrap();
        temporary_directory
    }
}
