use std::path::{Path, PathBuf};

use common_errors::DolrusError;
use serde::Serialize;

use crate::headless_gc_wii_disc_boot_state::{HeadlessGcWiiDiscBootStateRequest, boot_gc_wii_disc_to_launch_state_and_format_output};
use crate::headless_gc_wii_disc_inspection::{HeadlessGcWiiDiscInspectionRequest, inspect_gc_wii_disc_and_format_output};
use crate::headless_gc_wii_disc_main_dol_step::{HeadlessGcWiiDiscMainDolStepRequest, step_gc_wii_disc_main_dol_and_format_output};
use crate::headless_gc_wii_json_artifact_writer::maybe_write_json_artifact;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HeadlessGcWiiDiscDiagnosticsRequest {
    disc_file_path: String,
    diagnostics_directory_path: String,
    gamecube_ipl_file_path: Option<String>,
    maximum_apploader_callback_instruction_count: u64,
    main_dol_instruction_count: u64,
    main_dol_trace_instruction_count: u64,
    main_dol_read_capture_limit: u64,
    main_dol_write_capture_limit: u64,
    main_dol_capture_address_range: Option<(u32, u32)>,
    wii_common_keys: Vec<(u8, [u8; 16])>,
}

impl HeadlessGcWiiDiscDiagnosticsRequest {
    pub(crate) fn new(
        disc_file_path: String,
        diagnostics_directory_path: String,
    ) -> Self {
        Self {
            disc_file_path,
            diagnostics_directory_path,
            gamecube_ipl_file_path: None,
            maximum_apploader_callback_instruction_count: 0x100,
            main_dol_instruction_count: 1,
            main_dol_trace_instruction_count: 0,
            main_dol_read_capture_limit: 0,
            main_dol_write_capture_limit: 0,
            main_dol_capture_address_range: None,
            wii_common_keys: Vec::new(),
        }
    }

    pub(crate) fn with_gamecube_ipl_file_path(
        mut self,
        gamecube_ipl_file_path: String,
    ) -> Self {
        self.gamecube_ipl_file_path = Some(gamecube_ipl_file_path);
        self
    }

    pub(crate) fn with_maximum_apploader_callback_instruction_count(
        mut self,
        maximum_apploader_callback_instruction_count: u64,
    ) -> Self {
        self.maximum_apploader_callback_instruction_count = maximum_apploader_callback_instruction_count;
        self
    }

    pub(crate) fn with_main_dol_instruction_count(
        mut self,
        main_dol_instruction_count: u64,
    ) -> Self {
        self.main_dol_instruction_count = main_dol_instruction_count;
        self
    }

    pub(crate) fn with_main_dol_trace_instruction_count(
        mut self,
        main_dol_trace_instruction_count: u64,
    ) -> Self {
        self.main_dol_trace_instruction_count = main_dol_trace_instruction_count;
        self
    }

    pub(crate) fn with_main_dol_read_capture_limit(
        mut self,
        main_dol_read_capture_limit: u64,
    ) -> Self {
        self.main_dol_read_capture_limit = main_dol_read_capture_limit;
        self
    }

    pub(crate) fn with_main_dol_write_capture_limit(
        mut self,
        main_dol_write_capture_limit: u64,
    ) -> Self {
        self.main_dol_write_capture_limit = main_dol_write_capture_limit;
        self
    }

    pub(crate) fn with_main_dol_capture_address_range(
        mut self,
        start_address: u32,
        end_address_exclusive: u32,
    ) -> Self {
        self.main_dol_capture_address_range = Some((start_address, end_address_exclusive));
        self
    }

    pub(crate) fn with_wii_common_key(
        mut self,
        common_key_index: u8,
        common_key_bytes: [u8; 16],
    ) -> Self {
        self.wii_common_keys.push((common_key_index, common_key_bytes));
        self
    }

    pub(crate) fn disc_file_path(&self) -> &str {
        &self.disc_file_path
    }

    pub(crate) fn diagnostics_directory_path(&self) -> &str {
        &self.diagnostics_directory_path
    }

    pub(crate) fn gamecube_ipl_file_path(&self) -> Option<&str> {
        self.gamecube_ipl_file_path.as_deref()
    }

    pub(crate) const fn maximum_apploader_callback_instruction_count(&self) -> u64 {
        self.maximum_apploader_callback_instruction_count
    }

    pub(crate) const fn main_dol_instruction_count(&self) -> u64 {
        self.main_dol_instruction_count
    }

    pub(crate) const fn main_dol_trace_instruction_count(&self) -> u64 {
        self.main_dol_trace_instruction_count
    }

    pub(crate) const fn main_dol_read_capture_limit(&self) -> u64 {
        self.main_dol_read_capture_limit
    }

    pub(crate) const fn main_dol_write_capture_limit(&self) -> u64 {
        self.main_dol_write_capture_limit
    }

    pub(crate) const fn main_dol_capture_address_range(&self) -> Option<(u32, u32)> {
        self.main_dol_capture_address_range
    }

    pub(crate) fn wii_common_keys(&self) -> &[(u8, [u8; 16])] {
        &self.wii_common_keys
    }

    fn inspection_json_file_path(&self) -> PathBuf {
        Path::new(self.diagnostics_directory_path()).join("inspection.json")
    }

    fn boot_state_json_file_path(&self) -> PathBuf {
        Path::new(self.diagnostics_directory_path()).join("boot-state.json")
    }

    fn main_dol_step_json_file_path(&self) -> PathBuf {
        Path::new(self.diagnostics_directory_path()).join("main-dol-step.json")
    }

    fn diagnostics_manifest_json_file_path(&self) -> PathBuf {
        Path::new(self.diagnostics_directory_path()).join("manifest.json")
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessGcWiiDiscDiagnosticsManifest {
    capture_format_version: u32,
    disc_file_path: String,
    diagnostics_directory_path: String,
    gamecube_ipl_file_path: Option<String>,
    maximum_apploader_callback_instruction_count: u64,
    main_dol_instruction_count: u64,
    main_dol_trace_instruction_count: u64,
    main_dol_read_capture_limit: u64,
    main_dol_write_capture_limit: u64,
    main_dol_capture_address_range_start_hex: Option<String>,
    main_dol_capture_address_range_end_exclusive_hex: Option<String>,
    wii_common_key_indexes: Vec<u8>,
    inspection_json_file_path: String,
    boot_state_json_file_path: String,
    main_dol_step_json_file_path: String,
}

pub(crate) fn run_gc_wii_disc_diagnostics_and_format_output(diagnostics_request: &HeadlessGcWiiDiscDiagnosticsRequest) -> Result<String, DolrusError> {
    let inspection_json_file_path = diagnostics_request.inspection_json_file_path();
    let boot_state_json_file_path = diagnostics_request.boot_state_json_file_path();
    let main_dol_step_json_file_path = diagnostics_request.main_dol_step_json_file_path();
    let diagnostics_manifest_json_file_path = diagnostics_request.diagnostics_manifest_json_file_path();

    let mut inspection_request = HeadlessGcWiiDiscInspectionRequest::new(diagnostics_request.disc_file_path().to_owned())
        .with_inspection_json_file_path(inspection_json_file_path.display().to_string());
    if let Some(gamecube_ipl_file_path) = diagnostics_request.gamecube_ipl_file_path() {
        inspection_request = inspection_request.with_gamecube_ipl_file_path(gamecube_ipl_file_path.to_owned());
    }
    for (common_key_index, common_key_bytes) in diagnostics_request.wii_common_keys() {
        inspection_request = inspection_request.with_wii_common_key(*common_key_index, *common_key_bytes);
    }
    let inspection_output = inspect_gc_wii_disc_and_format_output(&inspection_request)?;

    let mut boot_state_request = HeadlessGcWiiDiscBootStateRequest::new(diagnostics_request.disc_file_path().to_owned())
        .with_launch_capture_json_file_path(boot_state_json_file_path.display().to_string())
        .with_maximum_apploader_callback_instruction_count(diagnostics_request.maximum_apploader_callback_instruction_count());
    if let Some(gamecube_ipl_file_path) = diagnostics_request.gamecube_ipl_file_path() {
        boot_state_request = boot_state_request.with_gamecube_ipl_file_path(gamecube_ipl_file_path.to_owned());
    }
    for (common_key_index, common_key_bytes) in diagnostics_request.wii_common_keys() {
        boot_state_request = boot_state_request.with_wii_common_key(*common_key_index, *common_key_bytes);
    }
    let boot_state_output = boot_gc_wii_disc_to_launch_state_and_format_output(&boot_state_request)?;

    let mut step_request = HeadlessGcWiiDiscMainDolStepRequest::new(diagnostics_request.disc_file_path().to_owned())
        .with_maximum_apploader_callback_instruction_count(diagnostics_request.maximum_apploader_callback_instruction_count())
        .with_main_dol_instruction_count(diagnostics_request.main_dol_instruction_count())
        .with_main_dol_trace_instruction_count(diagnostics_request.main_dol_trace_instruction_count())
        .with_main_dol_read_capture_limit(diagnostics_request.main_dol_read_capture_limit())
        .with_main_dol_write_capture_limit(diagnostics_request.main_dol_write_capture_limit())
        .with_launch_capture_json_file_path(main_dol_step_json_file_path.display().to_string());
    if let Some(gamecube_ipl_file_path) = diagnostics_request.gamecube_ipl_file_path() {
        step_request = step_request.with_gamecube_ipl_file_path(gamecube_ipl_file_path.to_owned());
    }
    if let Some((start_address, end_address_exclusive)) = diagnostics_request.main_dol_capture_address_range() {
        step_request = step_request.with_main_dol_capture_address_range(start_address, end_address_exclusive);
    }
    for (common_key_index, common_key_bytes) in diagnostics_request.wii_common_keys() {
        step_request = step_request.with_wii_common_key(*common_key_index, *common_key_bytes);
    }
    let main_dol_step_output = step_gc_wii_disc_main_dol_and_format_output(&step_request)?;

    let diagnostics_manifest = HeadlessGcWiiDiscDiagnosticsManifest {
        capture_format_version: 1,
        disc_file_path: diagnostics_request.disc_file_path().to_owned(),
        diagnostics_directory_path: diagnostics_request.diagnostics_directory_path().to_owned(),
        gamecube_ipl_file_path: diagnostics_request.gamecube_ipl_file_path().map(str::to_owned),
        maximum_apploader_callback_instruction_count: diagnostics_request.maximum_apploader_callback_instruction_count(),
        main_dol_instruction_count: diagnostics_request.main_dol_instruction_count(),
        main_dol_trace_instruction_count: diagnostics_request.main_dol_trace_instruction_count(),
        main_dol_read_capture_limit: diagnostics_request.main_dol_read_capture_limit(),
        main_dol_write_capture_limit: diagnostics_request.main_dol_write_capture_limit(),
        main_dol_capture_address_range_start_hex: diagnostics_request
            .main_dol_capture_address_range()
            .map(|(start_address, _)| format!("{start_address:#010X}")),
        main_dol_capture_address_range_end_exclusive_hex: diagnostics_request
            .main_dol_capture_address_range()
            .map(|(_, end_address_exclusive)| format!("{end_address_exclusive:#010X}")),
        wii_common_key_indexes: diagnostics_request
            .wii_common_keys()
            .iter()
            .map(|(common_key_index, _)| *common_key_index)
            .collect(),
        inspection_json_file_path: inspection_json_file_path.display().to_string(),
        boot_state_json_file_path: boot_state_json_file_path.display().to_string(),
        main_dol_step_json_file_path: main_dol_step_json_file_path.display().to_string(),
    };
    let diagnostics_manifest_output = maybe_write_json_artifact(
        Some(&diagnostics_manifest_json_file_path.display().to_string()),
        "diagnostics-manifest-output",
        "GC/Wii diagnostics manifest JSON",
        &diagnostics_manifest,
    )?;

    Ok(format!(
        "Dolrus headless GC/Wii disc diagnostics bundle completed.\ndisc path={}\ndiagnostics-directory path={}{}\n\n[inspection]\n{}\n\n[boot-state]\n{}\n\n[main-dol-step]\n{}",
        diagnostics_request.disc_file_path(),
        diagnostics_request.diagnostics_directory_path(),
        diagnostics_manifest_output,
        inspection_output,
        boot_state_output,
        main_dol_step_output,
    ))
}

#[cfg(test)]
mod tests;
