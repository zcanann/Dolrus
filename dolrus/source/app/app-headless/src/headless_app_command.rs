#[path = "headless_app_command_parsing.rs"]
mod headless_app_command_parsing;

use common_errors::DolrusError;
use emulation_session_types::SessionId;

use self::headless_app_command_parsing::{
    TargetArgumentKind, finalize_machine_count_from_owner_configuration, parse_console_indexed_path_argument, parse_console_indexed_step_argument,
    parse_console_indexed_step_host_transfer_argument, parse_console_indexed_step_mask_argument, parse_console_indexed_step_mode_argument,
    parse_console_indexed_step_packet_argument, parse_console_indexed_step_path_argument, parse_console_indexed_step_u8_numeric_argument,
    parse_console_indexed_step_u16_numeric_argument, parse_console_indexed_step_u16_pair_argument, parse_u32_argument, parse_u64_argument,
    parse_usize_argument, run_mode_target_description,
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessAppOutputDetail {
    SummaryOnly,
    DetailedReport,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HeadlessAppCommand {
    HelpRequested,
    RunGbaLinkedSession {
        configuration: HeadlessGbaLinkedSessionRunConfiguration,
        output_detail: HeadlessAppOutputDetail,
        program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
        program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles,
        cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
        cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
        input_script: HeadlessGbaLinkedSessionInputScript,
        joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
        joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
        joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
        joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
    },
}

impl HeadlessAppCommand {
    pub fn parse(arguments: &[String]) -> Result<Self, DolrusError> {
        let Some(first_argument) = arguments.first() else {
            return Ok(Self::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default(),
                output_detail: HeadlessAppOutputDetail::SummaryOnly,
                program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
                program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
                cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                input_script: HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            });
        };

        match first_argument.as_str() {
            "-h" | "--help" | "help" => Ok(Self::HelpRequested),
            "gba-linked-run" => Self::parse_gba_linked_run_arguments(&arguments[1..]),
            "gba-linked-step-batch" => Self::parse_gba_linked_step_batch_arguments(&arguments[1..]),
            "gba-linked-wait-joybus-host-work" => Self::parse_gba_linked_wait_joybus_host_work_arguments(&arguments[1..]),
            _ if first_argument.starts_with('-') => Self::parse_gba_linked_run_arguments(arguments),
            _ => Err(DolrusError::new(format!("app-headless does not recognize command '{}'", first_argument))),
        }
    }

    pub fn help_text() -> String {
        let default_configuration = HeadlessGbaLinkedSessionRunConfiguration::default();
        let default_step_batch_configuration = HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(1);
        let default_joybus_wait_configuration = HeadlessGbaLinkedSessionRunConfiguration::default().with_pending_joybus_host_work_wait();

        format!(
            "Usage:\n  app-headless [gba-linked-run] [--session-id N] [--gba-count N] [--cycles-per-step N] [--completed-frame-publications N] [--bios-file CONSOLE=PATH] [--cartridge-rom-file CONSOLE=PATH] [--cartridge-save-file CONSOLE=PATH] [--e-reader-scan-card-file CONSOLE=PATH] [--cartridge-save-output-file CONSOLE=PATH] [--cartridge-save-output-file-step CONSOLE=STEP=PATH] [--multiboot-ewram-file CONSOLE=PATH] [--bios-file-step CONSOLE=STEP=PATH] [--cartridge-rom-file-step CONSOLE=STEP=PATH] [--cartridge-save-file-step CONSOLE=STEP=PATH] [--e-reader-scan-card-file-step CONSOLE=STEP=PATH] [--multiboot-ewram-file-step CONSOLE=STEP=PATH] [--light-sensor-step CONSOLE=STEP=LUMINANCE] [--gyro-sensor-step CONSOLE=STEP=SAMPLE] [--tilt-sensor-step CONSOLE=STEP=XSAMPLE=YSAMPLE] [--clear-program-step CONSOLE=STEP] [--pressed-keys-step CONSOLE=STEP=MASK] [--game-boy-player-joybus-bootstrap-console CONSOLE] [--joybus-mode-step CONSOLE=STEP=CONTROLHEX=STATUSHEX] [--joybus-host-transfer-step CONSOLE=STEP=CONTROLHEX=STATUSHEX=TRANSMITHEX] [--joybus-packet-step CONSOLE=STEP=PACKETHEX] [--detailed-report]\n  app-headless gba-linked-step-batch [--session-id N] [--gba-count N] [--cycles-per-step N] [--session-steps N] [--bios-file CONSOLE=PATH] [--cartridge-rom-file CONSOLE=PATH] [--cartridge-save-file CONSOLE=PATH] [--e-reader-scan-card-file CONSOLE=PATH] [--cartridge-save-output-file CONSOLE=PATH] [--cartridge-save-output-file-step CONSOLE=STEP=PATH] [--multiboot-ewram-file CONSOLE=PATH] [--bios-file-step CONSOLE=STEP=PATH] [--cartridge-rom-file-step CONSOLE=STEP=PATH] [--cartridge-save-file-step CONSOLE=STEP=PATH] [--e-reader-scan-card-file-step CONSOLE=STEP=PATH] [--multiboot-ewram-file-step CONSOLE=STEP=PATH] [--light-sensor-step CONSOLE=STEP=LUMINANCE] [--gyro-sensor-step CONSOLE=STEP=SAMPLE] [--tilt-sensor-step CONSOLE=STEP=XSAMPLE=YSAMPLE] [--clear-program-step CONSOLE=STEP] [--pressed-keys-step CONSOLE=STEP=MASK] [--game-boy-player-joybus-bootstrap-console CONSOLE] [--joybus-mode-step CONSOLE=STEP=CONTROLHEX=STATUSHEX] [--joybus-host-transfer-step CONSOLE=STEP=CONTROLHEX=STATUSHEX=TRANSMITHEX] [--joybus-packet-step CONSOLE=STEP=PACKETHEX] [--detailed-report]\n  app-headless gba-linked-wait-joybus-host-work [--session-id N] [--gba-count N] [--joybus-host-work-batches N] [--bios-file CONSOLE=PATH] [--cartridge-rom-file CONSOLE=PATH] [--cartridge-save-file CONSOLE=PATH] [--e-reader-scan-card-file CONSOLE=PATH] [--multiboot-ewram-file CONSOLE=PATH] [--game-boy-player-joybus-bootstrap-console CONSOLE] [--detailed-report]\n\nDefault frame-target run:\n  session id: {}\n  gba count: {}\n  cycles per step: {}\n  completed frame publications: {}\n\nDefault step batch:\n  session id: {}\n  gba count: {}\n  cycles per step: {}\n  session steps: {}\n\nDedicated JoyBus wait run:\n  session id: {}\n  gba count: {}\n  JoyBus host-work batches: {}\n\nDetailed reports append one line per applied program update, applied input update, JoyBus mode batch, applied JoyBus mode update, JoyBus host-transfer batch, applied JoyBus host-transfer update, JoyBus packet batch, applied JoyBus packet update, JoyBus blocked batch, blocked JoyBus host command, JoyBus command batch, serviced JoyBus host command, completed-frame publication batch, completed-frame publication, and loaded-program boot report, including stable frame digests for diffing.\n\nIf media-loading or scripted console-targeting options reference a console index beyond --gba-count, the command either expands to the highest configured console index + 1 or rejects the explicit --gba-count.\n\n`--cartridge-save-file` seeds SRAM, Flash, or EEPROM bytes alongside `--cartridge-rom-file` so owner-facing runs can start from existing cart-backed save data.\n\nRepeat `--e-reader-scan-card-file` to queue one or more raw scan-card payload files for an e-Reader cartridge load. Initial load files require a cartridge ROM in the same load request. `--e-reader-scan-card-file-step` may instead target an already loaded compatible cartridge without replacing the ROM.\n\n`--cartridge-save-file-step` may replace the current cartridge save bytes for an already loaded cartridge without forcing a ROM reload. If the same step also replaces the ROM, the save bytes still belong to that same-step load request.\n\n`--cartridge-save-output-file` writes cartridge save bytes back out after the run so owner-facing CLI flows can round-trip SRAM, Flash, or EEPROM files through the same seam.\n\n`--cartridge-save-output-file-step` writes current cartridge save bytes out before the targeted linked-session step runs, which lets owner-facing cart replacement scripts preserve the outgoing cartridge save before a same-step load or clear.\n\n`--bios-file-step`, `--cartridge-rom-file-step`, `--multiboot-ewram-file-step`, and `--clear-program-step` schedule per-console media replacement before a specific linked-session step without rebuilding the entire session. `--cartridge-save-file-step`, `--e-reader-scan-card-file-step`, `--light-sensor-step`, `--gyro-sensor-step`, and `--tilt-sensor-step` instead target an already loaded cartridge and may be combined on the same step.\n\nSensor step flags require the targeted console to already have a cartridge ROM before that step, and they cannot be combined with same-step BIOS, cartridge ROM, or multiboot replacement.\n\n`--game-boy-player-joybus-bootstrap-console` synthesizes a tiny multiboot program for blank consoles and runs it before the linked-session loop so owner-facing JoyBus packet scripts can enter Game Boy Player mode without test-only setup.\n\n`gba-linked-wait-joybus-host-work` waits until loaded media surfaces pending JoyBus host work, services the surfaced batches, and reports them without guessing a session-step or frame-publication target. `--joybus-host-work-batches` controls how many waited batches to service before stopping. If the selected media never requests JoyBus host work, the command will keep waiting.\n\n`--joybus-mode-step` primes JoyBus mode, control, and status for a specific step so packet scripts can target media-backed consoles without direct driver mutation.\n\n`--joybus-host-transfer-step` primes Game Boy Player JoyBus transfer registers on a specific step so the same owner-facing run can reproduce blocked host-work retries without test-only driver mutation.\n\nWithout media, media-update, cartridge sensor, keypad, Game Boy Player JoyBus bootstrap, JoyBus mode, JoyBus host-transfer, JoyBus packet, or step-scoped save-output flags, no command still runs the default single-GBA blank-frame probe through the owner-facing linked-session driver.",
            default_configuration.session_id().0,
            default_configuration.machine_count(),
            default_configuration.elapsed_cycles_per_step(),
            run_mode_target_description(&default_configuration, TargetArgumentKind::CompletedFramePublications),
            default_step_batch_configuration.session_id().0,
            default_step_batch_configuration.machine_count(),
            default_step_batch_configuration.elapsed_cycles_per_step(),
            run_mode_target_description(&default_step_batch_configuration, TargetArgumentKind::SessionSteps),
            default_joybus_wait_configuration.session_id().0,
            default_joybus_wait_configuration.machine_count(),
            run_mode_target_description(&default_joybus_wait_configuration, TargetArgumentKind::JoybusHostWorkBatches),
        )
    }

    fn parse_gba_linked_run_arguments(arguments: &[String]) -> Result<Self, DolrusError> {
        Self::parse_gba_linked_command_arguments(
            arguments,
            HeadlessGbaLinkedSessionRunConfiguration::default(),
            TargetArgumentKind::CompletedFramePublications,
        )
    }

    fn parse_gba_linked_step_batch_arguments(arguments: &[String]) -> Result<Self, DolrusError> {
        Self::parse_gba_linked_command_arguments(
            arguments,
            HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(1),
            TargetArgumentKind::SessionSteps,
        )
    }

    fn parse_gba_linked_wait_joybus_host_work_arguments(arguments: &[String]) -> Result<Self, DolrusError> {
        let mut argument_index = 0;
        let mut configuration = HeadlessGbaLinkedSessionRunConfiguration::default().with_pending_joybus_host_work_wait();
        let mut output_detail = HeadlessAppOutputDetail::SummaryOnly;
        let mut program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default();
        let mut machine_count_was_explicitly_set = false;
        let mut joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default();

        while argument_index < arguments.len() {
            let flag = &arguments[argument_index];
            let value_index = argument_index + 1;

            match flag.as_str() {
                "-h" | "--help" => return Ok(Self::HelpRequested),
                "--detailed-report" => {
                    output_detail = HeadlessAppOutputDetail::DetailedReport;
                    argument_index += 1;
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
                "--cartridge-rom-file" => {
                    let (console_index, cartridge_rom_file_path) =
                        parse_console_indexed_path_argument(arguments, value_index, "cartridge ROM file", "--cartridge-rom-file")?;
                    program_load_files = program_load_files.with_cartridge_rom_file_path(console_index, cartridge_rom_file_path)?;
                    argument_index += 2;
                }
                "--cartridge-save-file" => {
                    let (console_index, cartridge_save_file_path) =
                        parse_console_indexed_path_argument(arguments, value_index, "cartridge save file", "--cartridge-save-file")?;
                    program_load_files = program_load_files.with_cartridge_save_file_path(console_index, cartridge_save_file_path)?;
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

        Ok(Self::RunGbaLinkedSession {
            configuration,
            output_detail,
            program_load_files,
            program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
            cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            input_script: HeadlessGbaLinkedSessionInputScript::default(),
            joybus_bootstrap,
            joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        })
    }

    fn parse_gba_linked_command_arguments(
        arguments: &[String],
        mut configuration: HeadlessGbaLinkedSessionRunConfiguration,
        target_argument_kind: TargetArgumentKind,
    ) -> Result<Self, DolrusError> {
        let mut argument_index = 0;
        let mut output_detail = HeadlessAppOutputDetail::SummaryOnly;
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

        while argument_index < arguments.len() {
            let flag = &arguments[argument_index];
            let value_index = argument_index + 1;

            match flag.as_str() {
                "-h" | "--help" => return Ok(Self::HelpRequested),
                "--detailed-report" => {
                    output_detail = HeadlessAppOutputDetail::DetailedReport;
                    argument_index += 1;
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
                    configuration =
                        configuration.with_elapsed_cycles_per_step(parse_u32_argument(arguments, value_index, "cycles per step", "--cycles-per-step")?);
                    argument_index += 2;
                }
                "--completed-frame-publications" if target_argument_kind == TargetArgumentKind::CompletedFramePublications => {
                    configuration = configuration.with_target_completed_frame_publication_count(parse_usize_argument(
                        arguments,
                        value_index,
                        "completed frame publication count",
                        "--completed-frame-publications",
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
                "--cartridge-rom-file" => {
                    let (console_index, cartridge_rom_file_path) =
                        parse_console_indexed_path_argument(arguments, value_index, "cartridge ROM file", "--cartridge-rom-file")?;
                    program_load_files = program_load_files.with_cartridge_rom_file_path(console_index, cartridge_rom_file_path)?;
                    argument_index += 2;
                }
                "--cartridge-save-file" => {
                    let (console_index, cartridge_save_file_path) =
                        parse_console_indexed_path_argument(arguments, value_index, "cartridge save file", "--cartridge-save-file")?;
                    program_load_files = program_load_files.with_cartridge_save_file_path(console_index, cartridge_save_file_path)?;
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
                "--cartridge-save-output-file-step" => {
                    let (console_index, session_step_index, cartridge_save_output_file_path) = parse_console_indexed_step_path_argument(
                        arguments,
                        value_index,
                        "cartridge save output file step",
                        "--cartridge-save-output-file-step",
                    )?;
                    cartridge_save_writeback_script = cartridge_save_writeback_script.with_writeback_step(
                        HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(console_index, session_step_index, cartridge_save_output_file_path),
                    )?;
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
                    program_update_files =
                        program_update_files.with_cartridge_rom_file_path_step(console_index, session_step_index, cartridge_rom_file_path)?;
                    argument_index += 2;
                }
                "--cartridge-save-file-step" => {
                    let (console_index, session_step_index, cartridge_save_file_path) =
                        parse_console_indexed_step_path_argument(arguments, value_index, "cartridge save file step", "--cartridge-save-file-step")?;
                    program_update_files =
                        program_update_files.with_cartridge_save_file_path_step(console_index, session_step_index, cartridge_save_file_path)?;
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
                    program_update_files = program_update_files.with_multiboot_ewram_payload_file_path_step(
                        console_index,
                        session_step_index,
                        multiboot_ewram_payload_file_path,
                    )?;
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

        Ok(Self::RunGbaLinkedSession {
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
        })
    }
}

#[cfg(test)]
#[path = "headless_app_command_tests.rs"]
mod tests;
