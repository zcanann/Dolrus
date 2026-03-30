#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaCartridgeSaveType {
    Eeprom,
    Flash512,
    Flash1M,
    Sram,
}

impl GbaCartridgeSaveType {
    pub(crate) const fn from_save_byte_count(save_byte_count: usize) -> Option<Self> {
        match save_byte_count {
            0x0000_0200 | 0x0000_2000 => Some(Self::Eeprom),
            0x0001_0000 => Some(Self::Flash512),
            0x0002_0000 => Some(Self::Flash1M),
            0x0000_8000 => Some(Self::Sram),
            _ => None,
        }
    }

    pub(crate) const fn can_load_save_type(
        self,
        loaded_save_type: Self,
    ) -> bool {
        match (self, loaded_save_type) {
            (Self::Eeprom, Self::Eeprom)
            | (Self::Flash512, Self::Flash512)
            | (Self::Flash512, Self::Flash1M)
            | (Self::Flash1M, Self::Flash1M)
            | (Self::Sram, Self::Sram) => true,
            _ => false,
        }
    }
}
