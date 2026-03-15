use crate::{
    GBA_IO_REGISTER_BG0HOFS_OFFSET, GBA_IO_REGISTER_BG0VOFS_OFFSET, GBA_IO_REGISTER_BG1HOFS_OFFSET, GBA_IO_REGISTER_BG1VOFS_OFFSET,
    GBA_IO_REGISTER_BG2HOFS_OFFSET, GBA_IO_REGISTER_BG2VOFS_OFFSET, GBA_IO_REGISTER_BG3HOFS_OFFSET, GBA_IO_REGISTER_BG3VOFS_OFFSET, GbaBackgroundId,
};

const GBA_BACKGROUND_OFFSET_MASK: u16 = 0x01FF;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaBackgroundOffsetAxis {
    Horizontal,
    Vertical,
}

impl GbaBackgroundId {
    pub const fn offset_register_offset(
        self,
        axis: GbaBackgroundOffsetAxis,
    ) -> u16 {
        match (self, axis) {
            (Self::Background0, GbaBackgroundOffsetAxis::Horizontal) => GBA_IO_REGISTER_BG0HOFS_OFFSET,
            (Self::Background0, GbaBackgroundOffsetAxis::Vertical) => GBA_IO_REGISTER_BG0VOFS_OFFSET,
            (Self::Background1, GbaBackgroundOffsetAxis::Horizontal) => GBA_IO_REGISTER_BG1HOFS_OFFSET,
            (Self::Background1, GbaBackgroundOffsetAxis::Vertical) => GBA_IO_REGISTER_BG1VOFS_OFFSET,
            (Self::Background2, GbaBackgroundOffsetAxis::Horizontal) => GBA_IO_REGISTER_BG2HOFS_OFFSET,
            (Self::Background2, GbaBackgroundOffsetAxis::Vertical) => GBA_IO_REGISTER_BG2VOFS_OFFSET,
            (Self::Background3, GbaBackgroundOffsetAxis::Horizontal) => GBA_IO_REGISTER_BG3HOFS_OFFSET,
            (Self::Background3, GbaBackgroundOffsetAxis::Vertical) => GBA_IO_REGISTER_BG3VOFS_OFFSET,
        }
    }

    pub const fn from_offset_register_offset(register_offset: u16) -> Option<(Self, GbaBackgroundOffsetAxis)> {
        match register_offset {
            GBA_IO_REGISTER_BG0HOFS_OFFSET => Some((Self::Background0, GbaBackgroundOffsetAxis::Horizontal)),
            GBA_IO_REGISTER_BG0VOFS_OFFSET => Some((Self::Background0, GbaBackgroundOffsetAxis::Vertical)),
            GBA_IO_REGISTER_BG1HOFS_OFFSET => Some((Self::Background1, GbaBackgroundOffsetAxis::Horizontal)),
            GBA_IO_REGISTER_BG1VOFS_OFFSET => Some((Self::Background1, GbaBackgroundOffsetAxis::Vertical)),
            GBA_IO_REGISTER_BG2HOFS_OFFSET => Some((Self::Background2, GbaBackgroundOffsetAxis::Horizontal)),
            GBA_IO_REGISTER_BG2VOFS_OFFSET => Some((Self::Background2, GbaBackgroundOffsetAxis::Vertical)),
            GBA_IO_REGISTER_BG3HOFS_OFFSET => Some((Self::Background3, GbaBackgroundOffsetAxis::Horizontal)),
            GBA_IO_REGISTER_BG3VOFS_OFFSET => Some((Self::Background3, GbaBackgroundOffsetAxis::Vertical)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaBackgroundOffset {
    raw_value: u16,
}

impl GbaBackgroundOffset {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn pixel_offset(self) -> u16 {
        self.raw_value & GBA_BACKGROUND_OFFSET_MASK
    }
}

impl From<u16> for GbaBackgroundOffset {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}

#[cfg(test)]
mod tests {
    use super::{GbaBackgroundId, GbaBackgroundOffset, GbaBackgroundOffsetAxis};
    use crate::{GBA_IO_REGISTER_BG0HOFS_OFFSET, GBA_IO_REGISTER_BG0VOFS_OFFSET, GBA_IO_REGISTER_BG3HOFS_OFFSET, GBA_IO_REGISTER_BG3VOFS_OFFSET};

    #[test]
    fn maps_background_offset_registers_across_axes() {
        assert_eq!(
            GbaBackgroundId::Background0.offset_register_offset(GbaBackgroundOffsetAxis::Horizontal),
            GBA_IO_REGISTER_BG0HOFS_OFFSET
        );
        assert_eq!(
            GbaBackgroundId::Background0.offset_register_offset(GbaBackgroundOffsetAxis::Vertical),
            GBA_IO_REGISTER_BG0VOFS_OFFSET
        );
        assert_eq!(
            GbaBackgroundId::Background3.offset_register_offset(GbaBackgroundOffsetAxis::Horizontal),
            GBA_IO_REGISTER_BG3HOFS_OFFSET
        );
        assert_eq!(
            GbaBackgroundId::Background3.offset_register_offset(GbaBackgroundOffsetAxis::Vertical),
            GBA_IO_REGISTER_BG3VOFS_OFFSET
        );
        assert_eq!(
            GbaBackgroundId::from_offset_register_offset(GBA_IO_REGISTER_BG0HOFS_OFFSET),
            Some((GbaBackgroundId::Background0, GbaBackgroundOffsetAxis::Horizontal))
        );
        assert_eq!(
            GbaBackgroundId::from_offset_register_offset(GBA_IO_REGISTER_BG3VOFS_OFFSET),
            Some((GbaBackgroundId::Background3, GbaBackgroundOffsetAxis::Vertical))
        );
        assert_eq!(GbaBackgroundId::from_offset_register_offset(0x002E), None);
    }

    #[test]
    fn decodes_the_visible_nine_bit_scroll_offset() {
        let background_offset = GbaBackgroundOffset::new(0xABCD);

        assert_eq!(background_offset.raw_value(), 0xABCD);
        assert_eq!(background_offset.pixel_offset(), 0x01CD);
    }
}
