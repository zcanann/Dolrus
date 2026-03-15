use crate::{
    GBA_IO_REGISTER_WIN0H_OFFSET, GBA_IO_REGISTER_WIN0V_OFFSET, GBA_IO_REGISTER_WIN1H_OFFSET, GBA_IO_REGISTER_WIN1V_OFFSET, GBA_IO_REGISTER_WININ_OFFSET,
    GBA_IO_REGISTER_WINOUT_OFFSET, GbaBackgroundId,
};

const GBA_WINDOW_CONTROL_BACKGROUND_0_ENABLE_MASK: u8 = 0x01;
const GBA_WINDOW_CONTROL_BACKGROUND_1_ENABLE_MASK: u8 = 0x02;
const GBA_WINDOW_CONTROL_BACKGROUND_2_ENABLE_MASK: u8 = 0x04;
const GBA_WINDOW_CONTROL_BACKGROUND_3_ENABLE_MASK: u8 = 0x08;
const GBA_WINDOW_CONTROL_OBJECT_ENABLE_MASK: u8 = 0x10;
const GBA_WINDOW_CONTROL_COLOR_EFFECT_ENABLE_MASK: u8 = 0x20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaWindowId {
    Window0,
    Window1,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaWindowAxis {
    Horizontal,
    Vertical,
}

impl GbaWindowId {
    pub const fn bounds_register_offset(
        self,
        axis: GbaWindowAxis,
    ) -> u16 {
        match (self, axis) {
            (Self::Window0, GbaWindowAxis::Horizontal) => GBA_IO_REGISTER_WIN0H_OFFSET,
            (Self::Window0, GbaWindowAxis::Vertical) => GBA_IO_REGISTER_WIN0V_OFFSET,
            (Self::Window1, GbaWindowAxis::Horizontal) => GBA_IO_REGISTER_WIN1H_OFFSET,
            (Self::Window1, GbaWindowAxis::Vertical) => GBA_IO_REGISTER_WIN1V_OFFSET,
        }
    }

    pub const fn from_bounds_register_offset(register_offset: u16) -> Option<(Self, GbaWindowAxis)> {
        match register_offset {
            GBA_IO_REGISTER_WIN0H_OFFSET => Some((Self::Window0, GbaWindowAxis::Horizontal)),
            GBA_IO_REGISTER_WIN0V_OFFSET => Some((Self::Window0, GbaWindowAxis::Vertical)),
            GBA_IO_REGISTER_WIN1H_OFFSET => Some((Self::Window1, GbaWindowAxis::Horizontal)),
            GBA_IO_REGISTER_WIN1V_OFFSET => Some((Self::Window1, GbaWindowAxis::Vertical)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaWindowBounds {
    raw_value: u16,
}

impl GbaWindowBounds {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn start_coordinate(self) -> u8 {
        (self.raw_value >> 8) as u8
    }

    pub const fn end_coordinate(self) -> u8 {
        self.raw_value as u8
    }
}

impl From<u16> for GbaWindowBounds {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaWindowControlRegion {
    Window0,
    Window1,
    OutsideWindow,
    ObjectWindow,
}

impl GbaWindowControlRegion {
    pub const fn register_offset(self) -> u16 {
        match self {
            Self::Window0 | Self::Window1 => GBA_IO_REGISTER_WININ_OFFSET,
            Self::OutsideWindow | Self::ObjectWindow => GBA_IO_REGISTER_WINOUT_OFFSET,
        }
    }

    pub const fn bit_shift(self) -> u8 {
        match self {
            Self::Window0 | Self::OutsideWindow => 0,
            Self::Window1 | Self::ObjectWindow => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaWindowControl {
    raw_value: u8,
}

impl GbaWindowControl {
    pub const fn new(raw_value: u8) -> Self {
        Self { raw_value }
    }

    pub const fn raw_value(self) -> u8 {
        self.raw_value
    }

    pub const fn background_0_enabled(self) -> bool {
        (self.raw_value & GBA_WINDOW_CONTROL_BACKGROUND_0_ENABLE_MASK) != 0
    }

    pub const fn background_1_enabled(self) -> bool {
        (self.raw_value & GBA_WINDOW_CONTROL_BACKGROUND_1_ENABLE_MASK) != 0
    }

    pub const fn background_2_enabled(self) -> bool {
        (self.raw_value & GBA_WINDOW_CONTROL_BACKGROUND_2_ENABLE_MASK) != 0
    }

    pub const fn background_3_enabled(self) -> bool {
        (self.raw_value & GBA_WINDOW_CONTROL_BACKGROUND_3_ENABLE_MASK) != 0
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
        (self.raw_value & GBA_WINDOW_CONTROL_OBJECT_ENABLE_MASK) != 0
    }

    pub const fn color_effects_enabled(self) -> bool {
        (self.raw_value & GBA_WINDOW_CONTROL_COLOR_EFFECT_ENABLE_MASK) != 0
    }
}

impl From<u8> for GbaWindowControl {
    fn from(raw_value: u8) -> Self {
        Self::new(raw_value)
    }
}

#[cfg(test)]
mod tests {
    use super::{GbaWindowAxis, GbaWindowBounds, GbaWindowControl, GbaWindowControlRegion, GbaWindowId};
    use crate::{
        GBA_IO_REGISTER_WIN0H_OFFSET, GBA_IO_REGISTER_WIN0V_OFFSET, GBA_IO_REGISTER_WIN1H_OFFSET, GBA_IO_REGISTER_WIN1V_OFFSET, GBA_IO_REGISTER_WININ_OFFSET,
        GBA_IO_REGISTER_WINOUT_OFFSET, GbaBackgroundId,
    };

    #[test]
    fn maps_window_bound_registers_across_axes() {
        assert_eq!(
            GbaWindowId::Window0.bounds_register_offset(GbaWindowAxis::Horizontal),
            GBA_IO_REGISTER_WIN0H_OFFSET
        );
        assert_eq!(
            GbaWindowId::Window0.bounds_register_offset(GbaWindowAxis::Vertical),
            GBA_IO_REGISTER_WIN0V_OFFSET
        );
        assert_eq!(
            GbaWindowId::Window1.bounds_register_offset(GbaWindowAxis::Horizontal),
            GBA_IO_REGISTER_WIN1H_OFFSET
        );
        assert_eq!(
            GbaWindowId::Window1.bounds_register_offset(GbaWindowAxis::Vertical),
            GBA_IO_REGISTER_WIN1V_OFFSET
        );
        assert_eq!(
            GbaWindowId::from_bounds_register_offset(GBA_IO_REGISTER_WIN0H_OFFSET),
            Some((GbaWindowId::Window0, GbaWindowAxis::Horizontal))
        );
        assert_eq!(
            GbaWindowId::from_bounds_register_offset(GBA_IO_REGISTER_WIN1V_OFFSET),
            Some((GbaWindowId::Window1, GbaWindowAxis::Vertical))
        );
        assert_eq!(GbaWindowId::from_bounds_register_offset(GBA_IO_REGISTER_WININ_OFFSET), None);
    }

    #[test]
    fn maps_window_control_regions_to_their_register_bytes() {
        assert_eq!(GbaWindowControlRegion::Window0.register_offset(), GBA_IO_REGISTER_WININ_OFFSET);
        assert_eq!(GbaWindowControlRegion::Window0.bit_shift(), 0);
        assert_eq!(GbaWindowControlRegion::Window1.register_offset(), GBA_IO_REGISTER_WININ_OFFSET);
        assert_eq!(GbaWindowControlRegion::Window1.bit_shift(), 8);
        assert_eq!(GbaWindowControlRegion::OutsideWindow.register_offset(), GBA_IO_REGISTER_WINOUT_OFFSET);
        assert_eq!(GbaWindowControlRegion::OutsideWindow.bit_shift(), 0);
        assert_eq!(GbaWindowControlRegion::ObjectWindow.register_offset(), GBA_IO_REGISTER_WINOUT_OFFSET);
        assert_eq!(GbaWindowControlRegion::ObjectWindow.bit_shift(), 8);
    }

    #[test]
    fn decodes_window_bounds_and_visible_layer_bits_needed_by_future_ppu_work() {
        let window_bounds = GbaWindowBounds::new(0xAB34);
        let window_control = GbaWindowControl::new(0x39);

        assert_eq!(window_bounds.raw_value(), 0xAB34);
        assert_eq!(window_bounds.start_coordinate(), 0xAB);
        assert_eq!(window_bounds.end_coordinate(), 0x34);

        assert_eq!(window_control.raw_value(), 0x39);
        assert!(window_control.background_0_enabled());
        assert!(!window_control.background_1_enabled());
        assert!(!window_control.background_2_enabled());
        assert!(window_control.background_3_enabled());
        assert!(window_control.background_enabled(GbaBackgroundId::Background3));
        assert!(window_control.objects_enabled());
        assert!(window_control.color_effects_enabled());
    }
}
