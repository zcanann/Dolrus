use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialJoybusCommandOutcome, GbaSerialPortState, GbaSerialTransferCompletion, GbaSerialTransferRequest};

use super::{
    GbaMachine,
    arm7tdmi_irq_delivery::{consume_arm7tdmi_irq_entry_delay_cycles, synchronize_arm7tdmi_irq_entry_delay},
};

impl GbaMachine {
    pub fn advance_serial_transfer_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) -> bool {
        let advanced = self.serial_controller.advance_transfer_cycles(elapsed_cycles);
        if advanced {
            self.invalidate_eventful_runtime_step_deadlines();
        }
        advanced
    }

    pub fn serial_port_state(&self) -> Result<GbaSerialPortState, DolrusError> {
        let serial_controller = &self.serial_controller;
        self.memory_map
            .with_io_register_bank(|register_bank| serial_controller.port_state(register_bank))
    }

    pub fn active_serial_transfer(&self) -> Result<Option<GbaSerialTransferRequest>, DolrusError> {
        let serial_controller = &self.serial_controller;
        self.memory_map
            .with_io_register_bank(|register_bank| serial_controller.active_transfer(register_bank))
    }

    pub fn finish_serial_transfer(
        &mut self,
        completion: GbaSerialTransferCompletion,
        remaining_cycles_after_completion: Option<u32>,
    ) -> Result<bool, DolrusError> {
        let irq_delay_was_inactive = self.arm7tdmi_irq_entry_delay_remaining_cycles.is_none();
        let transfer_completed = {
            let serial_controller = &mut self.serial_controller;
            self.memory_map
                .with_io_register_bank_mut(|register_bank| serial_controller.finish_transfer(register_bank, completion))?
        };
        synchronize_arm7tdmi_irq_entry_delay(self)?;
        if let Some(remaining_cycles_after_completion) = remaining_cycles_after_completion {
            if irq_delay_was_inactive && self.arm7tdmi_irq_entry_delay_remaining_cycles.is_some() {
                consume_arm7tdmi_irq_entry_delay_cycles(self, remaining_cycles_after_completion);
            }
        }
        self.invalidate_eventful_runtime_step_deadlines();

        Ok(transfer_completed)
    }

    pub fn activate_secondary_multiplayer_transfer(&mut self) -> Result<(), DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.activate_secondary_multiplayer_transfer(register_bank))
            .inspect(|_| self.invalidate_eventful_runtime_step_deadlines())
    }

    pub fn activate_secondary_multiplayer_transfer_with_cycle_count(
        &mut self,
        transfer_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            serial_controller.activate_secondary_multiplayer_transfer_with_cycle_count(register_bank, transfer_cycle_count)
        })?;
        self.invalidate_eventful_runtime_step_deadlines();
        Ok(())
    }

    pub fn activate_secondary_normal_transfer(
        &mut self,
        transfer_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.activate_secondary_normal_transfer(register_bank, transfer_cycle_count))
            .inspect(|_| self.invalidate_eventful_runtime_step_deadlines())
    }

    pub fn set_serial_connected_device_count(
        &mut self,
        connected_device_count: u8,
    ) -> Result<(), DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.set_connected_device_count(register_bank, connected_device_count))
            .inspect(|_| self.invalidate_eventful_runtime_step_deadlines())
    }

    pub fn set_serial_multiplayer_device_id(
        &mut self,
        multiplayer_device_id: u8,
    ) -> Result<u8, DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| Ok(serial_controller.set_multiplayer_device_id(register_bank, multiplayer_device_id)))
            .inspect(|_| self.invalidate_eventful_runtime_step_deadlines())
    }

    pub fn set_serial_multiplayer_ready(
        &mut self,
        multiplayer_ready: bool,
    ) -> Result<(), DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            serial_controller.set_multiplayer_ready(register_bank, multiplayer_ready);
            Ok(())
        })?;
        self.invalidate_eventful_runtime_step_deadlines();
        Ok(())
    }

    pub fn write_serial_multiplayer_send_data(
        &mut self,
        send_value: u16,
    ) -> Result<u16, DolrusError> {
        let serial_controller = &self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_multiplayer_send_data(register_bank, send_value))
            .inspect(|_| self.invalidate_eventful_runtime_step_deadlines())
    }

    pub fn write_serial_normal_8_data(
        &mut self,
        send_value: u8,
    ) -> Result<u8, DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_normal_8_data(register_bank, send_value))
            .inspect(|_| self.invalidate_eventful_runtime_step_deadlines())
    }

    pub fn write_serial_normal_32_data(
        &mut self,
        send_value: u32,
    ) -> Result<u32, DolrusError> {
        let serial_controller = &self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_normal_32_data(register_bank, send_value))
            .inspect(|_| self.invalidate_eventful_runtime_step_deadlines())
    }

    pub fn write_serial_control(
        &mut self,
        serial_control_value: u16,
    ) -> Result<u16, DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_serial_control(register_bank, serial_control_value))
            .inspect(|_| self.invalidate_eventful_runtime_step_deadlines())
    }

    pub fn write_serial_joybus_control(
        &mut self,
        joybus_control_value: u16,
    ) -> Result<u16, DolrusError> {
        let serial_controller = &self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_joybus_control(register_bank, joybus_control_value))
            .inspect(|_| self.invalidate_eventful_runtime_step_deadlines())
    }

    pub fn write_serial_joybus_status(
        &mut self,
        joybus_status_value: u16,
    ) -> Result<u16, DolrusError> {
        let serial_controller = &self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_joybus_status(register_bank, joybus_status_value))
            .inspect(|_| self.invalidate_eventful_runtime_step_deadlines())
    }

    pub fn write_serial_joybus_transmit_data(
        &mut self,
        transmit_value: u32,
    ) -> Result<u32, DolrusError> {
        let serial_controller = &self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_joybus_transmit_data(register_bank, transmit_value))
            .inspect(|_| self.invalidate_eventful_runtime_step_deadlines())
    }

    pub fn execute_serial_joybus_command(
        &mut self,
        joybus_command: GbaSerialJoybusCommand,
    ) -> Result<GbaSerialJoybusCommandOutcome, DolrusError> {
        let command_outcome = {
            let serial_controller = &self.serial_controller;
            self.memory_map
                .with_io_register_bank_mut(|register_bank| serial_controller.execute_joybus_command(register_bank, joybus_command))?
        };
        synchronize_arm7tdmi_irq_entry_delay(self)?;
        self.invalidate_eventful_runtime_step_deadlines();

        Ok(command_outcome)
    }

    pub fn pending_serial_joybus_host_command(&self) -> Result<Option<GbaSerialJoybusCommand>, DolrusError> {
        Ok(self.serial_port_state()?.pending_joybus_host_command())
    }

    pub fn write_serial_mode_control(
        &mut self,
        mode_control_value: u16,
    ) -> Result<u16, DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_mode_control(register_bank, mode_control_value))
            .inspect(|_| self.invalidate_eventful_runtime_step_deadlines())
    }
}
