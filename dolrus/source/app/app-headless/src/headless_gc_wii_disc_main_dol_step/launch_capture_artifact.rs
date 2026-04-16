use std::fs;
use std::path::Path;

use common_errors::DolrusError;
use emulation_powerpc_interpreter::PowerPcInterpreterRunOutcome;
use serde::Serialize;

use super::output_formatting::{format_hex_u32, format_hex_u32_with_byte_width, format_stop_reason};
use super::{HeadlessPowerPcInstructionTraceLine, HeadlessPowerPcMainRamReadCaptureLine, HeadlessPowerPcMainRamWriteCaptureLine};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGcWiiMainDolLaunchCaptureArtifact {
    pub(super) capture_format_version: u32,
    pub(super) console_name: &'static str,
    pub(super) disc_file_path: String,
    pub(super) disc_format: &'static str,
    pub(super) disc_byte_count: usize,
    pub(super) header: HeadlessGcWiiDiscHeaderLaunchCaptureArtifact,
    pub(super) boot: HeadlessGcWiiMainDolBootLaunchCaptureArtifact,
    pub(super) launch: HeadlessPowerPcMainDolLaunchCaptureArtifact,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) gamecube: Option<HeadlessGameCubeMainDolLaunchCaptureArtifact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) wii: Option<HeadlessWiiMainDolLaunchCaptureArtifact>,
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
pub(super) struct HeadlessGcWiiMainDolBootLaunchCaptureArtifact {
    pub(super) boot_path: String,
    pub(super) maximum_apploader_callback_instruction_count: u64,
    pub(super) main_dol_instruction_count: u64,
    pub(super) main_dol_trace_instruction_count: u64,
    pub(super) main_dol_read_capture_limit: u64,
    pub(super) main_dol_write_capture_limit: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) main_dol_capture_address_range_start_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) main_dol_capture_address_range_end_exclusive_hex: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessPowerPcMainDolLaunchCaptureArtifact {
    pub(super) entry_point_address_hex: String,
    pub(super) launch_program_counter_hex: String,
    pub(super) run_outcome: HeadlessPowerPcRunOutcomeLaunchCaptureArtifact,
    pub(super) final_state: HeadlessPowerPcFinalStateLaunchCaptureArtifact,
    pub(super) instruction_trace_requested_count: u64,
    pub(super) instruction_trace_captured_count: usize,
    pub(super) instruction_trace: Vec<HeadlessPowerPcInstructionTraceLaunchCaptureArtifact>,
    pub(super) main_ram_read_capture_requested_count: u64,
    pub(super) main_ram_read_capture_captured_count: usize,
    pub(super) main_ram_read_capture: Vec<HeadlessPowerPcMainRamReadCaptureLaunchCaptureArtifact>,
    pub(super) main_ram_write_capture_requested_count: u64,
    pub(super) main_ram_write_capture_captured_count: usize,
    pub(super) main_ram_write_capture: Vec<HeadlessPowerPcMainRamWriteCaptureLaunchCaptureArtifact>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessPowerPcRunOutcomeLaunchCaptureArtifact {
    pub(super) executed_instruction_count: u64,
    pub(super) stop_reason: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessPowerPcFinalStateLaunchCaptureArtifact {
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
pub(super) struct HeadlessPowerPcInstructionTraceLaunchCaptureArtifact {
    pub(super) step_index: u64,
    pub(super) program_counter_hex: String,
    pub(super) instruction_word_hex: String,
    pub(super) next_program_counter_hex: String,
    pub(super) link_register_hex: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessPowerPcMainRamReadCaptureLaunchCaptureArtifact {
    pub(super) step_index: u64,
    pub(super) address_hex: String,
    pub(super) byte_width: u8,
    pub(super) value_hex: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessPowerPcMainRamWriteCaptureLaunchCaptureArtifact {
    pub(super) step_index: u64,
    pub(super) address_hex: String,
    pub(super) byte_width: u8,
    pub(super) value_hex: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessGameCubeMainDolLaunchCaptureArtifact {
    pub(super) ipl_provided: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) ipl_path: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HeadlessWiiMainDolLaunchCaptureArtifact {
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

pub(super) fn build_powerpc_launch_capture_artifact(
    entry_point_address: u32,
    launch_program_counter: u32,
    run_outcome: PowerPcInterpreterRunOutcome,
    trace_lines: &[HeadlessPowerPcInstructionTraceLine],
    requested_trace_instruction_count: u64,
    main_ram_read_captures: &[HeadlessPowerPcMainRamReadCaptureLine],
    requested_read_capture_count: u64,
    main_ram_write_captures: &[HeadlessPowerPcMainRamWriteCaptureLine],
    requested_write_capture_count: u64,
    final_program_counter: u32,
    final_link_register: u32,
    register_values: &[(&'static str, u32)],
    privilege_level: String,
    instruction_relocation_enabled: bool,
    data_relocation_enabled: bool,
) -> HeadlessPowerPcMainDolLaunchCaptureArtifact {
    HeadlessPowerPcMainDolLaunchCaptureArtifact {
        entry_point_address_hex: format_hex_u32(entry_point_address),
        launch_program_counter_hex: format_hex_u32(launch_program_counter),
        run_outcome: HeadlessPowerPcRunOutcomeLaunchCaptureArtifact {
            executed_instruction_count: run_outcome.executed_instruction_count(),
            stop_reason: format_stop_reason(run_outcome),
        },
        final_state: HeadlessPowerPcFinalStateLaunchCaptureArtifact {
            program_counter_hex: format_hex_u32(final_program_counter),
            link_register_hex: format_hex_u32(final_link_register),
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
        },
        instruction_trace_requested_count: requested_trace_instruction_count,
        instruction_trace_captured_count: trace_lines.len(),
        instruction_trace: trace_lines
            .iter()
            .map(|trace_line| HeadlessPowerPcInstructionTraceLaunchCaptureArtifact {
                step_index: trace_line.step_index,
                program_counter_hex: format_hex_u32(trace_line.program_counter),
                instruction_word_hex: format_hex_u32(trace_line.instruction_word),
                next_program_counter_hex: format_hex_u32(trace_line.next_program_counter),
                link_register_hex: format_hex_u32(trace_line.link_register),
            })
            .collect(),
        main_ram_read_capture_requested_count: requested_read_capture_count,
        main_ram_read_capture_captured_count: main_ram_read_captures.len(),
        main_ram_read_capture: main_ram_read_captures
            .iter()
            .map(|read_capture| HeadlessPowerPcMainRamReadCaptureLaunchCaptureArtifact {
                step_index: read_capture.step_index,
                address_hex: format_hex_u32(read_capture.address),
                byte_width: read_capture.byte_width,
                value_hex: format_hex_u32_with_byte_width(read_capture.value, read_capture.byte_width),
            })
            .collect(),
        main_ram_write_capture_requested_count: requested_write_capture_count,
        main_ram_write_capture_captured_count: main_ram_write_captures.len(),
        main_ram_write_capture: main_ram_write_captures
            .iter()
            .map(|write_capture| HeadlessPowerPcMainRamWriteCaptureLaunchCaptureArtifact {
                step_index: write_capture.step_index,
                address_hex: format_hex_u32(write_capture.address),
                byte_width: write_capture.byte_width,
                value_hex: format_hex_u32_with_byte_width(write_capture.value, write_capture.byte_width),
            })
            .collect(),
    }
}

pub(super) fn maybe_write_launch_capture_json_artifact(
    launch_capture_json_file_path: Option<&str>,
    launch_capture_artifact: &HeadlessGcWiiMainDolLaunchCaptureArtifact,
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
