use common_errors::DolrusError;
use emulation_gba_link::GbaGameBoyPlayerJoybusResponse;

use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::{
    HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate,
};
use crate::headless_gba_linked_session_applied_joybus_mode_update::{
    HeadlessGbaLinkedSessionAppliedJoybusModeUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate,
};
use crate::headless_gba_linked_session_applied_joybus_packet_update::{
    HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate,
};
use crate::headless_gba_linked_session_applied_program_update::{
    HeadlessGbaLinkedSessionAppliedProgramClearUpdate, HeadlessGbaLinkedSessionAppliedProgramLoadUpdate, HeadlessGbaLinkedSessionAppliedProgramUpdate,
    HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate,
};
use crate::headless_gba_linked_session_cartridge_save_writeback_capture::HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
    HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_input_script::{HeadlessGbaLinkedSessionInputScript, HeadlessGbaLinkedSessionPressedKeysStep};
use crate::headless_gba_linked_session_joybus_host_transfer_script::{
    HeadlessGbaLinkedSessionJoybusHostTransferScript, HeadlessGbaLinkedSessionJoybusHostTransferStep,
};
use crate::headless_gba_linked_session_joybus_mode_script::{HeadlessGbaLinkedSessionJoybusModeScript, HeadlessGbaLinkedSessionJoybusModeStep};
use crate::headless_gba_linked_session_joybus_packet_script::{HeadlessGbaLinkedSessionJoybusPacketScript, HeadlessGbaLinkedSessionJoybusPacketStep};
use crate::headless_gba_linked_session_program_update_script::{
    HeadlessGbaLinkedSessionProgramLoadStep, HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep, HeadlessGbaLinkedSessionProgramUpdateScript,
    HeadlessGbaLinkedSessionProgramUpdateStep,
};

pub(crate) struct HeadlessGbaLinkedSessionOwnerStepScripts<'a> {
    program_update_script: &'a HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: &'a HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: &'a HeadlessGbaLinkedSessionInputScript,
    joybus_mode_script: &'a HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &'a HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: &'a HeadlessGbaLinkedSessionJoybusPacketScript,
}

impl<'a> HeadlessGbaLinkedSessionOwnerStepScripts<'a> {
    pub(crate) fn new(
        program_update_script: &'a HeadlessGbaLinkedSessionProgramUpdateScript,
        cartridge_save_writeback_script: &'a HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
        input_script: &'a HeadlessGbaLinkedSessionInputScript,
        joybus_mode_script: &'a HeadlessGbaLinkedSessionJoybusModeScript,
        joybus_host_transfer_script: &'a HeadlessGbaLinkedSessionJoybusHostTransferScript,
        joybus_packet_script: &'a HeadlessGbaLinkedSessionJoybusPacketScript,
    ) -> Self {
        Self {
            program_update_script,
            cartridge_save_writeback_script,
            input_script,
            joybus_mode_script,
            joybus_host_transfer_script,
            joybus_packet_script,
        }
    }
}

#[derive(Default)]
pub(crate) struct HeadlessGbaLinkedSessionOwnerStepCursor {
    next_program_update_step_index: usize,
    next_cartridge_save_writeback_step_index: usize,
    next_input_step_index: usize,
    next_joybus_mode_step_index: usize,
    next_joybus_host_transfer_step_index: usize,
    next_joybus_packet_step_index: usize,
}

pub(crate) fn apply_owner_updates_for_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    owner_step_scripts: &HeadlessGbaLinkedSessionOwnerStepScripts<'_>,
    owner_step_cursor: &mut HeadlessGbaLinkedSessionOwnerStepCursor,
    session_step_index: usize,
    applied_program_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
    captured_cartridge_save_writebacks: &mut Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>,
    applied_input_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
    applied_joybus_mode_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
    applied_joybus_host_transfer_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
    applied_joybus_packet_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
) -> Result<(), DolrusError> {
    captured_cartridge_save_writebacks.extend(capture_cartridge_save_writebacks_for_session_step(
        linked_session_driver,
        owner_step_scripts.cartridge_save_writeback_script,
        &mut owner_step_cursor.next_cartridge_save_writeback_step_index,
        session_step_index,
    )?);
    applied_program_updates.extend(apply_program_updates_for_session_step(
        linked_session_driver,
        owner_step_scripts.program_update_script,
        &mut owner_step_cursor.next_program_update_step_index,
        session_step_index,
    )?);
    applied_input_updates.extend(apply_input_updates_for_session_step(
        linked_session_driver,
        owner_step_scripts.input_script,
        &mut owner_step_cursor.next_input_step_index,
        session_step_index,
    )?);
    applied_joybus_mode_updates.extend(apply_joybus_mode_updates_for_session_step(
        linked_session_driver,
        owner_step_scripts.joybus_mode_script,
        &mut owner_step_cursor.next_joybus_mode_step_index,
        session_step_index,
    )?);
    applied_joybus_host_transfer_updates.extend(apply_joybus_host_transfer_updates_for_session_step(
        linked_session_driver,
        owner_step_scripts.joybus_host_transfer_script,
        &mut owner_step_cursor.next_joybus_host_transfer_step_index,
        session_step_index,
    )?);
    applied_joybus_packet_updates.extend(apply_joybus_packet_updates_for_session_step(
        linked_session_driver,
        owner_step_scripts.joybus_packet_script,
        &mut owner_step_cursor.next_joybus_packet_step_index,
        session_step_index,
    )?);

    Ok(())
}

fn capture_cartridge_save_writebacks_for_session_step(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    next_cartridge_save_writeback_step_index: &mut usize,
    session_step_index: usize,
) -> Result<Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>, DolrusError> {
    let mut captured_writebacks = Vec::new();

    while let Some(writeback_step) = cartridge_save_writeback_script
        .writeback_steps()
        .get(*next_cartridge_save_writeback_step_index)
    {
        if writeback_step.session_step_index() != session_step_index {
            break;
        }

        captured_writebacks.push(capture_cartridge_save_writeback_for_step(linked_session_driver, writeback_step)?);
        *next_cartridge_save_writeback_step_index += 1;
    }

    Ok(captured_writebacks)
}

fn capture_cartridge_save_writeback_for_step(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    writeback_step: &HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
) -> Result<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback, DolrusError> {
    let console_index = writeback_step.console_index();
    let session_step_index = writeback_step.session_step_index();
    let cartridge_save_bytes = linked_session_driver.cartridge_save_bytes(console_index)?.ok_or_else(|| {
        DolrusError::new(format!(
            "app-headless expected cartridge save bytes for GBA console {console_index} at session step {session_step_index} when --cartridge-save-output-file-step was configured"
        ))
    })?;
    let machine_media_provenance = linked_session_driver.machine_media_provenance(console_index)?.ok_or_else(|| {
        DolrusError::new(format!(
            "app-headless expected current media provenance for GBA console {console_index} at session step {session_step_index} when --cartridge-save-output-file-step was configured"
        ))
    })?;
    let cartridge_rom_source_path = linked_session_driver
        .machine_cartridge_rom_source_path(console_index)?
        .map(ToOwned::to_owned);

    Ok(HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback::new(
        console_index,
        session_step_index,
        machine_media_provenance,
        cartridge_rom_source_path,
        writeback_step.output_file_path().to_owned(),
        cartridge_save_bytes,
    ))
}

fn apply_program_updates_for_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_script: &HeadlessGbaLinkedSessionProgramUpdateScript,
    next_program_update_step_index: &mut usize,
    session_step_index: usize,
) -> Result<Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>, DolrusError> {
    let mut applied_program_updates = Vec::new();

    while let Some(program_update_step) = program_update_script
        .program_update_steps()
        .get(*next_program_update_step_index)
    {
        if program_update_step.session_step_index() != session_step_index {
            break;
        }

        applied_program_updates.push(apply_program_update_step(linked_session_driver, program_update_step)?);
        *next_program_update_step_index += 1;
    }

    Ok(applied_program_updates)
}

fn apply_program_update_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_step: &HeadlessGbaLinkedSessionProgramUpdateStep,
) -> Result<HeadlessGbaLinkedSessionAppliedProgramUpdate, DolrusError> {
    match program_update_step {
        HeadlessGbaLinkedSessionProgramUpdateStep::Load(program_load_step) => apply_program_load_step(linked_session_driver, program_load_step),
        HeadlessGbaLinkedSessionProgramUpdateStep::UpdateCartridgeState(program_update_cartridge_state_step) => {
            apply_program_update_cartridge_state_step(linked_session_driver, program_update_cartridge_state_step)
        }
        HeadlessGbaLinkedSessionProgramUpdateStep::Clear(program_clear_step) => {
            linked_session_driver
                .clear_machine_program(program_clear_step.console_index())
                .map_err(|error| {
                    map_program_replacement_step_error(
                        error,
                        "--clear-program-step",
                        program_clear_step.console_index(),
                        program_clear_step.session_step_index(),
                    )
                })?;
            Ok(HeadlessGbaLinkedSessionAppliedProgramClearUpdate::new(program_clear_step.session_step_index(), program_clear_step.console_index()).into())
        }
    }
}

fn apply_program_load_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_load_step: &HeadlessGbaLinkedSessionProgramLoadStep,
) -> Result<HeadlessGbaLinkedSessionAppliedProgramUpdate, DolrusError> {
    let load_report = linked_session_driver
        .load_machine_program_with_provenance(
            program_load_step.console_index(),
            program_load_step.load_request().as_program_load_request(),
            program_load_step.load_request().provenance(),
            program_load_step.load_request().cartridge_rom_source_path(),
        )
        .map_err(|error| {
            map_program_replacement_step_error(
                error,
                "the step-scoped program media update",
                program_load_step.console_index(),
                program_load_step.session_step_index(),
            )
        })?;

    Ok(HeadlessGbaLinkedSessionAppliedProgramLoadUpdate::new(
        program_load_step.session_step_index(),
        program_load_step.console_index(),
        load_report,
        program_load_step.load_request().provenance(),
        program_load_step
            .load_request()
            .cartridge_rom_source_path()
            .map(ToOwned::to_owned),
    )
    .into())
}

fn map_program_replacement_step_error(
    error: DolrusError,
    owner_step_label: &str,
    console_index: usize,
    session_step_index: usize,
) -> DolrusError {
    let is_program_replacement_error = error
        .message()
        .starts_with("gba linked session cannot replace machine ");
    let is_active_transfer_tracking_error = error
        .message()
        .contains("active linked transfer while refreshing session-owned transfer tracking");

    if !is_program_replacement_error && !is_active_transfer_tracking_error {
        return error;
    }

    if error.message().contains("active linked serial transfer") || is_active_transfer_tracking_error {
        return DolrusError::new(format!(
            "app-headless cannot apply {owner_step_label} for GBA console {console_index} at session step {session_step_index} in a direct driver run while an attached console remains in an active linked serial transfer"
        ));
    }

    if error.message().contains("blocked on pending JoyBus host work") {
        return DolrusError::new(format!(
            "app-headless cannot apply {owner_step_label} for GBA console {console_index} at session step {session_step_index} in a direct driver run while pending JoyBus host work remains blocked on an attached console"
        ));
    }

    error
}

fn apply_program_update_cartridge_state_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_cartridge_state_step: &HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep,
) -> Result<HeadlessGbaLinkedSessionAppliedProgramUpdate, DolrusError> {
    let console_index = program_update_cartridge_state_step.console_index();
    let session_step_index = program_update_cartridge_state_step.session_step_index();
    let queued_scan_card_bytes = program_update_cartridge_state_step
        .queued_e_reader_scan_card_bytes()
        .iter()
        .map(Vec::as_slice)
        .collect::<Vec<_>>();
    let mut machine_load_report = if program_update_cartridge_state_step
        .cartridge_save_bytes()
        .is_some()
        || !queued_scan_card_bytes.is_empty()
    {
        linked_session_driver
            .update_machine_cartridge_state(
                console_index,
                program_update_cartridge_state_step.cartridge_save_bytes(),
                &queued_scan_card_bytes,
            )
            .map_err(|error| {
                map_program_replacement_step_error(
                    error,
                    owner_step_label_for_program_update_cartridge_state_step(program_update_cartridge_state_step),
                    console_index,
                    session_step_index,
                )
            })?
    } else {
        linked_session_driver
            .machine_load_report(console_index)?
            .cloned()
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected GBA console {console_index} to already have loaded program media before session step {session_step_index} when a step-scoped cartridge hardware update was configured"
                ))
            })?
    };

    if let Some(light_sensor_luminance_level) = program_update_cartridge_state_step.light_sensor_luminance_level() {
        linked_session_driver.set_machine_cartridge_light_sensor_luminance_level(console_index, light_sensor_luminance_level)?;
    }
    if let Some(gyro_sensor_sample) = program_update_cartridge_state_step.gyro_sensor_sample() {
        linked_session_driver.set_machine_cartridge_gyro_sensor_sample(console_index, gyro_sensor_sample)?;
    }
    if let Some((x_sample, y_sample)) = program_update_cartridge_state_step.tilt_sensor_sample_levels() {
        linked_session_driver.set_machine_cartridge_tilt_sensor_sample_levels(console_index, x_sample, y_sample)?;
    }
    if let Some(scan_height) = program_update_cartridge_state_step.e_reader_scan_height() {
        linked_session_driver.set_machine_cartridge_e_reader_scan_height(console_index, scan_height)?;
    }
    if let Some(scan_enabled) = program_update_cartridge_state_step.e_reader_scan_enabled() {
        linked_session_driver.set_machine_cartridge_e_reader_scan_enabled(console_index, scan_enabled)?;
    }
    if program_update_cartridge_state_step.advances_e_reader_scanline() {
        linked_session_driver.advance_machine_cartridge_e_reader_scanline(console_index)?;
    }
    if program_update_cartridge_state_step.resets_e_reader() {
        linked_session_driver.reset_machine_cartridge_e_reader(console_index)?;
    }

    if program_update_cartridge_state_step.has_cartridge_hardware_updates() {
        machine_load_report = linked_session_driver
            .machine_load_report(console_index)?
            .cloned()
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected GBA console {console_index} to preserve its load report after applying a step-scoped cartridge hardware update"
                ))
            })?;
    }

    let machine_media_provenance = linked_session_driver
        .machine_media_provenance(console_index)?
        .ok_or_else(|| {
            DolrusError::new(format!(
                "app-headless expected GBA console {console_index} to preserve media provenance after updating cartridge state"
            ))
        })?;

    let mut applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate::new(
        session_step_index,
        console_index,
        program_update_cartridge_state_step
            .cartridge_save_bytes()
            .is_some(),
        program_update_cartridge_state_step
            .queued_e_reader_scan_card_bytes()
            .len(),
        machine_load_report,
        machine_media_provenance,
        linked_session_driver
            .machine_cartridge_rom_source_path(console_index)?
            .map(ToOwned::to_owned),
    );
    if let Some(light_sensor_luminance_level) = program_update_cartridge_state_step.light_sensor_luminance_level() {
        applied_program_update = applied_program_update.with_light_sensor_luminance_level(light_sensor_luminance_level);
    }
    if let Some(gyro_sensor_sample) = program_update_cartridge_state_step.gyro_sensor_sample() {
        applied_program_update = applied_program_update.with_gyro_sensor_sample(gyro_sensor_sample);
    }
    if let Some((x_sample, y_sample)) = program_update_cartridge_state_step.tilt_sensor_sample_levels() {
        applied_program_update = applied_program_update.with_tilt_sensor_sample_levels(x_sample, y_sample);
    }
    if let Some(scan_height) = program_update_cartridge_state_step.e_reader_scan_height() {
        applied_program_update = applied_program_update.with_e_reader_scan_height(scan_height);
    }
    if let Some(scan_enabled) = program_update_cartridge_state_step.e_reader_scan_enabled() {
        applied_program_update = applied_program_update.with_e_reader_scan_enabled(scan_enabled);
    }
    if program_update_cartridge_state_step.advances_e_reader_scanline() {
        applied_program_update = applied_program_update.with_e_reader_scanline_advance();
    }
    if program_update_cartridge_state_step.resets_e_reader() {
        applied_program_update = applied_program_update.with_e_reader_reset();
    }

    Ok(applied_program_update.into())
}

fn owner_step_label_for_program_update_cartridge_state_step(
    program_update_cartridge_state_step: &HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep
) -> &'static str {
    let updates_cartridge_save = program_update_cartridge_state_step
        .cartridge_save_bytes()
        .is_some();
    let queues_scan_cards = !program_update_cartridge_state_step
        .queued_e_reader_scan_card_bytes()
        .is_empty();

    match (updates_cartridge_save, queues_scan_cards) {
        (true, true) => "the step-scoped cartridge state update",
        (true, false) => "--cartridge-save-file-step",
        (false, true) => "--e-reader-scan-card-file-step",
        (false, false) => "the step-scoped cartridge state update",
    }
}

fn apply_input_updates_for_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    next_input_step_index: &mut usize,
    session_step_index: usize,
) -> Result<Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>, DolrusError> {
    let mut applied_input_updates = Vec::new();

    while let Some(pressed_keys_step) = input_script.pressed_keys_steps().get(*next_input_step_index) {
        if pressed_keys_step.session_step_index() != session_step_index {
            break;
        }

        applied_input_updates.push(apply_pressed_keys_step(linked_session_driver, *pressed_keys_step)?);
        *next_input_step_index += 1;
    }

    Ok(applied_input_updates)
}

fn apply_pressed_keys_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    pressed_keys_step: HeadlessGbaLinkedSessionPressedKeysStep,
) -> Result<HeadlessGbaLinkedSessionAppliedInputUpdate, DolrusError> {
    let keypad_irq_requested = linked_session_driver.set_pressed_keys(pressed_keys_step.console_index(), pressed_keys_step.pressed_keys_mask())?;

    Ok(HeadlessGbaLinkedSessionAppliedInputUpdate::new(
        pressed_keys_step.session_step_index(),
        pressed_keys_step.console_index(),
        pressed_keys_step.pressed_keys_mask(),
        keypad_irq_requested,
    ))
}

fn apply_joybus_mode_updates_for_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    next_joybus_mode_step_index: &mut usize,
    session_step_index: usize,
) -> Result<Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>, DolrusError> {
    let mut applied_joybus_mode_updates = Vec::new();

    while let Some(joybus_mode_step) = joybus_mode_script
        .joybus_mode_steps()
        .get(*next_joybus_mode_step_index)
    {
        if joybus_mode_step.session_step_index() != session_step_index {
            break;
        }

        applied_joybus_mode_updates.push(apply_joybus_mode_step(linked_session_driver, *joybus_mode_step)?);
        *next_joybus_mode_step_index += 1;
    }

    Ok(applied_joybus_mode_updates)
}

fn apply_joybus_mode_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_mode_step: HeadlessGbaLinkedSessionJoybusModeStep,
) -> Result<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate, DolrusError> {
    let session_step_index = joybus_mode_step.session_step_index();
    let console_index = joybus_mode_step.console_index();
    let joybus_control = joybus_mode_step.joybus_control();
    let joybus_status = joybus_mode_step.joybus_status();

    match joybus_mode_step {
        HeadlessGbaLinkedSessionJoybusModeStep::GameBoyPlayer(_) => {
            linked_session_driver
                .prime_game_boy_player_joybus_mode(console_index, joybus_control, joybus_status)
                .map_err(|error| map_joybus_mode_step_error(error, console_index, session_step_index))?;

            Ok(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate::new(session_step_index, console_index, joybus_control, joybus_status).into())
        }
    }
}

fn apply_joybus_host_transfer_updates_for_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
    next_joybus_host_transfer_step_index: &mut usize,
    session_step_index: usize,
) -> Result<Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>, DolrusError> {
    let mut applied_joybus_host_transfer_updates = Vec::new();

    while let Some(joybus_host_transfer_step) = joybus_host_transfer_script
        .joybus_host_transfer_steps()
        .get(*next_joybus_host_transfer_step_index)
    {
        if joybus_host_transfer_step.session_step_index() != session_step_index {
            break;
        }

        applied_joybus_host_transfer_updates.push(apply_joybus_host_transfer_step(linked_session_driver, *joybus_host_transfer_step)?);
        *next_joybus_host_transfer_step_index += 1;
    }

    Ok(applied_joybus_host_transfer_updates)
}

fn apply_joybus_host_transfer_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_host_transfer_step: HeadlessGbaLinkedSessionJoybusHostTransferStep,
) -> Result<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, DolrusError> {
    let session_step_index = joybus_host_transfer_step.session_step_index();
    let console_index = joybus_host_transfer_step.console_index();
    let joybus_control = joybus_host_transfer_step.joybus_control();
    let joybus_status = joybus_host_transfer_step.joybus_status();
    let joybus_transmit_data = joybus_host_transfer_step.joybus_transmit_data();

    match joybus_host_transfer_step {
        HeadlessGbaLinkedSessionJoybusHostTransferStep::GameBoyPlayer(_) => {
            linked_session_driver
                .prime_game_boy_player_joybus_host_transfer_request(console_index, joybus_control, joybus_status, joybus_transmit_data)
                .map_err(|error| map_joybus_host_transfer_step_error(error, console_index, session_step_index))?;

            Ok(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate::new(
                session_step_index,
                console_index,
                joybus_control,
                joybus_status,
                joybus_transmit_data,
            )
            .into())
        }
    }
}

fn map_joybus_mode_step_error(
    error: DolrusError,
    console_index: usize,
    session_step_index: usize,
) -> DolrusError {
    if error
        .message()
        .starts_with("gba linked session cannot rewrite Game Boy Player JoyBus mode")
    {
        return DolrusError::new(format!(
            "app-headless cannot apply --joybus-mode-step for GBA console {console_index} at session step {session_step_index} while a pending JoyBus host command remains blocked"
        ));
    }

    error
}

fn map_joybus_host_transfer_step_error(
    error: DolrusError,
    console_index: usize,
    session_step_index: usize,
) -> DolrusError {
    if error
        .message()
        .starts_with("gba linked session cannot replace Game Boy Player JoyBus host work")
    {
        return DolrusError::new(format!(
            "app-headless cannot apply --joybus-host-transfer-step for GBA console {console_index} at session step {session_step_index} while a pending JoyBus host command remains blocked"
        ));
    }

    error
}

fn apply_joybus_packet_updates_for_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
    next_joybus_packet_step_index: &mut usize,
    session_step_index: usize,
) -> Result<Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>, DolrusError> {
    let mut applied_joybus_packet_updates = Vec::new();

    while let Some(joybus_packet_step) = joybus_packet_script
        .joybus_packet_steps()
        .get(*next_joybus_packet_step_index)
    {
        if joybus_packet_step.session_step_index() != session_step_index {
            break;
        }

        applied_joybus_packet_updates.push(apply_joybus_packet_step(linked_session_driver, *joybus_packet_step)?);
        *next_joybus_packet_step_index += 1;
    }

    Ok(applied_joybus_packet_updates)
}

fn apply_joybus_packet_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_packet_step: HeadlessGbaLinkedSessionJoybusPacketStep,
) -> Result<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, DolrusError> {
    match joybus_packet_step {
        HeadlessGbaLinkedSessionJoybusPacketStep::GameBoyPlayer(joybus_packet_step) => {
            let (command_packet, command_len) = joybus_packet_step.command().encode();
            let (response_packet, response_len) = linked_session_driver
                .execute_joybus_command_packet(joybus_packet_step.console_index(), &command_packet[..command_len])
                .map_err(|error| map_joybus_packet_step_error(error, joybus_packet_step.console_index(), joybus_packet_step.session_step_index()))?;
            let response = GbaGameBoyPlayerJoybusResponse::decode(joybus_packet_step.command(), &response_packet[..response_len])?;

            Ok(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate::new(
                joybus_packet_step.session_step_index(),
                joybus_packet_step.console_index(),
                joybus_packet_step.command(),
                response,
            )
            .into())
        }
    }
}

fn map_joybus_packet_step_error(
    error: DolrusError,
    console_index: usize,
    session_step_index: usize,
) -> DolrusError {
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
