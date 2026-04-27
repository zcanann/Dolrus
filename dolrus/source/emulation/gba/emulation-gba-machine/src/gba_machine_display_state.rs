use emulation_gba_io::GbaBlendEffect;
use emulation_gba_ppu::{GbaPpuBitmapDirectScanlineMissReason, GbaPpuBitmapDirectScanlinePath};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineDisplayState {
    display_control_raw_value: u16,
    display_status_raw_value: u16,
    vertical_count: u16,
    backdrop_color_raw_value: u16,
    display_mode: u8,
    frame_select: bool,
    forced_blank: bool,
    blend_effect: GbaBlendEffect,
    background_0_enabled: bool,
    background_1_enabled: bool,
    background_2_enabled: bool,
    background_3_enabled: bool,
    objects_enabled: bool,
    window_0_enabled: bool,
    window_1_enabled: bool,
    object_window_enabled: bool,
    bitmap_direct_scanline_path: GbaPpuBitmapDirectScanlinePath,
}

impl GbaMachineDisplayState {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        display_control_raw_value: u16,
        display_status_raw_value: u16,
        vertical_count: u16,
        backdrop_color_raw_value: u16,
        display_mode: u8,
        frame_select: bool,
        forced_blank: bool,
        blend_effect: GbaBlendEffect,
        background_0_enabled: bool,
        background_1_enabled: bool,
        background_2_enabled: bool,
        background_3_enabled: bool,
        objects_enabled: bool,
        window_0_enabled: bool,
        window_1_enabled: bool,
        object_window_enabled: bool,
        bitmap_direct_scanline_path: GbaPpuBitmapDirectScanlinePath,
    ) -> Self {
        Self {
            display_control_raw_value,
            display_status_raw_value,
            vertical_count,
            backdrop_color_raw_value,
            display_mode,
            frame_select,
            forced_blank,
            blend_effect,
            background_0_enabled,
            background_1_enabled,
            background_2_enabled,
            background_3_enabled,
            objects_enabled,
            window_0_enabled,
            window_1_enabled,
            object_window_enabled,
            bitmap_direct_scanline_path,
        }
    }

    pub const fn display_control_raw_value(self) -> u16 {
        self.display_control_raw_value
    }

    pub const fn display_status_raw_value(self) -> u16 {
        self.display_status_raw_value
    }

    pub const fn vertical_count(self) -> u16 {
        self.vertical_count
    }

    pub const fn backdrop_color_raw_value(self) -> u16 {
        self.backdrop_color_raw_value
    }

    pub const fn display_mode(self) -> u8 {
        self.display_mode
    }

    pub const fn frame_select(self) -> bool {
        self.frame_select
    }

    pub const fn forced_blank(self) -> bool {
        self.forced_blank
    }

    pub const fn blend_effect(self) -> GbaBlendEffect {
        self.blend_effect
    }

    pub const fn blend_effect_active(self) -> bool {
        !matches!(self.blend_effect, GbaBlendEffect::None)
    }

    pub const fn blend_effect_label(self) -> &'static str {
        match self.blend_effect {
            GbaBlendEffect::None => "none",
            GbaBlendEffect::Alpha => "alpha",
            GbaBlendEffect::Brighten => "brighten",
            GbaBlendEffect::Darken => "darken",
        }
    }

    pub const fn background_0_enabled(self) -> bool {
        self.background_0_enabled
    }

    pub const fn background_1_enabled(self) -> bool {
        self.background_1_enabled
    }

    pub const fn background_2_enabled(self) -> bool {
        self.background_2_enabled
    }

    pub const fn background_3_enabled(self) -> bool {
        self.background_3_enabled
    }

    pub const fn objects_enabled(self) -> bool {
        self.objects_enabled
    }

    pub const fn window_0_enabled(self) -> bool {
        self.window_0_enabled
    }

    pub const fn window_1_enabled(self) -> bool {
        self.window_1_enabled
    }

    pub const fn object_window_enabled(self) -> bool {
        self.object_window_enabled
    }

    pub const fn bitmap_direct_scanline_path(self) -> GbaPpuBitmapDirectScanlinePath {
        self.bitmap_direct_scanline_path
    }

    pub const fn bitmap_direct_scanline_path_is_hit(self) -> bool {
        self.bitmap_direct_scanline_path.is_hit()
    }

    pub const fn bitmap_direct_scanline_miss_reason(self) -> Option<GbaPpuBitmapDirectScanlineMissReason> {
        self.bitmap_direct_scanline_path.miss_reason()
    }

    pub const fn bitmap_direct_scanline_path_label(self) -> &'static str {
        match self.bitmap_direct_scanline_path {
            GbaPpuBitmapDirectScanlinePath::Mode3 { .. } => "mode3",
            GbaPpuBitmapDirectScanlinePath::Mode4 { .. } => "mode4",
            GbaPpuBitmapDirectScanlinePath::Mode5 { .. } => "mode5",
            GbaPpuBitmapDirectScanlinePath::Miss(_) => "miss",
        }
    }

    pub const fn bitmap_direct_scanline_miss_reason_label(self) -> Option<&'static str> {
        match self.bitmap_direct_scanline_miss_reason() {
            Some(GbaPpuBitmapDirectScanlineMissReason::UnsupportedDisplayMode) => Some("unsupported_display_mode"),
            Some(GbaPpuBitmapDirectScanlineMissReason::Background2Disabled) => Some("background2_disabled"),
            Some(GbaPpuBitmapDirectScanlineMissReason::WindowEnabled) => Some("window_enabled"),
            Some(GbaPpuBitmapDirectScanlineMissReason::BlendingEnabled) => Some("blending_enabled"),
            Some(GbaPpuBitmapDirectScanlineMissReason::BackgroundMosaicEnabled) => Some("background_mosaic_enabled"),
            Some(GbaPpuBitmapDirectScanlineMissReason::AffineTransformUnsupported) => Some("affine_transform_unsupported"),
            Some(GbaPpuBitmapDirectScanlineMissReason::SubpixelSourceOrigin) => Some("subpixel_source_origin"),
            None => None,
        }
    }
}
