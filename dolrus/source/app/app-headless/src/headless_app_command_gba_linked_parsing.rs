use std::path::Path;

use app_gba_game_library::{
    derive_game_library_gba_save_output_file_path_from_rom_path, resolve_game_library_gba_bios_file_path, resolve_game_library_gba_rom_query,
    resolve_game_library_gba_save_file_path_from_rom_path,
};
use common_errors::DolrusError;
use emulation_session_types::SessionId;

use super::headless_app_command_parsing::{
    TargetArgumentKind, finalize_machine_count_from_owner_configuration, parse_console_indexed_path_argument, parse_console_indexed_step_argument,
    parse_console_indexed_step_host_transfer_argument, parse_console_indexed_step_mask_argument, parse_console_indexed_step_mode_argument,
    parse_console_indexed_step_packet_argument, parse_console_indexed_step_path_argument, parse_console_indexed_step_u8_numeric_argument,
    parse_console_indexed_step_u16_numeric_argument, parse_console_indexed_step_u16_pair_argument, parse_path_argument, parse_u32_argument, parse_u64_argument,
    parse_usize_argument,
};
use super::{
    HeadlessAppCommand, HeadlessAppOutputDetail, build_gba_linked_session_artifact_command, build_gba_linked_session_bitmap_command,
    build_gba_linked_session_command, build_gba_linked_session_html_command,
};
use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
    HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
};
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

pub(super) fn parse_gba_linked_run_arguments(
    arguments: &[String],
    working_directory: &Path,
) -> Result<HeadlessAppCommand, DolrusError> {
    parse_gba_linked_command_arguments(
        arguments,
        working_directory,
        HeadlessGbaLinkedSessionRunConfiguration::default(),
        TargetArgumentKind::CompletedFramePublications,
    )
}

pub(super) fn parse_gba_linked_step_batch_arguments(
    arguments: &[String],
    working_directory: &Path,
) -> Result<HeadlessAppCommand, DolrusError> {
    parse_gba_linked_command_arguments(
        arguments,
        working_directory,
        HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(1),
        TargetArgumentKind::SessionSteps,
    )
}

pub(super) fn parse_gba_linked_wait_joybus_host_work_arguments(
    arguments: &[String],
    working_directory: &Path,
) -> Result<HeadlessAppCommand, DolrusError> {
    let mut argument_index = 0;
    let mut configuration = HeadlessGbaLinkedSessionRunConfiguration::default().with_pending_joybus_host_work_wait();
    let mut output_detail = HeadlessAppOutputDetail::SummaryOnly;
    let mut output_detail_flag = None;
    let mut html_viewer_output_file_path = None;
    let mut open_html_viewer_after_render = false;
    let mut bitmap_output_file_path = None;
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
                html_viewer_output_file_path = Some(parse_path_argument(arguments, value_index, "HTML viewer output file", "--render-html-file")?);
                argument_index += 2;
            }
            "--open-html-viewer" => {
                open_html_viewer_after_render = true;
                argument_index += 1;
            }
            "--render-bitmap-file" => {
                bitmap_output_file_path = Some(parse_path_argument(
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
    reject_missing_html_viewer_render_request(html_viewer_output_file_path.as_deref(), open_html_viewer_after_render)?;

    Ok(
        if let (Some(html_viewer_output_file_path), Some(bitmap_output_file_path)) = (html_viewer_output_file_path, bitmap_output_file_path) {
            build_gba_linked_session_artifact_command(
                configuration,
                output_detail,
                program_load_files,
                HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
                HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap,
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                html_viewer_output_file_path,
                open_html_viewer_after_render,
                bitmap_output_file_path,
            )
        } else if let Some(html_viewer_output_file_path) = html_viewer_output_file_path {
            build_gba_linked_session_html_command(
                configuration,
                output_detail,
                program_load_files,
                HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
                HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap,
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                html_viewer_output_file_path,
                open_html_viewer_after_render,
            )
        } else if let Some(bitmap_output_file_path) = bitmap_output_file_path {
            build_gba_linked_session_bitmap_command(
                configuration,
                output_detail,
                program_load_files,
                HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
                HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap,
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                bitmap_output_file_path,
            )
        } else {
            build_gba_linked_session_command(
                configuration,
                output_detail,
                program_load_files,
                HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
                HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap,
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
        },
    )
}

fn parse_gba_linked_command_arguments(
    arguments: &[String],
    working_directory: &Path,
    mut configuration: HeadlessGbaLinkedSessionRunConfiguration,
    target_argument_kind: TargetArgumentKind,
) -> Result<HeadlessAppCommand, DolrusError> {
    let mut argument_index = 0;
    let mut output_detail = HeadlessAppOutputDetail::SummaryOnly;
    let mut output_detail_flag = None;
    let mut html_viewer_output_file_path = None;
    let mut open_html_viewer_after_render = false;
    let mut bitmap_output_file_path = None;
    let mut program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default();
    let mut program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default();
    let mut cartridge_save_writeback_files = HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default();
    let mut cartridge_save_writeback_script = HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default();
    let mut input_script = HeadlessGbaLinkedSessionInputScript::default();
    let mut joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default();
    let mut joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default();
    let mut joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default();
    let mut joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default();
    let mut machine_count_was_explicitly_set = false;
    let mut frame_target_flag = None;
    let mut pending_game_library_gba_save_console_indices = Vec::new();
    let mut pending_game_library_gba_save_steps = Vec::new();
    let mut pending_game_library_gba_save_output_console_indices = Vec::new();
    let mut pending_game_library_gba_save_output_steps = Vec::new();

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
                html_viewer_output_file_path = Some(parse_path_argument(arguments, value_index, "HTML viewer output file", "--render-html-file")?);
                argument_index += 2;
            }
            "--open-html-viewer" => {
                open_html_viewer_after_render = true;
                argument_index += 1;
            }
            "--render-bitmap-file" => {
                bitmap_output_file_path = Some(parse_path_argument(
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
            "--cycles-per-step" => {
                configuration = configuration.with_elapsed_cycles_per_step(parse_u32_argument(arguments, value_index, "cycles per step", "--cycles-per-step")?);
                argument_index += 2;
            }
            "--completed-frame-publications" if target_argument_kind == TargetArgumentKind::CompletedFramePublications => {
                reject_conflicting_frame_target_flag(frame_target_flag, "--completed-frame-publications")?;
                frame_target_flag = Some("--completed-frame-publications");
                configuration = configuration.with_target_completed_frame_publication_count(parse_usize_argument(
                    arguments,
                    value_index,
                    "completed frame publication count",
                    "--completed-frame-publications",
                )?);
                argument_index += 2;
            }
            "--visible-frame-publications" if target_argument_kind == TargetArgumentKind::CompletedFramePublications => {
                reject_conflicting_frame_target_flag(frame_target_flag, "--visible-frame-publications")?;
                frame_target_flag = Some("--visible-frame-publications");
                configuration = configuration.with_target_visible_frame_publication_count(parse_usize_argument(
                    arguments,
                    value_index,
                    "visible frame publication count",
                    "--visible-frame-publications",
                )?);
                argument_index += 2;
            }
            "--max-session-steps" if target_argument_kind == TargetArgumentKind::CompletedFramePublications => {
                configuration = configuration.with_max_session_step_count(parse_usize_argument(
                    arguments,
                    value_index,
                    "maximum session step count",
                    "--max-session-steps",
                )?);
                argument_index += 2;
            }
            "--session-steps" if target_argument_kind == TargetArgumentKind::SessionSteps => {
                configuration =
                    configuration.with_target_session_step_count(parse_usize_argument(arguments, value_index, "session step count", "--session-steps")?);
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
            "--cartridge-save-output-file" => {
                let (console_index, cartridge_save_output_file_path) =
                    parse_console_indexed_path_argument(arguments, value_index, "cartridge save output file", "--cartridge-save-output-file")?;
                cartridge_save_writeback_files =
                    cartridge_save_writeback_files.with_cartridge_save_output_file_path(console_index, cartridge_save_output_file_path)?;
                argument_index += 2;
            }
            "--game-library-gba-save-output" => {
                pending_game_library_gba_save_output_console_indices.push(parse_usize_argument(
                    arguments,
                    value_index,
                    "GBA console index",
                    "--game-library-gba-save-output",
                )?);
                argument_index += 2;
            }
            "--cartridge-save-output-file-step" => {
                let (console_index, session_step_index, cartridge_save_output_file_path) =
                    parse_console_indexed_step_path_argument(arguments, value_index, "cartridge save output file step", "--cartridge-save-output-file-step")?;
                cartridge_save_writeback_script = cartridge_save_writeback_script.with_writeback_step(
                    HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(console_index, session_step_index, cartridge_save_output_file_path),
                )?;
                argument_index += 2;
            }
            "--game-library-gba-save-output-step" => {
                pending_game_library_gba_save_output_steps.push(parse_console_indexed_step_argument(
                    arguments,
                    value_index,
                    "repo game-library GBA save output step",
                    "--game-library-gba-save-output-step",
                )?);
                argument_index += 2;
            }
            "--multiboot-ewram-file" => {
                let (console_index, multiboot_ewram_payload_file_path) =
                    parse_console_indexed_path_argument(arguments, value_index, "multiboot EWRAM payload file", "--multiboot-ewram-file")?;
                program_load_files = program_load_files.with_multiboot_ewram_payload_file_path(console_index, multiboot_ewram_payload_file_path)?;
                argument_index += 2;
            }
            "--bios-file-step" => {
                let (console_index, session_step_index, bios_file_path) =
                    parse_console_indexed_step_path_argument(arguments, value_index, "BIOS file step", "--bios-file-step")?;
                program_update_files = program_update_files.with_bios_file_path_step(console_index, session_step_index, bios_file_path)?;
                argument_index += 2;
            }
            "--cartridge-rom-file-step" => {
                let (console_index, session_step_index, cartridge_rom_file_path) =
                    parse_console_indexed_step_path_argument(arguments, value_index, "cartridge ROM file step", "--cartridge-rom-file-step")?;
                program_update_files = program_update_files.with_cartridge_rom_file_path_step(console_index, session_step_index, cartridge_rom_file_path)?;
                argument_index += 2;
            }
            "--cartridge-save-file-step" => {
                let (console_index, session_step_index, cartridge_save_file_path) =
                    parse_console_indexed_step_path_argument(arguments, value_index, "cartridge save file step", "--cartridge-save-file-step")?;
                program_update_files = program_update_files.with_cartridge_save_file_path_step(console_index, session_step_index, cartridge_save_file_path)?;
                argument_index += 2;
            }
            "--game-library-gba-save-step" => {
                pending_game_library_gba_save_steps.push(parse_console_indexed_step_argument(
                    arguments,
                    value_index,
                    "repo game-library GBA save step",
                    "--game-library-gba-save-step",
                )?);
                argument_index += 2;
            }
            "--e-reader-scan-card-file-step" => {
                let (console_index, session_step_index, e_reader_scan_card_file_path) =
                    parse_console_indexed_step_path_argument(arguments, value_index, "e-reader scan card file step", "--e-reader-scan-card-file-step")?;
                program_update_files =
                    program_update_files.with_e_reader_scan_card_file_path_step(console_index, session_step_index, e_reader_scan_card_file_path)?;
                argument_index += 2;
            }
            "--multiboot-ewram-file-step" => {
                let (console_index, session_step_index, multiboot_ewram_payload_file_path) =
                    parse_console_indexed_step_path_argument(arguments, value_index, "multiboot EWRAM payload file step", "--multiboot-ewram-file-step")?;
                program_update_files =
                    program_update_files.with_multiboot_ewram_payload_file_path_step(console_index, session_step_index, multiboot_ewram_payload_file_path)?;
                argument_index += 2;
            }
            "--light-sensor-step" => {
                let (console_index, session_step_index, light_sensor_luminance_level) =
                    parse_console_indexed_step_u8_numeric_argument(arguments, value_index, "light sensor step", "--light-sensor-step")?;
                program_update_files =
                    program_update_files.with_light_sensor_luminance_level_step(console_index, session_step_index, light_sensor_luminance_level)?;
                argument_index += 2;
            }
            "--gyro-sensor-step" => {
                let (console_index, session_step_index, gyro_sensor_sample) =
                    parse_console_indexed_step_u16_numeric_argument(arguments, value_index, "gyro sensor step", "--gyro-sensor-step")?;
                program_update_files = program_update_files.with_gyro_sensor_sample_step(console_index, session_step_index, gyro_sensor_sample)?;
                argument_index += 2;
            }
            "--tilt-sensor-step" => {
                let (console_index, session_step_index, x_sample, y_sample) = parse_console_indexed_step_u16_pair_argument(
                    arguments,
                    value_index,
                    "tilt sensor step",
                    "tilt sensor X sample",
                    "tilt sensor Y sample",
                    "--tilt-sensor-step",
                )?;
                program_update_files = program_update_files.with_tilt_sensor_sample_levels_step(console_index, session_step_index, x_sample, y_sample)?;
                argument_index += 2;
            }
            "--e-reader-scan-enabled-step" => {
                let (console_index, session_step_index, scan_enabled_numeric) =
                    parse_console_indexed_step_u8_numeric_argument(arguments, value_index, "e-reader scan enabled step", "--e-reader-scan-enabled-step")?;
                let scan_enabled = parse_step_enabled_state(scan_enabled_numeric, "--e-reader-scan-enabled-step")?;
                program_update_files = program_update_files.with_e_reader_scan_enabled_step(console_index, session_step_index, scan_enabled)?;
                argument_index += 2;
            }
            "--e-reader-scan-height-step" => {
                let (console_index, session_step_index, scan_height) =
                    parse_console_indexed_step_u16_numeric_argument(arguments, value_index, "e-reader scan height step", "--e-reader-scan-height-step")?;
                program_update_files = program_update_files.with_e_reader_scan_height_step(console_index, session_step_index, scan_height)?;
                argument_index += 2;
            }
            "--e-reader-scan-advance-step" => {
                let (console_index, session_step_index) =
                    parse_console_indexed_step_argument(arguments, value_index, "e-reader scan advance step", "--e-reader-scan-advance-step")?;
                program_update_files = program_update_files.with_e_reader_scan_advance_step(console_index, session_step_index)?;
                argument_index += 2;
            }
            "--e-reader-reset-step" => {
                let (console_index, session_step_index) =
                    parse_console_indexed_step_argument(arguments, value_index, "e-reader reset step", "--e-reader-reset-step")?;
                program_update_files = program_update_files.with_e_reader_reset_step(console_index, session_step_index)?;
                argument_index += 2;
            }
            "--clear-program-step" => {
                let (console_index, session_step_index) =
                    parse_console_indexed_step_argument(arguments, value_index, "program-clear step", "--clear-program-step")?;
                program_update_files = program_update_files.with_clear_program_step(console_index, session_step_index)?;
                argument_index += 2;
            }
            "--pressed-keys-step" => {
                let (console_index, session_step_index, pressed_keys_mask) =
                    parse_console_indexed_step_mask_argument(arguments, value_index, "pressed-key step", "--pressed-keys-step")?;
                input_script = input_script.with_pressed_keys_step(console_index, session_step_index, pressed_keys_mask)?;
                argument_index += 2;
            }
            "--game-boy-player-joybus-bootstrap-console" | "--joybus-bootstrap-console" => {
                let console_index = parse_usize_argument(arguments, value_index, "GBA console index", flag)?;
                joybus_bootstrap =
                    joybus_bootstrap.with_bootstrap_target(HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget::new(console_index).into())?;
                argument_index += 2;
            }
            "--joybus-mode-step" => {
                let joybus_mode_step = parse_console_indexed_step_mode_argument(arguments, value_index, "JoyBus mode step", "--joybus-mode-step")?;
                joybus_mode_script = joybus_mode_script.with_mode_step(joybus_mode_step)?;
                argument_index += 2;
            }
            "--joybus-host-transfer-step" => {
                let joybus_host_transfer_step =
                    parse_console_indexed_step_host_transfer_argument(arguments, value_index, "JoyBus host-transfer step", "--joybus-host-transfer-step")?;
                joybus_host_transfer_script = joybus_host_transfer_script.with_host_transfer_step(joybus_host_transfer_step)?;
                argument_index += 2;
            }
            "--joybus-packet-step" => {
                let joybus_packet_step = parse_console_indexed_step_packet_argument(arguments, value_index, "JoyBus packet step", "--joybus-packet-step")?;
                joybus_packet_script = joybus_packet_script.with_packet_step(joybus_packet_step)?;
                argument_index += 2;
            }
            _ => {
                return Err(DolrusError::new(format!("app-headless does not recognize option '{}'", flag)));
            }
        }
    }

    program_load_files = resolve_pending_game_library_gba_save_flags(working_directory, program_load_files, &pending_game_library_gba_save_console_indices)?;
    program_update_files = resolve_pending_game_library_gba_save_step_flags(
        working_directory,
        &program_load_files,
        program_update_files,
        &pending_game_library_gba_save_steps,
    )?;
    cartridge_save_writeback_files = resolve_pending_game_library_gba_save_output_flags(
        working_directory,
        &program_load_files,
        &program_update_files,
        cartridge_save_writeback_files,
        &pending_game_library_gba_save_output_console_indices,
    )?;
    cartridge_save_writeback_script = resolve_pending_game_library_gba_save_output_step_flags(
        working_directory,
        &program_load_files,
        &program_update_files,
        cartridge_save_writeback_script,
        &pending_game_library_gba_save_output_steps,
    )?;
    configuration = finalize_machine_count_from_owner_configuration(
        configuration,
        machine_count_was_explicitly_set,
        &program_load_files,
        &program_update_files,
        &cartridge_save_writeback_files,
        &cartridge_save_writeback_script,
        &input_script,
        &joybus_bootstrap,
        &joybus_mode_script,
        &joybus_host_transfer_script,
        &joybus_packet_script,
    )?;
    program_load_files.validate_for_machine_count(configuration.machine_count())?;
    program_update_files.validate_for_machine_count(configuration.machine_count())?;
    program_update_files.validate_against_program_media(&program_load_files)?;
    cartridge_save_writeback_files.validate_for_machine_count(configuration.machine_count())?;
    cartridge_save_writeback_script.validate_for_machine_count(configuration.machine_count())?;
    cartridge_save_writeback_files.validate_against_program_media(&program_load_files, &program_update_files)?;
    cartridge_save_writeback_script.validate_against_program_media(&program_load_files, &program_update_files)?;
    joybus_bootstrap.validate_against_program_load_files(&program_load_files)?;
    reject_missing_html_viewer_render_request(html_viewer_output_file_path.as_deref(), open_html_viewer_after_render)?;

    Ok(
        if let (Some(html_viewer_output_file_path), Some(bitmap_output_file_path)) = (html_viewer_output_file_path, bitmap_output_file_path) {
            build_gba_linked_session_artifact_command(
                configuration,
                output_detail,
                program_load_files,
                program_update_files,
                cartridge_save_writeback_files,
                cartridge_save_writeback_script,
                input_script,
                joybus_bootstrap,
                joybus_mode_script,
                joybus_host_transfer_script,
                joybus_packet_script,
                html_viewer_output_file_path,
                open_html_viewer_after_render,
                bitmap_output_file_path,
            )
        } else if let Some(html_viewer_output_file_path) = html_viewer_output_file_path {
            build_gba_linked_session_html_command(
                configuration,
                output_detail,
                program_load_files,
                program_update_files,
                cartridge_save_writeback_files,
                cartridge_save_writeback_script,
                input_script,
                joybus_bootstrap,
                joybus_mode_script,
                joybus_host_transfer_script,
                joybus_packet_script,
                html_viewer_output_file_path,
                open_html_viewer_after_render,
            )
        } else if let Some(bitmap_output_file_path) = bitmap_output_file_path {
            build_gba_linked_session_bitmap_command(
                configuration,
                output_detail,
                program_load_files,
                program_update_files,
                cartridge_save_writeback_files,
                cartridge_save_writeback_script,
                input_script,
                joybus_bootstrap,
                joybus_mode_script,
                joybus_host_transfer_script,
                joybus_packet_script,
                bitmap_output_file_path,
            )
        } else {
            build_gba_linked_session_command(
                configuration,
                output_detail,
                program_load_files,
                program_update_files,
                cartridge_save_writeback_files,
                cartridge_save_writeback_script,
                input_script,
                joybus_bootstrap,
                joybus_mode_script,
                joybus_host_transfer_script,
                joybus_packet_script,
            )
        },
    )
}

fn parse_step_enabled_state(
    scan_enabled_numeric: u8,
    flag: &str,
) -> Result<bool, DolrusError> {
    match scan_enabled_numeric {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(DolrusError::new(format!(
            "app-headless expected {flag} to use 0 or 1 for the enabled state, but received {scan_enabled_numeric}"
        ))),
    }
}

fn reject_conflicting_frame_target_flag(
    existing_flag: Option<&str>,
    new_flag: &str,
) -> Result<(), DolrusError> {
    match existing_flag {
        Some(existing_flag) if existing_flag != new_flag => Err(DolrusError::new(
            "app-headless expected at most one of --completed-frame-publications or --visible-frame-publications for the same run",
        )),
        _ => Ok(()),
    }
}

fn reject_conflicting_output_detail_flag(
    existing_flag: Option<&str>,
    new_flag: &str,
) -> Result<(), DolrusError> {
    match existing_flag {
        Some(existing_flag) if existing_flag != new_flag => Err(DolrusError::new(
            "app-headless expected at most one of --diagnostic-report or --detailed-report for the same run",
        )),
        _ => Ok(()),
    }
}

fn reject_missing_html_viewer_render_request(
    html_viewer_output_file_path: Option<&str>,
    open_html_viewer_after_render: bool,
) -> Result<(), DolrusError> {
    if open_html_viewer_after_render && html_viewer_output_file_path.is_none() {
        return Err(DolrusError::new(
            "app-headless expected --render-html-file PATH when --open-html-viewer was configured",
        ));
    }

    Ok(())
}

fn resolve_pending_game_library_gba_save_flags(
    working_directory: &Path,
    mut program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
    pending_game_library_gba_save_console_indices: &[usize],
) -> Result<HeadlessGbaLinkedSessionProgramLoadFiles, DolrusError> {
    for console_index in pending_game_library_gba_save_console_indices {
        let cartridge_rom_file_path = program_load_files
            .cartridge_rom_file_path_for_console(*console_index)
            .map(str::to_owned)
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected a cartridge ROM file for GBA console {console_index} before --game-library-gba-save could derive the repo game-library cartridge save path"
                ))
            })?;
        let cartridge_save_file_path =
            resolve_game_library_gba_save_file_path_from_rom_path(working_directory, *console_index, &cartridge_rom_file_path, "--game-library-gba-save")?;
        program_load_files = program_load_files.with_cartridge_save_file_path(*console_index, cartridge_save_file_path)?;
    }

    Ok(program_load_files)
}

fn resolve_pending_game_library_gba_save_output_flags(
    working_directory: &Path,
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: &HeadlessGbaLinkedSessionProgramUpdateFiles,
    mut cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    pending_game_library_gba_save_output_console_indices: &[usize],
) -> Result<HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles, DolrusError> {
    for console_index in pending_game_library_gba_save_output_console_indices {
        let final_cartridge_rom_file_path = program_update_files
            .final_cartridge_rom_file_path_for_console(*console_index, program_load_files)
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected a cartridge ROM file for GBA console {console_index} before --game-library-gba-save-output could derive the repo game-library cartridge save output path"
                ))
            })?;
        let cartridge_save_output_file_path = derive_game_library_gba_save_output_file_path_from_rom_path(
            working_directory,
            *console_index,
            &final_cartridge_rom_file_path,
            "--game-library-gba-save-output",
        )?;
        cartridge_save_writeback_files =
            cartridge_save_writeback_files.with_cartridge_save_output_file_path(*console_index, cartridge_save_output_file_path)?;
    }

    Ok(cartridge_save_writeback_files)
}

fn resolve_pending_game_library_gba_save_step_flags(
    working_directory: &Path,
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    mut program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles,
    pending_game_library_gba_save_steps: &[(usize, usize)],
) -> Result<HeadlessGbaLinkedSessionProgramUpdateFiles, DolrusError> {
    for (console_index, session_step_index) in pending_game_library_gba_save_steps {
        let cartridge_rom_file_path = program_update_files
            .cartridge_rom_file_path_for_console_at_session_step(*console_index, *session_step_index, program_load_files)
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected a cartridge ROM file for GBA console {console_index} before or at session step {session_step_index} before --game-library-gba-save-step could derive the repo game-library cartridge save path"
                ))
            })?;
        let cartridge_save_file_path =
            resolve_game_library_gba_save_file_path_from_rom_path(working_directory, *console_index, &cartridge_rom_file_path, "--game-library-gba-save-step")?;
        program_update_files = program_update_files.with_cartridge_save_file_path_step(*console_index, *session_step_index, cartridge_save_file_path)?;
    }

    Ok(program_update_files)
}

fn resolve_pending_game_library_gba_save_output_step_flags(
    working_directory: &Path,
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: &HeadlessGbaLinkedSessionProgramUpdateFiles,
    mut cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    pending_game_library_gba_save_output_steps: &[(usize, usize)],
) -> Result<HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, DolrusError> {
    for (console_index, session_step_index) in pending_game_library_gba_save_output_steps {
        let cartridge_rom_file_path = program_update_files
            .cartridge_rom_file_path_for_console_before_session_step(*console_index, *session_step_index, program_load_files)
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected a cartridge ROM file for GBA console {console_index} before session step {session_step_index} before --game-library-gba-save-output-step could derive the repo game-library cartridge save output path"
                ))
            })?;
        let cartridge_save_output_file_path = derive_game_library_gba_save_output_file_path_from_rom_path(
            working_directory,
            *console_index,
            &cartridge_rom_file_path,
            "--game-library-gba-save-output-step",
        )?;
        cartridge_save_writeback_script = cartridge_save_writeback_script.with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(
            *console_index,
            *session_step_index,
            cartridge_save_output_file_path,
        ))?;
    }

    Ok(cartridge_save_writeback_script)
}
