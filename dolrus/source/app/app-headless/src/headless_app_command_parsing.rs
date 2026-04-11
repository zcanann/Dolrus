use common_errors::DolrusError;

use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackScript;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep, HeadlessGbaLinkedSessionJoybusHostTransferScript,
    HeadlessGbaLinkedSessionJoybusHostTransferStep,
};
use crate::headless_gba_linked_session_joybus_mode_script::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep, HeadlessGbaLinkedSessionJoybusModeScript, HeadlessGbaLinkedSessionJoybusModeStep,
};
use crate::headless_gba_linked_session_joybus_packet_script::{HeadlessGbaLinkedSessionJoybusPacketScript, HeadlessGbaLinkedSessionJoybusPacketStep};
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;
use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunConfiguration, HeadlessGbaLinkedSessionRunMode};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TargetArgumentKind {
    CompletedFramePublications,
    SessionSteps,
    JoybusHostWorkBatches,
}

pub(super) fn run_mode_target_description(
    configuration: &HeadlessGbaLinkedSessionRunConfiguration,
    target_argument_kind: TargetArgumentKind,
) -> usize {
    match (configuration.run_mode(), target_argument_kind) {
        (
            HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
                target_completed_frame_publication_count,
            },
            TargetArgumentKind::CompletedFramePublications,
        ) => target_completed_frame_publication_count,
        (
            HeadlessGbaLinkedSessionRunMode::UntilVisibleFramePublicationCount {
                target_visible_frame_publication_count,
            },
            TargetArgumentKind::CompletedFramePublications,
        ) => target_visible_frame_publication_count,
        (HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count }, TargetArgumentKind::SessionSteps) => target_session_step_count,
        (
            HeadlessGbaLinkedSessionRunMode::UntilPendingJoybusHostWorkBatchCount {
                target_pending_joybus_host_work_batch_count,
            },
            TargetArgumentKind::JoybusHostWorkBatches,
        ) => target_pending_joybus_host_work_batch_count,
        _ => 0,
    }
}

pub(super) fn finalize_machine_count_from_owner_configuration(
    mut configuration: HeadlessGbaLinkedSessionRunConfiguration,
    machine_count_was_explicitly_set: bool,
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: &HeadlessGbaLinkedSessionProgramUpdateFiles,
    cartridge_save_writeback_files: &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunConfiguration, DolrusError> {
    let highest_configured_console_index = [
        program_load_files.highest_configured_console_index(),
        program_update_files.highest_configured_console_index(),
        cartridge_save_writeback_files.highest_configured_console_index(),
        cartridge_save_writeback_script.highest_configured_console_index(),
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

pub(super) fn parse_u64_argument(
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

pub(super) fn parse_u32_argument(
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

pub(super) fn parse_usize_argument(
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

pub(super) fn parse_path_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<String, DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    if raw_value.is_empty() {
        return Err(DolrusError::new(format!("app-headless expected a non-empty {value_name} after {flag}")));
    }

    Ok(raw_value.to_owned())
}

pub(super) fn parse_console_indexed_path_argument(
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

pub(super) fn parse_console_indexed_step_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<(usize, usize), DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    let Some((console_index_text, session_step_index_text)) = raw_value.split_once('=') else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP form after {flag}, but received '{}'",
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

    Ok((console_index, session_step_index))
}

pub(super) fn parse_console_indexed_step_path_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<(usize, usize, String), DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    let mut value_parts = raw_value.splitn(3, '=');
    let Some(console_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=PATH form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(session_step_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=PATH form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(file_path) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=PATH form after {flag}, but received '{}'",
            raw_value
        )));
    };

    if file_path.is_empty() {
        return Err(DolrusError::new(format!(
            "app-headless expected a path after the session step in '{}' for {flag}",
            raw_value
        )));
    }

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

    Ok((console_index, session_step_index, file_path.to_owned()))
}

pub(super) fn parse_console_indexed_step_mask_argument(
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

pub(super) fn parse_console_indexed_step_u8_numeric_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    flag: &str,
) -> Result<(usize, usize, u8), DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    let mut value_parts = raw_value.splitn(3, '=');
    let Some(console_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=VALUE form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(session_step_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=VALUE form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(numeric_value_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=VALUE form after {flag}, but received '{}'",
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
    let numeric_value = parse_u8_numeric_argument(numeric_value_text, value_name, flag)?;

    Ok((console_index, session_step_index, numeric_value))
}

pub(super) fn parse_console_indexed_step_u16_numeric_argument(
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
            "app-headless expected {value_name} in CONSOLE=STEP=VALUE form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(session_step_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=VALUE form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(numeric_value_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=VALUE form after {flag}, but received '{}'",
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
    let numeric_value = parse_u16_numeric_argument(numeric_value_text, value_name, flag)?;

    Ok((console_index, session_step_index, numeric_value))
}

pub(super) fn parse_console_indexed_step_u16_pair_argument(
    arguments: &[String],
    value_index: usize,
    value_name: &str,
    first_component_name: &str,
    second_component_name: &str,
    flag: &str,
) -> Result<(usize, usize, u16, u16), DolrusError> {
    let raw_value = arguments
        .get(value_index)
        .ok_or_else(|| DolrusError::new(format!("app-headless expected a {value_name} after {flag}")))?;

    let mut value_parts = raw_value.splitn(4, '=');
    let Some(console_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=VALUE=VALUE form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(session_step_index_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=VALUE=VALUE form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(first_numeric_value_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=VALUE=VALUE form after {flag}, but received '{}'",
            raw_value
        )));
    };
    let Some(second_numeric_value_text) = value_parts.next() else {
        return Err(DolrusError::new(format!(
            "app-headless expected {value_name} in CONSOLE=STEP=VALUE=VALUE form after {flag}, but received '{}'",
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
    let first_numeric_value = parse_u16_numeric_argument(first_numeric_value_text, first_component_name, flag)?;
    let second_numeric_value = parse_u16_numeric_argument(second_numeric_value_text, second_component_name, flag)?;

    Ok((console_index, session_step_index, first_numeric_value, second_numeric_value))
}

pub(super) fn parse_console_indexed_step_packet_argument(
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

pub(super) fn parse_console_indexed_step_mode_argument(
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

pub(super) fn parse_console_indexed_step_host_transfer_argument(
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

fn parse_u8_numeric_argument(
    raw_value: &str,
    value_name: &str,
    flag: &str,
) -> Result<u8, DolrusError> {
    if let Some(hex_value) = raw_value
        .strip_prefix("0x")
        .or_else(|| raw_value.strip_prefix("0X"))
    {
        return u8::from_str_radix(hex_value, 16)
            .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} '{}' after {flag}: {error}", raw_value)));
    }

    raw_value
        .parse::<u8>()
        .map_err(|error| DolrusError::new(format!("app-headless could not parse {value_name} '{}' after {flag}: {error}", raw_value)))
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
