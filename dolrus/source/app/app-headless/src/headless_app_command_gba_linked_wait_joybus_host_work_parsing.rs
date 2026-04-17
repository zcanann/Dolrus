use std::path::Path;

use app_gba_game_library::{resolve_game_library_gba_bios_file_path, resolve_game_library_gba_rom_query};
use common_errors::DolrusError;
use emulation_session_types::SessionId;

use super::headless_app_command_gba_linked_game_library_resolution::resolve_pending_game_library_gba_save_flags;
use super::headless_app_command_gba_linked_parsing_shared::{
    GbaLinkedRenderOutputs, build_gba_linked_command_with_default_scripts, reject_conflicting_output_detail_flag,
};
use super::headless_app_command_parsing::{
    finalize_machine_count_from_owner_configuration, parse_console_indexed_path_argument, parse_path_argument, parse_u64_argument, parse_usize_argument,
};
use super::{HeadlessAppCommand, HeadlessAppOutputDetail};
use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackScript;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget, HeadlessGbaLinkedSessionJoybusBootstrap,
};
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;
use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunConfiguration;

pub(super) fn parse_gba_linked_wait_joybus_host_work_arguments(
    arguments: &[String],
    working_directory: &Path,
) -> Result<HeadlessAppCommand, DolrusError> {
    let mut argument_index = 0;
    let mut configuration = HeadlessGbaLinkedSessionRunConfiguration::default().with_pending_joybus_host_work_wait();
    let mut output_detail = HeadlessAppOutputDetail::SummaryOnly;
    let mut output_detail_flag = None;
    let mut render_outputs = GbaLinkedRenderOutputs::default();
    let mut program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default();
    let mut machine_count_was_explicitly_set = false;
    let mut joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default();
    let mut pending_game_library_gba_save_console_indices = Vec::new();

    while argument_index < arguments.len() {
        let flag = &arguments[argument_index];
        let value_index = argument_index + 1;

        match flag.as_str() {
            "-h" | "--help" => return Ok(HeadlessAppCommand::HelpRequested),
            "--diagnostic-report" => {
                reject_conflicting_output_detail_flag(output_detail_flag, "--diagnostic-report")?;
                output_detail_flag = Some("--diagnostic-report");
                output_detail = HeadlessAppOutputDetail::DiagnosticReport;
                argument_index += 1;
            }
            "--detailed-report" => {
                reject_conflicting_output_detail_flag(output_detail_flag, "--detailed-report")?;
                output_detail_flag = Some("--detailed-report");
                output_detail = HeadlessAppOutputDetail::DetailedReport;
                argument_index += 1;
            }
            "--render-html-file" => {
                render_outputs.html_viewer_output_file_path =
                    Some(parse_path_argument(arguments, value_index, "HTML viewer output file", "--render-html-file")?);
                argument_index += 2;
            }
            "--open-html-viewer" => {
                render_outputs.open_html_viewer_after_render = true;
                argument_index += 1;
            }
            "--render-bitmap-file" => {
                render_outputs.bitmap_output_file_path = Some(parse_path_argument(
                    arguments,
                    value_index,
                    "bitmap capture output file",
                    "--render-bitmap-file",
                )?);
                argument_index += 2;
            }
            "--session-id" => {
                configuration = configuration.with_session_id(SessionId(parse_u64_argument(arguments, value_index, "session id", "--session-id")?));
                argument_index += 2;
            }
            "--gba-count" => {
                configuration = configuration.with_machine_count(parse_usize_argument(arguments, value_index, "GBA count", "--gba-count")?);
                machine_count_was_explicitly_set = true;
                argument_index += 2;
            }
            "--joybus-host-work-batches" => {
                configuration = configuration.with_target_pending_joybus_host_work_batch_count(parse_usize_argument(
                    arguments,
                    value_index,
                    "JoyBus host-work batch count",
                    "--joybus-host-work-batches",
                )?);
                argument_index += 2;
            }
            "--bios-file" => {
                let (console_index, bios_file_path) = parse_console_indexed_path_argument(arguments, value_index, "BIOS file", "--bios-file")?;
                program_load_files = program_load_files.with_bios_file_path(console_index, bios_file_path)?;
                argument_index += 2;
            }
            "--game-library-gba-bios" => {
                let console_index = parse_usize_argument(arguments, value_index, "GBA console index", "--game-library-gba-bios")?;
                let bios_file_path = resolve_game_library_gba_bios_file_path(working_directory, console_index, "--game-library-gba-bios")?;
                program_load_files = program_load_files.with_bios_file_path(console_index, bios_file_path)?;
                argument_index += 2;
            }
            "--cartridge-rom-file" => {
                let (console_index, cartridge_rom_file_path) =
                    parse_console_indexed_path_argument(arguments, value_index, "cartridge ROM file", "--cartridge-rom-file")?;
                program_load_files = program_load_files.with_cartridge_rom_file_path(console_index, cartridge_rom_file_path)?;
                argument_index += 2;
            }
            "--game-library-gba-rom" => {
                let (console_index, rom_query) =
                    parse_console_indexed_path_argument(arguments, value_index, "repo game-library GBA ROM query", "--game-library-gba-rom")?;
                let cartridge_rom_file_path = resolve_game_library_gba_rom_query(working_directory, console_index, &rom_query, "--game-library-gba-rom")?;
                program_load_files = program_load_files.with_cartridge_rom_file_path(console_index, cartridge_rom_file_path)?;
                argument_index += 2;
            }
            "--cartridge-save-file" => {
                let (console_index, cartridge_save_file_path) =
                    parse_console_indexed_path_argument(arguments, value_index, "cartridge save file", "--cartridge-save-file")?;
                program_load_files = program_load_files.with_cartridge_save_file_path(console_index, cartridge_save_file_path)?;
                argument_index += 2;
            }
            "--game-library-gba-save" => {
                pending_game_library_gba_save_console_indices.push(parse_usize_argument(
                    arguments,
                    value_index,
                    "GBA console index",
                    "--game-library-gba-save",
                )?);
                argument_index += 2;
            }
            "--e-reader-scan-card-file" => {
                let (console_index, e_reader_scan_card_file_path) =
                    parse_console_indexed_path_argument(arguments, value_index, "e-reader scan card file", "--e-reader-scan-card-file")?;
                program_load_files = program_load_files.with_e_reader_scan_card_file_path(console_index, e_reader_scan_card_file_path)?;
                argument_index += 2;
            }
            "--multiboot-ewram-file" => {
                let (console_index, multiboot_ewram_payload_file_path) =
                    parse_console_indexed_path_argument(arguments, value_index, "multiboot EWRAM payload file", "--multiboot-ewram-file")?;
                program_load_files = program_load_files.with_multiboot_ewram_payload_file_path(console_index, multiboot_ewram_payload_file_path)?;
                argument_index += 2;
            }
            "--game-boy-player-joybus-bootstrap-console" | "--joybus-bootstrap-console" => {
                let console_index = parse_usize_argument(arguments, value_index, "GBA console index", flag)?;
                joybus_bootstrap =
                    joybus_bootstrap.with_bootstrap_target(HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget::new(console_index).into())?;
                argument_index += 2;
            }
            _ => {
                return Err(DolrusError::new(format!("app-headless does not recognize option '{}'", flag)));
            }
        }
    }

    program_load_files = resolve_pending_game_library_gba_save_flags(working_directory, program_load_files, &pending_game_library_gba_save_console_indices)?;
    configuration = finalize_machine_count_from_owner_configuration(
        configuration,
        machine_count_was_explicitly_set,
        &program_load_files,
        &HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
        &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
        &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
        &HeadlessGbaLinkedSessionInputScript::default(),
        &joybus_bootstrap,
        &HeadlessGbaLinkedSessionJoybusModeScript::default(),
        &HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
        &HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )?;
    program_load_files.validate_for_machine_count(configuration.machine_count())?;
    joybus_bootstrap.validate_against_program_load_files(&program_load_files)?;

    build_gba_linked_command_with_default_scripts(configuration, output_detail, program_load_files, joybus_bootstrap, render_outputs)
}
