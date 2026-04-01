use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate;
use crate::headless_gba_linked_session_applied_joybus_mode_update::HeadlessGbaLinkedSessionAppliedJoybusModeUpdate;
use crate::headless_gba_linked_session_applied_joybus_packet_update::HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate;
use crate::headless_gba_linked_session_applied_program_update::HeadlessGbaLinkedSessionAppliedProgramUpdate;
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
use crate::headless_gba_linked_session_joybus_step_execution::{
    apply_joybus_host_transfer_step_to_driver, apply_joybus_mode_step_to_driver, apply_joybus_packet_step_to_driver,
};
use crate::headless_gba_linked_session_media_owner_step_walk::{
    HeadlessGbaLinkedSessionMediaOwnerStepCursor, HeadlessGbaLinkedSessionMediaOwnerStepScripts, HeadlessGbaLinkedSessionMediaOwnerStepVisitor,
    visit_media_owner_steps_for_session_step,
};
use crate::headless_gba_linked_session_media_step_execution::{apply_program_update_step_to_driver, capture_cartridge_save_writeback_for_step};
use crate::headless_gba_linked_session_program_update_script::{HeadlessGbaLinkedSessionProgramUpdateScript, HeadlessGbaLinkedSessionProgramUpdateStep};
use common_errors::DolrusError;

pub(crate) struct HeadlessGbaLinkedSessionOwnerStepScripts<'a> {
    media_owner_step_scripts: HeadlessGbaLinkedSessionMediaOwnerStepScripts<'a>,
    input_script: &'a HeadlessGbaLinkedSessionInputScript,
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
            media_owner_step_scripts: HeadlessGbaLinkedSessionMediaOwnerStepScripts::new(
                cartridge_save_writeback_script,
                program_update_script,
                joybus_mode_script,
                joybus_host_transfer_script,
                joybus_packet_script,
            ),
            input_script,
        }
    }
}

#[derive(Default)]
pub(crate) struct HeadlessGbaLinkedSessionOwnerStepCursor {
    media_owner_step_cursor: HeadlessGbaLinkedSessionMediaOwnerStepCursor,
    next_input_step_index: usize,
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
    let mut media_owner_step_visitor = OwnerStepApplicationVisitor {
        linked_session_driver,
        applied_program_updates,
        captured_cartridge_save_writebacks,
        applied_joybus_mode_updates,
        applied_joybus_host_transfer_updates,
        applied_joybus_packet_updates,
    };
    visit_media_owner_steps_for_session_step(
        &owner_step_scripts.media_owner_step_scripts,
        &mut owner_step_cursor.media_owner_step_cursor,
        session_step_index,
        &mut media_owner_step_visitor,
    )?;
    applied_input_updates.extend(apply_input_updates_for_session_step(
        linked_session_driver,
        owner_step_scripts.input_script,
        &mut owner_step_cursor.next_input_step_index,
        session_step_index,
    )?);

    Ok(())
}

struct OwnerStepApplicationVisitor<'a> {
    linked_session_driver: &'a mut HeadlessGbaLinkedSessionDriver,
    applied_program_updates: &'a mut Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
    captured_cartridge_save_writebacks: &'a mut Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>,
    applied_joybus_mode_updates: &'a mut Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
    applied_joybus_host_transfer_updates: &'a mut Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
    applied_joybus_packet_updates: &'a mut Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
}

impl HeadlessGbaLinkedSessionMediaOwnerStepVisitor for OwnerStepApplicationVisitor<'_> {
    fn visit_writeback_step(
        &mut self,
        writeback_step: &HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
    ) -> Result<(), DolrusError> {
        self.captured_cartridge_save_writebacks
            .push(capture_cartridge_save_writeback_for_step(self.linked_session_driver, writeback_step)?);
        Ok(())
    }

    fn visit_program_update_step(
        &mut self,
        program_update_step: &HeadlessGbaLinkedSessionProgramUpdateStep,
    ) -> Result<(), DolrusError> {
        self.applied_program_updates
            .push(apply_program_update_step_to_driver(self.linked_session_driver, program_update_step)?);
        Ok(())
    }

    fn visit_joybus_mode_step(
        &mut self,
        joybus_mode_step: &HeadlessGbaLinkedSessionJoybusModeStep,
    ) -> Result<(), DolrusError> {
        self.applied_joybus_mode_updates
            .push(apply_joybus_mode_step(self.linked_session_driver, *joybus_mode_step)?);
        Ok(())
    }

    fn visit_joybus_host_transfer_step(
        &mut self,
        joybus_host_transfer_step: &HeadlessGbaLinkedSessionJoybusHostTransferStep,
    ) -> Result<(), DolrusError> {
        self.applied_joybus_host_transfer_updates
            .push(apply_joybus_host_transfer_step(self.linked_session_driver, *joybus_host_transfer_step)?);
        Ok(())
    }

    fn visit_joybus_packet_step(
        &mut self,
        joybus_packet_step: &HeadlessGbaLinkedSessionJoybusPacketStep,
    ) -> Result<(), DolrusError> {
        self.applied_joybus_packet_updates
            .push(apply_joybus_packet_step(self.linked_session_driver, *joybus_packet_step)?);
        Ok(())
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

fn apply_joybus_mode_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_mode_step: HeadlessGbaLinkedSessionJoybusModeStep,
) -> Result<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate, DolrusError> {
    apply_joybus_mode_step_to_driver(linked_session_driver, joybus_mode_step)
}

fn apply_joybus_host_transfer_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_host_transfer_step: HeadlessGbaLinkedSessionJoybusHostTransferStep,
) -> Result<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, DolrusError> {
    apply_joybus_host_transfer_step_to_driver(linked_session_driver, joybus_host_transfer_step)
}

fn apply_joybus_packet_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_packet_step: HeadlessGbaLinkedSessionJoybusPacketStep,
) -> Result<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, DolrusError> {
    apply_joybus_packet_step_to_driver(linked_session_driver, joybus_packet_step)
}
