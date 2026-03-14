use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialPortState, GbaSerialTransferCompletion, GbaSerialTransferRequest};

use super::GbaMachine;

impl GbaMachine {
    pub fn advance_serial_transfer_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) -> bool {
        self.serial_controller.advance_transfer_cycles(elapsed_cycles)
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

    pub fn finish_serial_multiplayer_transfer(
        &mut self,
        received_data: [u16; 4],
    ) -> Result<bool, DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.finish_multiplayer_transfer(register_bank, received_data))
    }

    pub fn finish_serial_normal_8_transfer(
        &mut self,
        received_value: u8,
    ) -> Result<bool, DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.finish_normal_8_transfer(register_bank, received_value))
    }

    pub fn finish_serial_normal_32_transfer(
        &mut self,
        received_value: u32,
    ) -> Result<bool, DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.finish_normal_32_transfer(register_bank, received_value))
    }

    pub fn finish_serial_transfer(
        &mut self,
        completion: GbaSerialTransferCompletion,
    ) -> Result<bool, DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.finish_transfer(register_bank, completion))
    }

    pub fn set_serial_connected_device_count(
        &mut self,
        connected_device_count: u8,
    ) -> Result<(), DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.set_connected_device_count(register_bank, connected_device_count))
    }

    pub fn set_serial_multiplayer_device_id(
        &mut self,
        multiplayer_device_id: u8,
    ) -> Result<u8, DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| Ok(serial_controller.set_multiplayer_device_id(register_bank, multiplayer_device_id)))
    }

    pub fn write_serial_multiplayer_send_data(
        &mut self,
        send_value: u16,
    ) -> Result<u16, DolrusError> {
        let serial_controller = &self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_multiplayer_send_data(register_bank, send_value))
    }

    pub fn write_serial_normal_8_data(
        &mut self,
        send_value: u8,
    ) -> Result<u8, DolrusError> {
        let serial_controller = &self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_normal_8_data(register_bank, send_value))
    }

    pub fn write_serial_normal_32_data(
        &mut self,
        send_value: u32,
    ) -> Result<u32, DolrusError> {
        let serial_controller = &self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_normal_32_data(register_bank, send_value))
    }

    pub fn write_serial_control(
        &mut self,
        serial_control_value: u16,
    ) -> Result<u16, DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_serial_control(register_bank, serial_control_value))
    }

    pub fn write_serial_mode_control(
        &mut self,
        mode_control_value: u16,
    ) -> Result<u16, DolrusError> {
        let serial_controller = &mut self.serial_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| serial_controller.write_mode_control(register_bank, mode_control_value))
    }
}
