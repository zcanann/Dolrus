use emulation_gba_io::{
    GBA_BACKGROUND_COUNT, GbaAffineBackgroundId, GbaAffineBackgroundParameter, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis,
    GbaAffineBackgroundReferencePoint, GbaBackgroundControl, GbaBackgroundId, GbaBackgroundOffset, GbaBackgroundOffsetAxis, GbaBlendAlphaCoefficients,
    GbaBlendControl, GbaBrightnessCoefficient, GbaDisplayControl, GbaIoRegisterBank, GbaMosaicControl, GbaWindowBounds, GbaWindowControl,
    GbaWindowControlRegion, GbaWindowId,
};

use crate::gba_ppu_affine_background_state::GbaPpuAffineBackgroundState;

const GBA_PPU_DEFAULT_WINDOW_CONTROL_RAW_VALUE: u8 = 0x3F;
const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: u8 = 240;
const GBA_PPU_DEFAULT_BACKGROUND_CONTROL: GbaBackgroundControl = GbaBackgroundControl::new(0);
const GBA_PPU_DEFAULT_BACKGROUND_OFFSET: GbaBackgroundOffset = GbaBackgroundOffset::new(0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuPreparedAffineBackground {
    pa: GbaAffineBackgroundParameter,
    pb: GbaAffineBackgroundParameter,
    pc: GbaAffineBackgroundParameter,
    pd: GbaAffineBackgroundParameter,
    x_reference: GbaAffineBackgroundReferencePoint,
    y_reference: GbaAffineBackgroundReferencePoint,
    current_x_reference: GbaAffineBackgroundReferencePoint,
    current_y_reference: GbaAffineBackgroundReferencePoint,
}

impl GbaPpuPreparedAffineBackground {
    fn from_register_bank(
        register_bank: &GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
        affine_background_state: GbaPpuAffineBackgroundState,
    ) -> Self {
        Self {
            pa: register_bank.affine_background_parameter_register(background_id, GbaAffineBackgroundParameterComponent::Pa),
            pb: register_bank.affine_background_parameter_register(background_id, GbaAffineBackgroundParameterComponent::Pb),
            pc: register_bank.affine_background_parameter_register(background_id, GbaAffineBackgroundParameterComponent::Pc),
            pd: register_bank.affine_background_parameter_register(background_id, GbaAffineBackgroundParameterComponent::Pd),
            x_reference: register_bank.affine_background_reference_register(background_id, GbaAffineBackgroundReferenceAxis::X),
            y_reference: register_bank.affine_background_reference_register(background_id, GbaAffineBackgroundReferenceAxis::Y),
            current_x_reference: affine_background_state.current_reference(GbaAffineBackgroundReferenceAxis::X),
            current_y_reference: affine_background_state.current_reference(GbaAffineBackgroundReferenceAxis::Y),
        }
    }

    pub fn parameter(
        self,
        component: GbaAffineBackgroundParameterComponent,
    ) -> GbaAffineBackgroundParameter {
        match component {
            GbaAffineBackgroundParameterComponent::Pa => self.pa,
            GbaAffineBackgroundParameterComponent::Pb => self.pb,
            GbaAffineBackgroundParameterComponent::Pc => self.pc,
            GbaAffineBackgroundParameterComponent::Pd => self.pd,
        }
    }

    pub fn reference(
        self,
        axis: GbaAffineBackgroundReferenceAxis,
    ) -> GbaAffineBackgroundReferencePoint {
        match axis {
            GbaAffineBackgroundReferenceAxis::X => self.x_reference,
            GbaAffineBackgroundReferenceAxis::Y => self.y_reference,
        }
    }

    pub fn current_reference(
        self,
        axis: GbaAffineBackgroundReferenceAxis,
    ) -> GbaAffineBackgroundReferencePoint {
        match axis {
            GbaAffineBackgroundReferenceAxis::X => self.current_x_reference,
            GbaAffineBackgroundReferenceAxis::Y => self.current_y_reference,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuWindowHorizontalRange {
    start_pixel: u8,
    end_pixel: u8,
    wraps: bool,
}

impl GbaPpuWindowHorizontalRange {
    fn from_bounds(bounds: GbaWindowBounds) -> Self {
        let mut start_pixel = bounds.start_coordinate();
        let mut end_pixel = bounds.end_coordinate();

        if start_pixel > GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT && start_pixel > end_pixel {
            start_pixel = 0;
        }

        if end_pixel > GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            end_pixel = GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT;
            if start_pixel > GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT {
                start_pixel = GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT;
            }
        }

        Self {
            start_pixel,
            end_pixel,
            wraps: end_pixel < start_pixel,
        }
    }

    pub const fn start_pixel(self) -> u8 {
        self.start_pixel
    }

    pub const fn end_pixel(self) -> u8 {
        self.end_pixel
    }

    pub const fn wraps(self) -> bool {
        self.wraps
    }

    pub const fn spans_any_pixel(self) -> bool {
        self.start_pixel != self.end_pixel
    }

    pub fn contains_pixel(
        self,
        pixel: u16,
    ) -> bool {
        if pixel >= u16::from(GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT) || !self.spans_any_pixel() {
            return false;
        }

        if self.wraps {
            pixel < u16::from(self.end_pixel) || pixel >= u16::from(self.start_pixel)
        } else {
            pixel >= u16::from(self.start_pixel) && pixel < u16::from(self.end_pixel)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuPreparedWindow {
    display_enabled: bool,
    horizontal_bounds: GbaWindowBounds,
    vertical_bounds: GbaWindowBounds,
    horizontal_range: GbaPpuWindowHorizontalRange,
    control: GbaWindowControl,
    vertical_active: bool,
}

impl GbaPpuPreparedWindow {
    fn new(
        display_enabled: bool,
        horizontal_bounds: GbaWindowBounds,
        vertical_bounds: GbaWindowBounds,
        control: GbaWindowControl,
        scanline: u16,
    ) -> Self {
        Self {
            display_enabled,
            horizontal_bounds,
            vertical_bounds,
            horizontal_range: GbaPpuWindowHorizontalRange::from_bounds(horizontal_bounds),
            control,
            vertical_active: window_vertical_range_contains_scanline(vertical_bounds, scanline),
        }
    }

    pub const fn display_enabled(self) -> bool {
        self.display_enabled
    }

    pub const fn horizontal_bounds(self) -> GbaWindowBounds {
        self.horizontal_bounds
    }

    pub const fn vertical_bounds(self) -> GbaWindowBounds {
        self.vertical_bounds
    }

    pub const fn horizontal_range(self) -> GbaPpuWindowHorizontalRange {
        self.horizontal_range
    }

    pub const fn control(self) -> GbaWindowControl {
        self.control
    }

    pub const fn vertical_active(self) -> bool {
        self.vertical_active
    }

    pub const fn active_on_scanline(self) -> bool {
        self.display_enabled && self.vertical_active && self.horizontal_range.spans_any_pixel()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlinePreparation {
    scanline: u16,
    display_control: GbaDisplayControl,
    background_rendering_enabled: [bool; GBA_BACKGROUND_COUNT],
    background_controls: [GbaBackgroundControl; GBA_BACKGROUND_COUNT],
    background_horizontal_offsets: [GbaBackgroundOffset; GBA_BACKGROUND_COUNT],
    background_vertical_offsets: [GbaBackgroundOffset; GBA_BACKGROUND_COUNT],
    affine_background_2: GbaPpuPreparedAffineBackground,
    affine_background_3: GbaPpuPreparedAffineBackground,
    object_rendering_enabled: bool,
    window_0: GbaPpuPreparedWindow,
    window_1: GbaPpuPreparedWindow,
    windowing_enabled: bool,
    default_window_control: GbaWindowControl,
    object_window_enabled: bool,
    object_window_control: GbaWindowControl,
    mosaic_control: GbaMosaicControl,
    blend_control: GbaBlendControl,
    blend_alpha_coefficients: GbaBlendAlphaCoefficients,
    brightness_coefficient: GbaBrightnessCoefficient,
}

impl GbaPpuScanlinePreparation {
    pub(crate) fn from_register_bank(
        register_bank: &GbaIoRegisterBank,
        affine_background_2_state: GbaPpuAffineBackgroundState,
        affine_background_3_state: GbaPpuAffineBackgroundState,
    ) -> Self {
        let scanline = register_bank.vertical_count();
        let display_control = register_bank.display_control_register();
        let windowing_enabled = display_control.window_0_enabled() || display_control.window_1_enabled() || display_control.object_window_enabled();
        let mut background_controls = [GBA_PPU_DEFAULT_BACKGROUND_CONTROL; GBA_BACKGROUND_COUNT];
        let mut background_horizontal_offsets = [GBA_PPU_DEFAULT_BACKGROUND_OFFSET; GBA_BACKGROUND_COUNT];
        let mut background_vertical_offsets = [GBA_PPU_DEFAULT_BACKGROUND_OFFSET; GBA_BACKGROUND_COUNT];

        let window_0_control = register_bank.window_control_register(GbaWindowControlRegion::Window0);
        let window_1_control = register_bank.window_control_register(GbaWindowControlRegion::Window1);
        let outside_window_control = register_bank.window_control_register(GbaWindowControlRegion::OutsideWindow);
        let object_window_control = register_bank.window_control_register(GbaWindowControlRegion::ObjectWindow);

        let mut background_rendering_enabled = [false; GBA_BACKGROUND_COUNT];
        for background_id in GbaBackgroundId::ALL {
            background_rendering_enabled[background_id.index()] =
                display_control.background_enabled(background_id) && background_supported_in_display_mode(display_control.display_mode(), background_id);
            background_controls[background_id.index()] = register_bank.background_control_register(background_id);
            background_horizontal_offsets[background_id.index()] = register_bank.background_offset_register(background_id, GbaBackgroundOffsetAxis::Horizontal);
            background_vertical_offsets[background_id.index()] = register_bank.background_offset_register(background_id, GbaBackgroundOffsetAxis::Vertical);
        }

        Self {
            scanline,
            display_control,
            background_rendering_enabled,
            background_controls,
            background_horizontal_offsets,
            background_vertical_offsets,
            affine_background_2: GbaPpuPreparedAffineBackground::from_register_bank(
                register_bank,
                GbaAffineBackgroundId::Background2,
                affine_background_2_state,
            ),
            affine_background_3: GbaPpuPreparedAffineBackground::from_register_bank(
                register_bank,
                GbaAffineBackgroundId::Background3,
                affine_background_3_state,
            ),
            object_rendering_enabled: display_control.objects_enabled(),
            window_0: GbaPpuPreparedWindow::new(
                display_control.window_0_enabled(),
                register_bank.window_bounds_register(GbaWindowId::Window0, emulation_gba_io::GbaWindowAxis::Horizontal),
                register_bank.window_bounds_register(GbaWindowId::Window0, emulation_gba_io::GbaWindowAxis::Vertical),
                window_0_control,
                scanline,
            ),
            window_1: GbaPpuPreparedWindow::new(
                display_control.window_1_enabled(),
                register_bank.window_bounds_register(GbaWindowId::Window1, emulation_gba_io::GbaWindowAxis::Horizontal),
                register_bank.window_bounds_register(GbaWindowId::Window1, emulation_gba_io::GbaWindowAxis::Vertical),
                window_1_control,
                scanline,
            ),
            windowing_enabled,
            default_window_control: if windowing_enabled {
                outside_window_control
            } else {
                GbaWindowControl::new(GBA_PPU_DEFAULT_WINDOW_CONTROL_RAW_VALUE)
            },
            object_window_enabled: display_control.object_window_enabled(),
            object_window_control,
            mosaic_control: register_bank.mosaic_control_register(),
            blend_control: register_bank.blend_control_register(),
            blend_alpha_coefficients: register_bank.blend_alpha_coefficients_register(),
            brightness_coefficient: register_bank.brightness_coefficient_register(),
        }
    }

    pub const fn scanline(self) -> u16 {
        self.scanline
    }

    pub const fn display_control(self) -> GbaDisplayControl {
        self.display_control
    }

    pub fn background_rendering_enabled(
        self,
        background_id: GbaBackgroundId,
    ) -> bool {
        self.background_rendering_enabled[background_id.index()]
    }

    pub fn background_control(
        self,
        background_id: GbaBackgroundId,
    ) -> GbaBackgroundControl {
        self.background_controls[background_id.index()]
    }

    pub fn background_offset(
        self,
        background_id: GbaBackgroundId,
        axis: GbaBackgroundOffsetAxis,
    ) -> GbaBackgroundOffset {
        match axis {
            GbaBackgroundOffsetAxis::Horizontal => self.background_horizontal_offsets[background_id.index()],
            GbaBackgroundOffsetAxis::Vertical => self.background_vertical_offsets[background_id.index()],
        }
    }

    pub fn affine_background(
        self,
        background_id: GbaAffineBackgroundId,
    ) -> GbaPpuPreparedAffineBackground {
        match background_id {
            GbaAffineBackgroundId::Background2 => self.affine_background_2,
            GbaAffineBackgroundId::Background3 => self.affine_background_3,
        }
    }

    pub const fn object_rendering_enabled(self) -> bool {
        self.object_rendering_enabled
    }

    pub const fn windowing_enabled(self) -> bool {
        self.windowing_enabled
    }

    pub const fn object_window_enabled(self) -> bool {
        self.object_window_enabled
    }

    pub fn window(
        self,
        window_id: GbaWindowId,
    ) -> GbaPpuPreparedWindow {
        match window_id {
            GbaWindowId::Window0 => self.window_0,
            GbaWindowId::Window1 => self.window_1,
        }
    }

    pub fn window_control(
        self,
        region: GbaWindowControlRegion,
    ) -> GbaWindowControl {
        match region {
            GbaWindowControlRegion::Window0 => self.window_0.control(),
            GbaWindowControlRegion::Window1 => self.window_1.control(),
            GbaWindowControlRegion::OutsideWindow => self.default_window_control,
            GbaWindowControlRegion::ObjectWindow => self.object_window_control,
        }
    }

    pub const fn default_window_control(self) -> GbaWindowControl {
        self.default_window_control
    }

    pub const fn object_window_control(self) -> GbaWindowControl {
        self.object_window_control
    }

    pub const fn mosaic_control(self) -> GbaMosaicControl {
        self.mosaic_control
    }

    pub const fn blend_control(self) -> GbaBlendControl {
        self.blend_control
    }

    pub const fn blend_alpha_coefficients(self) -> GbaBlendAlphaCoefficients {
        self.blend_alpha_coefficients
    }

    pub const fn brightness_coefficient(self) -> GbaBrightnessCoefficient {
        self.brightness_coefficient
    }
}

const fn background_supported_in_display_mode(
    display_mode: u8,
    background_id: GbaBackgroundId,
) -> bool {
    match display_mode {
        0 => true,
        1 => matches!(
            background_id,
            GbaBackgroundId::Background0 | GbaBackgroundId::Background1 | GbaBackgroundId::Background2
        ),
        2 => matches!(background_id, GbaBackgroundId::Background2 | GbaBackgroundId::Background3),
        3 | 4 | 5 => matches!(background_id, GbaBackgroundId::Background2),
        _ => false,
    }
}

const fn window_vertical_range_contains_scanline(
    bounds: GbaWindowBounds,
    scanline: u16,
) -> bool {
    let start_scanline = bounds.start_coordinate() as u16;
    let end_scanline = bounds.end_coordinate() as u16;

    if start_scanline == end_scanline {
        return false;
    }

    if start_scanline < end_scanline {
        scanline >= start_scanline && scanline < end_scanline
    } else {
        scanline < end_scanline || scanline >= start_scanline
    }
}
