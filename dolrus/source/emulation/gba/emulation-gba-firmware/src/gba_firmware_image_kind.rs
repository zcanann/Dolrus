#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaFirmwareImageKind {
    OfficialGbaBios,
    OfficialNintendoDsBios,
    KnownBrokenDebugBios,
    Unknown,
}

impl GbaFirmwareImageKind {
    pub const fn from_checksum(checksum: u32) -> Self {
        match checksum {
            crate::GBA_OFFICIAL_BIOS_CHECKSUM => Self::OfficialGbaBios,
            crate::GBA_DS_BIOS_CHECKSUM => Self::OfficialNintendoDsBios,
            crate::GBA_DEBUG_BIOS_CHECKSUM => Self::KnownBrokenDebugBios,
            _ => Self::Unknown,
        }
    }
}
