use emulation_gba_cartridge::GbaCartridgeHeader;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaCartridgeLoadMetadata {
    header: GbaCartridgeHeader,
    pristine_rom_byte_count: usize,
    visible_rom_byte_count: usize,
}

impl GbaCartridgeLoadMetadata {
    pub fn new(
        header: GbaCartridgeHeader,
        pristine_rom_byte_count: usize,
        visible_rom_byte_count: usize,
    ) -> Self {
        Self {
            header,
            pristine_rom_byte_count,
            visible_rom_byte_count,
        }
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
