use emulation_gba_io::{GBA_BACKGROUND_COUNT, GbaBackgroundId, GbaColorEffectTarget, GbaIoRegisterBank, GbaWindowControl, GbaWindowControlRegion};

use crate::{GbaPpuScanlinePreparation, GbaPpuScanlineWindowSegment};

const GBA_PPU_SCANLINE_VISIBILITY_SEGMENT_COUNT: usize = 5;
const GBA_PPU_EMPTY_VISIBILITY_SEGMENT: GbaPpuScanlineVisibilitySegment = GbaPpuScanlineVisibilitySegment::empty();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlineVisibilitySegment {
    start_pixel: u8,
    end_pixel: u8,
    control_region: GbaWindowControlRegion,
    window_control: GbaWindowControl,
    background_visibility: [bool; GBA_BACKGROUND_COUNT],
    objects_visible: bool,
    target_1_background_color_effect_enabled: [bool; GBA_BACKGROUND_COUNT],
    target_1_object_color_effect_enabled: bool,
    target_1_backdrop_color_effect_enabled: bool,
    target_2_background_color_effect_enabled: [bool; GBA_BACKGROUND_COUNT],
    target_2_object_color_effect_enabled: bool,
    target_2_backdrop_color_effect_enabled: bool,
}

impl GbaPpuScanlineVisibilitySegment {
    const fn empty() -> Self {
        Self {
            start_pixel: 0,
            end_pixel: 0,
            control_region: GbaWindowControlRegion::OutsideWindow,
            window_control: GbaWindowControl::new(0),
            background_visibility: [false; GBA_BACKGROUND_COUNT],
            objects_visible: false,
            target_1_background_color_effect_enabled: [false; GBA_BACKGROUND_COUNT],
            target_1_object_color_effect_enabled: false,
            target_1_backdrop_color_effect_enabled: false,
            target_2_background_color_effect_enabled: [false; GBA_BACKGROUND_COUNT],
            target_2_object_color_effect_enabled: false,
            target_2_backdrop_color_effect_enabled: false,
        }
    }

    fn from_window_segment(
        window_segment: GbaPpuScanlineWindowSegment,
        scanline_preparation: GbaPpuScanlinePreparation,
    ) -> Self {
        let window_control = window_segment.control();
        let blend_control = scanline_preparation.blend_control();
        let color_effects_enabled = window_control.color_effects_enabled();

        let mut background_visibility = [false; GBA_BACKGROUND_COUNT];
        let mut target_1_background_color_effect_enabled = [false; GBA_BACKGROUND_COUNT];
        let mut target_2_background_color_effect_enabled = [false; GBA_BACKGROUND_COUNT];

        for background_id in GbaBackgroundId::ALL {
            let background_visible = scanline_preparation.background_rendering_enabled(background_id) && window_control.background_enabled(background_id);
            background_visibility[background_id.index()] = background_visible;

            target_1_background_color_effect_enabled[background_id.index()] =
                background_visible && color_effects_enabled && blend_control.target_1_enabled(background_color_effect_target(background_id));
            target_2_background_color_effect_enabled[background_id.index()] =
                background_visible && color_effects_enabled && blend_control.target_2_enabled(background_color_effect_target(background_id));
        }

        let objects_visible = scanline_preparation.object_rendering_enabled() && window_control.objects_enabled();

        Self {
            start_pixel: window_segment.start_pixel(),
            end_pixel: window_segment.end_pixel(),
            control_region: window_segment.control_region(),
            window_control,
            background_visibility,
            objects_visible,
            target_1_background_color_effect_enabled,
            target_1_object_color_effect_enabled: objects_visible && color_effects_enabled && blend_control.target_1_enabled(GbaColorEffectTarget::Object),
            target_1_backdrop_color_effect_enabled: color_effects_enabled && blend_control.target_1_enabled(GbaColorEffectTarget::Backdrop),
            target_2_background_color_effect_enabled,
            target_2_object_color_effect_enabled: objects_visible && color_effects_enabled && blend_control.target_2_enabled(GbaColorEffectTarget::Object),
            target_2_backdrop_color_effect_enabled: color_effects_enabled && blend_control.target_2_enabled(GbaColorEffectTarget::Backdrop),
        }
    }

    pub const fn start_pixel(self) -> u8 {
        self.start_pixel
    }

    pub const fn end_pixel(self) -> u8 {
        self.end_pixel
    }

    pub const fn control_region(self) -> GbaWindowControlRegion {
        self.control_region
    }

    pub const fn window_control(self) -> GbaWindowControl {
        self.window_control
    }

    pub fn background_visible(
        self,
        background_id: GbaBackgroundId,
    ) -> bool {
        self.background_visibility[background_id.index()]
    }

    pub const fn objects_visible(self) -> bool {
        self.objects_visible
    }

    pub const fn backdrop_visible(self) -> bool {
        true
    }

    pub const fn color_effects_enabled(self) -> bool {
        self.window_control.color_effects_enabled()
    }

    pub fn target_1_color_effect_enabled(
        self,
        target: GbaColorEffectTarget,
    ) -> bool {
        match target {
            GbaColorEffectTarget::Background0 => self.target_1_background_color_effect_enabled[GbaBackgroundId::Background0.index()],
            GbaColorEffectTarget::Background1 => self.target_1_background_color_effect_enabled[GbaBackgroundId::Background1.index()],
            GbaColorEffectTarget::Background2 => self.target_1_background_color_effect_enabled[GbaBackgroundId::Background2.index()],
            GbaColorEffectTarget::Background3 => self.target_1_background_color_effect_enabled[GbaBackgroundId::Background3.index()],
            GbaColorEffectTarget::Object => self.target_1_object_color_effect_enabled,
            GbaColorEffectTarget::Backdrop => self.target_1_backdrop_color_effect_enabled,
        }
    }

    pub fn target_2_color_effect_enabled(
        self,
        target: GbaColorEffectTarget,
    ) -> bool {
        match target {
            GbaColorEffectTarget::Background0 => self.target_2_background_color_effect_enabled[GbaBackgroundId::Background0.index()],
            GbaColorEffectTarget::Background1 => self.target_2_background_color_effect_enabled[GbaBackgroundId::Background1.index()],
            GbaColorEffectTarget::Background2 => self.target_2_background_color_effect_enabled[GbaBackgroundId::Background2.index()],
            GbaColorEffectTarget::Background3 => self.target_2_background_color_effect_enabled[GbaBackgroundId::Background3.index()],
            GbaColorEffectTarget::Object => self.target_2_object_color_effect_enabled,
            GbaColorEffectTarget::Backdrop => self.target_2_backdrop_color_effect_enabled,
        }
    }

    pub fn contains_pixel(
        self,
        pixel: u16,
    ) -> bool {
        pixel >= u16::from(self.start_pixel) && pixel < u16::from(self.end_pixel)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlineVisibility {
    preparation: GbaPpuScanlinePreparation,
    segments: [GbaPpuScanlineVisibilitySegment; GBA_PPU_SCANLINE_VISIBILITY_SEGMENT_COUNT],
    segment_count: usize,
}

impl GbaPpuScanlineVisibility {
    pub(crate) fn from_scanline_preparation(scanline_preparation: GbaPpuScanlinePreparation) -> Self {
        let window_layout = scanline_preparation.resolve_window_layout();
        let mut segments = [GBA_PPU_EMPTY_VISIBILITY_SEGMENT; GBA_PPU_SCANLINE_VISIBILITY_SEGMENT_COUNT];
        let mut segment_count = 0;

        for window_segment in window_layout.segments() {
            segments[segment_count] = GbaPpuScanlineVisibilitySegment::from_window_segment(*window_segment, scanline_preparation);
            segment_count += 1;
        }

        Self {
            preparation: scanline_preparation,
            segments,
            segment_count,
        }
    }

    pub fn from_register_bank(register_bank: &GbaIoRegisterBank) -> Self {
        Self::from_scanline_preparation(GbaPpuScanlinePreparation::from_register_bank(register_bank))
    }

    pub const fn scanline(self) -> u16 {
        self.preparation.scanline()
    }

    pub const fn preparation(self) -> GbaPpuScanlinePreparation {
        self.preparation
    }

    pub const fn segment_count(self) -> usize {
        self.segment_count
    }

    pub fn segments(&self) -> &[GbaPpuScanlineVisibilitySegment] {
        &self.segments[..self.segment_count]
    }

    pub fn segment_containing_pixel(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuScanlineVisibilitySegment> {
        self.segments()
            .iter()
            .copied()
            .find(|segment| segment.contains_pixel(pixel))
    }
}

impl GbaPpuScanlinePreparation {
    pub fn resolve_visibility(self) -> GbaPpuScanlineVisibility {
        GbaPpuScanlineVisibility::from_scanline_preparation(self)
    }
}

const fn background_color_effect_target(background_id: GbaBackgroundId) -> GbaColorEffectTarget {
    match background_id {
        GbaBackgroundId::Background0 => GbaColorEffectTarget::Background0,
        GbaBackgroundId::Background1 => GbaColorEffectTarget::Background1,
        GbaBackgroundId::Background2 => GbaColorEffectTarget::Background2,
        GbaBackgroundId::Background3 => GbaColorEffectTarget::Background3,
    }
}
