use std::path::Path;

use app_gc_wii_game_library::resolve_game_library_gc_wii_disc_query;
use common_errors::DolrusError;

use super::HeadlessAppCommand;
use super::headless_app_command_gc_wii_disc_inspection_parsing::parse_wii_common_key;
use super::headless_app_command_parsing::{parse_path_argument, parse_u32_numeric_argument, parse_u64_argument};
use crate::headless_gc_wii_disc_diagnostics::HeadlessGcWiiDiscDiagnosticsRequest;

pub(super) fn parse_gc_wii_disc_diagnostics_arguments(
    arguments: &[String],
    working_directory: &Path,
) -> Result<HeadlessAppCommand, DolrusError> {
    let mut argument_index = 0;
    let mut disc_file_path = None;
    let mut game_library_gc_wii_disc_query = None;
    let mut gamecube_ipl_file_path = None;
    let mut diagnostics_directory_path = None;
    let mut maximum_apploader_callback_instruction_count = None;
    let mut main_dol_instruction_count = None;
    let mut main_dol_trace_instruction_count = None;
    let mut main_dol_read_capture_limit = None;
    let mut main_dol_write_capture_limit = None;
    let mut main_dol_capture_address_start = None;
    let mut main_dol_capture_address_end = None;
    let mut wii_common_keys = Vec::new();

    while argument_index < arguments.len() {
        let flag = &arguments[argument_index];
        let value_index = argument_index + 1;

        match flag.as_str() {
            "-h" | "--help" => return Ok(HeadlessAppCommand::HelpRequested),
            "--disc-file" => {
                disc_file_path = Some(parse_path_argument(arguments, value_index, "disc file", "--disc-file")?);
                argument_index += 2;
            }
            "--game-library-gc-wii-disc" => {
                game_library_gc_wii_disc_query = Some(parse_path_argument(
                    arguments,
                    value_index,
                    "repo game-library GC/Wii disc query",
                    "--game-library-gc-wii-disc",
                )?);
                argument_index += 2;
            }
            "--gamecube-ipl-file" => {
                gamecube_ipl_file_path = Some(parse_path_argument(arguments, value_index, "GameCube IPL file", "--gamecube-ipl-file")?);
                argument_index += 2;
            }
            "--diagnostics-directory" => {
                diagnostics_directory_path = Some(parse_path_argument(
                    arguments,
                    value_index,
                    "GC/Wii diagnostics directory",
                    "--diagnostics-directory",
                )?);
                argument_index += 2;
            }
            "--wii-common-key" => {
                let raw_value = arguments
                    .get(value_index)
                    .ok_or_else(|| DolrusError::new("app-headless expected an INDEX=HEXKEY value after --wii-common-key"))?;
                let (common_key_index, common_key_bytes) = parse_wii_common_key(raw_value)?;
                wii_common_keys.push((common_key_index, common_key_bytes));
                argument_index += 2;
            }
            "--max-apploader-callback-instructions" => {
                maximum_apploader_callback_instruction_count = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "apploader callback instruction count",
                    "--max-apploader-callback-instructions",
                )?);
                argument_index += 2;
            }
            "--main-dol-instructions" => {
                main_dol_instruction_count = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "main DOL instruction count",
                    "--main-dol-instructions",
                )?);
                argument_index += 2;
            }
            "--main-dol-trace-instructions" => {
                main_dol_trace_instruction_count = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "main DOL trace instruction count",
                    "--main-dol-trace-instructions",
                )?);
                argument_index += 2;
            }
            "--main-dol-read-capture-limit" => {
                main_dol_read_capture_limit = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "main DOL read capture limit",
                    "--main-dol-read-capture-limit",
                )?);
                argument_index += 2;
            }
            "--main-dol-write-capture-limit" => {
                main_dol_write_capture_limit = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "main DOL write capture limit",
                    "--main-dol-write-capture-limit",
                )?);
                argument_index += 2;
            }
            "--main-dol-capture-address-start" => {
                let raw_value = arguments
                    .get(value_index)
                    .ok_or_else(|| DolrusError::new("app-headless expected a main DOL capture address start after --main-dol-capture-address-start"))?;
                main_dol_capture_address_start = Some(parse_u32_numeric_argument(
                    raw_value,
                    "main DOL capture address start",
                    "--main-dol-capture-address-start",
                )?);
                argument_index += 2;
            }
            "--main-dol-capture-address-end" => {
                let raw_value = arguments
                    .get(value_index)
                    .ok_or_else(|| DolrusError::new("app-headless expected a main DOL capture address end after --main-dol-capture-address-end"))?;
                main_dol_capture_address_end = Some(parse_u32_numeric_argument(
                    raw_value,
                    "main DOL capture address end",
                    "--main-dol-capture-address-end",
                )?);
                argument_index += 2;
            }
            _ => {
                return Err(DolrusError::new(format!("app-headless does not recognize option '{}'", flag)));
            }
        }
    }

    let disc_file_path = match (disc_file_path, game_library_gc_wii_disc_query) {
        (Some(_), Some(_)) => {
            return Err(DolrusError::new(
                "app-headless expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-diagnostics",
            ));
        }
        (Some(disc_file_path), None) => disc_file_path,
        (None, Some(disc_query)) => resolve_game_library_gc_wii_disc_query(working_directory, &disc_query, "--game-library-gc-wii-disc")?,
        (None, None) => {
            return Err(DolrusError::new(
                "app-headless expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-diagnostics",
            ));
        }
    };
    let diagnostics_directory_path =
        diagnostics_directory_path.ok_or_else(|| DolrusError::new("app-headless expected --diagnostics-directory PATH for gc-wii-disc-diagnostics"))?;
    let mut diagnostics_request = HeadlessGcWiiDiscDiagnosticsRequest::new(disc_file_path, diagnostics_directory_path);
    if let Some(gamecube_ipl_file_path) = gamecube_ipl_file_path {
        diagnostics_request = diagnostics_request.with_gamecube_ipl_file_path(gamecube_ipl_file_path);
    }
    if let Some(maximum_apploader_callback_instruction_count) = maximum_apploader_callback_instruction_count {
        diagnostics_request = diagnostics_request.with_maximum_apploader_callback_instruction_count(maximum_apploader_callback_instruction_count);
    }
    if let Some(main_dol_instruction_count) = main_dol_instruction_count {
        diagnostics_request = diagnostics_request.with_main_dol_instruction_count(main_dol_instruction_count);
    }
    if let Some(main_dol_trace_instruction_count) = main_dol_trace_instruction_count {
        diagnostics_request = diagnostics_request.with_main_dol_trace_instruction_count(main_dol_trace_instruction_count);
    }
    if let Some(main_dol_read_capture_limit) = main_dol_read_capture_limit {
        diagnostics_request = diagnostics_request.with_main_dol_read_capture_limit(main_dol_read_capture_limit);
    }
    if let Some(main_dol_write_capture_limit) = main_dol_write_capture_limit {
        diagnostics_request = diagnostics_request.with_main_dol_write_capture_limit(main_dol_write_capture_limit);
    }
    match (main_dol_capture_address_start, main_dol_capture_address_end) {
        (Some(main_dol_capture_address_start), Some(main_dol_capture_address_end)) => {
            if main_dol_capture_address_end <= main_dol_capture_address_start {
                return Err(DolrusError::new(format!(
                    "app-headless expected --main-dol-capture-address-end ({main_dol_capture_address_end:#010X}) to be greater than --main-dol-capture-address-start ({main_dol_capture_address_start:#010X})"
                )));
            }

            diagnostics_request = diagnostics_request.with_main_dol_capture_address_range(main_dol_capture_address_start, main_dol_capture_address_end);
        }
        (None, None) => {}
        _ => {
            return Err(DolrusError::new(
                "app-headless expected both --main-dol-capture-address-start and --main-dol-capture-address-end together for gc-wii-disc-diagnostics",
            ));
        }
    }
    for (common_key_index, common_key_bytes) in wii_common_keys {
        diagnostics_request = diagnostics_request.with_wii_common_key(common_key_index, common_key_bytes);
    }

    Ok(HeadlessAppCommand::RunGcWiiDiscDiagnostics { diagnostics_request })
}
