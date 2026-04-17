use std::path::Path;

use app_gc_wii_game_library::resolve_game_library_gc_wii_disc_query;
use common_errors::DolrusError;

use super::HeadlessAppCommand;
use super::headless_app_command_parsing::parse_path_argument;
use crate::headless_gc_wii_disc_inspection::HeadlessGcWiiDiscInspectionRequest;

pub(super) fn parse_gc_wii_disc_inspect_arguments(
    arguments: &[String],
    working_directory: &Path,
) -> Result<HeadlessAppCommand, DolrusError> {
    let mut argument_index = 0;
    let mut disc_file_path = None;
    let mut game_library_gc_wii_disc_query = None;
    let mut gamecube_ipl_file_path = None;
    let mut inspection_json_file_path = None;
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
            "--wii-common-key" => {
                let raw_value = arguments
                    .get(value_index)
                    .ok_or_else(|| DolrusError::new("app-headless expected an INDEX=HEXKEY value after --wii-common-key"))?;
                let (common_key_index, common_key_bytes) = parse_wii_common_key(raw_value)?;
                wii_common_keys.push((common_key_index, common_key_bytes));
                argument_index += 2;
            }
            "--inspection-json-file" => {
                inspection_json_file_path = Some(parse_path_argument(
                    arguments,
                    value_index,
                    "GC/Wii inspection JSON file",
                    "--inspection-json-file",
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
                "app-headless expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-inspect",
            ));
        }
        (Some(disc_file_path), None) => disc_file_path,
        (None, Some(disc_query)) => resolve_game_library_gc_wii_disc_query(working_directory, &disc_query, "--game-library-gc-wii-disc")?,
        (None, None) => {
            return Err(DolrusError::new(
                "app-headless expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-inspect",
            ));
        }
    };
    let mut inspection_request = HeadlessGcWiiDiscInspectionRequest::new(disc_file_path);
    if let Some(gamecube_ipl_file_path) = gamecube_ipl_file_path {
        inspection_request = inspection_request.with_gamecube_ipl_file_path(gamecube_ipl_file_path);
    }
    if let Some(inspection_json_file_path) = inspection_json_file_path {
        inspection_request = inspection_request.with_inspection_json_file_path(inspection_json_file_path);
    }
    for (common_key_index, common_key_bytes) in wii_common_keys {
        inspection_request = inspection_request.with_wii_common_key(common_key_index, common_key_bytes);
    }

    Ok(HeadlessAppCommand::InspectGcWiiDisc { inspection_request })
}

pub(super) fn parse_wii_common_key(raw_value: &str) -> Result<(u8, [u8; 16]), DolrusError> {
    let Some((common_key_index_text, common_key_hex_text)) = raw_value.split_once('=') else {
        return Err(DolrusError::new(format!(
            "app-headless expected --wii-common-key in INDEX=HEXKEY form, but received '{}'",
            raw_value
        )));
    };
    let common_key_index = common_key_index_text.parse::<u8>().map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not parse Wii common key index '{}' before --wii-common-key: {error}",
            common_key_index_text
        ))
    })?;
    let sanitized_hex_text = common_key_hex_text
        .strip_prefix("0x")
        .or_else(|| common_key_hex_text.strip_prefix("0X"))
        .unwrap_or(common_key_hex_text)
        .replace('_', "");
    if sanitized_hex_text.len() != 32 {
        return Err(DolrusError::new(format!(
            "app-headless expected exactly 32 hex digits for --wii-common-key, but received '{}'",
            common_key_hex_text
        )));
    }

    let mut fixed_common_key_bytes = [0u8; 16];
    for byte_index in 0..fixed_common_key_bytes.len() {
        let hex_offset = byte_index * 2;
        fixed_common_key_bytes[byte_index] = u8::from_str_radix(&sanitized_hex_text[hex_offset..hex_offset + 2], 16).map_err(|error| {
            DolrusError::new(format!(
                "app-headless could not parse Wii common key bytes '{}' after --wii-common-key: {error}",
                common_key_hex_text
            ))
        })?;
    }

    Ok((common_key_index, fixed_common_key_bytes))
}
