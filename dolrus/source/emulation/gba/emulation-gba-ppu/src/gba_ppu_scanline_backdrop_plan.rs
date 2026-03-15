use emulation_gba_io::{GbaBlendEffect, GbaIoRegisterBank, GbaWindowControlRegion};

use crate::{
    GbaPpuColor, GbaPpuScanlineColorEffectPlan, GbaPpuScanlineColorEffectSegment, GbaPpuScanlineCompositingPlan, GbaPpuScanlineLayerPlan,
    GbaPpuScanlinePreparation, GbaPpuScanlineVisibility,
};

const GBA_PPU_SCANLINE_BACKDROP_SEGMENT_COUNT: usize = 5;
const GBA_PPU_EMPTY_BACKDROP_SEGMENT: GbaPpuScanlineBackdropSegment = GbaPpuScanlineBackdropSegment::empty();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlineBackdropSegment {
    color_effect_segment: GbaPpuScanlineColorEffectSegment,
    backdrop_color: GbaPpuColor,
    backdrop_uses_variant_color: bool,
}

impl GbaPpuScanlineBackdropSegment {
    const fn empty() -> Self {
        Self {
            color_effect_segment: GbaPpuScanlineColorEffectSegment::empty(),
            backdrop_color: GbaPpuColor::new(0),
            backdrop_uses_variant_color: false,
        }
    }

    fn from_color_effect_segment(
        color_effect_segment: GbaPpuScanlineColorEffectSegment,
        normal_backdrop_color: GbaPpuColor,
        variant_backdrop_color: GbaPpuColor,
    ) -> Self {
        let backdrop_uses_variant_color = color_effect_segment
            .backdrop_candidate()
            .map(|candidate| candidate.uses_variant_palette())
            .unwrap_or(false);

        Self {
            color_effect_segment,
            backdrop_color: if backdrop_uses_variant_color {
                variant_backdrop_color
            } else {
                normal_backdrop_color
            },
            backdrop_uses_variant_color,
        }
    }

    pub const fn start_pixel(self) -> u8 {
        self.color_effect_segment.start_pixel()
    }

    pub const fn end_pixel(self) -> u8 {
        self.color_effect_segment.end_pixel()
    }

    pub const fn control_region(self) -> GbaWindowControlRegion {
        self.color_effect_segment.control_region()
    }

    pub const fn color_effect_segment(self) -> GbaPpuScanlineColorEffectSegment {
        self.color_effect_segment
    }

    pub const fn backdrop_color(self) -> GbaPpuColor {
        self.backdrop_color
    }

    pub const fn backdrop_uses_variant_color(self) -> bool {
        self.backdrop_uses_variant_color
    }

    pub fn contains_pixel(
        self,
        pixel: u16,
    ) -> bool {
        self.color_effect_segment.contains_pixel(pixel)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlineBackdropPlan {
    color_effect_plan: GbaPpuScanlineColorEffectPlan,
    normal_backdrop_color: GbaPpuColor,
    variant_backdrop_color: GbaPpuColor,
    segments: [GbaPpuScanlineBackdropSegment; GBA_PPU_SCANLINE_BACKDROP_SEGMENT_COUNT],
    segment_count: usize,
}

impl GbaPpuScanlineBackdropPlan {
    pub(crate) fn from_color_effect_plan(
        color_effect_plan: GbaPpuScanlineColorEffectPlan,
        backdrop_palette_color_value: u16,
    ) -> Self {
        let normal_backdrop_color = GbaPpuColor::new(backdrop_palette_color_value);
        let variant_backdrop_color = match color_effect_plan.blend_effect() {
            GbaBlendEffect::Brighten => normal_backdrop_color.brighten(color_effect_plan.brightness_coefficient()),
            GbaBlendEffect::Darken => normal_backdrop_color.darken(color_effect_plan.brightness_coefficient()),
            GbaBlendEffect::None | GbaBlendEffect::Alpha => normal_backdrop_color,
        };
        let mut segments = [GBA_PPU_EMPTY_BACKDROP_SEGMENT; GBA_PPU_SCANLINE_BACKDROP_SEGMENT_COUNT];
        let mut segment_count = 0;

        for color_effect_segment in color_effect_plan.segments() {
            segments[segment_count] =
                GbaPpuScanlineBackdropSegment::from_color_effect_segment(*color_effect_segment, normal_backdrop_color, variant_backdrop_color);
            segment_count += 1;
        }

        Self {
            color_effect_plan,
            normal_backdrop_color,
            variant_backdrop_color,
            segments,
            segment_count,
        }
    }

    pub fn from_register_bank(
        register_bank: &GbaIoRegisterBank,
        backdrop_palette_color_value: u16,
    ) -> Self {
        Self::from_color_effect_plan(GbaPpuScanlineColorEffectPlan::from_register_bank(register_bank), backdrop_palette_color_value)
    }

    pub const fn scanline(self) -> u16 {
        self.color_effect_plan.scanline()
    }

    pub const fn color_effect_plan(self) -> GbaPpuScanlineColorEffectPlan {
        self.color_effect_plan
    }

    pub const fn blend_effect(self) -> GbaBlendEffect {
        self.color_effect_plan.blend_effect()
    }

    pub const fn normal_backdrop_color(self) -> GbaPpuColor {
        self.normal_backdrop_color
    }

    pub const fn variant_backdrop_color(self) -> GbaPpuColor {
        self.variant_backdrop_color
    }

    pub const fn segment_count(self) -> usize {
        self.segment_count
    }

    pub fn segments(&self) -> &[GbaPpuScanlineBackdropSegment] {
        &self.segments[..self.segment_count]
    }

    pub fn segment_containing_pixel(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuScanlineBackdropSegment> {
        self.segments()
            .iter()
            .copied()
            .find(|segment| segment.contains_pixel(pixel))
    }
}

impl GbaPpuScanlineColorEffectPlan {
    pub fn resolve_backdrop_plan(
        self,
        backdrop_palette_color_value: u16,
    ) -> GbaPpuScanlineBackdropPlan {
        GbaPpuScanlineBackdropPlan::from_color_effect_plan(self, backdrop_palette_color_value)
    }
}

impl GbaPpuScanlineCompositingPlan {
    pub fn resolve_backdrop_plan(
        self,
        backdrop_palette_color_value: u16,
    ) -> GbaPpuScanlineBackdropPlan {
        self.resolve_color_effect_plan()
            .resolve_backdrop_plan(backdrop_palette_color_value)
    }
}

impl GbaPpuScanlineLayerPlan {
    pub fn resolve_backdrop_plan(
        self,
        backdrop_palette_color_value: u16,
    ) -> GbaPpuScanlineBackdropPlan {
        self.resolve_color_effect_plan()
            .resolve_backdrop_plan(backdrop_palette_color_value)
    }
}

impl GbaPpuScanlineVisibility {
    pub fn resolve_backdrop_plan(
        self,
        backdrop_palette_color_value: u16,
    ) -> GbaPpuScanlineBackdropPlan {
        self.resolve_color_effect_plan()
            .resolve_backdrop_plan(backdrop_palette_color_value)
    }
}

impl GbaPpuScanlinePreparation {
    pub fn resolve_backdrop_plan(
        self,
        backdrop_palette_color_value: u16,
    ) -> GbaPpuScanlineBackdropPlan {
        self.resolve_color_effect_plan()
            .resolve_backdrop_plan(backdrop_palette_color_value)
    }
}
