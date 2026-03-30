use common_errors::DolrusError;

use super::GbaLinkedSession;

#[cfg(test)]
impl GbaLinkedSession {
    pub(crate) fn write_serial_mode_control(
        &mut self,
        console_index: usize,
        serial_mode_control_value: u16,
    ) -> Result<u16, DolrusError> {
        self.machine_mut(console_index)?
            .write_serial_mode_control(serial_mode_control_value)
    }

    pub(crate) fn write_serial_multiplayer_send_data(
        &mut self,
        console_index: usize,
        send_data: u16,
    ) -> Result<u16, DolrusError> {
        self.machine_mut(console_index)?
            .write_serial_multiplayer_send_data(send_data)
    }

    pub(crate) fn write_serial_normal_8_data(
        &mut self,
        console_index: usize,
        send_data: u8,
    ) -> Result<u8, DolrusError> {
        self.machine_mut(console_index)?
            .write_serial_normal_8_data(send_data)
    }

    pub(crate) fn write_serial_normal_32_data(
        &mut self,
        console_index: usize,
        send_data: u32,
    ) -> Result<u32, DolrusError> {
        self.machine_mut(console_index)?
            .write_serial_normal_32_data(send_data)
    }

    pub(crate) fn write_serial_control(
        &mut self,
        console_index: usize,
        serial_control_value: u16,
    ) -> Result<u16, DolrusError> {
        self.machine_mut(console_index)?
            .write_serial_control(serial_control_value)
    }

    pub(crate) fn write_serial_joybus_control(
        &mut self,
        console_index: usize,
        joybus_control_value: u16,
    ) -> Result<u16, DolrusError> {
        self.machine_mut(console_index)?
            .write_serial_joybus_control(joybus_control_value)
    }

    pub(crate) fn write_serial_joybus_transmit_data(
        &mut self,
        console_index: usize,
        joybus_transmit_data: u32,
    ) -> Result<u32, DolrusError> {
        self.machine_mut(console_index)?
            .write_serial_joybus_transmit_data(joybus_transmit_data)
    }
}
