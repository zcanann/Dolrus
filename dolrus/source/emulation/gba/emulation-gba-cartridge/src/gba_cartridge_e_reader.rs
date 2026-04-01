use std::collections::VecDeque;

use crate::gba_cartridge_e_reader_scan_status::GbaCartridgeEReaderScanStatus;

pub const GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT: usize = 44;
pub const GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT: usize = GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT * 2;
const EREADER_BLOCK_WORD_COUNT: usize = GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT;
const EREADER_BLOCK_BYTE_COUNT: usize = GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT;
const EREADER_CALIBRATION_REGION_BYTE_COUNT: usize = 0x1000;
const EREADER_CONTROL0_DATA_MASK: u8 = 0x01;
const EREADER_CONTROL0_CLOCK_MASK: u8 = 0x02;
const EREADER_CONTROL0_DIRECTION_MASK: u8 = 0x04;
const EREADER_CONTROL0_LED_ENABLE_MASK: u8 = 0x08;
const EREADER_CONTROL0_SCAN_MASK: u8 = 0x10;
const EREADER_CONTROL1_SCANLINE_MASK: u8 = 0x02;
const EREADER_DATA_REGISTER_LOCAL_ADDRESS: u32 = 0x0004_0000;
const EREADER_FLASH_CONTROL0_LOCAL_ADDRESS: u32 = 0x0000_FFB0;
const EREADER_FLASH_CONTROL1_LOCAL_ADDRESS: u32 = 0x0000_FFB1;
const EREADER_FLASH_LED_LOW_LOCAL_ADDRESS: u32 = 0x0000_FFB2;
const EREADER_FLASH_LED_HIGH_LOCAL_ADDRESS: u32 = 0x0000_FFB3;
const EREADER_REGISTER_SPACE_LOCAL_MASK: u32 = 0x0007_00FF;
const EREADER_ROM_REGISTER_LOCAL_START_ADDRESS: u32 = 0x00F8_0000;
const EREADER_SCAN_X_STEP: i32 = 210;
const EREADER_SERIAL_REGISTER_COUNT: usize = 92;
const EREADER_SERIAL_SCAN_HEIGHT_REGISTER_HIGH: usize = 0x14;
const EREADER_SERIAL_SCAN_HEIGHT_REGISTER_LOW: usize = 0x15;
const EREADER_UNKNOWN_REGISTER_LOCAL_ADDRESS: u32 = 0x0000_0000;
const EREADER_RESET_REGISTER_LOCAL_ADDRESS: u32 = 0x0002_0000;
const EREADER_READ_ONLY_SERIAL_REGISTER_END: u8 = 0x5A;

pub(crate) const EREADER_CALIBRATION_REGION_0_OFFSET: usize = 0x0000_D000;
pub(crate) const EREADER_CALIBRATION_REGION_1_OFFSET: usize = 0x0000_E000;

const EREADER_CALIBRATION_TEMPLATE: &[u8] = &[
    0x43, 0x61, 0x72, 0x64, 0x2D, 0x45, 0x20, 0x52, 0x65, 0x61, 0x64, 0x65, 0x72, 0x20, 0x32, 0x30, 0x30, 0x31, 0x00, 0x00, 0xCF, 0x72, 0x2F, 0x37, 0x3A, 0x3A,
    0x3A, 0x38, 0x33, 0x30, 0x30, 0x37, 0x3A, 0x39, 0x37, 0x35, 0x33, 0x2F, 0x2F, 0x34, 0x36, 0x36, 0x37, 0x36, 0x34, 0x31, 0x2D, 0x30, 0x32, 0x34, 0x35, 0x35,
    0x34, 0x30, 0x2A, 0x2D, 0x2D, 0x2F, 0x31, 0x32, 0x31, 0x2F, 0x29, 0x2A, 0x2C, 0x2B, 0x2C, 0x2E, 0x2E, 0x2D, 0x18, 0x2D, 0x8F, 0x03, 0x00, 0x00, 0xC0, 0xFD,
    0x77, 0x00, 0x00, 0x00, 0x01,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeEReader {
    data_words: [u16; EREADER_BLOCK_WORD_COUNT],
    serial_registers: [u8; EREADER_SERIAL_REGISTER_COUNT],
    register_unknown: u16,
    register_reset: u16,
    register_control0: u8,
    register_control1: u8,
    register_led: u16,
    serial_state: GbaCartridgeEReaderSerialState,
    serial_command: u8,
    active_serial_register: u8,
    serial_byte_accumulator: u8,
    scan_x: i32,
    scan_y: i32,
    current_scanline_block_loaded: bool,
    activated_scan_card_count: usize,
    active_scan_card_scanline_block_count: usize,
    active_scan_card_blocks: VecDeque<[u16; EREADER_BLOCK_WORD_COUNT]>,
    active_scanline_blocks: VecDeque<[u16; EREADER_BLOCK_WORD_COUNT]>,
    queued_scan_cards: VecDeque<VecDeque<[u16; EREADER_BLOCK_WORD_COUNT]>>,
}

impl GbaCartridgeEReader {
    pub(crate) fn new() -> Self {
        let mut e_reader = Self {
            data_words: [0; EREADER_BLOCK_WORD_COUNT],
            serial_registers: [0; EREADER_SERIAL_REGISTER_COUNT],
            register_unknown: 0,
            register_reset: 4,
            register_control0: 0,
            register_control1: 0x80,
            register_led: 0,
            serial_state: GbaCartridgeEReaderSerialState::Inactive,
            serial_command: GbaCartridgeEReaderCommand::Idle as u8,
            active_serial_register: 0,
            serial_byte_accumulator: 0,
            scan_x: 0,
            scan_y: 0,
            current_scanline_block_loaded: false,
            activated_scan_card_count: 0,
            active_scan_card_scanline_block_count: 0,
            active_scan_card_blocks: VecDeque::new(),
            active_scanline_blocks: VecDeque::new(),
            queued_scan_cards: VecDeque::new(),
        };
        e_reader.reset();
        e_reader
    }

    pub(crate) const fn calibration_template() -> &'static [u8] {
        EREADER_CALIBRATION_TEMPLATE
    }

    pub(crate) const fn calibration_region_byte_count() -> usize {
        EREADER_CALIBRATION_REGION_BYTE_COUNT
    }

    pub(crate) fn queue_scan_card(
        &mut self,
        scanline_blocks: Vec<[u16; EREADER_BLOCK_WORD_COUNT]>,
    ) {
        self.queued_scan_cards
            .push_back(scanline_blocks.into_iter().collect());
    }

    pub(crate) fn queue_scan_card_bytes(
        &mut self,
        scan_card_bytes: &[u8],
    ) {
        self.queue_scan_card(build_scanline_blocks_from_bytes(scan_card_bytes));
    }

    pub(crate) fn queued_scan_card_count(&self) -> usize {
        self.queued_scan_cards.len()
    }

    pub(crate) fn scan_status(&self) -> GbaCartridgeEReaderScanStatus {
        GbaCartridgeEReaderScanStatus::new(
            control_bit_is_set(self.register_control0, EREADER_CONTROL0_SCAN_MASK),
            u16::try_from(self.scan_x).unwrap_or(0),
            u16::try_from(self.scan_y).unwrap_or(0),
            self.configured_scan_height(),
            self.current_scanline_block_loaded,
            self.activated_scan_card_count,
            self.queued_scan_cards.len(),
            self.active_scan_card_scanline_block_count,
            self.active_scanline_blocks.len(),
        )
    }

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
    ) -> bool {
        match local_address {
            EREADER_FLASH_CONTROL0_LOCAL_ADDRESS => {
                self.write_control0(value);
                true
            }
            EREADER_FLASH_CONTROL1_LOCAL_ADDRESS => {
                self.write_control1(value);
                true
            }
            EREADER_FLASH_LED_LOW_LOCAL_ADDRESS => {
                self.register_led = (self.register_led & 0xFF00) | u16::from(value);
                true
            }
            EREADER_FLASH_LED_HIGH_LOCAL_ADDRESS => {
                self.register_led = (self.register_led & 0x00FF) | (u16::from(value) << 8);
                true
            }
            _ => false,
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

    fn reset(&mut self) {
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

    fn abort_serial_session(&mut self) {
        self.serial_state = GbaCartridgeEReaderSerialState::Inactive;
        self.serial_command = GbaCartridgeEReaderCommand::Idle as u8;
        self.serial_byte_accumulator = 0;
    }

    fn write_control0(
        &mut self,
        value: u8,
    ) {
        let mut control = value & 0x7F;
        let previous_control = self.register_control0;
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
            self.read_scanline_block();
        }
    }

    fn write_control1(
        &mut self,
        value: u8,
    ) {
        if self.serial_state != GbaCartridgeEReaderSerialState::Inactive {
            self.abort_serial_session();
        }

        self.register_control1 = (value & 0x32) | 0x80;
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

            self.read_scanline_block();
        }
    }

    fn capture_serial_write_bit(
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

    fn drive_serial_read_bit(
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

    fn read_scanline_block(&mut self) {
        if let Some(scanline_block) = self.active_scanline_blocks.pop_front() {
            self.data_words = scanline_block;
            self.current_scanline_block_loaded = true;
        } else {
            self.data_words = [0; EREADER_BLOCK_WORD_COUNT];
            self.current_scanline_block_loaded = false;
        }
        self.register_control1 |= EREADER_CONTROL1_SCANLINE_MASK;
    }

    fn prepare_scan_card_for_scan_start(&mut self) {
        if self.scan_x > 0 {
            self.activate_next_scan_card();
            return;
        }

        if self.active_scan_card_blocks.is_empty() {
            self.activate_next_scan_card();
            return;
        }

        self.active_scanline_blocks = self.active_scan_card_blocks.clone();
    }

    fn activate_next_scan_card(&mut self) {
        if let Some(next_scan_card) = self.queued_scan_cards.pop_front() {
            self.active_scan_card_blocks = next_scan_card.clone();
            self.active_scanline_blocks = next_scan_card;
            self.activated_scan_card_count = self.activated_scan_card_count.saturating_add(1);
            self.active_scan_card_scanline_block_count = self.active_scan_card_blocks.len();
        } else {
            self.active_scan_card_blocks.clear();
            self.active_scanline_blocks.clear();
            self.activated_scan_card_count = 0;
            self.active_scan_card_scanline_block_count = 0;
        }
    }

    fn configured_scan_height(&self) -> u16 {
        u16::from_le_bytes([
            self.serial_registers[EREADER_SERIAL_SCAN_HEIGHT_REGISTER_LOW],
            self.serial_registers[EREADER_SERIAL_SCAN_HEIGHT_REGISTER_HIGH],
        ])
    }

    fn read_active_serial_register_value(&self) -> u8 {
        self.serial_registers
            .get(usize::from(self.active_serial_register & 0x7F))
            .copied()
            .unwrap_or(0)
    }
}

fn build_scanline_blocks_from_bytes(scan_card_bytes: &[u8]) -> Vec<[u16; EREADER_BLOCK_WORD_COUNT]> {
    let mut scanline_blocks = Vec::with_capacity(scan_card_bytes.len().div_ceil(EREADER_BLOCK_BYTE_COUNT));

    for block_bytes in scan_card_bytes.chunks(EREADER_BLOCK_BYTE_COUNT) {
        let mut scanline_block = [0; EREADER_BLOCK_WORD_COUNT];
        for (word_index, word_bytes) in block_bytes.chunks(2).enumerate() {
            let low_byte = word_bytes[0];
            let high_byte = word_bytes.get(1).copied().unwrap_or(0);
            scanline_block[word_index] = u16::from_le_bytes([low_byte, high_byte]);
        }

        scanline_blocks.push(scanline_block);
    }

    scanline_blocks
}

fn control_bit_is_set(
    control: u8,
    mask: u8,
) -> bool {
    control & mask != 0
}

fn read_halfword_byte(
    value: u16,
    register_address: u32,
) -> u8 {
    value.to_le_bytes()[(register_address & 0x1) as usize]
}

fn rom_register_address(local_address: u32) -> Option<u32> {
    if local_address < EREADER_ROM_REGISTER_LOCAL_START_ADDRESS {
        return None;
    }

    Some(local_address & EREADER_REGISTER_SPACE_LOCAL_MASK)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaCartridgeEReaderSerialState {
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
enum GbaCartridgeEReaderCommand {
    Idle = 0x00,
    WriteData = 0x01,
    SetIndex = 0x22,
    ReadData = 0x23,
}
