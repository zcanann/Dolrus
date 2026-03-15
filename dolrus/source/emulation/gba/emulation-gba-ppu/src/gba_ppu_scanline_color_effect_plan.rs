use emulation_gba_io::{GBA_BACKGROUND_COUNT, GbaBlendAlphaCoefficients, GbaBlendEffect, GbaBrightnessCoefficient, GbaIoRegisterBank};

use crate::{
    GbaPpuScanlineCompositingCandidate, GbaPpuScanlineCompositingPlan, GbaPpuScanlineCompositingSegment, GbaPpuScanlineLayerPlan, GbaPpuScanlinePreparation,
    GbaPpuScanlineVisibility,
};

const GBA_PPU_SCANLINE_COLOR_EFFECT_SEGMENT_COUNT: usize = 5;
const GBA_PPU_SCANLINE_COLOR_EFFECT_CANDIDATE_COUNT: usize = GBA_BACKGROUND_COUNT + 1;
const GBA_PPU_EMPTY_COLOR_EFFECT_SEGMENT: GbaPpuScanlineColorEffectSegment = GbaPpuScanlineColorEffectSegment::empty();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlineColorEffectSegment {
    compositing_segment: GbaPpuScanlineCompositingSegment,
    alpha_target_2_candidate_indices: [Option<usize>; GBA_PPU_SCANLINE_COLOR_EFFECT_CANDIDATE_COUNT],
    object_alpha_target_2_candidate_index: Option<usize>,
}

impl GbaPpuScanlineColorEffectSegment {
    pub(crate) const fn empty() -> Self {
        Self {
            compositing_segment: GbaPpuScanlineCompositingSegment::empty(),
            alpha_target_2_candidate_indices: [None; GBA_PPU_SCANLINE_COLOR_EFFECT_CANDIDATE_COUNT],
            object_alpha_target_2_candidate_index: None,
        }
    }

    fn from_compositing_segment(
        compositing_segment: GbaPpuScanlineCompositingSegment,
        alpha_effect_active: bool,
    ) -> Self {
        let mut alpha_target_2_candidate_indices = [None; GBA_PPU_SCANLINE_COLOR_EFFECT_CANDIDATE_COUNT];

        if alpha_effect_active {
            for candidate_index in 0..compositing_segment.candidate_count() {
                let Some(candidate) = compositing_segment.candidate(candidate_index) else {
                    continue;
                };

                if !candidate.target_1_color_effect_enabled() {
                    continue;
                }

                alpha_target_2_candidate_indices[candidate_index] = next_target_2_candidate_index(compositing_segment, candidate_index + 1);
            }
        }

        let object_alpha_target_2_candidate_index =
            if alpha_effect_active && compositing_segment.objects_visible() && compositing_segment.object_target_1_color_effect_enabled() {
                next_target_2_candidate_index(compositing_segment, 0)
            } else {
                None
            };

        Self {
            compositing_segment,
            alpha_target_2_candidate_indices,
            object_alpha_target_2_candidate_index,
        }
    }

    pub const fn start_pixel(self) -> u8 {
        self.compositing_segment.start_pixel()
    }

    pub const fn end_pixel(self) -> u8 {
        self.compositing_segment.end_pixel()
    }

    pub const fn control_region(self) -> emulation_gba_io::GbaWindowControlRegion {
        self.compositing_segment.control_region()
    }

    pub const fn compositing_segment(self) -> GbaPpuScanlineCompositingSegment {
        self.compositing_segment
    }

    pub const fn candidate_count(self) -> usize {
        self.compositing_segment.candidate_count()
    }

    pub fn candidate(
        self,
        candidate_index: usize,
    ) -> Option<GbaPpuScanlineCompositingCandidate> {
        self.compositing_segment.candidate(candidate_index)
    }

    pub fn candidates(&self) -> impl Iterator<Item = GbaPpuScanlineCompositingCandidate> + '_ {
        self.compositing_segment.candidates()
    }

    pub fn frontmost_candidate(self) -> Option<GbaPpuScanlineCompositingCandidate> {
        self.compositing_segment.frontmost_candidate()
    }

    pub fn backdrop_candidate(self) -> Option<GbaPpuScanlineCompositingCandidate> {
        self.compositing_segment.backdrop_candidate()
    }

    pub const fn objects_visible(self) -> bool {
        self.compositing_segment.objects_visible()
    }

    pub const fn object_target_1_color_effect_enabled(self) -> bool {
        self.compositing_segment.object_target_1_color_effect_enabled()
    }

    pub const fn object_target_2_color_effect_enabled(self) -> bool {
        self.compositing_segment.object_target_2_color_effect_enabled()
    }

    pub fn alpha_target_2_candidate_index(
        self,
        target_1_candidate_index: usize,
    ) -> Option<usize> {
        self.alpha_target_2_candidate_indices
            .get(target_1_candidate_index)
            .copied()
            .flatten()
    }

    pub fn alpha_target_2_candidate(
        self,
        target_1_candidate_index: usize,
    ) -> Option<GbaPpuScanlineCompositingCandidate> {
        let alpha_target_2_candidate_index = self.alpha_target_2_candidate_index(target_1_candidate_index)?;
        self.candidate(alpha_target_2_candidate_index)
    }

    pub fn object_alpha_target_2_candidate_index(self) -> Option<usize> {
        self.object_alpha_target_2_candidate_index
    }

    pub fn object_alpha_target_2_candidate(self) -> Option<GbaPpuScanlineCompositingCandidate> {
        let object_alpha_target_2_candidate_index = self.object_alpha_target_2_candidate_index?;
        self.candidate(object_alpha_target_2_candidate_index)
    }

    pub fn contains_pixel(
        self,
        pixel: u16,
    ) -> bool {
        self.compositing_segment.contains_pixel(pixel)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlineColorEffectPlan {
    compositing_plan: GbaPpuScanlineCompositingPlan,
    segments: [GbaPpuScanlineColorEffectSegment; GBA_PPU_SCANLINE_COLOR_EFFECT_SEGMENT_COUNT],
    segment_count: usize,
}

impl GbaPpuScanlineColorEffectPlan {
    pub(crate) fn from_compositing_plan(compositing_plan: GbaPpuScanlineCompositingPlan) -> Self {
        let alpha_effect_active = alpha_effect_is_active(
            compositing_plan.blend_effect(),
            compositing_plan
                .layer_plan()
                .visibility()
                .preparation()
                .blend_alpha_coefficients(),
        );
        let mut segments = [GBA_PPU_EMPTY_COLOR_EFFECT_SEGMENT; GBA_PPU_SCANLINE_COLOR_EFFECT_SEGMENT_COUNT];
        let mut segment_count = 0;

        for compositing_segment in compositing_plan.segments() {
            segments[segment_count] = GbaPpuScanlineColorEffectSegment::from_compositing_segment(*compositing_segment, alpha_effect_active);
            segment_count += 1;
        }

        Self {
            compositing_plan,
            segments,
            segment_count,
        }
    }

    pub fn from_register_bank(register_bank: &GbaIoRegisterBank) -> Self {
        Self::from_compositing_plan(GbaPpuScanlineCompositingPlan::from_register_bank(register_bank))
    }

    pub const fn scanline(self) -> u16 {
        self.compositing_plan.scanline()
    }

    pub const fn compositing_plan(self) -> GbaPpuScanlineCompositingPlan {
        self.compositing_plan
    }

    pub const fn blend_effect(self) -> GbaBlendEffect {
        self.compositing_plan.blend_effect()
    }

    pub const fn blend_alpha_coefficients(self) -> GbaBlendAlphaCoefficients {
        self.compositing_plan
            .layer_plan()
            .visibility()
            .preparation()
            .blend_alpha_coefficients()
    }

    pub const fn brightness_coefficient(self) -> GbaBrightnessCoefficient {
        self.compositing_plan
            .layer_plan()
            .visibility()
            .preparation()
            .brightness_coefficient()
    }

    pub const fn alpha_effect_active(self) -> bool {
        alpha_effect_is_active(self.blend_effect(), self.blend_alpha_coefficients())
    }

    pub const fn segment_count(self) -> usize {
        self.segment_count
    }

    pub fn segments(&self) -> &[GbaPpuScanlineColorEffectSegment] {
        &self.segments[..self.segment_count]
    }

    pub fn segment_containing_pixel(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuScanlineColorEffectSegment> {
        self.segments()
            .iter()
            .copied()
            .find(|segment| segment.contains_pixel(pixel))
    }
}

impl GbaPpuScanlineCompositingPlan {
    pub fn resolve_color_effect_plan(self) -> GbaPpuScanlineColorEffectPlan {
        GbaPpuScanlineColorEffectPlan::from_compositing_plan(self)
    }
}

impl GbaPpuScanlineLayerPlan {
    pub fn resolve_color_effect_plan(self) -> GbaPpuScanlineColorEffectPlan {
        self.resolve_compositing_plan().resolve_color_effect_plan()
    }
}

impl GbaPpuScanlineVisibility {
    pub fn resolve_color_effect_plan(self) -> GbaPpuScanlineColorEffectPlan {
        self.resolve_compositing_plan().resolve_color_effect_plan()
    }
}

impl GbaPpuScanlinePreparation {
    pub fn resolve_color_effect_plan(self) -> GbaPpuScanlineColorEffectPlan {
        self.resolve_compositing_plan().resolve_color_effect_plan()
    }
}

const fn alpha_effect_is_active(
    blend_effect: GbaBlendEffect,
    blend_alpha_coefficients: GbaBlendAlphaCoefficients,
) -> bool {
    matches!(blend_effect, GbaBlendEffect::Alpha)
        && !(blend_alpha_coefficients.target_1_coefficient() == 0x10 && blend_alpha_coefficients.target_2_coefficient() == 0)
}

fn next_target_2_candidate_index(
    compositing_segment: GbaPpuScanlineCompositingSegment,
    start_index: usize,
) -> Option<usize> {
    for candidate_index in start_index..compositing_segment.candidate_count() {
        let Some(candidate) = compositing_segment.candidate(candidate_index) else {
            continue;
        };

        if candidate.target_2_color_effect_enabled() {
            return Some(candidate_index);
        }
    }

    None
}
