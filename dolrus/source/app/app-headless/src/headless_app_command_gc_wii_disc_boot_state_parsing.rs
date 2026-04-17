use std::path::Path;

use app_gc_wii_game_library::resolve_game_library_gc_wii_disc_query;
use common_errors::DolrusError;

use super::HeadlessAppCommand;
use super::headless_app_command_gc_wii_disc_inspection_parsing::parse_wii_common_key;
use super::headless_app_command_parsing::{parse_path_argument, parse_u64_argument};
use crate::headless_gc_wii_disc_boot_state::HeadlessGcWiiDiscBootStateRequest;

pub(super) fn parse_gc_wii_disc_boot_state_arguments(
    arguments: &[String],
    working_directory: &Path,
) -> Result<HeadlessAppCommand, DolrusError> {
    let mut argument_index = 0;
    let mut disc_file_path = None;
    let mut game_library_gc_wii_disc_query = None;
    let mut gamecube_ipl_file_path = None;
    let mut launch_capture_json_file_path = None;
    let mut maximum_apploader_callback_instruction_count = None;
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
            "--max-apploader-callback-instructions" => {
                maximum_apploader_callback_instruction_count = Some(parse_u64_argument(
                    arguments,
                    value_index,
                    "apploader callback instruction count",
                    "--max-apploader-callback-instructions",
                )?);
                argument_index += 2;
            }
            "--launch-capture-json-file" => {
                launch_capture_json_file_path = Some(parse_path_argument(
                    arguments,
                    value_index,
                    "GC/Wii launch capture JSON file",
                    "--launch-capture-json-file",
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
                "app-headless expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-boot-state",
            ));
        }
        (Some(disc_file_path), None) => disc_file_path,
        (None, Some(disc_query)) => resolve_game_library_gc_wii_disc_query(working_directory, &disc_query, "--game-library-gc-wii-disc")?,
        (None, None) => {
            return Err(DolrusError::new(
                "app-headless expected exactly one of --disc-file or --game-library-gc-wii-disc for gc-wii-disc-boot-state",
            ));
        }
    };
    let mut boot_state_request = HeadlessGcWiiDiscBootStateRequest::new(disc_file_path);
    if let Some(gamecube_ipl_file_path) = gamecube_ipl_file_path {
        boot_state_request = boot_state_request.with_gamecube_ipl_file_path(gamecube_ipl_file_path);
    }
    if let Some(maximum_apploader_callback_instruction_count) = maximum_apploader_callback_instruction_count {
        boot_state_request = boot_state_request.with_maximum_apploader_callback_instruction_count(maximum_apploader_callback_instruction_count);
    }
    if let Some(launch_capture_json_file_path) = launch_capture_json_file_path {
        boot_state_request = boot_state_request.with_launch_capture_json_file_path(launch_capture_json_file_path);
    }
    for (common_key_index, common_key_bytes) in wii_common_keys {
        boot_state_request = boot_state_request.with_wii_common_key(common_key_index, common_key_bytes);
    }

    Ok(HeadlessAppCommand::BootGcWiiDiscState { boot_state_request })
}
