use common_errors::DolrusError;

use crate::gba_cartridge_eeprom_state::{GbaCartridgeEepromCommandState, GbaCartridgeEepromState};

const GBA_EEPROM_512_BYTE_COUNT: usize = 0x0000_0200;
const GBA_EEPROM_8K_BYTE_COUNT: usize = 0x0000_2000;
const EEPROM_DATA_BIT_COUNT: i8 = 64;
const EEPROM_READ_RESPONSE_BIT_COUNT: i8 = 68;
pub(crate) const GBA_EEPROM_SETTLE_CYCLES: u32 = 115_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeEepromSaveDevice {
    command: GbaCartridgeEepromCommand,
    read_address: u32,
    read_bits_remaining: i8,
    settle_remaining_cycles: u32,
    storage_bytes: Vec<u8>,
    write_address: u32,
}

impl GbaCartridgeEepromSaveDevice {
    pub(crate) fn new() -> Self {
        Self {
            command: GbaCartridgeEepromCommand::None,
            read_address: 0,
            read_bits_remaining: 0,
            settle_remaining_cycles: 0,
            storage_bytes: vec![0xFF; GBA_EEPROM_512_BYTE_COUNT],
            write_address: 0,
        }
    }

    pub(crate) fn advance_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) -> bool {
        let was_busy = self.settle_remaining_cycles != 0;
        self.settle_remaining_cycles = self.settle_remaining_cycles.saturating_sub(elapsed_cycles);
        let is_busy = self.settle_remaining_cycles != 0;

        was_busy != is_busy
    }

    pub(crate) fn read_halfword(&mut self) -> u16 {
        if self.command != GbaCartridgeEepromCommand::Read {
            return u16::from(self.settle_remaining_cycles == 0);
        }

        self.read_bits_remaining -= 1;
        if self.read_bits_remaining < EEPROM_DATA_BIT_COUNT {
            let bit_step = (EEPROM_DATA_BIT_COUNT - 1 - self.read_bits_remaining) as u32;
            let byte_index = ((self.read_address + bit_step) >> 3) as usize;
            self.ensure_storage_for_byte_index(byte_index);
            if byte_index >= GBA_EEPROM_8K_BYTE_COUNT {
                return 0x00FF;
            }

            let data_bit = (self.storage_bytes[byte_index] >> (0x7 - (bit_step & 0x7))) & 0x1;
            if self.read_bits_remaining == 0 {
                self.command = GbaCartridgeEepromCommand::None;
            }

            return u16::from(data_bit);
        }

        0
    }

    pub(crate) fn read_side_effect_free_halfword(&self) -> Option<u16> {
        (self.command != GbaCartridgeEepromCommand::Read).then_some(u16::from(self.settle_remaining_cycles == 0))
    }

    pub(crate) fn write_halfword(
        &mut self,
        value: u16,
        remaining_transfer_unit_count: u32,
    ) {
        let data_bit = (value & 0x1) as u8;

        match self.command {
            GbaCartridgeEepromCommand::None => {
                self.command = if data_bit == 0 {
                    GbaCartridgeEepromCommand::None
                } else {
                    GbaCartridgeEepromCommand::Pending
                };
            }
            GbaCartridgeEepromCommand::Pending => {
                if data_bit == 0 {
                    self.command = GbaCartridgeEepromCommand::Write;
                    self.write_address = 0;
                } else {
                    self.command = GbaCartridgeEepromCommand::ReadPending;
                    self.read_address = 0;
                }
            }
            GbaCartridgeEepromCommand::Write => {
                if remaining_transfer_unit_count > 65 {
                    self.write_address <<= 1;
                    self.write_address |= u32::from(data_bit) << 6;
                } else if remaining_transfer_unit_count == 1 {
                    self.command = GbaCartridgeEepromCommand::None;
                } else {
                    let byte_index = (self.write_address >> 3) as usize;
                    self.ensure_storage_for_byte_index(byte_index);
                    if byte_index >= GBA_EEPROM_8K_BYTE_COUNT {
                        return;
                    }

                    let bit_index = 0x7 - (self.write_address & 0x7);
                    let current_byte = &mut self.storage_bytes[byte_index];
                    *current_byte &= !(1 << bit_index);
                    *current_byte |= data_bit << bit_index;
                    self.settle_remaining_cycles = GBA_EEPROM_SETTLE_CYCLES;
                    self.write_address += 1;
                }
            }
            GbaCartridgeEepromCommand::ReadPending => {
                if remaining_transfer_unit_count > 1 {
                    self.read_address <<= 1;
                    if data_bit != 0 {
                        self.read_address |= 0x40;
                    }
                } else {
                    self.command = GbaCartridgeEepromCommand::Read;
                    self.read_bits_remaining = EEPROM_READ_RESPONSE_BIT_COUNT;
                }
            }
            GbaCartridgeEepromCommand::Read => {}
        }
    }

    pub(crate) fn load_storage_bytes(
        &mut self,
        save_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        match save_bytes.len() {
            GBA_EEPROM_512_BYTE_COUNT | GBA_EEPROM_8K_BYTE_COUNT => {}
            save_byte_count => {
                return Err(DolrusError::new(format!(
                    "gba cartridge EEPROM save data must contain either {GBA_EEPROM_512_BYTE_COUNT} or {GBA_EEPROM_8K_BYTE_COUNT} bytes, but {save_byte_count} were provided"
                )));
            }
        }

        self.command = GbaCartridgeEepromCommand::None;
        self.read_address = 0;
        self.read_bits_remaining = 0;
        self.settle_remaining_cycles = 0;
        self.storage_bytes = save_bytes.to_vec();
        self.write_address = 0;
        Ok(())
    }

    pub(crate) fn storage_bytes(&self) -> &[u8] {
        &self.storage_bytes
    }

    pub(crate) fn state(&self) -> GbaCartridgeEepromState {
        GbaCartridgeEepromState::new(
            self.command.state(),
            self.settle_remaining_cycles != 0,
            self.settle_remaining_cycles,
            self.read_bits_remaining,
            self.read_address,
            self.write_address,
            self.storage_bytes.len(),
        )
    }

    pub(crate) fn reset_volatile_state_preserving_storage(&mut self) {
        self.command = GbaCartridgeEepromCommand::None;
        self.read_address = 0;
        self.read_bits_remaining = 0;
        self.settle_remaining_cycles = 0;
        self.write_address = 0;
    }

    pub(crate) fn force_settle_remaining_cycles_for_testing(
        &mut self,
        settle_remaining_cycles: u32,
    ) {
        self.command = GbaCartridgeEepromCommand::None;
        self.read_address = 0;
        self.read_bits_remaining = 0;
        self.settle_remaining_cycles = settle_remaining_cycles;
        self.write_address = 0;
    }

    fn ensure_storage_for_byte_index(
        &mut self,
        byte_index: usize,
    ) {
        if byte_index < GBA_EEPROM_512_BYTE_COUNT || self.storage_bytes.len() >= GBA_EEPROM_8K_BYTE_COUNT {
            return;
        }

        self.storage_bytes.resize(GBA_EEPROM_8K_BYTE_COUNT, 0xFF);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaCartridgeEepromCommand {
    None,
    Pending,
    Write,
    ReadPending,
    Read,
}

impl GbaCartridgeEepromCommand {
    const fn state(self) -> GbaCartridgeEepromCommandState {
        match self {
            Self::None => GbaCartridgeEepromCommandState::None,
            Self::Pending => GbaCartridgeEepromCommandState::Pending,
            Self::Write => GbaCartridgeEepromCommandState::Write,
            Self::ReadPending => GbaCartridgeEepromCommandState::ReadPending,
            Self::Read => GbaCartridgeEepromCommandState::Read,
        }
    }
}
