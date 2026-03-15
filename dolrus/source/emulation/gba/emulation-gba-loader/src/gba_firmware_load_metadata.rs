use emulation_gba_firmware::GbaFirmwareImageKind;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaFirmwareLoadMetadata {
    bios_checksum: u32,
    image_kind: GbaFirmwareImageKind,
}

impl GbaFirmwareLoadMetadata {
    pub const fn new(
        bios_checksum: u32,
        image_kind: GbaFirmwareImageKind,
    ) -> Self {
        Self { bios_checksum, image_kind }
    }

    pub const fn bios_checksum(&self) -> u32 {
        self.bios_checksum
    }

    pub const fn image_kind(&self) -> GbaFirmwareImageKind {
        self.image_kind
    }
}
