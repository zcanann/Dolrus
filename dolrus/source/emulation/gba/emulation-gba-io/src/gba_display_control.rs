use crate::GbaBackgroundId;

const GBA_DISPLAY_CONTROL_MODE_MASK: u16 = 0x0007;
const GBA_DISPLAY_CONTROL_CGB_MODE_MASK: u16 = 0x0008;
const GBA_DISPLAY_CONTROL_FRAME_SELECT_MASK: u16 = 0x0010;
const GBA_DISPLAY_CONTROL_HBLANK_INTERVAL_FREE_MASK: u16 = 0x0020;
const GBA_DISPLAY_CONTROL_OBJECT_CHARACTER_MAPPING_MASK: u16 = 0x0040;
const GBA_DISPLAY_CONTROL_FORCED_BLANK_MASK: u16 = 0x0080;
const GBA_DISPLAY_CONTROL_BACKGROUND_0_ENABLE_MASK: u16 = 0x0100;
const GBA_DISPLAY_CONTROL_BACKGROUND_1_ENABLE_MASK: u16 = 0x0200;
const GBA_DISPLAY_CONTROL_BACKGROUND_2_ENABLE_MASK: u16 = 0x0400;
const GBA_DISPLAY_CONTROL_BACKGROUND_3_ENABLE_MASK: u16 = 0x0800;
const GBA_DISPLAY_CONTROL_OBJECT_ENABLE_MASK: u16 = 0x1000;
const GBA_DISPLAY_CONTROL_WINDOW_0_ENABLE_MASK: u16 = 0x2000;
const GBA_DISPLAY_CONTROL_WINDOW_1_ENABLE_MASK: u16 = 0x4000;
const GBA_DISPLAY_CONTROL_OBJECT_WINDOW_ENABLE_MASK: u16 = 0x8000;
const GBA_DISPLAY_CONTROL_BITMAP_MODE_START: u8 = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaDisplayControl {
    raw_value: u16,
}

impl GbaDisplayControl {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn display_mode(self) -> u8 {
        (self.raw_value & GBA_DISPLAY_CONTROL_MODE_MASK) as u8
    }

    pub const fn cgb_mode_requested(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_CGB_MODE_MASK) != 0
    }

    pub const fn frame_select(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_FRAME_SELECT_MASK) != 0
    }

    pub const fn hblank_interval_free(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_HBLANK_INTERVAL_FREE_MASK) != 0
    }

    pub const fn objects_use_one_dimensional_character_mapping(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_OBJECT_CHARACTER_MAPPING_MASK) != 0
    }

    pub const fn forced_blank(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_FORCED_BLANK_MASK) != 0
    }

    pub const fn background_0_enabled(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_BACKGROUND_0_ENABLE_MASK) != 0
    }

    pub const fn background_1_enabled(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_BACKGROUND_1_ENABLE_MASK) != 0
    }

    pub const fn background_2_enabled(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_BACKGROUND_2_ENABLE_MASK) != 0
    }

    pub const fn background_3_enabled(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_BACKGROUND_3_ENABLE_MASK) != 0
    }

    pub const fn background_enabled(
        self,
        background_id: GbaBackgroundId,
    ) -> bool {
        match background_id {
            GbaBackgroundId::Background0 => self.background_0_enabled(),
            GbaBackgroundId::Background1 => self.background_1_enabled(),
            GbaBackgroundId::Background2 => self.background_2_enabled(),
            GbaBackgroundId::Background3 => self.background_3_enabled(),
        }
    }

    pub const fn objects_enabled(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_OBJECT_ENABLE_MASK) != 0
    }

    pub const fn window_0_enabled(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_WINDOW_0_ENABLE_MASK) != 0
    }

    pub const fn window_1_enabled(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_WINDOW_1_ENABLE_MASK) != 0
    }

    pub const fn object_window_enabled(self) -> bool {
        (self.raw_value & GBA_DISPLAY_CONTROL_OBJECT_WINDOW_ENABLE_MASK) != 0
    }

    pub const fn is_bitmap_mode(self) -> bool {
        self.display_mode() >= GBA_DISPLAY_CONTROL_BITMAP_MODE_START
    }
}

impl From<u16> for GbaDisplayControl {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}

#[cfg(test)]
mod tests {
    use crate::GbaBackgroundId;

    use super::GbaDisplayControl;

    #[test]
    fn decodes_display_control_flags_needed_by_memory_and_ppu_work() {
        let display_control = GbaDisplayControl::new(0xD5DD);

        assert_eq!(display_control.raw_value(), 0xD5DD);
        assert_eq!(display_control.display_mode(), 5);
        assert!(display_control.cgb_mode_requested());
        assert!(display_control.frame_select());
        assert!(!display_control.hblank_interval_free());
        assert!(display_control.objects_use_one_dimensional_character_mapping());
        assert!(display_control.forced_blank());
        assert!(display_control.background_0_enabled());
        assert!(!display_control.background_1_enabled());
        assert!(display_control.background_2_enabled());
        assert!(!display_control.background_3_enabled());
        assert!(display_control.background_enabled(GbaBackgroundId::Background0));
        assert!(!display_control.background_enabled(GbaBackgroundId::Background1));
        assert!(display_control.background_enabled(GbaBackgroundId::Background2));
        assert!(!display_control.background_enabled(GbaBackgroundId::Background3));
        assert!(display_control.objects_enabled());
        assert!(!display_control.window_0_enabled());
        assert!(display_control.window_1_enabled());
        assert!(display_control.object_window_enabled());
        assert!(display_control.is_bitmap_mode());
    }

    #[test]
    fn recognizes_the_bitmap_mode_boundary() {
        assert!(!GbaDisplayControl::new(0x0002).is_bitmap_mode());
        assert!(GbaDisplayControl::new(0x0003).is_bitmap_mode());
    }
}
