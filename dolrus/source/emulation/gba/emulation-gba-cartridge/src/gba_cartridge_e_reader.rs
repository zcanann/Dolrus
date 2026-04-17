use std::collections::VecDeque;

use crate::gba_cartridge_e_reader_scan_status::GbaCartridgeEReaderScanStatus;
use crate::gba_cartridge_game_pak_interrupt_request::GbaCartridgeGamePakInterruptRequest;

mod register_access;
mod scan_cards;
mod serial_session;

use serial_session::{GbaCartridgeEReaderCommand, GbaCartridgeEReaderSerialState};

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
    active_scan_card_blocks: Vec<[u16; EREADER_BLOCK_WORD_COUNT]>,
    next_active_scanline_block_index: usize,
    queued_scan_cards: VecDeque<Vec<[u16; EREADER_BLOCK_WORD_COUNT]>>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaCartridgeEReaderWriteOutcome {
    handled: bool,
    game_pak_interrupt_request: GbaCartridgeGamePakInterruptRequest,
}

impl GbaCartridgeEReaderWriteOutcome {
    pub(crate) const fn new_handled(game_pak_interrupt_request: GbaCartridgeGamePakInterruptRequest) -> Self {
        Self {
            handled: true,
            game_pak_interrupt_request,
        }
    }

    pub(crate) const fn unhandled() -> Self {
        Self {
            handled: false,
            game_pak_interrupt_request: GbaCartridgeGamePakInterruptRequest::none(),
        }
    }

    pub(crate) const fn was_handled(self) -> bool {
        self.handled
    }

    pub(crate) const fn game_pak_interrupt_request(self) -> GbaCartridgeGamePakInterruptRequest {
        self.game_pak_interrupt_request
    }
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
            active_scan_card_blocks: Vec::new(),
            next_active_scanline_block_index: 0,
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

    pub(crate) fn scan_status(&self) -> GbaCartridgeEReaderScanStatus {
        GbaCartridgeEReaderScanStatus::new(
            (self.register_control0 & EREADER_CONTROL0_SCAN_MASK) != 0,
            u16::try_from(self.scan_x).unwrap_or(0),
            u16::try_from(self.scan_y).unwrap_or(0),
            self.configured_scan_height(),
            self.current_scanline_block_loaded,
            self.activated_scan_card_count,
            self.queued_scan_cards.len(),
            self.active_scan_card_blocks.len(),
            self.active_scan_card_blocks
                .len()
                .saturating_sub(self.next_active_scanline_block_index),
        )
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

    pub(crate) fn set_scan_enabled_from_host(
        &mut self,
        scan_enabled: bool,
    ) -> GbaCartridgeGamePakInterruptRequest {
        let control_value = if scan_enabled { 0x18 } else { 0x08 };
        let mut game_pak_interrupt_request = self.write_control0(control_value);
        if scan_enabled {
            game_pak_interrupt_request = game_pak_interrupt_request.merge_with_later(self.write_control0(control_value));
        }

        game_pak_interrupt_request
    }

    pub(crate) fn advance_scanline_from_host(&mut self) -> GbaCartridgeGamePakInterruptRequest {
        self.write_control1(0x00)
    }

    pub(crate) fn reset_volatile_state_preserving_queued_scan_cards(&mut self) {
        let mut queued_scan_cards = std::mem::take(&mut self.queued_scan_cards);
        if !self.active_scan_card_blocks.is_empty() {
            queued_scan_cards.push_front(std::mem::take(&mut self.active_scan_card_blocks));
        }

        *self = Self::new();
        self.queued_scan_cards = queued_scan_cards;
    }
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
