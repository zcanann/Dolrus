use common_errors::DolrusError;
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
    HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::{
    HeadlessGbaLinkedSessionJoybusHostTransferScript, HeadlessGbaLinkedSessionJoybusHostTransferStep,
};
use crate::headless_gba_linked_session_joybus_mode_script::{HeadlessGbaLinkedSessionJoybusModeScript, HeadlessGbaLinkedSessionJoybusModeStep};
use crate::headless_gba_linked_session_joybus_packet_script::{HeadlessGbaLinkedSessionJoybusPacketScript, HeadlessGbaLinkedSessionJoybusPacketStep};
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_update_script::{
    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep, HeadlessGbaLinkedSessionProgramUpdateScript, HeadlessGbaLinkedSessionProgramUpdateStep,
};

pub(crate) fn validate_configured_media_timeline(
    elapsed_cycles_per_step: u32,
    machine_count: usize,
    owned_program_load_requests: &[Option<HeadlessOwnedGbaProgramLoadRequest>],
    program_update_script: &HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_files: &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<(), DolrusError> {
    if !media_timeline_requires_validation(
        owned_program_load_requests,
        program_update_script,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
    ) && !cartridge_save_writeback_files.has_writeback_file_paths()
        && !cartridge_save_writeback_script.has_writeback_steps()
    {
        return Ok(());
    }

    let mut owned_program_load_requests = owned_program_load_requests.to_vec();
    joybus_bootstrap.apply_synthesized_program_load_requests(&mut owned_program_load_requests)?;
    let mut linked_session_driver = HeadlessGbaLinkedSessionDriver::new(SessionId(0), machine_count)?;
    for (console_index, owned_program_load_request) in owned_program_load_requests.iter().enumerate() {
        let Some(owned_program_load_request) = owned_program_load_request else {
            continue;
        };

        validate_initial_load_scan_cards(console_index, owned_program_load_request)?;
        linked_session_driver.load_machine_program_with_provenance(
            console_index,
            owned_program_load_request.as_program_load_request(),
            owned_program_load_request.provenance(),
            owned_program_load_request.cartridge_rom_source_path(),
        )?;
    }

    for bootstrap_target in joybus_bootstrap.bootstrap_targets() {
        linked_session_driver
            .step_machine_until_executed_arm7tdmi_instruction_count(bootstrap_target.console_index(), bootstrap_target.instruction_step_count() as u32)?;
    }

    let highest_owner_step_index = [
        program_update_script
            .program_update_steps()
            .last()
            .map(HeadlessGbaLinkedSessionProgramUpdateStep::session_step_index),
        cartridge_save_writeback_script
            .writeback_steps()
            .last()
            .map(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::session_step_index),
        joybus_mode_script
            .joybus_mode_steps()
            .last()
            .map(HeadlessGbaLinkedSessionJoybusModeStep::session_step_index),
        joybus_host_transfer_script
            .joybus_host_transfer_steps()
            .last()
            .map(HeadlessGbaLinkedSessionJoybusHostTransferStep::session_step_index),
        joybus_packet_script
            .joybus_packet_steps()
            .last()
            .map(HeadlessGbaLinkedSessionJoybusPacketStep::session_step_index),
    ]
    .into_iter()
    .flatten()
    .max();

    let mut next_program_update_step_index = 0;
    let mut next_writeback_step_index = 0;
    let mut next_joybus_mode_step_index = 0;
    let mut next_joybus_host_transfer_step_index = 0;
    let mut next_joybus_packet_step_index = 0;

    for session_step_index in 0..=highest_owner_step_index.unwrap_or(0) {
        while let Some(writeback_step) = cartridge_save_writeback_script
            .writeback_steps()
            .get(next_writeback_step_index)
        {
            if writeback_step.session_step_index() != session_step_index {
                break;
            }

            ensure_step_writeback_has_save_bytes(&linked_session_driver, writeback_step)?;
            next_writeback_step_index = next_writeback_step_index
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("app-headless writeback validation step index overflowed"))?;
        }

        while let Some(program_update_step) = program_update_script
            .program_update_steps()
            .get(next_program_update_step_index)
        {
            if program_update_step.session_step_index() != session_step_index {
                break;
            }

            validate_program_update_step_scan_cards(&linked_session_driver, program_update_step)?;
            apply_program_update_step(&mut linked_session_driver, program_update_step)?;
            next_program_update_step_index = next_program_update_step_index
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("app-headless program update validation step index overflowed"))?;
        }

        while let Some(joybus_mode_step) = joybus_mode_script
            .joybus_mode_steps()
            .get(next_joybus_mode_step_index)
        {
            if joybus_mode_step.session_step_index() != session_step_index {
                break;
            }

            linked_session_driver.prime_game_boy_player_joybus_mode(
                joybus_mode_step.console_index(),
                joybus_mode_step.joybus_control(),
                joybus_mode_step.joybus_status(),
            )?;
            next_joybus_mode_step_index = next_joybus_mode_step_index
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("app-headless JoyBus mode validation step index overflowed"))?;
        }

        while let Some(joybus_host_transfer_step) = joybus_host_transfer_script
            .joybus_host_transfer_steps()
            .get(next_joybus_host_transfer_step_index)
        {
            if joybus_host_transfer_step.session_step_index() != session_step_index {
                break;
            }

            linked_session_driver.prime_game_boy_player_joybus_host_transfer_request(
                joybus_host_transfer_step.console_index(),
                joybus_host_transfer_step.joybus_control(),
                joybus_host_transfer_step.joybus_status(),
                joybus_host_transfer_step.joybus_transmit_data(),
            )?;
            next_joybus_host_transfer_step_index = next_joybus_host_transfer_step_index
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("app-headless JoyBus host-transfer validation step index overflowed"))?;
        }

        while let Some(joybus_packet_step) = joybus_packet_script
            .joybus_packet_steps()
            .get(next_joybus_packet_step_index)
        {
            if joybus_packet_step.session_step_index() != session_step_index {
                break;
            }

            validate_joybus_packet_step(&mut linked_session_driver, *joybus_packet_step)?;
            next_joybus_packet_step_index = next_joybus_packet_step_index
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("app-headless JoyBus packet validation step index overflowed"))?;
        }

        if session_step_index < highest_owner_step_index.unwrap_or(0) {
            linked_session_driver.step_and_service_blocked_joybus_host_work(elapsed_cycles_per_step)?;
        }
    }

    let Some(highest_configured_console_index) = cartridge_save_writeback_files.highest_configured_console_index() else {
        return Ok(());
    };

    for console_index in 0..=highest_configured_console_index {
        if cartridge_save_writeback_files
            .output_file_path_for_console(console_index)
            .is_none()
        {
            continue;
        }

        ensure_final_writeback_has_save_bytes(&linked_session_driver, console_index)?;
    }

    Ok(())
}

fn media_timeline_requires_validation(
    owned_program_load_requests: &[Option<HeadlessOwnedGbaProgramLoadRequest>],
    program_update_script: &HeadlessGbaLinkedSessionProgramUpdateScript,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
) -> bool {
    owned_program_load_requests
        .iter()
        .flatten()
        .any(load_request_has_scan_cards)
        || program_update_script
            .program_update_steps()
            .iter()
            .any(program_update_step_requires_validation)
        || joybus_mode_script.has_joybus_mode_steps()
        || joybus_host_transfer_script.has_joybus_host_transfer_steps()
        || joybus_packet_script.has_joybus_packet_steps()
}

fn load_request_has_scan_cards(owned_program_load_request: &HeadlessOwnedGbaProgramLoadRequest) -> bool {
    !owned_program_load_request
        .as_program_load_request()
        .queued_e_reader_scan_card_bytes()
        .is_empty()
}

fn program_update_step_requires_validation(program_update_step: &HeadlessGbaLinkedSessionProgramUpdateStep) -> bool {
    match program_update_step {
        HeadlessGbaLinkedSessionProgramUpdateStep::Load(program_load_step) => load_request_has_scan_cards(program_load_step.load_request()),
        HeadlessGbaLinkedSessionProgramUpdateStep::UpdateCartridgeState(program_update_cartridge_state_step) => {
            !program_update_cartridge_state_step
                .queued_e_reader_scan_card_bytes()
                .is_empty()
                || program_update_cartridge_state_step.has_cartridge_hardware_updates()
        }
        HeadlessGbaLinkedSessionProgramUpdateStep::Clear(_) => false,
    }
}

fn validate_initial_load_scan_cards(
    console_index: usize,
    owned_program_load_request: &HeadlessOwnedGbaProgramLoadRequest,
) -> Result<(), DolrusError> {
    validate_load_request_scan_cards(console_index, None, owned_program_load_request, "--e-reader-scan-card-file")
}

fn validate_program_update_step_scan_cards(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    program_update_step: &HeadlessGbaLinkedSessionProgramUpdateStep,
) -> Result<(), DolrusError> {
    match program_update_step {
        HeadlessGbaLinkedSessionProgramUpdateStep::Load(program_load_step) => validate_load_request_scan_cards(
            program_load_step.console_index(),
            Some(program_load_step.session_step_index()),
            program_load_step.load_request(),
            "--e-reader-scan-card-file-step",
        ),
        HeadlessGbaLinkedSessionProgramUpdateStep::UpdateCartridgeState(program_update_cartridge_state_step) => {
            validate_existing_cartridge_scan_cards(linked_session_driver, program_update_cartridge_state_step)?;
            validate_existing_cartridge_hardware(linked_session_driver, program_update_cartridge_state_step)
        }
        HeadlessGbaLinkedSessionProgramUpdateStep::Clear(_) => Ok(()),
    }
}

fn validate_load_request_scan_cards(
    console_index: usize,
    session_step_index: Option<usize>,
    owned_program_load_request: &HeadlessOwnedGbaProgramLoadRequest,
    flag_name: &str,
) -> Result<(), DolrusError> {
    if !load_request_has_scan_cards(owned_program_load_request) {
        return Ok(());
    }

    let scan_card_validation_error = match session_step_index {
        Some(session_step_index) => DolrusError::new(format!(
            "app-headless expected GBA console {console_index} to load a cartridge with provisioned e-reader hardware at session step {session_step_index} when {flag_name} was configured"
        )),
        None => DolrusError::new(format!(
            "app-headless expected GBA console {console_index} to load a cartridge with provisioned e-reader hardware when {flag_name} was configured"
        )),
    };

    let mut validation_driver = HeadlessGbaLinkedSessionDriver::new(SessionId(0), 1)?;
    let load_result = validation_driver.load_machine_program_with_provenance(
        0,
        owned_program_load_request.as_program_load_request(),
        owned_program_load_request.provenance(),
        owned_program_load_request.cartridge_rom_source_path(),
    );
    if let Err(error) = load_result {
        return Err(map_scan_card_validation_error(error, scan_card_validation_error));
    }

    Ok(())
}

fn validate_existing_cartridge_scan_cards(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    program_update_cartridge_state_step: &HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep,
) -> Result<(), DolrusError> {
    if program_update_cartridge_state_step
        .queued_e_reader_scan_card_bytes()
        .is_empty()
    {
        return Ok(());
    }

    let console_index = program_update_cartridge_state_step.console_index();
    let session_step_index = program_update_cartridge_state_step.session_step_index();
    let has_provisioned_e_reader = linked_session_driver
        .machine_load_report(console_index)?
        .and_then(|load_report| load_report.cartridge_metadata())
        .is_some_and(|cartridge_metadata| cartridge_metadata.provisioned_e_reader());
    if has_provisioned_e_reader {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "app-headless expected GBA console {console_index} to already have a cartridge with provisioned e-reader hardware before session step {session_step_index} when --e-reader-scan-card-file-step was configured without a same-step cartridge ROM replacement"
    )))
}

fn validate_existing_cartridge_hardware(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    program_update_cartridge_state_step: &HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep,
) -> Result<(), DolrusError> {
    if !program_update_cartridge_state_step.has_cartridge_hardware_updates() {
        return Ok(());
    }

    let console_index = program_update_cartridge_state_step.console_index();
    let session_step_index = program_update_cartridge_state_step.session_step_index();
    let Some(cartridge_metadata) = linked_session_driver
        .machine_load_report(console_index)?
        .and_then(|load_report| load_report.cartridge_metadata())
    else {
        let required_hardware_kind = if program_update_cartridge_state_step
            .e_reader_scan_enabled()
            .is_some()
            || program_update_cartridge_state_step
                .e_reader_scan_height()
                .is_some()
            || program_update_cartridge_state_step.advances_e_reader_scanline()
            || program_update_cartridge_state_step.resets_e_reader()
        {
            "e-reader"
        } else {
            "sensor"
        };
        return Err(DolrusError::new(format!(
            "app-headless expected GBA console {console_index} to already have a cartridge with provisioned {required_hardware_kind} hardware before session step {session_step_index} when a step-scoped cartridge hardware update was configured"
        )));
    };

    if program_update_cartridge_state_step
        .light_sensor_luminance_level()
        .is_some()
        && !cartridge_metadata.provisioned_light_sensor()
    {
        return Err(DolrusError::new(format!(
            "app-headless expected GBA console {console_index} to already have a cartridge with provisioned light-sensor hardware before session step {session_step_index} when a step-scoped cartridge light-sensor update was configured"
        )));
    }
    if program_update_cartridge_state_step
        .gyro_sensor_sample()
        .is_some()
        && !cartridge_metadata.provisioned_gyro_sensor()
    {
        return Err(DolrusError::new(format!(
            "app-headless expected GBA console {console_index} to already have a cartridge with provisioned gyro-sensor hardware before session step {session_step_index} when a step-scoped cartridge gyro-sensor update was configured"
        )));
    }
    if program_update_cartridge_state_step
        .tilt_sensor_sample_levels()
        .is_some()
        && !cartridge_metadata.provisioned_tilt_sensor()
    {
        return Err(DolrusError::new(format!(
            "app-headless expected GBA console {console_index} to already have a cartridge with provisioned tilt-sensor hardware before session step {session_step_index} when a step-scoped cartridge tilt-sensor update was configured"
        )));
    }
    if (program_update_cartridge_state_step
        .e_reader_scan_enabled()
        .is_some()
        || program_update_cartridge_state_step
            .e_reader_scan_height()
            .is_some()
        || program_update_cartridge_state_step.advances_e_reader_scanline()
        || program_update_cartridge_state_step.resets_e_reader())
        && !cartridge_metadata.provisioned_e_reader()
    {
        return Err(DolrusError::new(format!(
            "app-headless expected GBA console {console_index} to already have a cartridge with provisioned e-reader hardware before session step {session_step_index} when a step-scoped cartridge e-reader update was configured"
        )));
    }

    Ok(())
}

fn validate_joybus_packet_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_packet_step: HeadlessGbaLinkedSessionJoybusPacketStep,
) -> Result<(), DolrusError> {
    let mut command_packet = [0u8; 5];
    let (encoded_packet, command_length) = match joybus_packet_step {
        HeadlessGbaLinkedSessionJoybusPacketStep::GameBoyPlayer(game_boy_player_packet_step) => {
            let (encoded_packet, command_length) = game_boy_player_packet_step.command().encode();
            command_packet[..command_length].copy_from_slice(&encoded_packet[..command_length]);
            (command_packet, command_length)
        }
    };

    linked_session_driver
        .execute_joybus_command_packet(joybus_packet_step.console_index(), &encoded_packet[..command_length])
        .map(|_| ())
        .map_err(|error| map_joybus_packet_validation_error(error, joybus_packet_step))
}

fn map_scan_card_validation_error(
    error: DolrusError,
    app_layer_error: DolrusError,
) -> DolrusError {
    if error.message() == "gba cartridge e-reader scan-card queueing requires a provisioned e-reader" {
        return app_layer_error;
    }

    error
}

fn map_joybus_packet_validation_error(
    error: DolrusError,
    joybus_packet_step: HeadlessGbaLinkedSessionJoybusPacketStep,
) -> DolrusError {
    let console_index = joybus_packet_step.console_index();
    let session_step_index = joybus_packet_step.session_step_index();

    if error
        .message()
        .starts_with("gba serial joybus commands require JoyBus mode")
    {
        return DolrusError::new(format!(
            "app-headless expected GBA console {console_index} to already be in JoyBus mode before session step {session_step_index} when --joybus-packet-step was configured"
        ));
    }

    if error
        .message()
        .starts_with("gba linked session cannot execute a direct Game Boy Player JoyBus command")
    {
        return DolrusError::new(format!(
            "app-headless cannot apply --joybus-packet-step for GBA console {console_index} at session step {session_step_index} while a pending JoyBus host command remains blocked"
        ));
    }

    error
}

fn apply_program_update_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_step: &HeadlessGbaLinkedSessionProgramUpdateStep,
) -> Result<(), DolrusError> {
    match program_update_step {
        HeadlessGbaLinkedSessionProgramUpdateStep::Load(program_load_step) => {
            linked_session_driver.load_machine_program_with_provenance(
                program_load_step.console_index(),
                program_load_step.load_request().as_program_load_request(),
                program_load_step.load_request().provenance(),
                program_load_step.load_request().cartridge_rom_source_path(),
            )?;
        }
        HeadlessGbaLinkedSessionProgramUpdateStep::UpdateCartridgeState(program_update_cartridge_state_step) => {
            let queued_scan_card_bytes = program_update_cartridge_state_step
                .queued_e_reader_scan_card_bytes()
                .iter()
                .map(Vec::as_slice)
                .collect::<Vec<_>>();
            if program_update_cartridge_state_step
                .cartridge_save_bytes()
                .is_some()
                || !queued_scan_card_bytes.is_empty()
            {
                linked_session_driver.update_machine_cartridge_state(
                    program_update_cartridge_state_step.console_index(),
                    program_update_cartridge_state_step.cartridge_save_bytes(),
                    &queued_scan_card_bytes,
                )?;
            }
            if let Some(light_sensor_luminance_level) = program_update_cartridge_state_step.light_sensor_luminance_level() {
                linked_session_driver
                    .set_machine_cartridge_light_sensor_luminance_level(program_update_cartridge_state_step.console_index(), light_sensor_luminance_level)?;
            }
            if let Some(gyro_sensor_sample) = program_update_cartridge_state_step.gyro_sensor_sample() {
                linked_session_driver.set_machine_cartridge_gyro_sensor_sample(program_update_cartridge_state_step.console_index(), gyro_sensor_sample)?;
            }
            if let Some((x_sample, y_sample)) = program_update_cartridge_state_step.tilt_sensor_sample_levels() {
                linked_session_driver.set_machine_cartridge_tilt_sensor_sample_levels(
                    program_update_cartridge_state_step.console_index(),
                    x_sample,
                    y_sample,
                )?;
            }
            if let Some(scan_height) = program_update_cartridge_state_step.e_reader_scan_height() {
                linked_session_driver.set_machine_cartridge_e_reader_scan_height(program_update_cartridge_state_step.console_index(), scan_height)?;
            }
            if let Some(scan_enabled) = program_update_cartridge_state_step.e_reader_scan_enabled() {
                linked_session_driver.set_machine_cartridge_e_reader_scan_enabled(program_update_cartridge_state_step.console_index(), scan_enabled)?;
            }
            if program_update_cartridge_state_step.advances_e_reader_scanline() {
                linked_session_driver.advance_machine_cartridge_e_reader_scanline(program_update_cartridge_state_step.console_index())?;
            }
            if program_update_cartridge_state_step.resets_e_reader() {
                linked_session_driver.reset_machine_cartridge_e_reader(program_update_cartridge_state_step.console_index())?;
            }
        }
        HeadlessGbaLinkedSessionProgramUpdateStep::Clear(program_clear_step) => {
            linked_session_driver.clear_machine_program(program_clear_step.console_index())?;
        }
    }

    Ok(())
}

fn ensure_step_writeback_has_save_bytes(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    writeback_step: &HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
) -> Result<(), DolrusError> {
    let console_index = writeback_step.console_index();
    let session_step_index = writeback_step.session_step_index();

    if linked_session_driver
        .cartridge_save_bytes(console_index)?
        .is_some()
    {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "app-headless expected cartridge save bytes for GBA console {console_index} at session step {session_step_index} when --cartridge-save-output-file-step was configured"
    )))
}

fn ensure_final_writeback_has_save_bytes(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    console_index: usize,
) -> Result<(), DolrusError> {
    if linked_session_driver
        .cartridge_save_bytes(console_index)?
        .is_some()
    {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "app-headless expected cartridge save bytes for GBA console {console_index} when --cartridge-save-output-file was configured"
    )))
}

#[cfg(test)]
mod tests {
    use super::validate_configured_media_timeline;
    use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
    use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
        HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
    };
    use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
    use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
    use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
    use crate::headless_gba_linked_session_joybus_packet_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep, HeadlessGbaLinkedSessionJoybusPacketScript,
    };
    use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
    use crate::headless_gba_linked_session_program_update_script::{
        HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep, HeadlessGbaLinkedSessionProgramUpdateScript,
    };
    use crate::headless_gba_test_media::{
        build_boktai_test_cartridge_rom, build_e_reader_test_cartridge_rom, build_gyro_test_cartridge_rom, build_test_cartridge_rom,
        build_tilt_test_cartridge_rom,
    };
    use emulation_gba_link::GbaGameBoyPlayerJoybusCommand;

    #[test]
    fn validate_media_timeline_rejects_initial_scan_cards_for_cartridges_without_provisioned_e_reader_hardware() {
        std::thread::Builder::new()
            .name("app-headless-media-validation-initial-scan-card-capability-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_media_timeline(
                    0,
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new()
                            .with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))
                            .with_queued_e_reader_scan_card_bytes(vec![vec![0x12, 0x34]]),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                    &HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                    &HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    &HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                    &HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                )
                .unwrap_err();

                assert_eq!(
                    validation_error.message(),
                    "app-headless expected GBA console 0 to load a cartridge with provisioned e-reader hardware when --e-reader-scan-card-file was configured"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_rejects_existing_cartridge_scan_card_steps_for_non_e_reader_cartridges() {
        std::thread::Builder::new()
            .name("app-headless-media-validation-step-scan-card-capability-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_media_timeline(
                    0,
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default()
                        .with_program_update_step(
                            HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, vec![vec![0x12, 0x34]]).into(),
                        )
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                    &HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                    &HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    &HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                    &HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                )
                .unwrap_err();

                assert_eq!(
                    validation_error.message(),
                    "app-headless expected GBA console 0 to already have a cartridge with provisioned e-reader hardware before session step 0 when --e-reader-scan-card-file-step was configured without a same-step cartridge ROM replacement"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_accepts_scan_card_steps_for_provisioned_e_reader_cartridges() {
        std::thread::Builder::new()
            .name("app-headless-media-validation-step-scan-card-success-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                validate_configured_media_timeline(
                    0,
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_e_reader_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default()
                        .with_program_update_step(HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, vec![vec![0x12, 0x34]]).into())
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                    &HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                    &HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    &HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                    &HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                )
                .unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_rejects_e_reader_hardware_steps_for_non_e_reader_cartridges() {
        std::thread::Builder::new()
            .name("app-headless-media-validation-step-e-reader-hardware-capability-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_media_timeline(
                    0,
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default()
                        .with_program_update_step(
                            HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, Vec::new())
                                .with_e_reader_scan_enabled(true)
                                .into(),
                        )
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                    &HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                    &HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    &HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                    &HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                )
                .unwrap_err();

                assert_eq!(
                    validation_error.message(),
                    "app-headless expected GBA console 0 to already have a cartridge with provisioned e-reader hardware before session step 0 when a step-scoped cartridge e-reader update was configured"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_accepts_e_reader_hardware_steps_for_provisioned_e_reader_cartridges() {
        std::thread::Builder::new()
            .name("app-headless-media-validation-step-e-reader-hardware-success-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                validate_configured_media_timeline(
                    0,
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_e_reader_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default()
                        .with_program_update_step(
                            HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, Vec::new())
                                .with_e_reader_scan_height(14)
                                .with_e_reader_scan_enabled(true)
                                .with_e_reader_scanline_advance()
                                .with_e_reader_reset()
                                .into(),
                        )
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                    &HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                    &HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    &HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                    &HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                )
                .unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_rejects_light_sensor_steps_for_non_light_sensor_cartridges() {
        std::thread::Builder::new()
            .name("app-headless-media-validation-light-sensor-capability-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_media_timeline(
                    0,
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default()
                        .with_program_update_step(
                            HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, Vec::new())
                                .with_light_sensor_luminance_level(3)
                                .into(),
                        )
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                    &HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                    &HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    &HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                    &HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                )
                .unwrap_err();

                assert_eq!(
                    validation_error.message(),
                    "app-headless expected GBA console 0 to already have a cartridge with provisioned light-sensor hardware before session step 0 when a step-scoped cartridge light-sensor update was configured"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_accepts_sensor_steps_for_provisioned_sensor_cartridges() {
        std::thread::Builder::new()
            .name("app-headless-media-validation-sensor-success-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                validate_configured_media_timeline(
                    0,
                    3,
                    &[
                        Some(HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_boktai_test_cartridge_rom(0x0002_0000))),
                        Some(HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_gyro_test_cartridge_rom(0x0002_0000))),
                        Some(HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_tilt_test_cartridge_rom(0x0002_0000))),
                    ],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default()
                        .with_program_update_step(
                            HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, Vec::new())
                                .with_light_sensor_luminance_level(3)
                                .into(),
                        )
                        .unwrap()
                        .with_program_update_step(
                            HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(1, 0, None, Vec::new())
                                .with_gyro_sensor_sample(0x0ABC)
                                .into(),
                        )
                        .unwrap()
                        .with_program_update_step(
                            HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(2, 0, None, Vec::new())
                                .with_tilt_sensor_sample_levels(0x0345, 0x0678)
                                .into(),
                        )
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                    &HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                    &HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    &HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                    &HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                )
                .unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_rejects_final_exports_for_cartridges_without_save_storage() {
        std::thread::Builder::new()
            .name("app-headless-writeback-validation-no-save-final-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_media_timeline(
                    0,
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
                        .with_cartridge_save_output_file_path(0, "C:/captures/final.sav")
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                    &HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                    &HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    &HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                    &HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                )
                .unwrap_err();

                assert_eq!(
                    validation_error.message(),
                    "app-headless expected cartridge save bytes for GBA console 0 when --cartridge-save-output-file was configured"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_rejects_step_exports_before_same_step_save_updates_enable_signatureless_carts() {
        std::thread::Builder::new()
            .name("app-headless-writeback-validation-no-save-step-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_media_timeline(
                    0,
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default()
                        .with_program_update_step(
                            HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, Some(vec![0xFF; 0x0000_0200]), Vec::new()).into(),
                        )
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
                        .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 0, "C:/captures/before-seed.sav"))
                        .unwrap(),
                    &HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                    &HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    &HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                    &HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                )
                .unwrap_err();

                assert_eq!(
                    validation_error.message(),
                    "app-headless expected cartridge save bytes for GBA console 0 at session step 0 when --cartridge-save-output-file-step was configured"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_accepts_final_exports_after_save_updates_enable_signatureless_carts() {
        std::thread::Builder::new()
            .name("app-headless-writeback-validation-seeded-final-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                validate_configured_media_timeline(
                    0,
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default()
                        .with_program_update_step(
                            HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, Some(vec![0xFF; 0x0000_0200]), Vec::new()).into(),
                        )
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
                        .with_cartridge_save_output_file_path(0, "C:/captures/final.sav")
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                    &HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                    &HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    &HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                    &HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                )
                .unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_rejects_joybus_packet_steps_for_consoles_that_never_enter_joybus_mode() {
        std::thread::Builder::new()
            .name("app-headless-media-validation-joybus-packet-mode-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_media_timeline(
                    0,
                    1,
                    &[None],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                    &HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                    &HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    &HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                    &HeadlessGbaLinkedSessionJoybusPacketScript::default()
                        .with_packet_step(HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(0, 0, GbaGameBoyPlayerJoybusCommand::Poll).into())
                        .unwrap(),
                )
                .unwrap_err();

                assert_eq!(
                    validation_error.message(),
                    "app-headless expected GBA console 0 to already be in JoyBus mode before session step 0 when --joybus-packet-step was configured"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
