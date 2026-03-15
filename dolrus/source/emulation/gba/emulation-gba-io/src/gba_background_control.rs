use crate::{GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_BG1CNT_OFFSET, GBA_IO_REGISTER_BG2CNT_OFFSET, GBA_IO_REGISTER_BG3CNT_OFFSET};

const GBA_BACKGROUND_CONTROL_PRIORITY_MASK: u16 = 0x0003;
const GBA_BACKGROUND_CONTROL_CHARACTER_BASE_MASK: u16 = 0x000C;
const GBA_BACKGROUND_CONTROL_STEREO_MODE_MASK: u16 = 0x0030;
const GBA_BACKGROUND_CONTROL_MOSAIC_MASK: u16 = 0x0040;
const GBA_BACKGROUND_CONTROL_256_COLOR_MASK: u16 = 0x0080;
const GBA_BACKGROUND_CONTROL_SCREEN_BASE_MASK: u16 = 0x1F00;
const GBA_BACKGROUND_CONTROL_WRAPAROUND_MASK: u16 = 0x2000;
const GBA_BACKGROUND_CONTROL_SCREEN_SIZE_MASK: u16 = 0xC000;
const GBA_BACKGROUND_CHARACTER_BASE_BLOCK_BYTE_COUNT: u32 = 0x4000;
const GBA_BACKGROUND_SCREEN_BASE_BLOCK_BYTE_COUNT: u32 = 0x0800;

pub const GBA_BACKGROUND_COUNT: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaBackgroundId {
    Background0,
    Background1,
    Background2,
    Background3,
}

impl GbaBackgroundId {
    pub const ALL: [Self; GBA_BACKGROUND_COUNT] = [
        Self::Background0,
        Self::Background1,
        Self::Background2,
        Self::Background3,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Background0 => 0,
            Self::Background1 => 1,
            Self::Background2 => 2,
            Self::Background3 => 3,
        }
    }

    pub const fn control_register_mask(self) -> u16 {
        match self {
            Self::Background0 | Self::Background1 => 0xDFFF,
            Self::Background2 | Self::Background3 => 0xFFFF,
        }
    }

    pub const fn control_register_offset(self) -> u16 {
        match self {
            Self::Background0 => GBA_IO_REGISTER_BG0CNT_OFFSET,
            Self::Background1 => GBA_IO_REGISTER_BG1CNT_OFFSET,
            Self::Background2 => GBA_IO_REGISTER_BG2CNT_OFFSET,
            Self::Background3 => GBA_IO_REGISTER_BG3CNT_OFFSET,
        }
    }

    pub const fn from_control_register_offset(register_offset: u16) -> Option<Self> {
        match register_offset {
            GBA_IO_REGISTER_BG0CNT_OFFSET => Some(Self::Background0),
            GBA_IO_REGISTER_BG1CNT_OFFSET => Some(Self::Background1),
            GBA_IO_REGISTER_BG2CNT_OFFSET => Some(Self::Background2),
            GBA_IO_REGISTER_BG3CNT_OFFSET => Some(Self::Background3),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaBackgroundControl {
    raw_value: u16,
}

impl GbaBackgroundControl {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn priority(self) -> u8 {
        (self.raw_value & GBA_BACKGROUND_CONTROL_PRIORITY_MASK) as u8
    }

    pub const fn character_base_block(self) -> u8 {
        ((self.raw_value & GBA_BACKGROUND_CONTROL_CHARACTER_BASE_MASK) >> 2) as u8
    }

    pub const fn character_base_byte_offset(self) -> u32 {
        (self.character_base_block() as u32) * GBA_BACKGROUND_CHARACTER_BASE_BLOCK_BYTE_COUNT
    }

    pub const fn stereo_mode(self) -> u8 {
        ((self.raw_value & GBA_BACKGROUND_CONTROL_STEREO_MODE_MASK) >> 4) as u8
    }

    pub const fn mosaic_enabled(self) -> bool {
        (self.raw_value & GBA_BACKGROUND_CONTROL_MOSAIC_MASK) != 0
    }

    pub const fn uses_256_color_tiles(self) -> bool {
        (self.raw_value & GBA_BACKGROUND_CONTROL_256_COLOR_MASK) != 0
    }

    pub const fn screen_base_block(self) -> u8 {
        ((self.raw_value & GBA_BACKGROUND_CONTROL_SCREEN_BASE_MASK) >> 8) as u8
    }

    pub const fn screen_base_byte_offset(self) -> u32 {
        (self.screen_base_block() as u32) * GBA_BACKGROUND_SCREEN_BASE_BLOCK_BYTE_COUNT
    }

    pub const fn wraparound_enabled(self) -> bool {
        (self.raw_value & GBA_BACKGROUND_CONTROL_WRAPAROUND_MASK) != 0
    }

    pub const fn screen_size(self) -> u8 {
        ((self.raw_value & GBA_BACKGROUND_CONTROL_SCREEN_SIZE_MASK) >> 14) as u8
    }
}

impl From<u16> for GbaBackgroundControl {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}

#[cfg(test)]
mod tests {
    use super::{GbaBackgroundControl, GbaBackgroundId};
    use crate::{GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_BG1CNT_OFFSET, GBA_IO_REGISTER_BG2CNT_OFFSET, GBA_IO_REGISTER_BG3CNT_OFFSET};

    #[test]
    fn maps_background_control_register_offsets_and_masks() {
        assert_eq!(GbaBackgroundId::Background0.index(), 0);
        assert_eq!(GbaBackgroundId::Background0.control_register_offset(), GBA_IO_REGISTER_BG0CNT_OFFSET);
        assert_eq!(GbaBackgroundId::Background0.control_register_mask(), 0xDFFF);
        assert_eq!(GbaBackgroundId::Background1.control_register_offset(), GBA_IO_REGISTER_BG1CNT_OFFSET);
        assert_eq!(GbaBackgroundId::Background1.control_register_mask(), 0xDFFF);
        assert_eq!(GbaBackgroundId::Background2.control_register_offset(), GBA_IO_REGISTER_BG2CNT_OFFSET);
        assert_eq!(GbaBackgroundId::Background2.control_register_mask(), 0xFFFF);
        assert_eq!(GbaBackgroundId::Background3.control_register_offset(), GBA_IO_REGISTER_BG3CNT_OFFSET);
        assert_eq!(GbaBackgroundId::Background3.control_register_mask(), 0xFFFF);
        assert_eq!(
            GbaBackgroundId::from_control_register_offset(GBA_IO_REGISTER_BG2CNT_OFFSET),
            Some(GbaBackgroundId::Background2)
        );
        assert_eq!(GbaBackgroundId::from_control_register_offset(0x0010), None);
    }

    #[test]
    fn decodes_background_control_fields_needed_by_future_ppu_work() {
        let background_control = GbaBackgroundControl::new(0xDFFF);

        assert_eq!(background_control.raw_value(), 0xDFFF);
        assert_eq!(background_control.priority(), 3);
        assert_eq!(background_control.character_base_block(), 3);
        assert_eq!(background_control.character_base_byte_offset(), 0xC000);
        assert_eq!(background_control.stereo_mode(), 3);
        assert!(background_control.mosaic_enabled());
        assert!(background_control.uses_256_color_tiles());
        assert_eq!(background_control.screen_base_block(), 31);
        assert_eq!(background_control.screen_base_byte_offset(), 0xF800);
        assert!(!background_control.wraparound_enabled());
        assert_eq!(background_control.screen_size(), 3);
    }
}
