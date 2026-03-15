const GBA_MOSAIC_BACKGROUND_HORIZONTAL_MASK: u16 = 0x000F;
const GBA_MOSAIC_BACKGROUND_VERTICAL_MASK: u16 = 0x00F0;
const GBA_MOSAIC_OBJECT_HORIZONTAL_MASK: u16 = 0x0F00;
const GBA_MOSAIC_OBJECT_VERTICAL_MASK: u16 = 0xF000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMosaicControl {
    raw_value: u16,
}

impl GbaMosaicControl {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn background_horizontal_size(self) -> u8 {
        (self.raw_value & GBA_MOSAIC_BACKGROUND_HORIZONTAL_MASK) as u8
    }

    pub const fn background_vertical_size(self) -> u8 {
        ((self.raw_value & GBA_MOSAIC_BACKGROUND_VERTICAL_MASK) >> 4) as u8
    }

    pub const fn object_horizontal_size(self) -> u8 {
        ((self.raw_value & GBA_MOSAIC_OBJECT_HORIZONTAL_MASK) >> 8) as u8
    }

    pub const fn object_vertical_size(self) -> u8 {
        ((self.raw_value & GBA_MOSAIC_OBJECT_VERTICAL_MASK) >> 12) as u8
    }

    pub const fn background_horizontal_span(self) -> u8 {
        self.background_horizontal_size() + 1
    }

    pub const fn background_vertical_span(self) -> u8 {
        self.background_vertical_size() + 1
    }

    pub const fn object_horizontal_span(self) -> u8 {
        self.object_horizontal_size() + 1
    }

    pub const fn object_vertical_span(self) -> u8 {
        self.object_vertical_size() + 1
    }
}

impl From<u16> for GbaMosaicControl {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}

#[cfg(test)]
mod tests {
    use super::GbaMosaicControl;

    #[test]
    fn decodes_mosaic_sizes_and_effective_spans() {
        let mosaic_control = GbaMosaicControl::new(0x3210);

        assert_eq!(mosaic_control.raw_value(), 0x3210);
        assert_eq!(mosaic_control.background_horizontal_size(), 0);
        assert_eq!(mosaic_control.background_vertical_size(), 1);
        assert_eq!(mosaic_control.object_horizontal_size(), 2);
        assert_eq!(mosaic_control.object_vertical_size(), 3);
        assert_eq!(mosaic_control.background_horizontal_span(), 1);
        assert_eq!(mosaic_control.background_vertical_span(), 2);
        assert_eq!(mosaic_control.object_horizontal_span(), 3);
        assert_eq!(mosaic_control.object_vertical_span(), 4);
    }
}
