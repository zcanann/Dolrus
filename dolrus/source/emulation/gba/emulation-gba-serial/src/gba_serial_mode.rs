#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaSerialMode {
    Normal8,
    Normal32,
    Multiplayer,
    Uart,
    Gpio,
    JoyBus,
}

impl GbaSerialMode {
    pub const fn from_control_registers(
        serial_control_register_value: u16,
        mode_control_register_value: u16,
    ) -> Self {
        let raw_mode = ((mode_control_register_value & 0xC000) | (serial_control_register_value & 0x3000)) >> 12;

        if raw_mode < 8 {
            return match raw_mode & 0x0003 {
                0 => Self::Normal8,
                1 => Self::Normal32,
                2 => Self::Multiplayer,
                _ => Self::Uart,
            };
        }

        match raw_mode & 0x000C {
            8 => Self::Gpio,
            _ => Self::JoyBus,
        }
    }
}
