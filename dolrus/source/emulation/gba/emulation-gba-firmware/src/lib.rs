mod gba_firmware;
mod gba_firmware_hle_software_interrupt;
mod gba_firmware_image_kind;
mod gba_hle_bios;

#[cfg(test)]
mod gba_firmware_tests;

pub use gba_firmware::{
    GBA_DEBUG_BIOS_CHECKSUM, GBA_DS_BIOS_CHECKSUM, GBA_FIRMWARE_BIOS_BYTE_COUNT, GBA_FIRMWARE_HLE_IRQ_HANDLER_PREFETCH_WORD,
    GBA_FIRMWARE_HLE_IRQ_RETURN_PREFETCH_WORD, GBA_FIRMWARE_HLE_SOFTWARE_INTERRUPT_PREFETCH_WORD, GBA_OFFICIAL_BIOS_CHECKSUM, GbaFirmware,
};
pub use gba_firmware_hle_software_interrupt::GbaFirmwareHleSoftwareInterrupt;
pub use gba_firmware_image_kind::GbaFirmwareImageKind;
pub use gba_hle_bios::GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS;
