mod gba_cartridge;
mod gba_cartridge_detection;
mod gba_cartridge_e_reader;
mod gba_cartridge_e_reader_scan_status;
mod gba_cartridge_eeprom_save_device;
mod gba_cartridge_eeprom_state;
mod gba_cartridge_flash_save_device;
mod gba_cartridge_game_pak_interrupt_request;
mod gba_cartridge_gpio;
mod gba_cartridge_gyro_sensor;
mod gba_cartridge_header;
mod gba_cartridge_light_sensor;
mod gba_cartridge_persistent_save;
mod gba_cartridge_rtc;
mod gba_cartridge_rumble;
mod gba_cartridge_save_device;
mod gba_cartridge_save_type;
mod gba_cartridge_tilt_sensor;

#[cfg(test)]
mod gba_cartridge_tests;

pub use gba_cartridge::{GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GbaCartridge, GbaCartridgeRomLoadPlan};
pub use gba_cartridge_e_reader::{GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT, GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT};
pub use gba_cartridge_e_reader_scan_status::GbaCartridgeEReaderScanStatus;
pub use gba_cartridge_eeprom_state::{GbaCartridgeEepromCommandState, GbaCartridgeEepromState};
pub use gba_cartridge_game_pak_interrupt_request::GbaCartridgeGamePakInterruptRequest;
pub use gba_cartridge_header::{GBA_CARTRIDGE_HEADER_BYTE_COUNT, GbaCartridgeHeader};
pub use gba_cartridge_save_device::GBA_CARTRIDGE_SAVE_WINDOW_BYTE_COUNT;
pub use gba_cartridge_save_type::GbaCartridgeSaveType;
