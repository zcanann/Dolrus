use emulation_gba_io::{GBA_BACKGROUND_COUNT, GbaBackgroundId, GbaBlendEffect, GbaIoRegisterBank, GbaWindowControlRegion};

use crate::{
    GbaPpuBackdropLayer, GbaPpuBackgroundLayer, GbaPpuScanlineLayerPlan, GbaPpuScanlineLayerSegment, GbaPpuScanlinePreparation, GbaPpuScanlineVisibility,
};

const GBA_PPU_SCANLINE_COMPOSITING_SEGMENT_COUNT: usize = 5;
const GBA_PPU_SCANLINE_COMPOSITING_CANDIDATE_COUNT: usize = GBA_BACKGROUND_COUNT + 1;
const GBA_PPU_EMPTY_COMPOSITING_SEGMENT: GbaPpuScanlineCompositingSegment = GbaPpuScanlineCompositingSegment::empty();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaPpuScanlineCompositingCandidate {
    Background(GbaPpuBackgroundLayer),
    Backdrop(GbaPpuBackdropLayer),
}

impl GbaPpuScanlineCompositingCandidate {
    pub fn background_layer(self) -> Option<GbaPpuBackgroundLayer> {
        match self {
            Self::Background(background_layer) => Some(background_layer),
            Self::Backdrop(_) => None,
        }
    }

    pub fn backdrop_layer(self) -> Option<GbaPpuBackdropLayer> {
        match self {
            Self::Background(_) => None,
            Self::Backdrop(backdrop_layer) => Some(backdrop_layer),
        }
    }

    pub const fn target_1_color_effect_enabled(self) -> bool {
        match self {
            Self::Background(background_layer) => background_layer.target_1_color_effect_enabled(),
            Self::Backdrop(backdrop_layer) => backdrop_layer.target_1_color_effect_enabled(),
        }
    }

    pub const fn target_2_color_effect_enabled(self) -> bool {
        match self {
            Self::Background(background_layer) => background_layer.target_2_color_effect_enabled(),
            Self::Backdrop(backdrop_layer) => backdrop_layer.target_2_color_effect_enabled(),
        }
    }

    pub const fn uses_variant_palette(self) -> bool {
        match self {
            Self::Background(background_layer) => background_layer.uses_variant_palette(),
            Self::Backdrop(backdrop_layer) => backdrop_layer.uses_variant_palette(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlineCompositingSegment {
    start_pixel: u8,
    end_pixel: u8,
    control_region: GbaWindowControlRegion,
    candidates: [Option<GbaPpuScanlineCompositingCandidate>; GBA_PPU_SCANLINE_COMPOSITING_CANDIDATE_COUNT],
    candidate_count: usize,
    objects_visible: bool,
    object_target_1_color_effect_enabled: bool,
    object_target_2_color_effect_enabled: bool,
}

impl GbaPpuScanlineCompositingSegment {
    pub(crate) const fn empty() -> Self {
        Self {
            start_pixel: 0,
            end_pixel: 0,
            control_region: GbaWindowControlRegion::OutsideWindow,
            candidates: [None; GBA_PPU_SCANLINE_COMPOSITING_CANDIDATE_COUNT],
            candidate_count: 0,
            objects_visible: false,
            object_target_1_color_effect_enabled: false,
            object_target_2_color_effect_enabled: false,
        }
    }

    fn from_layer_segment(layer_segment: GbaPpuScanlineLayerSegment) -> Self {
        let mut ordered_background_layers = [None; GBA_BACKGROUND_COUNT];
        let mut background_layer_count = 0;

        for background_id in GbaBackgroundId::ALL {
            let Some(background_layer) = layer_segment.background_layer(background_id) else {
                continue;
            };

            insert_background_layer_by_priority(&mut ordered_background_layers, &mut background_layer_count, background_layer);
        }

        let mut candidates = [None; GBA_PPU_SCANLINE_COMPOSITING_CANDIDATE_COUNT];
        let mut candidate_count = 0;

        for background_slot_index in 0..background_layer_count {
            let Some(background_layer) = ordered_background_layers[background_slot_index] else {
                continue;
            };

            candidates[candidate_count] = Some(GbaPpuScanlineCompositingCandidate::Background(background_layer));
            candidate_count += 1;
        }

        candidates[candidate_count] = Some(GbaPpuScanlineCompositingCandidate::Backdrop(layer_segment.backdrop_layer()));
        candidate_count += 1;

        Self {
            start_pixel: layer_segment.start_pixel(),
            end_pixel: layer_segment.end_pixel(),
            control_region: layer_segment.control_region(),
            candidates,
            candidate_count,
            objects_visible: layer_segment.objects_visible(),
            object_target_1_color_effect_enabled: layer_segment.object_target_1_color_effect_enabled(),
            object_target_2_color_effect_enabled: layer_segment.object_target_2_color_effect_enabled(),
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

    pub const fn candidate_count(self) -> usize {
        self.candidate_count
    }

    pub fn candidate(
        self,
        candidate_index: usize,
    ) -> Option<GbaPpuScanlineCompositingCandidate> {
        if candidate_index >= self.candidate_count {
            return None;
        }

        self.candidates[candidate_index]
    }

    pub fn candidates(&self) -> impl Iterator<Item = GbaPpuScanlineCompositingCandidate> + '_ {
        self.candidates[..self.candidate_count]
            .iter()
            .filter_map(|candidate| *candidate)
    }

    pub fn frontmost_candidate(self) -> Option<GbaPpuScanlineCompositingCandidate> {
        self.candidate(0)
    }

    pub fn backdrop_candidate(self) -> Option<GbaPpuScanlineCompositingCandidate> {
        self.candidate(self.candidate_count.saturating_sub(1))
    }

    pub const fn objects_visible(self) -> bool {
        self.objects_visible
    }

    pub const fn object_target_1_color_effect_enabled(self) -> bool {
        self.object_target_1_color_effect_enabled
    }

    pub const fn object_target_2_color_effect_enabled(self) -> bool {
        self.object_target_2_color_effect_enabled
    }

    pub fn contains_pixel(
        self,
        pixel: u16,
    ) -> bool {
        pixel >= u16::from(self.start_pixel) && pixel < u16::from(self.end_pixel)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlineCompositingPlan {
    layer_plan: GbaPpuScanlineLayerPlan,
    segments: [GbaPpuScanlineCompositingSegment; GBA_PPU_SCANLINE_COMPOSITING_SEGMENT_COUNT],
    segment_count: usize,
}

impl GbaPpuScanlineCompositingPlan {
    pub(crate) fn from_layer_plan(layer_plan: GbaPpuScanlineLayerPlan) -> Self {
        let mut segments = [GBA_PPU_EMPTY_COMPOSITING_SEGMENT; GBA_PPU_SCANLINE_COMPOSITING_SEGMENT_COUNT];
        let mut segment_count = 0;

        for layer_segment in layer_plan.segments() {
            segments[segment_count] = GbaPpuScanlineCompositingSegment::from_layer_segment(*layer_segment);
            segment_count += 1;
        }

        Self {
            layer_plan,
            segments,
            segment_count,
        }
    }

    pub fn from_register_bank(register_bank: &GbaIoRegisterBank) -> Self {
        Self::from_layer_plan(GbaPpuScanlineLayerPlan::from_register_bank(register_bank))
    }

    pub const fn scanline(self) -> u16 {
        self.layer_plan.scanline()
    }

    pub const fn layer_plan(self) -> GbaPpuScanlineLayerPlan {
        self.layer_plan
    }

    pub const fn blend_effect(self) -> GbaBlendEffect {
        self.layer_plan.blend_effect()
    }

    pub const fn segment_count(self) -> usize {
        self.segment_count
    }

    pub fn segments(&self) -> &[GbaPpuScanlineCompositingSegment] {
        &self.segments[..self.segment_count]
    }

    pub fn segment_containing_pixel(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuScanlineCompositingSegment> {
        self.segments()
            .iter()
            .copied()
            .find(|segment| segment.contains_pixel(pixel))
    }
}

impl GbaPpuScanlineLayerPlan {
    pub fn resolve_compositing_plan(self) -> GbaPpuScanlineCompositingPlan {
        GbaPpuScanlineCompositingPlan::from_layer_plan(self)
    }
}

impl GbaPpuScanlineVisibility {
    pub fn resolve_compositing_plan(self) -> GbaPpuScanlineCompositingPlan {
        self.resolve_layer_plan().resolve_compositing_plan()
    }
}

impl GbaPpuScanlinePreparation {
    pub fn resolve_compositing_plan(self) -> GbaPpuScanlineCompositingPlan {
        self.resolve_layer_plan().resolve_compositing_plan()
    }
}

fn insert_background_layer_by_priority(
    ordered_background_layers: &mut [Option<GbaPpuBackgroundLayer>; GBA_BACKGROUND_COUNT],
    background_layer_count: &mut usize,
    background_layer: GbaPpuBackgroundLayer,
) {
    let insert_index = ordered_background_layers[..*background_layer_count]
        .iter()
        .position(|existing_layer| {
            existing_layer
                .map(|existing_layer| background_sort_key(background_layer) < background_sort_key(existing_layer))
                .unwrap_or(false)
        })
        .unwrap_or(*background_layer_count);

    for shift_index in (insert_index..*background_layer_count).rev() {
        ordered_background_layers[shift_index + 1] = ordered_background_layers[shift_index];
    }

    ordered_background_layers[insert_index] = Some(background_layer);
    *background_layer_count += 1;
}

const fn background_sort_key(background_layer: GbaPpuBackgroundLayer) -> u16 {
    ((background_layer.priority() as u16) << 8) | (background_layer.background_id().index() as u16)
}
