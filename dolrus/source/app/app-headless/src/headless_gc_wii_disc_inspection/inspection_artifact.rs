use common_errors::DolrusError;
use serde::Serialize;

use crate::headless_gc_wii_json_artifact_writer::maybe_write_json_artifact;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGcWiiDiscInspectionArtifact {
    pub(super) capture_format_version: u32,
    pub(super) console_name: &'static str,
    pub(super) disc_file_path: String,
    pub(super) disc_format: &'static str,
    pub(super) disc_byte_count: usize,
    pub(super) header: HeadlessGcWiiDiscHeaderInspectionArtifact,
    pub(super) boot: HeadlessGcWiiDiscBootInspectionArtifact,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) gamecube: Option<HeadlessGameCubeDiscInspectionArtifact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) wii: Option<HeadlessWiiDiscInspectionArtifact>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGcWiiDiscHeaderInspectionArtifact {
    pub(super) disc_id: String,
    pub(super) game_title: String,
    pub(super) disc_number: u8,
    pub(super) disc_version: u8,
    pub(super) audio_streaming_enabled: bool,
    pub(super) streaming_buffer_size: u8,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGcWiiDiscBootInspectionArtifact {
    pub(super) boot_path: String,
    pub(super) game_code: String,
    pub(super) region_code: String,
    pub(super) maker_code: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGcWiiDiscApploaderInspectionArtifact {
    pub(super) offset_hex: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) absolute_offset_hex: Option<String>,
    pub(super) build_date: String,
    pub(super) entry_point_address_hex: String,
    pub(super) code_byte_count: u32,
    pub(super) trailer_byte_count: u32,
    pub(super) total_byte_count: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGcWiiDiscMainDolInspectionArtifact {
    pub(super) entry_point_address_hex: String,
    pub(super) section_count: usize,
    pub(super) image_byte_count: usize,
    pub(super) bss_start_address_hex: String,
    pub(super) bss_byte_count: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGcWiiDiscFstInspectionArtifact {
    pub(super) offset_hex: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) absolute_offset_hex: Option<String>,
    pub(super) size_byte_count: u32,
    pub(super) maximum_size_byte_count: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGameCubeDiscInspectionArtifact {
    pub(super) apploader: HeadlessGcWiiDiscApploaderInspectionArtifact,
    pub(super) main_dol: HeadlessGcWiiDiscMainDolInspectionArtifact,
    pub(super) fst: HeadlessGcWiiDiscFstInspectionArtifact,
    pub(super) ipl: HeadlessGameCubeIplInspectionArtifact,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGameCubeIplInspectionArtifact {
    pub(super) provided: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) ipl_path: Option<String>,
    pub(super) ipl_byte_count: usize,
    pub(super) bootstrap_byte_count: usize,
    pub(super) apploader_handoff_state_available: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessWiiDiscInspectionArtifact {
    pub(super) data_partition: HeadlessWiiDataPartitionInspectionArtifact,
    pub(super) decrypted_data_available: bool,
    pub(super) common_key_indexes: Vec<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) apploader: Option<HeadlessGcWiiDiscApploaderInspectionArtifact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) main_dol: Option<HeadlessGcWiiDiscMainDolInspectionArtifact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) fst: Option<HeadlessGcWiiDiscFstInspectionArtifact>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessWiiDataPartitionInspectionArtifact {
    pub(super) partition_group_index: usize,
    pub(super) partition_index_within_group: usize,
    pub(super) partition_table_entry_offset_hex: String,
    pub(super) partition_offset_hex: String,
    pub(super) data_offset_hex: String,
    pub(super) data_byte_count: u64,
    pub(super) title_id_hex: String,
    pub(super) common_key_index: u8,
}

pub(super) fn maybe_write_inspection_json_artifact(
    inspection_json_file_path: Option<&str>,
    inspection_artifact: &HeadlessGcWiiDiscInspectionArtifact,
) -> Result<String, DolrusError> {
    maybe_write_json_artifact(inspection_json_file_path, "inspection-output", "GC/Wii inspection JSON", inspection_artifact)
}
