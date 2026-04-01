use super::*;

impl GbaCartridgeEReader {
    pub(crate) fn read_rom_u8(
        &self,
        local_address: u32,
    ) -> Option<u8> {
        let register_address = rom_register_address(local_address)?;
        match register_address >> 17 {
            0 => Some(read_halfword_byte(self.register_unknown, register_address)),
            1 => Some(read_halfword_byte(self.register_reset, register_address)),
            2 => {
                if register_address > EREADER_DATA_REGISTER_LOCAL_ADDRESS + (EREADER_BLOCK_BYTE_COUNT as u32 - 1) {
                    return Some(0);
                }

                let byte_index = (register_address - EREADER_DATA_REGISTER_LOCAL_ADDRESS) as usize;
                Some(self.data_words[byte_index / 2].to_le_bytes()[byte_index & 0x1])
            }
            _ => Some(0),
        }
    }

    pub(crate) fn write_rom_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) -> bool {
        let register_address = match rom_register_address(local_address) {
            Some(register_address) => register_address,
            None => return false,
        };

        let aligned_register_address = register_address & !0x1;
        let mut halfword_bytes = self.read_rom_halfword(aligned_register_address).to_le_bytes();
        halfword_bytes[(register_address & 0x1) as usize] = value;
        self.write_rom_halfword(aligned_register_address, u16::from_le_bytes(halfword_bytes));
        true
    }

    pub(crate) fn read_save_u8(
        &self,
        local_address: u32,
    ) -> Option<u8> {
        match local_address {
            EREADER_FLASH_CONTROL0_LOCAL_ADDRESS => Some(self.register_control0),
            EREADER_FLASH_CONTROL1_LOCAL_ADDRESS => Some(self.register_control1),
            EREADER_FLASH_LED_LOW_LOCAL_ADDRESS => Some(self.register_led as u8),
            EREADER_FLASH_LED_HIGH_LOCAL_ADDRESS => Some((self.register_led >> 8) as u8),
            _ => None,
        }
    }

    pub(crate) fn write_save_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) -> GbaCartridgeEReaderWriteOutcome {
        match local_address {
            EREADER_FLASH_CONTROL0_LOCAL_ADDRESS => GbaCartridgeEReaderWriteOutcome::new_handled(self.write_control0(value)),
            EREADER_FLASH_CONTROL1_LOCAL_ADDRESS => GbaCartridgeEReaderWriteOutcome::new_handled(self.write_control1(value)),
            EREADER_FLASH_LED_LOW_LOCAL_ADDRESS => {
                self.register_led = (self.register_led & 0xFF00) | u16::from(value);
                GbaCartridgeEReaderWriteOutcome::new_handled(GbaCartridgeGamePakInterruptRequest::none())
            }
            EREADER_FLASH_LED_HIGH_LOCAL_ADDRESS => {
                self.register_led = (self.register_led & 0x00FF) | (u16::from(value) << 8);
                GbaCartridgeEReaderWriteOutcome::new_handled(GbaCartridgeGamePakInterruptRequest::none())
            }
            _ => GbaCartridgeEReaderWriteOutcome::unhandled(),
        }
    }

    fn read_rom_halfword(
        &self,
        aligned_register_address: u32,
    ) -> u16 {
        match aligned_register_address {
            EREADER_UNKNOWN_REGISTER_LOCAL_ADDRESS => self.register_unknown,
            EREADER_RESET_REGISTER_LOCAL_ADDRESS => self.register_reset,
            register_address if (EREADER_DATA_REGISTER_LOCAL_ADDRESS..=EREADER_DATA_REGISTER_LOCAL_ADDRESS + 0x58).contains(&register_address) => {
                let word_index = ((register_address - EREADER_DATA_REGISTER_LOCAL_ADDRESS) / 2) as usize;
                self.data_words[word_index]
            }
            _ => 0,
        }
    }

    fn write_rom_halfword(
        &mut self,
        aligned_register_address: u32,
        value: u16,
    ) {
        match aligned_register_address {
            EREADER_UNKNOWN_REGISTER_LOCAL_ADDRESS => {
                self.register_unknown = value & 0x000F;
            }
            EREADER_RESET_REGISTER_LOCAL_ADDRESS => {
                self.register_reset = (value & 0x008A) | 0x0004;
                if value & 0x0002 != 0 {
                    self.reset();
                }
            }
            _ => {}
        }
    }

    pub(super) fn reset(&mut self) {
        self.data_words.fill(0);
        self.register_unknown = 0;
        self.register_reset = 4;
        self.register_control0 = 0;
        self.register_control1 = 0x80;
        self.register_led = 0;
        self.abort_serial_session();
        self.active_serial_register = 0;
        self.current_scanline_block_loaded = false;
    }

    pub(super) fn write_control0(
        &mut self,
        value: u8,
    ) -> GbaCartridgeGamePakInterruptRequest {
        let mut control = value & 0x7F;
        let previous_control = self.register_control0;
        let mut game_pak_interrupt_request = GbaCartridgeGamePakInterruptRequest::none();
        if self.serial_state != GbaCartridgeEReaderSerialState::Inactive
            && (control_bit_is_set(control, EREADER_CONTROL0_LED_ENABLE_MASK) || control_bit_is_set(control, EREADER_CONTROL0_SCAN_MASK))
        {
            self.abort_serial_session();
        }

        if self.serial_state == GbaCartridgeEReaderSerialState::Inactive {
            if control_bit_is_set(previous_control, EREADER_CONTROL0_CLOCK_MASK)
                && control_bit_is_set(previous_control, EREADER_CONTROL0_DATA_MASK)
                && !control_bit_is_set(control, EREADER_CONTROL0_DATA_MASK)
            {
                self.serial_state = GbaCartridgeEReaderSerialState::Starting;
                self.serial_byte_accumulator = 0;
            }
        } else if control_bit_is_set(previous_control, EREADER_CONTROL0_CLOCK_MASK)
            && !control_bit_is_set(previous_control, EREADER_CONTROL0_DATA_MASK)
            && control_bit_is_set(control, EREADER_CONTROL0_DATA_MASK)
        {
            self.abort_serial_session();
        } else if self.serial_state == GbaCartridgeEReaderSerialState::Starting {
            if control_bit_is_set(previous_control, EREADER_CONTROL0_CLOCK_MASK)
                && !control_bit_is_set(previous_control, EREADER_CONTROL0_DATA_MASK)
                && !control_bit_is_set(control, EREADER_CONTROL0_CLOCK_MASK)
            {
                self.serial_state = GbaCartridgeEReaderSerialState::Bit0;
                self.serial_command = GbaCartridgeEReaderCommand::Idle as u8;
                self.serial_byte_accumulator = 0;
            }
        } else if control_bit_is_set(previous_control, EREADER_CONTROL0_CLOCK_MASK) && !control_bit_is_set(control, EREADER_CONTROL0_CLOCK_MASK) {
            if control_bit_is_set(control, EREADER_CONTROL0_DIRECTION_MASK) {
                self.capture_serial_write_bit(control);
            } else if self.serial_command == GbaCartridgeEReaderCommand::ReadData as u8 {
                control = self.drive_serial_read_bit(control);
            }
        } else if !control_bit_is_set(control, EREADER_CONTROL0_DIRECTION_MASK) {
            control &= !EREADER_CONTROL0_DATA_MASK;
        }

        self.register_control0 = control;
        if !control_bit_is_set(previous_control, EREADER_CONTROL0_SCAN_MASK) && control_bit_is_set(control, EREADER_CONTROL0_SCAN_MASK) {
            self.prepare_scan_card_for_scan_start();
            self.scan_x = 0;
            self.scan_y = 0;
        } else if control_bit_is_set(control, EREADER_CONTROL0_LED_ENABLE_MASK)
            && control_bit_is_set(control, EREADER_CONTROL0_SCAN_MASK)
            && !control_bit_is_set(self.register_control1, EREADER_CONTROL1_SCANLINE_MASK)
        {
            game_pak_interrupt_request = self.read_scanline_block();
        }

        game_pak_interrupt_request
    }

    pub(super) fn write_control1(
        &mut self,
        value: u8,
    ) -> GbaCartridgeGamePakInterruptRequest {
        if self.serial_state != GbaCartridgeEReaderSerialState::Inactive {
            self.abort_serial_session();
        }

        self.register_control1 = (value & 0x32) | 0x80;
        let mut game_pak_interrupt_request = GbaCartridgeGamePakInterruptRequest::none();
        if control_bit_is_set(self.register_control0, EREADER_CONTROL0_SCAN_MASK) && !control_bit_is_set(self.register_control1, EREADER_CONTROL1_SCANLINE_MASK)
        {
            self.scan_y += 1;
            let expected_scan_height = i32::from(self.configured_scan_height());
            if self.scan_y == expected_scan_height {
                self.scan_y = 0;
                if self.scan_x < 4050 {
                    self.scan_x += EREADER_SCAN_X_STEP;
                }
            }

            game_pak_interrupt_request = self.read_scanline_block();
        }

        game_pak_interrupt_request
    }
}
