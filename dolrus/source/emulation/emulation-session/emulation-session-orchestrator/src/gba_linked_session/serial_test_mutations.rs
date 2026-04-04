use common_errors::DolrusError;
use emulation_gba_serial::GbaSerialTransferCompletion;

use super::GbaLinkedSession;

#[cfg(test)]
impl GbaLinkedSession {
    pub(crate) fn advance_serial_transfer_cycles(
        &mut self,
        console_index: usize,
        elapsed_cycles: u32,
    ) -> Result<bool, DolrusError> {
        Ok(self
            .machine_mut(console_index)?
            .advance_serial_transfer_cycles(elapsed_cycles))
    }

    pub(crate) fn activate_secondary_multiplayer_transfer(
        &mut self,
        console_index: usize,
    ) -> Result<(), DolrusError> {
        self.machine_mut(console_index)?
            .activate_secondary_multiplayer_transfer()
    }

    pub(crate) fn complete_ready_multiplayer_transfer_for_test(
        &mut self,
        remaining_cycles_after_completion: u32,
    ) -> Result<bool, DolrusError> {
        self.complete_ready_multiplayer_transfer(remaining_cycles_after_completion)
    }

    pub(crate) fn activate_secondary_normal_transfer(
        &mut self,
        console_index: usize,
        transfer_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        self.machine_mut(console_index)?
            .activate_secondary_normal_transfer(transfer_cycle_count)
    }

    pub(crate) fn finish_serial_transfer(
        &mut self,
        console_index: usize,
        completion: GbaSerialTransferCompletion,
        remaining_cycles_after_completion: Option<u32>,
    ) -> Result<bool, DolrusError> {
        self.machine_mut(console_index)?
            .finish_serial_transfer(completion, remaining_cycles_after_completion)
    }

    pub(crate) fn set_serial_connected_device_count(
        &mut self,
        console_index: usize,
        connected_device_count: u8,
    ) -> Result<(), DolrusError> {
        self.machine_mut(console_index)?
            .set_serial_connected_device_count(connected_device_count)
    }

    pub(crate) fn set_serial_multiplayer_device_id(
        &mut self,
        console_index: usize,
        multiplayer_device_id: u8,
    ) -> Result<u8, DolrusError> {
        self.machine_mut(console_index)?
            .set_serial_multiplayer_device_id(multiplayer_device_id)
    }

    pub(crate) fn set_serial_multiplayer_ready(
        &mut self,
        console_index: usize,
        multiplayer_ready: bool,
    ) -> Result<(), DolrusError> {
        self.machine_mut(console_index)?
            .set_serial_multiplayer_ready(multiplayer_ready)
    }
}
