use emulation_gba_cartridge::{GbaCartridgeHeader, GbaCartridgeSaveType};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaCartridgeLoadMetadata {
    detected_save_type: Option<GbaCartridgeSaveType>,
    provisioned_save_type: Option<GbaCartridgeSaveType>,
    header: GbaCartridgeHeader,
    pristine_rom_byte_count: usize,
    visible_rom_byte_count: usize,
}

impl GbaCartridgeLoadMetadata {
    pub fn new(
        detected_save_type: Option<GbaCartridgeSaveType>,
        header: GbaCartridgeHeader,
        pristine_rom_byte_count: usize,
        visible_rom_byte_count: usize,
    ) -> Self {
        Self {
            detected_save_type,
            provisioned_save_type: detected_save_type,
            header,
            pristine_rom_byte_count,
            visible_rom_byte_count,
        }
    }

    pub const fn detected_save_type(&self) -> Option<GbaCartridgeSaveType> {
        self.detected_save_type
    }

    pub const fn provisioned_save_type(&self) -> Option<GbaCartridgeSaveType> {
        self.provisioned_save_type
    }

    pub const fn with_provisioned_save_type(
        mut self,
        provisioned_save_type: Option<GbaCartridgeSaveType>,
    ) -> Self {
        self.provisioned_save_type = provisioned_save_type;
        self
    }

    pub const fn header(&self) -> &GbaCartridgeHeader {
        &self.header
    }

    pub const fn pristine_rom_byte_count(&self) -> usize {
        self.pristine_rom_byte_count
    }

    pub const fn visible_rom_byte_count(&self) -> usize {
        self.visible_rom_byte_count
    }
}
