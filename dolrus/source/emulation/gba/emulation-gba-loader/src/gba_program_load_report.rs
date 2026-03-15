use emulation_gba_machine::GbaMachineBootPath;

use crate::{GbaCartridgeLoadMetadata, GbaFirmwareLoadMetadata};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaProgramLoadReport {
    boot_path: GbaMachineBootPath,
    firmware_metadata: Option<GbaFirmwareLoadMetadata>,
    cartridge_metadata: Option<GbaCartridgeLoadMetadata>,
}

impl GbaProgramLoadReport {
    pub fn new(
        boot_path: GbaMachineBootPath,
        firmware_metadata: Option<GbaFirmwareLoadMetadata>,
        cartridge_metadata: Option<GbaCartridgeLoadMetadata>,
    ) -> Self {
        Self {
            boot_path,
            firmware_metadata,
            cartridge_metadata,
        }
    }

    pub const fn boot_path(&self) -> GbaMachineBootPath {
        self.boot_path
    }

    pub const fn firmware_metadata(&self) -> Option<&GbaFirmwareLoadMetadata> {
        self.firmware_metadata.as_ref()
    }

    pub const fn cartridge_metadata(&self) -> Option<&GbaCartridgeLoadMetadata> {
        self.cartridge_metadata.as_ref()
    }
}
