use std::path::Path;

use app_gba_game_library::{resolve_game_library_gba_rom_query_without_console, resolve_game_library_gba_save_file_path_from_rom_path_without_console};
use common_errors::DolrusError;

use super::HeadlessAppCommand;
use super::headless_app_command_parsing::parse_path_argument;
use crate::headless_gba_cartridge_inspection::HeadlessGbaCartridgeInspectionRequest;

pub(super) fn parse_gba_cartridge_inspect_arguments(
    arguments: &[String],
    working_directory: &Path,
) -> Result<HeadlessAppCommand, DolrusError> {
    let mut argument_index = 0;
    let mut cartridge_rom_file_path = None;
    let mut cartridge_rom_source_flag = None;
    let mut cartridge_save_file_path = None;
    let mut cartridge_save_source_flag = None;
    let mut derive_game_library_gba_save_path = false;
    let mut e_reader_scan_card_file_paths = Vec::new();

    while argument_index < arguments.len() {
        let flag = &arguments[argument_index];
        let value_index = argument_index + 1;

        match flag.as_str() {
            "-h" | "--help" => return Ok(HeadlessAppCommand::HelpRequested),
            "--cartridge-rom-file" => {
                reject_conflicting_source_flags(
                    cartridge_rom_source_flag,
                    "--cartridge-rom-file",
                    "--game-library-gba-rom",
                    flag,
                    "cartridge ROM media",
                )?;
                cartridge_rom_source_flag = Some(flag.as_str());
                cartridge_rom_file_path = Some(parse_path_argument(arguments, value_index, "cartridge ROM file", "--cartridge-rom-file")?);
                argument_index += 2;
            }
            "--game-library-gba-rom" => {
                reject_conflicting_source_flags(
                    cartridge_rom_source_flag,
                    "--cartridge-rom-file",
                    "--game-library-gba-rom",
                    flag,
                    "cartridge ROM media",
                )?;
                cartridge_rom_source_flag = Some(flag.as_str());
                let rom_query = parse_path_argument(arguments, value_index, "repo game-library GBA ROM query", "--game-library-gba-rom")?;
                cartridge_rom_file_path = Some(resolve_game_library_gba_rom_query_without_console(
                    working_directory,
                    &rom_query,
                    "--game-library-gba-rom",
                )?);
                argument_index += 2;
            }
            "--cartridge-save-file" => {
                reject_conflicting_source_flags(
                    cartridge_save_source_flag,
                    "--cartridge-save-file",
                    "--game-library-gba-save",
                    flag,
                    "cartridge save media",
                )?;
                cartridge_save_source_flag = Some(flag.as_str());
                cartridge_save_file_path = Some(parse_path_argument(arguments, value_index, "cartridge save file", "--cartridge-save-file")?);
                argument_index += 2;
            }
            "--game-library-gba-save" => {
                reject_conflicting_source_flags(
                    cartridge_save_source_flag,
                    "--cartridge-save-file",
                    "--game-library-gba-save",
                    flag,
                    "cartridge save media",
                )?;
                cartridge_save_source_flag = Some(flag.as_str());
                derive_game_library_gba_save_path = true;
                argument_index += 1;
            }
            "--e-reader-scan-card-file" => {
                e_reader_scan_card_file_paths.push(parse_path_argument(
                    arguments,
                    value_index,
                    "e-reader scan card file",
                    "--e-reader-scan-card-file",
                )?);
                argument_index += 2;
            }
            _ => {
                return Err(DolrusError::new(format!("app-headless does not recognize option '{}'", flag)));
            }
        }
    }

    let cartridge_rom_file_path = cartridge_rom_file_path
        .ok_or_else(|| DolrusError::new("app-headless expected exactly one of --cartridge-rom-file or --game-library-gba-rom for gba-cartridge-inspect"))?;

    let resolved_cartridge_save_file_path = if derive_game_library_gba_save_path {
        Some(resolve_game_library_gba_save_file_path_from_rom_path_without_console(
            working_directory,
            &cartridge_rom_file_path,
            "--game-library-gba-save",
        )?)
    } else {
        cartridge_save_file_path
    };

    let mut inspection_request = HeadlessGbaCartridgeInspectionRequest::new(cartridge_rom_file_path);
    if let Some(cartridge_save_file_path) = resolved_cartridge_save_file_path {
        inspection_request = inspection_request.with_cartridge_save_file_path(cartridge_save_file_path);
    }
    for e_reader_scan_card_file_path in e_reader_scan_card_file_paths {
        inspection_request = inspection_request.with_e_reader_scan_card_file_path(e_reader_scan_card_file_path);
    }

    Ok(HeadlessAppCommand::InspectGbaCartridge { inspection_request })
}

fn reject_conflicting_source_flags(
    existing_flag: Option<&str>,
    first_flag: &str,
    second_flag: &str,
    new_flag: &str,
    media_description: &str,
) -> Result<(), DolrusError> {
    match existing_flag {
        Some(existing_flag) if existing_flag != new_flag => Err(DolrusError::new(format!(
            "app-headless expected at most one of {first_flag} or {second_flag} while configuring {media_description} for gba-cartridge-inspect"
        ))),
        _ => Ok(()),
    }
}
