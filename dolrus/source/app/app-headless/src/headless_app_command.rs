use common_errors::DolrusError;
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget, HeadlessGbaLinkedSessionJoybusBootstrap,
};
use crate::headless_gba_linked_session_joybus_host_transfer_script::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep, HeadlessGbaLinkedSessionJoybusHostTransferScript,
    HeadlessGbaLinkedSessionJoybusHostTransferStep,
};
use crate::headless_gba_linked_session_joybus_mode_script::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep, HeadlessGbaLinkedSessionJoybusModeScript, HeadlessGbaLinkedSessionJoybusModeStep,
};
use crate::headless_gba_linked_session_joybus_packet_script::{HeadlessGbaLinkedSessionJoybusPacketScript, HeadlessGbaLinkedSessionJoybusPacketStep};
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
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
            _ if first_argument.starts_with('-') => Self::parse_gba_linked_run_arguments(arguments),
            _ => Err(DolrusError::new(format!("app-headless does not recognize command '{}'", first_argument))),
        }
    }

    pub fn help_text() -> String {
        let default_configuration = HeadlessGbaLinkedSessionRunConfiguration::default();
        let default_step_batch_configuration = HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(1);

        format!(
            "Usage:\n  app-headless [gba-linked-run] [--session-id N] [--gba-count N] [--cycles-per-step N] [--completed-frame-publications N] [--bios-file CONSOLE=PATH] [--cartridge-rom-file CONSOLE=PATH] [--multiboot-ewram-file CONSOLE=PATH] [--pressed-keys-step CONSOLE=STEP=MASK] [--game-boy-player-joybus-bootstrap-console CONSOLE] [--joybus-mode-step CONSOLE=STEP=CONTROLHEX=STATUSHEX] [--joybus-host-transfer-step CONSOLE=STEP=CONTROLHEX=STATUSHEX=TRANSMITHEX] [--joybus-packet-step CONSOLE=STEP=PACKETHEX] [--detailed-report]\n  app-headless gba-linked-step-batch [--session-id N] [--gba-count N] [--cycles-per-step N] [--session-steps N] [--bios-file CONSOLE=PATH] [--cartridge-rom-file CONSOLE=PATH] [--multiboot-ewram-file CONSOLE=PATH] [--pressed-keys-step CONSOLE=STEP=MASK] [--game-boy-player-joybus-bootstrap-console CONSOLE] [--joybus-mode-step CONSOLE=STEP=CONTROLHEX=STATUSHEX] [--joybus-host-transfer-step CONSOLE=STEP=CONTROLHEX=STATUSHEX=TRANSMITHEX] [--joybus-packet-step CONSOLE=STEP=PACKETHEX] [--detailed-report]\n\nDefault frame-target run:\n  session id: {}\n  gba count: {}\n  cycles per step: {}\n  completed frame publications: {}\n\nDefault step batch:\n  session id: {}\n  gba count: {}\n  cycles per step: {}\n  session steps: {}\n\nDetailed reports append one line per applied input update, applied JoyBus mode update, applied JoyBus host-transfer update, applied JoyBus packet update, completed-frame publication, serviced JoyBus host command, and loaded-program boot report, including a stable frame digest for diffing.\n\nIf media-loading or scripted console-targeting options reference a console index beyond --gba-count, the command either expands to the highest configured console index + 1 or rejects the explicit --gba-count.\n\n`--game-boy-player-joybus-bootstrap-console` synthesizes a tiny multiboot program for blank consoles and runs it before the linked-session loop so owner-facing JoyBus packet scripts can enter Game Boy Player mode without test-only setup.\n\n`--joybus-mode-step` primes JoyBus mode, control, and status for a specific step so packet scripts can target media-backed consoles without direct driver mutation.\n\n`--joybus-host-transfer-step` primes Game Boy Player JoyBus transfer registers on a specific step so the same owner-facing run can reproduce blocked host-work retries without test-only driver mutation.\n\nWithout media, keypad, Game Boy Player JoyBus bootstrap, JoyBus mode, JoyBus host-transfer, or JoyBus packet script flags, no command still runs the default single-GBA blank-frame probe through the owner-facing linked-session driver.",
            default_configuration.session_id().0,
            default_configuration.machine_count(),
            default_configuration.elapsed_cycles_per_step(),
            run_mode_target_description(&default_configuration, TargetArgumentKind::CompletedFramePublications),
            default_step_batch_configuration.session_id().0,
            default_step_batch_configuration.machine_count(),
            default_step_batch_configuration.elapsed_cycles_per_step(),
            run_mode_target_description(&default_step_batch_configuration, TargetArgumentKind::SessionSteps),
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

    fn parse_gba_linked_command_arguments(
        arguments: &[String],
        mut configuration: HeadlessGbaLinkedSessionRunConfiguration,
        target_argument_kind: TargetArgumentKind,
    ) -> Result<Self, DolrusError> {
        let mut argument_index = 0;
        let mut output_detail = HeadlessAppOutputDetail::SummaryOnly;
        let mut program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default();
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
                "--multiboot-ewram-file" => {
                    let (console_index, multiboot_ewram_payload_file_path) =
                        parse_console_indexed_path_argument(arguments, value_index, "multiboot EWRAM payload file", "--multiboot-ewram-file")?;
                    program_load_files = program_load_files.with_multiboot_ewram_payload_file_path(console_index, multiboot_ewram_payload_file_path)?;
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
            &input_script,
            &joybus_bootstrap,
            &joybus_mode_script,
            &joybus_host_transfer_script,
            &joybus_packet_script,
        )?;
        program_load_files.validate_for_machine_count(configuration.machine_count())?;
        joybus_bootstrap.validate_against_program_load_files(&program_load_files)?;

        Ok(Self::RunGbaLinkedSession {
            configuration,
            output_detail,
            program_load_files,
            input_script,
            joybus_bootstrap,
            joybus_mode_script,
            joybus_host_transfer_script,
            joybus_packet_script,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TargetArgumentKind {
    CompletedFramePublications,
    SessionSteps,
}

fn run_mode_target_description(
    configuration: &HeadlessGbaLinkedSessionRunConfiguration,
    target_argument_kind: TargetArgumentKind,
) -> usize {
    match (configuration.run_mode(), target_argument_kind) {
        (
            crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
                target_completed_frame_publication_count,
            },
            TargetArgumentKind::CompletedFramePublications,
        ) => target_completed_frame_publication_count,
        (
            crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count },
            TargetArgumentKind::SessionSteps,
        ) => target_session_step_count,
        _ => 0,
    }
}

fn finalize_machine_count_from_owner_configuration(
    mut configuration: HeadlessGbaLinkedSessionRunConfiguration,
    machine_count_was_explicitly_set: bool,
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunConfiguration, DolrusError> {
    let highest_configured_console_index = [
        program_load_files.highest_configured_console_index(),
        input_script.highest_configured_console_index(),
        joybus_bootstrap.highest_configured_console_index(),
        joybus_mode_script.highest_configured_console_index(),
        joybus_host_transfer_script.highest_configured_console_index(),
        joybus_packet_script.highest_configured_console_index(),
    ]
    .into_iter()
    .flatten()
    .max();

    let Some(highest_configured_console_index) = highest_configured_console_index else {
        return Ok(configuration);
    };

    let required_machine_count = highest_configured_console_index + 1;
    if configuration.machine_count() >= required_machine_count {
        return Ok(configuration);
    }

    if machine_count_was_explicitly_set {
        return Err(DolrusError::new(format!(
            "app-headless expected --gba-count to be at least {required_machine_count} because owner configuration targeted GBA console {highest_configured_console_index}"
        )));
    }

    configuration = configuration.with_machine_count(required_machine_count);
    Ok(configuration)
}

fn parse_u64_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<u64, DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    raw_value
        .parse::<u64>()
        .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} '{}' after {flag}: {error}", raw_value)))
}

fn parse_u32_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<u32, DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    raw_value
        .parse::<u32>()
        .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} '{}' after {flag}: {error}", raw_value)))
}

fn parse_usize_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<usize, DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    raw_value
        .parse::<usize>()
        .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} '{}' after {flag}: {error}", raw_value)))
}

fn parse_console_indexed_path_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<(usize, String), DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    let Some((console_index_text, file_path)) = raw_value.split_once('=') else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=PATH form after {flag}, but received '{}'",
            raw_value
        )));
    };

    if file_path.is_empty() {
        return Err(DolrusError::new(format!(
            "app-headless expected a path after the console index in '{}' for {flag}",
            raw_value
        )));
    }

    let console_index = console_index_text.parse::<usize>().map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not parse the GBA console index '{}' before {flag}: {error}",
            console_index_text
        ))
    })?;

    Ok((console_index, file_path.to_owned()))
}

fn parse_console_indexed_step_mask_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<(usize, usize, u16), DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    let mut value_parts = raw_value.splitn(3, '=');
    let Some(console_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=MASK form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(session_step_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=MASK form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(pressed_keys_mask_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=MASK form after {flag}, but received '{}'",
            raw_value
        )));
    };

    let console_index = console_index_text.parse::<usize>().map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not parse the GBA console index '{}' before {flag}: {error}",
            console_index_text
        ))
    })?;
    let session_step_index = session_step_index_text.parse::<usize>().map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not parse the session step index '{}' before {flag}: {error}",
            session_step_index_text
        ))
    })?;
    let pressed_keys_mask = parse_u16_mask_argument(pressed_keys_mask_text, value_name, flag)?;

    Ok((console_index, session_step_index, pressed_keys_mask))
}

fn parse_console_indexed_step_packet_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<HeadlessGbaLinkedSessionJoybusPacketStep, DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    let mut value_parts = raw_value.splitn(3, '=');
    let Some(console_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=PACKETHEX form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(session_step_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=PACKETHEX form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(command_packet_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=PACKETHEX form after {flag}, but received '{}'",
            raw_value
        )));
    };

    let console_index = console_index_text.parse::<usize>().map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not parse the GBA console index '{}' before {flag}: {error}",
            console_index_text
        ))
    })?;
    let session_step_index = session_step_index_text.parse::<usize>().map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not parse the session step index '{}' before {flag}: {error}",
            session_step_index_text
        ))
    })?;
    let command_packet = parse_hex_bytes_argument(command_packet_text, value_name, flag)?;

    HeadlessGbaLinkedSessionJoybusPacketStep::decode(console_index, session_step_index, &command_packet)
}

fn parse_console_indexed_step_mode_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<HeadlessGbaLinkedSessionJoybusModeStep, DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    let mut value_parts = raw_value.splitn(4, '=');
    let Some(console_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=CONTROLHEX=STATUSHEX form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(session_step_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=CONTROLHEX=STATUSHEX form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(joybus_control_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=CONTROLHEX=STATUSHEX form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(joybus_status_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=CONTROLHEX=STATUSHEX form after {flag}, but received '{}'",
            raw_value
        )));
    };

    let console_index = console_index_text.parse::<usize>().map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not parse the GBA console index '{}' before {flag}: {error}",
            console_index_text
        ))
    })?;
    let session_step_index = session_step_index_text.parse::<usize>().map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not parse the session step index '{}' before {flag}: {error}",
            session_step_index_text
        ))
    })?;
    let joybus_control = parse_u16_numeric_argument(joybus_control_text, "JoyBus control", flag)?;
    let joybus_status = parse_u16_numeric_argument(joybus_status_text, "JoyBus status", flag)?;

    Ok(HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep::new(console_index, session_step_index, joybus_control, joybus_status).into())
}

fn parse_console_indexed_step_host_transfer_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<HeadlessGbaLinkedSessionJoybusHostTransferStep, DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    let mut value_parts = raw_value.splitn(5, '=');
    let Some(console_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=CONTROLHEX=STATUSHEX=TRANSMITHEX form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(session_step_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=CONTROLHEX=STATUSHEX=TRANSMITHEX form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(joybus_control_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=CONTROLHEX=STATUSHEX=TRANSMITHEX form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(joybus_status_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=CONTROLHEX=STATUSHEX=TRANSMITHEX form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(joybus_transmit_data_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=CONTROLHEX=STATUSHEX=TRANSMITHEX form after {flag}, but received '{}'",
            raw_value
        )));
    };

    let console_index = console_index_text.parse::<usize>().map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not parse the GBA console index '{}' before {flag}: {error}",
            console_index_text
        ))
    })?;
    let session_step_index = session_step_index_text.parse::<usize>().map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not parse the session step index '{}' before {flag}: {error}",
            session_step_index_text
        ))
    })?;
    let joybus_control = parse_u16_numeric_argument(joybus_control_text, "JoyBus control", flag)?;
    let joybus_status = parse_u16_numeric_argument(joybus_status_text, "JoyBus status", flag)?;
    let joybus_transmit_data = parse_u32_numeric_argument(joybus_transmit_data_text, "JoyBus transmit data", flag)?;

    Ok(
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep::new(
            console_index,
            session_step_index,
            joybus_control,
            joybus_status,
            joybus_transmit_data,
        )
        .into(),
    )
}

fn parse_u16_mask_argument(
    raw_value: &str,
    value_name: &str,
    flag: &str,
) -> Result<u16, DolrusError> {
    if let Some(hex_value) = raw_value
        .strip_prefix("0x")
        .or_else(|| raw_value.strip_prefix("0X"))
    {
        return u16::from_str_radix(hex_value, 16)
            .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} mask '{}' after {flag}: {error}", raw_value)));
    }

    raw_value
        .parse::<u16>()
        .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} mask '{}' after {flag}: {error}", raw_value)))
}

fn parse_u16_numeric_argument(
    raw_value: &str,
    value_name: &str,
    flag: &str,
) -> Result<u16, DolrusError> {
    if let Some(hex_value) = raw_value
        .strip_prefix("0x")
        .or_else(|| raw_value.strip_prefix("0X"))
    {
        return u16::from_str_radix(hex_value, 16)
            .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} '{}' after {flag}: {error}", raw_value)));
    }

    raw_value
        .parse::<u16>()
        .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} '{}' after {flag}: {error}", raw_value)))
}

fn parse_u32_numeric_argument(
    raw_value: &str,
    value_name: &str,
    flag: &str,
) -> Result<u32, DolrusError> {
    if let Some(hex_value) = raw_value
        .strip_prefix("0x")
        .or_else(|| raw_value.strip_prefix("0X"))
    {
        return u32::from_str_radix(hex_value, 16)
            .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} '{}' after {flag}: {error}", raw_value)));
    }

    raw_value
        .parse::<u32>()
        .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} '{}' after {flag}: {error}", raw_value)))
}

fn parse_hex_bytes_argument(
    raw_value: &str,
    value_name: &str,
    flag: &str,
) -> Result<Vec<u8>, DolrusError> {
    let sanitized_hex = raw_value
        .strip_prefix("0x")
        .or_else(|| raw_value.strip_prefix("0X"))
        .unwrap_or(raw_value)
        .replace('_', "");

    if sanitized_hex.is_empty() {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} bytes after {flag}, but received '{}'",
            raw_value
        )));
    }
    if sanitized_hex.len() % 2 != 0 {
        return Err(DolrusError::new(format!(
            "app-headless expected an even number of hex digits for {value_name} bytes '{}' after {flag}",
            raw_value
        )));
    }

    (0..sanitized_hex.len())
        .step_by(2)
        .map(|hex_index| {
            u8::from_str_radix(&sanitized_hex[hex_index..hex_index + 2], 16)
                .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} bytes '{}' after {flag}: {error}", raw_value)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use emulation_gba_link::GbaGameBoyPlayerJoybusCommand;
    use emulation_session_types::SessionId;

    use super::{HeadlessAppCommand, HeadlessAppOutputDetail};
    use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
    use crate::headless_gba_linked_session_joybus_bootstrap::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget, HeadlessGbaLinkedSessionJoybusBootstrap,
    };
    use crate::headless_gba_linked_session_joybus_host_transfer_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep, HeadlessGbaLinkedSessionJoybusHostTransferScript,
    };
    use crate::headless_gba_linked_session_joybus_mode_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep, HeadlessGbaLinkedSessionJoybusModeScript,
    };
    use crate::headless_gba_linked_session_joybus_packet_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep, HeadlessGbaLinkedSessionJoybusPacketScript,
    };
    use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
    use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunConfiguration;

    #[test]
    fn parse_without_arguments_uses_the_default_gba_linked_run_configuration() {
        let command = HeadlessAppCommand::parse(&[]).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default(),
                output_detail: HeadlessAppOutputDetail::SummaryOnly,
                program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
                input_script: HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            }
        );
    }

    #[test]
    fn parse_gba_linked_run_command_accepts_explicit_configuration() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--session-id".to_owned(),
            "9".to_owned(),
            "--gba-count".to_owned(),
            "2".to_owned(),
            "--cycles-per-step".to_owned(),
            "4096".to_owned(),
            "--completed-frame-publications".to_owned(),
            "3".to_owned(),
            "--detailed-report".to_owned(),
        ];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(SessionId(9))
                    .with_machine_count(2)
                    .with_elapsed_cycles_per_step(4096)
                    .with_target_completed_frame_publication_count(3),
                output_detail: HeadlessAppOutputDetail::DetailedReport,
                program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
                input_script: HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            }
        );
    }

    #[test]
    fn parse_gba_linked_step_batch_command_accepts_explicit_configuration() {
        let arguments = vec![
            "gba-linked-step-batch".to_owned(),
            "--session-id".to_owned(),
            "7".to_owned(),
            "--gba-count".to_owned(),
            "3".to_owned(),
            "--cycles-per-step".to_owned(),
            "0".to_owned(),
            "--session-steps".to_owned(),
            "5".to_owned(),
            "--detailed-report".to_owned(),
        ];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(SessionId(7))
                    .with_machine_count(3)
                    .with_elapsed_cycles_per_step(0)
                    .with_target_session_step_count(5),
                output_detail: HeadlessAppOutputDetail::DetailedReport,
                program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
                input_script: HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            }
        );
    }

    #[test]
    fn parse_help_flag_returns_help_requested() {
        let arguments = vec!["--help".to_owned()];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(command, HeadlessAppCommand::HelpRequested);
    }

    #[test]
    fn parse_rejects_unknown_options() {
        let arguments = vec!["--unknown-option".to_owned()];

        let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

        assert_eq!(error.message(), "app-headless does not recognize option '--unknown-option'");
    }

    #[test]
    fn parse_rejects_session_steps_without_the_step_batch_command() {
        let arguments = vec!["--session-steps".to_owned(), "2".to_owned()];

        let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

        assert_eq!(error.message(), "app-headless does not recognize option '--session-steps'");
    }

    #[test]
    fn parse_gba_linked_run_command_accepts_per_console_media_files() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--completed-frame-publications".to_owned(),
            "0".to_owned(),
            "--bios-file".to_owned(),
            "0=C:\\roms\\gba_bios.bin".to_owned(),
            "--cartridge-rom-file".to_owned(),
            "1=C:\\roms\\game.gba".to_owned(),
            "--multiboot-ewram-file".to_owned(),
            "2=C:\\roms\\payload.mb".to_owned(),
            "--detailed-report".to_owned(),
        ];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_machine_count(3)
                    .with_target_completed_frame_publication_count(0),
                output_detail: HeadlessAppOutputDetail::DetailedReport,
                program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                    .with_bios_file_path(0, "C:\\roms\\gba_bios.bin")
                    .unwrap()
                    .with_cartridge_rom_file_path(1, "C:\\roms\\game.gba")
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(2, "C:\\roms\\payload.mb",)
                    .unwrap(),
                input_script: HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            }
        );
    }

    #[test]
    fn parse_allows_sparse_media_file_configurations() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--cartridge-rom-file".to_owned(),
            "1=C:\\roms\\game.gba".to_owned(),
        ];

        assert_eq!(
            HeadlessAppCommand::parse(&arguments).unwrap(),
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default().with_machine_count(2),
                output_detail: HeadlessAppOutputDetail::SummaryOnly,
                program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default()
                    .with_cartridge_rom_file_path(1, "C:\\roms\\game.gba")
                    .unwrap(),
                input_script: HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            }
        );
    }

    #[test]
    fn parse_rejects_explicit_gba_count_that_is_too_small_for_media_flags() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--gba-count".to_owned(),
            "1".to_owned(),
            "--cartridge-rom-file".to_owned(),
            "1=C:\\roms\\game.gba".to_owned(),
        ];

        let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless expected --gba-count to be at least 2 because owner configuration targeted GBA console 1"
        );
    }

    #[test]
    fn parse_gba_linked_step_batch_command_accepts_pressed_key_steps() {
        let arguments = vec![
            "gba-linked-step-batch".to_owned(),
            "--session-steps".to_owned(),
            "2".to_owned(),
            "--pressed-keys-step".to_owned(),
            "0=0=0x0001".to_owned(),
            "--pressed-keys-step".to_owned(),
            "1=1=2".to_owned(),
        ];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_machine_count(2)
                    .with_target_session_step_count(2),
                output_detail: HeadlessAppOutputDetail::SummaryOnly,
                program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
                input_script: HeadlessGbaLinkedSessionInputScript::default()
                    .with_pressed_keys_step(0, 0, 0x0001)
                    .unwrap()
                    .with_pressed_keys_step(1, 1, 0x0002)
                    .unwrap(),
                joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            }
        );
    }

    #[test]
    fn parse_rejects_explicit_gba_count_that_is_too_small_for_input_script_flags() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--gba-count".to_owned(),
            "1".to_owned(),
            "--pressed-keys-step".to_owned(),
            "2=0=0x0001".to_owned(),
        ];

        let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
        );
    }

    #[test]
    fn parse_gba_linked_run_command_accepts_joybus_bootstrap_consoles() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--completed-frame-publications".to_owned(),
            "0".to_owned(),
            "--game-boy-player-joybus-bootstrap-console".to_owned(),
            "1".to_owned(),
        ];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_machine_count(2)
                    .with_target_completed_frame_publication_count(0),
                output_detail: HeadlessAppOutputDetail::SummaryOnly,
                program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
                input_script: HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default()
                    .with_bootstrap_target(game_boy_player_bootstrap_target(1))
                    .unwrap(),
                joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            }
        );
    }

    #[test]
    fn parse_rejects_explicit_gba_count_that_is_too_small_for_joybus_bootstrap_flags() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--gba-count".to_owned(),
            "1".to_owned(),
            "--game-boy-player-joybus-bootstrap-console".to_owned(),
            "2".to_owned(),
        ];

        let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
        );
    }

    #[test]
    fn parse_rejects_joybus_bootstrap_consoles_that_also_have_explicit_media() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--multiboot-ewram-file".to_owned(),
            "0=C:\\roms\\payload.mb".to_owned(),
            "--game-boy-player-joybus-bootstrap-console".to_owned(),
            "0".to_owned(),
        ];

        let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless cannot combine --game-boy-player-joybus-bootstrap-console for GBA console 0 with explicit program media for that console"
        );
    }

    #[test]
    fn parse_gba_linked_step_batch_command_accepts_joybus_host_transfer_steps() {
        let arguments = vec![
            "gba-linked-step-batch".to_owned(),
            "--session-steps".to_owned(),
            "2".to_owned(),
            "--joybus-host-transfer-step".to_owned(),
            "0=0=0x0000=0x0000=0x11223344".to_owned(),
            "--joybus-host-transfer-step".to_owned(),
            "1=1=0x0040=0x0030=0x55667788".to_owned(),
        ];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_machine_count(2)
                    .with_target_session_step_count(2),
                output_detail: HeadlessAppOutputDetail::SummaryOnly,
                program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
                input_script: HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
                    .with_host_transfer_step(game_boy_player_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344))
                    .unwrap()
                    .with_host_transfer_step(game_boy_player_host_transfer_step(1, 1, 0x0040, 0x0030, 0x5566_7788))
                    .unwrap(),
                joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            }
        );
    }

    #[test]
    fn parse_gba_linked_step_batch_command_accepts_joybus_mode_steps() {
        let arguments = vec![
            "gba-linked-step-batch".to_owned(),
            "--session-steps".to_owned(),
            "2".to_owned(),
            "--joybus-mode-step".to_owned(),
            "0=0=0x0040=0x0030".to_owned(),
            "--joybus-mode-step".to_owned(),
            "1=1=0x0000=0x0008".to_owned(),
        ];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_machine_count(2)
                    .with_target_session_step_count(2),
                output_detail: HeadlessAppOutputDetail::SummaryOnly,
                program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
                input_script: HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default()
                    .with_mode_step(game_boy_player_mode_step(0, 0, 0x0040, 0x0030))
                    .unwrap()
                    .with_mode_step(game_boy_player_mode_step(1, 1, 0x0000, 0x0008))
                    .unwrap(),
                joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            }
        );
    }

    #[test]
    fn parse_rejects_explicit_gba_count_that_is_too_small_for_joybus_mode_flags() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--gba-count".to_owned(),
            "1".to_owned(),
            "--joybus-mode-step".to_owned(),
            "2=0=0x0040=0x0030".to_owned(),
        ];

        let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
        );
    }

    #[test]
    fn parse_rejects_explicit_gba_count_that_is_too_small_for_joybus_host_transfer_flags() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--gba-count".to_owned(),
            "1".to_owned(),
            "--joybus-host-transfer-step".to_owned(),
            "2=0=0x0000=0x0000=0x11223344".to_owned(),
        ];

        let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
        );
    }

    #[test]
    fn parse_gba_linked_step_batch_command_accepts_joybus_packet_steps() {
        let arguments = vec![
            "gba-linked-step-batch".to_owned(),
            "--session-steps".to_owned(),
            "2".to_owned(),
            "--joybus-packet-step".to_owned(),
            "0=0=0x15AABBCCDD".to_owned(),
            "--joybus-packet-step".to_owned(),
            "1=1=0x00".to_owned(),
        ];

        let command = HeadlessAppCommand::parse(&arguments).unwrap();

        assert_eq!(
            command,
            HeadlessAppCommand::RunGbaLinkedSession {
                configuration: HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_machine_count(2)
                    .with_target_session_step_count(2),
                output_detail: HeadlessAppOutputDetail::SummaryOnly,
                program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles::default(),
                input_script: HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript::default()
                    .with_packet_step(game_boy_player_packet_step(
                        0,
                        0,
                        GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0xDDCC_BBAA },
                    ))
                    .unwrap()
                    .with_packet_step(game_boy_player_packet_step(1, 1, GbaGameBoyPlayerJoybusCommand::Poll))
                    .unwrap(),
            }
        );
    }

    #[test]
    fn parse_rejects_invalid_joybus_packet_steps() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--joybus-packet-step".to_owned(),
            "0=0=0x15AA".to_owned(),
        ];

        let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

        assert_eq!(error.message(), "game boy player receive packets must contain 5 bytes, but 2 were provided");
    }

    #[test]
    fn parse_rejects_explicit_gba_count_that_is_too_small_for_joybus_packet_flags() {
        let arguments = vec![
            "gba-linked-run".to_owned(),
            "--gba-count".to_owned(),
            "1".to_owned(),
            "--joybus-packet-step".to_owned(),
            "2=0=0x00".to_owned(),
        ];

        let error = HeadlessAppCommand::parse(&arguments).unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless expected --gba-count to be at least 3 because owner configuration targeted GBA console 2"
        );
    }

    fn game_boy_player_packet_step(
        console_index: usize,
        session_step_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketStep {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(console_index, session_step_index, command).into()
    }

    fn game_boy_player_mode_step(
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeStep {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep::new(console_index, session_step_index, joybus_control, joybus_status).into()
    }

    fn game_boy_player_host_transfer_step(
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferStep {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep::new(console_index, session_step_index, joybus_control, joybus_status, joybus_transmit_data)
            .into()
    }

    fn game_boy_player_bootstrap_target(
        console_index: usize
    ) -> crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrapTarget {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget::new(console_index).into()
    }
}
