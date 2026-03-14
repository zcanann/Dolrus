use common_errors::DolrusError;
use emulation_gba_io::{
    GBA_IO_REGISTER_SIOMULTI0_OFFSET, GBA_IO_REGISTER_SIOMULTI1_OFFSET, GBA_IO_REGISTER_SIOMULTI2_OFFSET, GBA_IO_REGISTER_SIOMULTI3_OFFSET, GbaIoRegisterBank,
};

use crate::{GbaSerialControl, GbaSerialMode};

use super::{
    GBA_SERIAL_CLOCK_SIGNAL_MASK, GBA_SERIAL_INPUT_SIGNAL_MASK, GBA_SERIAL_MAX_CONNECTED_DEVICE_COUNT, GBA_SERIAL_MULTIPLAYER_STATUS_PRESERVE_MASK,
    GbaSerialController,
};

impl GbaSerialController {
    pub fn set_connected_device_count(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        connected_device_count: u8,
    ) -> Result<(), DolrusError> {
        if connected_device_count > GBA_SERIAL_MAX_CONNECTED_DEVICE_COUNT {
            return Err(DolrusError::new(format!(
                "gba serial connected device count {connected_device_count} exceeds the 0..=3 hardware-supported range"
            )));
        }

        self.connected_device_count = connected_device_count;
        self.synchronize_multiplayer_state(register_bank);
        Ok(())
    }

    pub fn set_multiplayer_ready(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        multiplayer_ready: bool,
    ) {
        self.multiplayer_ready = multiplayer_ready;
        self.synchronize_multiplayer_state(register_bank);
    }

    pub fn set_multiplayer_device_id(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        multiplayer_device_id: u8,
    ) -> u8 {
        self.multiplayer_device_id = multiplayer_device_id & 0x03;
        self.synchronize_multiplayer_state(register_bank);
        self.multiplayer_device_id
    }

    pub fn write_mode_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        value: u16,
    ) -> Result<u16, DolrusError> {
        let previous_mode = self.current_mode;
        let current_mode_control = register_bank.mode_control();
        let next_mode_selection_control = (current_mode_control & 0x01FF) | (value & 0xC000);
        let next_mode = GbaSerialMode::from_control_registers(register_bank.serial_control(), next_mode_selection_control);
        let next_mode_control = if next_mode == GbaSerialMode::Gpio {
            (next_mode_selection_control & 0xC000) | (value & 0x01FF)
        } else {
            (next_mode_selection_control & 0xC00F) | (value & 0x01F0)
        };

        register_bank.set_mode_control_register_value(next_mode_control);
        self.current_mode = next_mode;
        if self.current_mode != previous_mode {
            self.active_transfer_cycle_count = None;
            self.remaining_transfer_cycle_count = None;
            self.clear_inactive_unsupported_activity();
        }
        if self.current_mode == GbaSerialMode::Gpio && (next_mode_control & 0x01FF) != 0 {
            self.gpio_activity_pending = true;
        }
        self.synchronize_multiplayer_state(register_bank);
        Ok(register_bank.mode_control())
    }

    pub fn write_serial_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        value: u16,
    ) -> Result<u16, DolrusError> {
        let previous_mode = self.current_mode;
        let previous_serial_control = GbaSerialControl::new(register_bank.serial_control());

        self.current_mode = GbaSerialMode::from_control_registers(value & 0x7FFF, register_bank.mode_control());
        let mut next_serial_control = value & 0x7FFF;

        match self.current_mode {
            GbaSerialMode::Multiplayer => {
                next_serial_control &= 0x7F83;
                next_serial_control = GbaSerialControl::new(next_serial_control)
                    .with_multiplayer_slave(self.multiplayer_device_id != 0 || self.connected_device_count == 0)
                    .with_multiplayer_id(self.multiplayer_device_id)
                    .register_value();
                next_serial_control |= previous_serial_control.register_value() & GBA_SERIAL_MULTIPLAYER_STATUS_PRESERVE_MASK;
                self.set_mode_control_signal(register_bank, GBA_SERIAL_CLOCK_SIGNAL_MASK, true);
            }
            GbaSerialMode::Normal8 | GbaSerialMode::Normal32 => {
                if GbaSerialControl::new(next_serial_control).normal_serial_clock_high() {
                    self.set_mode_control_signal(register_bank, GBA_SERIAL_CLOCK_SIGNAL_MASK, true);
                }
            }
            GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => {}
        }

        next_serial_control = match self.current_mode {
            GbaSerialMode::Normal8 | GbaSerialMode::Normal32 => GbaSerialControl::new(next_serial_control)
                .with_normal_serial_in_filled()
                .register_value(),
            GbaSerialMode::Multiplayer => GbaSerialControl::new(next_serial_control)
                .with_multiplayer_ready(self.multiplayer_ready)
                .register_value(),
            GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => next_serial_control,
        };
        register_bank.set_serial_control_register_value(next_serial_control);
        if self.current_mode != previous_mode {
            self.clear_inactive_unsupported_activity();
        }
        self.synchronize_multiplayer_state(register_bank);

        if self.current_mode == GbaSerialMode::Multiplayer
            && GbaSerialControl::new(next_serial_control).multiplayer_busy()
            && !previous_serial_control.multiplayer_busy()
            && self.multiplayer_device_id == 0
        {
            self.begin_multiplayer_transfer(register_bank)?;
        }

        self.refresh_transfer_progress(
            register_bank,
            previous_mode,
            previous_serial_control,
            GbaSerialControl::new(next_serial_control),
        )?;

        Ok(register_bank.serial_control())
    }

    fn clear_inactive_unsupported_activity(&mut self) {
        if self.current_mode != GbaSerialMode::Uart {
            self.uart_activity_pending = false;
        }

        if self.current_mode != GbaSerialMode::Gpio {
            self.gpio_activity_pending = false;
        }
    }

    fn begin_multiplayer_transfer(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> Result<(), DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0xFFFF)?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0xFFFF)?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0xFFFF)?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0xFFFF)?;
        self.set_mode_control_signal(register_bank, GBA_SERIAL_CLOCK_SIGNAL_MASK, false);
        Ok(())
    }

    pub(super) fn set_mode_control_signal(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        signal_mask: u16,
        signal_high: bool,
    ) {
        let current_mode_control = register_bank.mode_control();
        let next_mode_control = if signal_high {
            current_mode_control | signal_mask
        } else {
            current_mode_control & !signal_mask
        };
        register_bank.set_mode_control_register_value(next_mode_control);
    }

    pub(super) fn synchronize_multiplayer_state(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) {
        if self.current_mode != GbaSerialMode::Multiplayer {
            return;
        }

        let next_serial_control = GbaSerialControl::new(register_bank.serial_control())
            .with_multiplayer_slave(self.multiplayer_device_id != 0 || self.connected_device_count == 0)
            .with_multiplayer_id(self.multiplayer_device_id)
            .with_multiplayer_ready(self.multiplayer_ready)
            .register_value();
        register_bank.set_serial_control_register_value(next_serial_control);
        self.set_mode_control_signal(register_bank, GBA_SERIAL_INPUT_SIGNAL_MASK, self.multiplayer_device_id != 0);
    }
}
