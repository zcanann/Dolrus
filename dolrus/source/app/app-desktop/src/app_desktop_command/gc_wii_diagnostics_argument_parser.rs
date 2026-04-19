use std::path::{Path, PathBuf};

use app_gc_wii_game_library::resolve_game_library_gc_wii_disc_query;
use common_errors::DolrusError;

use crate::AppDesktopGcWiiDiscDiagnosticsOptions;

pub(super) fn parse_gc_wii_disc_diagnostics_arguments(
    arguments: &[String],
    working_directory: &Path,
) -> Result<AppDesktopGcWiiDiscDiagnosticsOptions, DolrusError> {
    let mut disc_file_path = None;
    let mut game_library_gc_wii_disc_query = None;
    let mut diagnostics_directory_path = None;
    let mut gamecube_ipl_file_path = None;
    let mut maximum_apploader_callback_instruction_count = None;
    let mut main_dol_instruction_count = None;
    let mut main_dol_trace_instruction_count = None;
    let mut main_dol_read_capture_limit = None;
    let mut main_dol_write_capture_limit = None;
    let mut main_dol_capture_address_start = None;
    let mut main_dol_capture_address_end_exclusive = None;
    let mut wii_common_keys = Vec::new();

    let mut argument_index = 0;
    while argument_index < arguments.len() {
        match arguments[argument_index].as_str() {
            "--disc-file" => {
                let value_index = argument_index + 1;
                disc_file_path = Some(parse_path_argument(arguments, value_index, "GC/Wii disc file", "--disc-file")?);
                argument_index = value_index + 1;
            }
            "--game-library-gc-wii-disc" => {
                let value_index = argument_index + 1;
                let disc_query = arguments
                    .get(value_index)
                    .ok_or_else(|| DolrusError::new("app-desktop expected a repo game-library GC/Wii disc query after --game-library-gc-wii-disc"))?;
                if disc_query.is_empty() {
                    return Err(DolrusError::new(
                        "app-desktop expected a non-empty repo game-library GC/Wii disc query after --game-library-gc-wii-disc",
                    ));
                }

                game_library_gc_wii_disc_query = Some(disc_query.to_owned());
                argument_index = value_index + 1;
            }
            "--diagnostics-directory" => {
                let value_index = argument_index + 1;
                diagnostics_directory_path = Some(parse_path_argument(
                    arguments,
                    value_index,
                    "GC/Wii diagnostics directory",
                    "--diagnostics-directory",
                )?);
                argument_index = value_index + 1;
            }
            "--gamecube-ipl-file" => {
                let value_index = argument_index + 1;
                gamecube_ipl_file_path = Some(parse_path_argument(arguments, value_index, "GameCube IPL file", "--gamecube-ipl-file")?);
                argument_index = value_index + 1;
            }
            "--max-apploader-callback-instructions" => {
                let value_index = argument_index + 1;
                maximum_apploader_callback_instruction_count = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "maximum apploader callback instruction count",
                    "--max-apploader-callback-instructions",
                )?);
                argument_index = value_index + 1;
            }
            "--main-dol-instructions" => {
                let value_index = argument_index + 1;
                main_dol_instruction_count = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "main-DOL instruction count",
                    "--main-dol-instructions",
                )?);
                argument_index = value_index + 1;
            }
            "--main-dol-trace-instructions" => {
                let value_index = argument_index + 1;
                main_dol_trace_instruction_count = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "main-DOL trace instruction count",
                    "--main-dol-trace-instructions",
                )?);
                argument_index = value_index + 1;
            }
            "--main-dol-read-capture-limit" => {
                let value_index = argument_index + 1;
                main_dol_read_capture_limit = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "main-DOL read capture limit",
                    "--main-dol-read-capture-limit",
                )?);
                argument_index = value_index + 1;
            }
            "--main-dol-write-capture-limit" => {
                let value_index = argument_index + 1;
                main_dol_write_capture_limit = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "main-DOL write capture limit",
                    "--main-dol-write-capture-limit",
                )?);
                argument_index = value_index + 1;
            }
            "--main-dol-capture-address-start" => {
                let value_index = argument_index + 1;
                main_dol_capture_address_start = Some(parse_u32_argument(
                    arguments,
                    value_index,
                    "main-DOL capture address start",
                    "--main-dol-capture-address-start",
                )?);
                argument_index = value_index + 1;
            }
            "--main-dol-capture-address-end" => {
                let value_index = argument_index + 1;
                main_dol_capture_address_end_exclusive = Some(parse_u32_argument(
                    arguments,
                    value_index,
                    "main-DOL capture address end",
                    "--main-dol-capture-address-end",
                )?);
                argument_index = value_index + 1;
            }
            "--wii-common-key" => {
                let value_index = argument_index + 1;
                wii_common_keys.push(parse_wii_common_key(arguments, value_index)?);
                argument_index = value_index + 1;
            }
            unknown_option if unknown_option.starts_with('-') => {
                return Err(DolrusError::new(format!(
                    "app-desktop does not recognize GC/Wii diagnostics option '{unknown_option}'"
                )));
            }
            unknown_argument => {
                return Err(DolrusError::new(format!(
                    "app-desktop does not recognize GC/Wii diagnostics argument '{unknown_argument}'"
                )));
            }
        }
    }

    let (disc_file_path, game_library_gc_wii_disc_query) = match (disc_file_path, game_library_gc_wii_disc_query) {
        (Some(_), Some(_)) => {
            return Err(DolrusError::new(
                "app-desktop expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-diagnostics",
            ));
        }
        (Some(disc_file_path), None) => (disc_file_path, None),
        (None, Some(game_library_gc_wii_disc_query)) => (
            PathBuf::from(resolve_game_library_gc_wii_disc_query(
                working_directory,
                &game_library_gc_wii_disc_query,
                "--game-library-gc-wii-disc",
            )?),
            Some(game_library_gc_wii_disc_query),
        ),
        (None, None) => {
            return Err(DolrusError::new(
                "app-desktop expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-diagnostics",
            ));
        }
    };
    let mut diagnostics_options = AppDesktopGcWiiDiscDiagnosticsOptions::new(disc_file_path);
    if let Some(game_library_gc_wii_disc_query) = game_library_gc_wii_disc_query {
        diagnostics_options = diagnostics_options.with_game_library_gc_wii_disc_query(game_library_gc_wii_disc_query);
    }
    if let Some(diagnostics_directory_path) = diagnostics_directory_path {
        diagnostics_options = diagnostics_options.with_diagnostics_directory_path(diagnostics_directory_path);
    }
    if let Some(gamecube_ipl_file_path) = gamecube_ipl_file_path {
        diagnostics_options = diagnostics_options.with_gamecube_ipl_file_path(gamecube_ipl_file_path);
    }
    if let Some(maximum_apploader_callback_instruction_count) = maximum_apploader_callback_instruction_count {
        diagnostics_options = diagnostics_options.with_maximum_apploader_callback_instruction_count(maximum_apploader_callback_instruction_count);
    }
    if let Some(main_dol_instruction_count) = main_dol_instruction_count {
        diagnostics_options = diagnostics_options.with_main_dol_instruction_count(main_dol_instruction_count);
    }
    if let Some(main_dol_trace_instruction_count) = main_dol_trace_instruction_count {
        diagnostics_options = diagnostics_options.with_main_dol_trace_instruction_count(main_dol_trace_instruction_count);
    }
    if let Some(main_dol_read_capture_limit) = main_dol_read_capture_limit {
        diagnostics_options = diagnostics_options.with_main_dol_read_capture_limit(main_dol_read_capture_limit);
    }
    if let Some(main_dol_write_capture_limit) = main_dol_write_capture_limit {
        diagnostics_options = diagnostics_options.with_main_dol_write_capture_limit(main_dol_write_capture_limit);
    }

    match (main_dol_capture_address_start, main_dol_capture_address_end_exclusive) {
        (Some(start_address), Some(end_address_exclusive)) => {
            diagnostics_options = diagnostics_options.with_main_dol_capture_address_range(start_address, end_address_exclusive);
        }
        (None, None) => {}
        _ => {
            return Err(DolrusError::new(
                "app-desktop expected both --main-dol-capture-address-start and --main-dol-capture-address-end together for gc-wii-disc-diagnostics",
            ));
        }
    }

    for (common_key_index, common_key_bytes) in wii_common_keys {
        diagnostics_options = diagnostics_options.with_wii_common_key(common_key_index, common_key_bytes);
    }

    Ok(diagnostics_options)
}

fn parse_path_argument(
    arguments: &[String],
    value_index: usize,
    path_label: &str,
    option_name: &str,
) -> Result<PathBuf, DolrusError> {
    let path_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-desktop expected {path_label} after {option_name}")))?;
    if path_value.is_empty() {
        return Err(DolrusError::new(format!("app-desktop expected a non-empty {path_label} after {option_name}")));
    }

    Ok(PathBuf::from(path_value))
}

fn parse_u64_argument(
    arguments: &[String],
    value_index: usize,
    value_label: &str,
    option_name: &str,
) -> Result<u64, DolrusError> {
    let value_text = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-desktop expected {value_label} after {option_name}")))?;
    value_text.parse::<u64>().map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not parse the {value_label} '{value_text}' after {option_name}: {error}"
        ))
    })
}

fn parse_u32_argument(
    arguments: &[String],
    value_index: usize,
    value_label: &str,
    option_name: &str,
) -> Result<u32, DolrusError> {
    let value_text = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-desktop expected {value_label} after {option_name}")))?;
    parse_u32_value(value_text).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not parse the {value_label} '{value_text}' after {option_name}: {error}"
        ))
    })
}

fn parse_u32_value(value_text: &str) -> Result<u32, std::num::ParseIntError> {
    if let Some(hexadecimal_value_text) = value_text
        .strip_prefix("0x")
        .or_else(|| value_text.strip_prefix("0X"))
    {
        return u32::from_str_radix(hexadecimal_value_text, 16);
    }

    value_text.parse::<u32>()
}

fn parse_wii_common_key(
    arguments: &[String],
    value_index: usize,
) -> Result<(u8, [u8; 16]), DolrusError> {
    let encoded_common_key = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new("app-desktop expected INDEX=HEXKEY after --wii-common-key"))?;
    let (index_text, hex_key_text) = encoded_common_key.split_once('=').ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop expected INDEX=HEXKEY after --wii-common-key, but received '{encoded_common_key}'"
        ))
    })?;

    let common_key_index = index_text.parse::<u8>().map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not parse the Wii common key index '{index_text}' before --wii-common-key: {error}"
        ))
    })?;

    let common_key_hex = hex_key_text.trim();
    if common_key_hex.len() != 32 {
        return Err(DolrusError::new(format!(
            "app-desktop expected 32 hex characters after --wii-common-key, but received {} in '{common_key_hex}'",
            common_key_hex.len()
        )));
    }

    let mut common_key_bytes = [0u8; 16];
    for byte_index in 0..common_key_bytes.len() {
        let hex_byte_start = byte_index * 2;
        let hex_byte_end = hex_byte_start + 2;
        common_key_bytes[byte_index] = u8::from_str_radix(&common_key_hex[hex_byte_start..hex_byte_end], 16).map_err(|error| {
            DolrusError::new(format!(
                "app-desktop could not parse the Wii common key bytes '{common_key_hex}' after --wii-common-key: {error}"
            ))
        })?;
    }

    Ok((common_key_index, common_key_bytes))
}
