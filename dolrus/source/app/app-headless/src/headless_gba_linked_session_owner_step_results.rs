use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate;
use crate::headless_gba_linked_session_applied_joybus_mode_update::HeadlessGbaLinkedSessionAppliedJoybusModeUpdate;
use crate::headless_gba_linked_session_applied_joybus_packet_update::HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate;
use crate::headless_gba_linked_session_applied_program_update::HeadlessGbaLinkedSessionAppliedProgramUpdate;
use crate::headless_gba_linked_session_cartridge_save_writeback_capture::HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct HeadlessGbaLinkedSessionOwnerStepResults {
    pub(crate) applied_program_updates: Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
    pub(crate) captured_cartridge_save_writebacks: Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>,
    pub(crate) applied_input_updates: Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
    pub(crate) applied_joybus_mode_updates: Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
    pub(crate) applied_joybus_host_transfer_updates: Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
    pub(crate) applied_joybus_packet_updates: Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
}

impl HeadlessGbaLinkedSessionOwnerStepResults {
    pub(crate) fn push_program_update(
        &mut self,
        applied_program_update: HeadlessGbaLinkedSessionAppliedProgramUpdate,
    ) {
        self.applied_program_updates.push(applied_program_update);
    }

    pub(crate) fn push_cartridge_save_writeback(
        &mut self,
        captured_cartridge_save_writeback: HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback,
    ) {
        self.captured_cartridge_save_writebacks
            .push(captured_cartridge_save_writeback);
    }

    pub(crate) fn push_input_update(
        &mut self,
        applied_input_update: HeadlessGbaLinkedSessionAppliedInputUpdate,
    ) {
        self.applied_input_updates.push(applied_input_update);
    }

    pub(crate) fn push_joybus_mode_update(
        &mut self,
        applied_joybus_mode_update: HeadlessGbaLinkedSessionAppliedJoybusModeUpdate,
    ) {
        self.applied_joybus_mode_updates
            .push(applied_joybus_mode_update);
    }

    pub(crate) fn push_joybus_host_transfer_update(
        &mut self,
        applied_joybus_host_transfer_update: HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate,
    ) {
        self.applied_joybus_host_transfer_updates
            .push(applied_joybus_host_transfer_update);
    }

    pub(crate) fn push_joybus_packet_update(
        &mut self,
        applied_joybus_packet_update: HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate,
    ) {
        self.applied_joybus_packet_updates
            .push(applied_joybus_packet_update);
    }
}
