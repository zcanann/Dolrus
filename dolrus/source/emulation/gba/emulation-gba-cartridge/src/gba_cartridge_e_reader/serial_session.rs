use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaCartridgeEReaderSerialState {
    Inactive,
    Starting,
    Bit0,
    Bit1,
    Bit2,
    Bit3,
    Bit4,
    Bit5,
    Bit6,
    Bit7,
    EndBit,
}

impl GbaCartridgeEReaderSerialState {
    const fn bit_index(self) -> Option<u8> {
        match self {
            Self::Bit0 => Some(0),
            Self::Bit1 => Some(1),
            Self::Bit2 => Some(2),
            Self::Bit3 => Some(3),
            Self::Bit4 => Some(4),
            Self::Bit5 => Some(5),
            Self::Bit6 => Some(6),
            Self::Bit7 => Some(7),
            Self::Inactive | Self::Starting | Self::EndBit => None,
        }
    }

    const fn advance(self) -> Self {
        match self {
            Self::Bit0 => Self::Bit1,
            Self::Bit1 => Self::Bit2,
            Self::Bit2 => Self::Bit3,
            Self::Bit3 => Self::Bit4,
            Self::Bit4 => Self::Bit5,
            Self::Bit5 => Self::Bit6,
            Self::Bit6 => Self::Bit7,
            Self::Bit7 => Self::EndBit,
            Self::Inactive | Self::Starting | Self::EndBit => self,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaCartridgeEReaderCommand {
    Idle = 0x00,
    WriteData = 0x01,
    SetIndex = 0x22,
    ReadData = 0x23,
}

impl GbaCartridgeEReader {
    pub(super) fn abort_serial_session(&mut self) {
        self.serial_state = GbaCartridgeEReaderSerialState::Inactive;
        self.serial_command = GbaCartridgeEReaderCommand::Idle as u8;
        self.serial_byte_accumulator = 0;
    }

    pub(super) fn capture_serial_write_bit(
        &mut self,
        control: u8,
    ) {
        let bit_index = match self.serial_state.bit_index() {
            Some(bit_index) => bit_index,
            None => return,
        };

        let data_bit = if control_bit_is_set(control, EREADER_CONTROL0_DATA_MASK) { 1 } else { 0 };
        self.serial_byte_accumulator |= data_bit << (7 - bit_index);
        self.serial_state = self.serial_state.advance();
        if self.serial_state != GbaCartridgeEReaderSerialState::EndBit {
            return;
        }

        self.process_serial_byte();
        self.serial_state = GbaCartridgeEReaderSerialState::Bit0;
        self.serial_byte_accumulator = 0;
    }

    pub(super) fn drive_serial_read_bit(
        &mut self,
        mut control: u8,
    ) -> u8 {
        let bit_index = match self.serial_state.bit_index() {
            Some(bit_index) => bit_index,
            None => return control & !EREADER_CONTROL0_DATA_MASK,
        };

        let register_value = self.read_active_serial_register_value();
        let bit = (register_value >> (7 - bit_index)) & 0x1;
        control = (control & !EREADER_CONTROL0_DATA_MASK) | bit;
        self.serial_state = self.serial_state.advance();
        if self.serial_state == GbaCartridgeEReaderSerialState::EndBit {
            self.active_serial_register = self.active_serial_register.wrapping_add(1);
            self.serial_state = GbaCartridgeEReaderSerialState::Bit0;
        }

        control
    }

    fn process_serial_byte(&mut self) {
        match self.serial_command {
            value if value == GbaCartridgeEReaderCommand::Idle as u8 => {
                self.serial_command = self.serial_byte_accumulator;
            }
            value if value == GbaCartridgeEReaderCommand::SetIndex as u8 => {
                self.active_serial_register = self.serial_byte_accumulator;
                self.serial_command = GbaCartridgeEReaderCommand::WriteData as u8;
            }
            value if value == GbaCartridgeEReaderCommand::WriteData as u8 => {
                let active_register = self.active_serial_register & 0x7F;
                if active_register != 0 && !(0x57..=0x5A).contains(&active_register) && active_register <= EREADER_READ_ONLY_SERIAL_REGISTER_END {
                    self.serial_registers[usize::from(active_register)] = self.serial_byte_accumulator;
                }
                self.active_serial_register = self.active_serial_register.wrapping_add(1);
            }
            _ => {}
        }
    }
}
