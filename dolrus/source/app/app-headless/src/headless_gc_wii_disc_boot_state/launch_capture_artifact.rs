use std::fs;
use std::path::Path;

use common_errors::DolrusError;
use serde::Serialize;

use super::output_formatting::format_hex_u32;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGcWiiBootStateLaunchCaptureArtifact {
    pub(super) capture_format_version: u32,
    pub(super) console_name: &'static str,
    pub(super) disc_file_path: String,
    pub(super) disc_format: &'static str,
    pub(super) disc_byte_count: usize,
    pub(super) header: HeadlessGcWiiDiscHeaderLaunchCaptureArtifact,
    pub(super) boot: HeadlessGcWiiBootStateBootLaunchCaptureArtifact,
    pub(super) launch: HeadlessPowerPcBootStateLaunchCaptureArtifact,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) gamecube: Option<HeadlessGameCubeBootStateLaunchCaptureArtifact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) wii: Option<HeadlessWiiBootStateLaunchCaptureArtifact>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGcWiiDiscHeaderLaunchCaptureArtifact {
    pub(super) disc_id: String,
    pub(super) game_title: String,
    pub(super) disc_number: u8,
    pub(super) disc_version: u8,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGcWiiBootStateBootLaunchCaptureArtifact {
    pub(super) boot_path: String,
    pub(super) maximum_apploader_callback_instruction_count: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessPowerPcBootStateLaunchCaptureArtifact {
    pub(super) entry_point_address_hex: String,
    pub(super) program_counter_hex: String,
    pub(super) link_register_hex: String,
    pub(super) registers: Vec<HeadlessPowerPcRegisterLaunchCaptureArtifact>,
    pub(super) machine_state: HeadlessPowerPcMachineStateLaunchCaptureArtifact,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessPowerPcRegisterLaunchCaptureArtifact {
    pub(super) name: &'static str,
    pub(super) value_hex: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessPowerPcMachineStateLaunchCaptureArtifact {
    pub(super) privilege_level: String,
    pub(super) instruction_relocation_enabled: bool,
    pub(super) data_relocation_enabled: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGameCubeBootStateLaunchCaptureArtifact {
    pub(super) ipl_provided: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) ipl_path: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessWiiBootStateLaunchCaptureArtifact {
    pub(super) decrypted_data_available: bool,
    pub(super) common_key_indexes: Vec<u8>,
    pub(super) data_partition: HeadlessWiiDataPartitionLaunchCaptureArtifact,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessWiiDataPartitionLaunchCaptureArtifact {
    pub(super) partition_group_index: usize,
    pub(super) partition_index_within_group: usize,
    pub(super) partition_offset_hex: String,
    pub(super) title_id_hex: String,
    pub(super) common_key_index: u8,
}

pub(super) fn build_powerpc_boot_state_launch_capture_artifact(
    entry_point_address: u32,
    program_counter: u32,
    link_register: u32,
    register_values: &[(&'static str, u32)],
    privilege_level: String,
    instruction_relocation_enabled: bool,
    data_relocation_enabled: bool,
) -> HeadlessPowerPcBootStateLaunchCaptureArtifact {
    HeadlessPowerPcBootStateLaunchCaptureArtifact {
        entry_point_address_hex: format_hex_u32(entry_point_address),
        program_counter_hex: format_hex_u32(program_counter),
        link_register_hex: format_hex_u32(link_register),
        registers: register_values
            .iter()
            .map(|(register_name, register_value)| HeadlessPowerPcRegisterLaunchCaptureArtifact {
                name: register_name,
                value_hex: format_hex_u32(*register_value),
            })
            .collect(),
        machine_state: HeadlessPowerPcMachineStateLaunchCaptureArtifact {
            privilege_level,
            instruction_relocation_enabled,
            data_relocation_enabled,
        },
    }
}

pub(super) fn maybe_write_launch_capture_json_artifact(
    launch_capture_json_file_path: Option<&str>,
    launch_capture_artifact: &HeadlessGcWiiBootStateLaunchCaptureArtifact,
) -> Result<String, DolrusError> {
    let Some(launch_capture_json_file_path) = launch_capture_json_file_path else {
        return Ok(String::new());
    };

    let launch_capture_output_path = Path::new(launch_capture_json_file_path);
    if let Some(parent_directory) = launch_capture_output_path.parent()
        && !parent_directory.as_os_str().is_empty()
    {
        fs::create_dir_all(parent_directory).map_err(|error| {
            DolrusError::new(format!(
                "app-headless could not create GC/Wii launch capture directory '{}': {error}",
                parent_directory.display()
            ))
        })?;
    }

    let launch_capture_json = serde_json::to_string_pretty(launch_capture_artifact)
        .map_err(|error| DolrusError::new(format!("app-headless could not serialize GC/Wii launch capture JSON: {error}")))?;
    fs::write(launch_capture_output_path, launch_capture_json).map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not write GC/Wii launch capture JSON file '{}': {error}",
            launch_capture_json_file_path
        ))
    })?;

    Ok(format!("\nlaunch-capture-output path={} format=json", launch_capture_output_path.display()))
}
