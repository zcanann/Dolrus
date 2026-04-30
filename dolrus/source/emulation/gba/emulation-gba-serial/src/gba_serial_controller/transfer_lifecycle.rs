use common_errors::DolrusError;
use emulation_gba_interrupts::{GbaInterruptKind, request_interrupt};
use emulation_gba_io::{
    GBA_IO_REGISTER_SIODATA8_OFFSET, GBA_IO_REGISTER_SIODATA32_HI_OFFSET, GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SIOMULTI0_OFFSET,
    GBA_IO_REGISTER_SIOMULTI1_OFFSET, GBA_IO_REGISTER_SIOMULTI2_OFFSET, GBA_IO_REGISTER_SIOMULTI3_OFFSET, GbaIoRegisterBank,
};

use crate::{GbaSerialControl, GbaSerialMode, GbaSerialStepOutcome, GbaSerialTransferCompletion};

use super::{GBA_SERIAL_CLOCK_SIGNAL_MASK, GbaSerialController, serial_words::write_serial_word};

impl GbaSerialController {
    pub fn can_step_eventlessly(
        &self,
        _register_bank: &GbaIoRegisterBank,
    ) -> Result<bool, DolrusError> {
        Ok(self
            .cycles_until_next_eventless_boundary_from_local_state()
            .is_none())
    }

    pub fn cycles_until_next_eventless_boundary(
        &self,
        _register_bank: &GbaIoRegisterBank,
    ) -> Result<Option<u32>, DolrusError> {
        Ok(self.cycles_until_next_eventless_boundary_from_local_state())
    }

    pub fn cycles_until_next_eventless_boundary_from_local_state(&self) -> Option<u32> {
        if !matches!(self.current_mode, GbaSerialMode::Normal8 | GbaSerialMode::Normal32) {
            return None;
        }

        self.remaining_transfer_cycle_count
            .map(|remaining_cycle_count| u32::from(remaining_cycle_count != 0))
    }

    pub fn advance_transfer_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) -> bool {
        let Some(remaining_transfer_cycle_count) = self.remaining_transfer_cycle_count else {
            return false;
        };

        if remaining_transfer_cycle_count == 0 || elapsed_cycles == 0 {
            return false;
        }

        if elapsed_cycles >= remaining_transfer_cycle_count {
            self.remaining_transfer_cycle_count = Some(0);
            return true;
        }

        self.remaining_transfer_cycle_count = Some(remaining_transfer_cycle_count - elapsed_cycles);
        false
    }

    pub fn advance_local_transfer_cycles_eventlessly(
        &mut self,
        elapsed_cycles: u32,
    ) -> bool {
        if !matches!(self.current_mode, GbaSerialMode::Normal8 | GbaSerialMode::Normal32) {
            return true;
        }
        let Some(remaining_transfer_cycle_count) = self.remaining_transfer_cycle_count else {
            return true;
        };
        if elapsed_cycles == 0 {
            return true;
        }
        if remaining_transfer_cycle_count <= elapsed_cycles {
            return false;
        }

        self.remaining_transfer_cycle_count = Some(remaining_transfer_cycle_count - elapsed_cycles);
        true
    }

    pub fn step_local_transfer_cycles(
        &mut self,
        _register_bank: &GbaIoRegisterBank,
        elapsed_cycles: u32,
    ) -> Result<GbaSerialStepOutcome, DolrusError> {
        Ok(self.step_local_transfer_cycles_from_local_state(elapsed_cycles))
    }

    pub fn step_local_transfer_cycles_from_local_state(
        &mut self,
        elapsed_cycles: u32,
    ) -> GbaSerialStepOutcome {
        if !matches!(self.current_mode, GbaSerialMode::Normal8 | GbaSerialMode::Normal32) {
            return GbaSerialStepOutcome::default();
        }

        let Some(remaining_cycle_count) = self.remaining_transfer_cycle_count else {
            return GbaSerialStepOutcome::default();
        };
        let mut step_outcome = GbaSerialStepOutcome::default();
        if remaining_cycle_count == 0 || elapsed_cycles == 0 {
            return step_outcome;
        }

        step_outcome.record_advanced_transfer();
        if self.advance_transfer_cycles(elapsed_cycles) {
            step_outcome.record_transfer_ready_to_finish(elapsed_cycles - remaining_cycle_count);
        }

        step_outcome
    }

    pub fn activate_secondary_multiplayer_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> Result<(), DolrusError> {
        let transfer_cycle_count = self
            .transfer_cycle_count(register_bank)?
            .ok_or_else(|| DolrusError::new("gba serial multiplayer activation could not resolve transfer timing from the current register state"))?;
        self.activate_secondary_multiplayer_transfer_with_cycle_count(register_bank, transfer_cycle_count)
    }

    pub fn activate_secondary_multiplayer_transfer_with_cycle_count(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        transfer_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        if self.current_mode != GbaSerialMode::Multiplayer {
            return Err(DolrusError::new(format!(
                "gba serial secondary multiplayer activation requires multiplayer mode, but current mode is {:?}",
                self.current_mode
            )));
        }
        if self.multiplayer_device_id == 0 {
            return Err(DolrusError::new(
                "gba serial secondary multiplayer activation cannot target multiplayer device 0",
            ));
        }

        let previous_serial_control = GbaSerialControl::new(register_bank.serial_control());
        if previous_serial_control.multiplayer_busy() || self.remaining_transfer_cycle_count.is_some() {
            return Err(DolrusError::new(
                "gba serial secondary multiplayer activation requested while a transfer is already active",
            ));
        }

        let next_serial_control = previous_serial_control
            .with_multiplayer_busy_filled()
            .register_value();
        register_bank.set_serial_control_register_value(next_serial_control);
        self.synchronize_multiplayer_state(register_bank);
        self.apply_multiplayer_transfer_start_side_effects(register_bank)?;
        self.begin_transfer(transfer_cycle_count);

        Ok(())
    }

    pub fn activate_secondary_normal_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        transfer_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        if self.current_mode != GbaSerialMode::Normal8 && self.current_mode != GbaSerialMode::Normal32 {
            return Err(DolrusError::new(format!(
                "gba serial secondary normal activation requires normal mode, but current mode is {:?}",
                self.current_mode
            )));
        }

        let previous_serial_control = GbaSerialControl::new(register_bank.serial_control());
        if previous_serial_control.normal_start_requested() || self.remaining_transfer_cycle_count.is_some() {
            return Err(DolrusError::new(
                "gba serial secondary normal activation requested while a transfer is already active",
            ));
        }

        let next_serial_control = previous_serial_control
            .with_normal_serial_in_filled()
            .with_normal_start_filled()
            .register_value();
        register_bank.set_serial_control_register_value(next_serial_control);
        if GbaSerialControl::new(next_serial_control).normal_serial_clock_high() {
            self.set_mode_control_signal(register_bank, GBA_SERIAL_CLOCK_SIGNAL_MASK, true);
        }
        self.begin_transfer(transfer_cycle_count);

        Ok(())
    }

    pub fn finish_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        completion: GbaSerialTransferCompletion,
    ) -> Result<bool, DolrusError> {
        let Some(active_transfer) = self.active_transfer(register_bank)? else {
            return Err(DolrusError::new("gba serial transfer completion requested with no active transfer"));
        };

        if active_transfer.mode() != completion.mode() {
            return Err(DolrusError::new(format!(
                "gba serial transfer completion mode {:?} does not match active transfer mode {:?}",
                completion.mode(),
                active_transfer.mode()
            )));
        }
        if !active_transfer.ready_to_finish() {
            return Err(DolrusError::new(format!(
                "gba serial transfer completion for {:?} was requested {} cycles before the transfer became ready",
                active_transfer.mode(),
                active_transfer.remaining_cycle_count()
            )));
        }

        match completion {
            GbaSerialTransferCompletion::Multiplayer { received_data } => self.finish_multiplayer_transfer(register_bank, received_data),
            GbaSerialTransferCompletion::Normal8 { received_value } => self.finish_normal_8_transfer(register_bank, received_value),
            GbaSerialTransferCompletion::Normal32 { received_value } => self.finish_normal_32_transfer(register_bank, received_value),
        }
    }

    pub(super) fn transfer_cycle_count(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<Option<u32>, DolrusError> {
        let serial_control = GbaSerialControl::new(register_bank.serial_control());

        let cycle_count = match self.current_mode {
            GbaSerialMode::Normal8 => {
                if serial_control.normal_uses_internal_clock() {
                    Some(64)
                } else {
                    Some(512)
                }
            }
            GbaSerialMode::Normal32 => {
                if serial_control.normal_uses_internal_clock() {
                    Some(256)
                } else {
                    Some(2_048)
                }
            }
            GbaSerialMode::Multiplayer => Some(
                serial_control
                    .multiplayer_baud_rate()
                    .transfer_cycles_for_connected_device_count(self.connected_device_count)?,
            ),
            GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => None,
        };

        Ok(cycle_count)
    }

    pub(super) fn refresh_transfer_progress(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        previous_mode: GbaSerialMode,
        previous_serial_control: GbaSerialControl,
        next_serial_control: GbaSerialControl,
    ) -> Result<(), DolrusError> {
        let previous_transfer_active = Self::transfer_is_active(previous_mode, previous_serial_control);
        let next_transfer_active = Self::transfer_is_active(self.current_mode, next_serial_control);

        if !next_transfer_active {
            self.clear_active_transfer();
            return Ok(());
        }

        if self.current_mode == previous_mode
            && previous_transfer_active
            && self.remaining_transfer_cycle_count.is_some()
            && self.active_transfer_cycle_count.is_some()
            && self.active_transfer_generation.is_some()
        {
            return Ok(());
        }

        let Some(transfer_cycle_count) = self.transfer_cycle_count(register_bank)? else {
            return Err(DolrusError::new(format!(
                "gba serial mode {:?} does not expose transfer timing for an active transfer",
                self.current_mode
            )));
        };
        if self.current_mode == GbaSerialMode::Multiplayer && !previous_transfer_active {
            self.reset_multiplayer_receive_registers(register_bank)?;
        }
        self.begin_transfer(transfer_cycle_count);
        Ok(())
    }

    pub(super) fn reset_multiplayer_receive_registers(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> Result<(), DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0xFFFF)?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0xFFFF)?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0xFFFF)?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0xFFFF)?;
        Ok(())
    }

    fn finish_multiplayer_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        received_data: [u16; 4],
    ) -> Result<bool, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET), received_data[0])?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET), received_data[1])?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET), received_data[2])?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET), received_data[3])?;

        let next_serial_control = GbaSerialControl::new(register_bank.serial_control())
            .with_multiplayer_busy_cleared()
            .with_multiplayer_id(self.multiplayer_device_id)
            .register_value();
        register_bank.set_serial_control_register_value(next_serial_control);
        self.clear_active_transfer();
        self.set_mode_control_signal(register_bank, GBA_SERIAL_CLOCK_SIGNAL_MASK, true);

        if GbaSerialControl::new(next_serial_control).irq_enabled() {
            request_interrupt(register_bank, GbaInterruptKind::Serial);
            return Ok(true);
        }

        Ok(false)
    }

    fn finish_normal_8_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        received_value: u8,
    ) -> Result<bool, DolrusError> {
        let next_serial_control = GbaSerialControl::new(register_bank.serial_control())
            .with_normal_start_cleared()
            .register_value();
        register_bank.set_serial_control_register_value(next_serial_control);
        self.clear_active_transfer();
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIODATA8_OFFSET), u16::from(received_value))?;

        if GbaSerialControl::new(next_serial_control).irq_enabled() {
            request_interrupt(register_bank, GbaInterruptKind::Serial);
            return Ok(true);
        }

        Ok(false)
    }

    fn finish_normal_32_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        received_value: u32,
    ) -> Result<bool, DolrusError> {
        let next_serial_control = GbaSerialControl::new(register_bank.serial_control())
            .with_normal_start_cleared()
            .register_value();
        register_bank.set_serial_control_register_value(next_serial_control);
        self.clear_active_transfer();
        write_serial_word(
            register_bank,
            GBA_IO_REGISTER_SIODATA32_LO_OFFSET,
            GBA_IO_REGISTER_SIODATA32_HI_OFFSET,
            received_value,
        )?;

        if GbaSerialControl::new(next_serial_control).irq_enabled() {
            request_interrupt(register_bank, GbaInterruptKind::Serial);
            return Ok(true);
        }

        Ok(false)
    }

    const fn transfer_is_active(
        mode: GbaSerialMode,
        serial_control: GbaSerialControl,
    ) -> bool {
        match mode {
            GbaSerialMode::Normal8 | GbaSerialMode::Normal32 => serial_control.normal_start_requested(),
            GbaSerialMode::Multiplayer => serial_control.multiplayer_busy(),
            GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => false,
        }
    }

    pub(super) fn begin_transfer(
        &mut self,
        transfer_cycle_count: u32,
    ) {
        self.transfer_generation_counter = self.transfer_generation_counter.wrapping_add(1);
        self.active_transfer_generation = Some(self.transfer_generation_counter);
        self.active_transfer_cycle_count = Some(transfer_cycle_count);
        self.remaining_transfer_cycle_count = Some(transfer_cycle_count);
    }

    pub(super) fn clear_active_transfer(&mut self) {
        self.active_transfer_generation = None;
        self.active_transfer_cycle_count = None;
        self.remaining_transfer_cycle_count = None;
    }
}
