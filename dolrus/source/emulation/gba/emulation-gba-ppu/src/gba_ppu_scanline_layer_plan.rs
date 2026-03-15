use emulation_gba_io::{
    GBA_BACKGROUND_COUNT, GbaAffineBackgroundId, GbaBackgroundControl, GbaBackgroundId, GbaBackgroundOffset, GbaBlendEffect, GbaColorEffectTarget,
    GbaIoRegisterBank, GbaWindowControlRegion,
};

use crate::{GbaPpuPreparedAffineBackground, GbaPpuScanlinePreparation, GbaPpuScanlineVisibility, GbaPpuScanlineVisibilitySegment};

const GBA_PPU_SCANLINE_LAYER_SEGMENT_COUNT: usize = 5;
const GBA_PPU_EMPTY_LAYER_SEGMENT: GbaPpuScanlineLayerSegment = GbaPpuScanlineLayerSegment::empty();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaPpuBackgroundRenderKind {
    Text,
    Affine,
    BitmapMode3,
    BitmapMode4,
    BitmapMode5,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuBackgroundLayer {
    background_id: GbaBackgroundId,
    render_kind: GbaPpuBackgroundRenderKind,
    control: GbaBackgroundControl,
    horizontal_offset: GbaBackgroundOffset,
    vertical_offset: GbaBackgroundOffset,
    affine_background: Option<GbaPpuPreparedAffineBackground>,
    target_1_color_effect_enabled: bool,
    target_2_color_effect_enabled: bool,
    uses_variant_palette: bool,
}

impl GbaPpuBackgroundLayer {
    pub const fn background_id(self) -> GbaBackgroundId {
        self.background_id
    }

    pub const fn render_kind(self) -> GbaPpuBackgroundRenderKind {
        self.render_kind
    }

    pub const fn control(self) -> GbaBackgroundControl {
        self.control
    }

    pub const fn priority(self) -> u8 {
        self.control.priority()
    }

    pub const fn horizontal_offset(self) -> GbaBackgroundOffset {
        self.horizontal_offset
    }

    pub const fn vertical_offset(self) -> GbaBackgroundOffset {
        self.vertical_offset
    }

    pub const fn affine_background(self) -> Option<GbaPpuPreparedAffineBackground> {
        self.affine_background
    }

    pub const fn target_1_color_effect_enabled(self) -> bool {
        self.target_1_color_effect_enabled
    }

    pub const fn target_2_color_effect_enabled(self) -> bool {
        self.target_2_color_effect_enabled
    }

    pub const fn uses_variant_palette(self) -> bool {
        self.uses_variant_palette
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuBackdropLayer {
    target_1_color_effect_enabled: bool,
    target_2_color_effect_enabled: bool,
    uses_variant_palette: bool,
}

impl GbaPpuBackdropLayer {
    const fn empty() -> Self {
        Self {
            target_1_color_effect_enabled: false,
            target_2_color_effect_enabled: false,
            uses_variant_palette: false,
        }
    }

    pub const fn target_1_color_effect_enabled(self) -> bool {
        self.target_1_color_effect_enabled
    }

    pub const fn target_2_color_effect_enabled(self) -> bool {
        self.target_2_color_effect_enabled
    }

    pub const fn uses_variant_palette(self) -> bool {
        self.uses_variant_palette
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlineLayerSegment {
    start_pixel: u8,
    end_pixel: u8,
    control_region: GbaWindowControlRegion,
    background_layers: [Option<GbaPpuBackgroundLayer>; GBA_BACKGROUND_COUNT],
    objects_visible: bool,
    object_target_1_color_effect_enabled: bool,
    object_target_2_color_effect_enabled: bool,
    backdrop_layer: GbaPpuBackdropLayer,
}

impl GbaPpuScanlineLayerSegment {
    const fn empty() -> Self {
        Self {
            start_pixel: 0,
            end_pixel: 0,
            control_region: GbaWindowControlRegion::OutsideWindow,
            background_layers: [None; GBA_BACKGROUND_COUNT],
            objects_visible: false,
            object_target_1_color_effect_enabled: false,
            object_target_2_color_effect_enabled: false,
            backdrop_layer: GbaPpuBackdropLayer::empty(),
        }
    }

    fn from_visibility_segment(
        visibility_segment: GbaPpuScanlineVisibilitySegment,
        scanline_preparation: GbaPpuScanlinePreparation,
    ) -> Self {
        let blend_effect = scanline_preparation.blend_control().effect();
        let mut background_layers = [None; GBA_BACKGROUND_COUNT];

        for background_id in GbaBackgroundId::ALL {
            if !visibility_segment.background_visible(background_id) {
                continue;
            }

            let Some(render_kind) = background_render_kind(scanline_preparation, background_id) else {
                continue;
            };

            background_layers[background_id.index()] = Some(GbaPpuBackgroundLayer {
                background_id,
                render_kind,
                control: scanline_preparation.background_control(background_id),
                horizontal_offset: scanline_preparation.background_offset(background_id, emulation_gba_io::GbaBackgroundOffsetAxis::Horizontal),
                vertical_offset: scanline_preparation.background_offset(background_id, emulation_gba_io::GbaBackgroundOffsetAxis::Vertical),
                affine_background: affine_background_for_layer(scanline_preparation, render_kind, background_id),
                target_1_color_effect_enabled: visibility_segment.target_1_color_effect_enabled(background_color_effect_target(background_id)),
                target_2_color_effect_enabled: visibility_segment.target_2_color_effect_enabled(background_color_effect_target(background_id)),
                uses_variant_palette: visibility_segment.target_1_color_effect_enabled(background_color_effect_target(background_id))
                    && matches!(blend_effect, GbaBlendEffect::Brighten | GbaBlendEffect::Darken),
            });
        }

        let backdrop_target_1_color_effect_enabled = visibility_segment.target_1_color_effect_enabled(GbaColorEffectTarget::Backdrop);

        Self {
            start_pixel: visibility_segment.start_pixel(),
            end_pixel: visibility_segment.end_pixel(),
            control_region: visibility_segment.control_region(),
            background_layers,
            objects_visible: visibility_segment.objects_visible(),
            object_target_1_color_effect_enabled: visibility_segment.target_1_color_effect_enabled(GbaColorEffectTarget::Object),
            object_target_2_color_effect_enabled: visibility_segment.target_2_color_effect_enabled(GbaColorEffectTarget::Object),
            backdrop_layer: GbaPpuBackdropLayer {
                target_1_color_effect_enabled: backdrop_target_1_color_effect_enabled,
                target_2_color_effect_enabled: visibility_segment.target_2_color_effect_enabled(GbaColorEffectTarget::Backdrop),
                uses_variant_palette: backdrop_target_1_color_effect_enabled && matches!(blend_effect, GbaBlendEffect::Brighten | GbaBlendEffect::Darken),
            },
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

    pub fn background_layer(
        self,
        background_id: GbaBackgroundId,
    ) -> Option<GbaPpuBackgroundLayer> {
        self.background_layers[background_id.index()]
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

    pub const fn backdrop_layer(self) -> GbaPpuBackdropLayer {
        self.backdrop_layer
    }

    pub fn contains_pixel(
        self,
        pixel: u16,
    ) -> bool {
        pixel >= u16::from(self.start_pixel) && pixel < u16::from(self.end_pixel)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlineLayerPlan {
    visibility: GbaPpuScanlineVisibility,
    segments: [GbaPpuScanlineLayerSegment; GBA_PPU_SCANLINE_LAYER_SEGMENT_COUNT],
    segment_count: usize,
}

impl GbaPpuScanlineLayerPlan {
    pub(crate) fn from_visibility(visibility: GbaPpuScanlineVisibility) -> Self {
        let mut segments = [GBA_PPU_EMPTY_LAYER_SEGMENT; GBA_PPU_SCANLINE_LAYER_SEGMENT_COUNT];
        let mut segment_count = 0;

        for visibility_segment in visibility.segments() {
            segments[segment_count] = GbaPpuScanlineLayerSegment::from_visibility_segment(*visibility_segment, visibility.preparation());
            segment_count += 1;
        }

        Self {
            visibility,
            segments,
            segment_count,
        }
    }

    pub fn from_register_bank(register_bank: &GbaIoRegisterBank) -> Self {
        Self::from_visibility(GbaPpuScanlineVisibility::from_register_bank(register_bank))
    }

    pub const fn scanline(self) -> u16 {
        self.visibility.scanline()
    }

    pub const fn visibility(self) -> GbaPpuScanlineVisibility {
        self.visibility
    }

    pub const fn blend_effect(self) -> GbaBlendEffect {
        self.visibility.preparation().blend_control().effect()
    }

    pub const fn segment_count(self) -> usize {
        self.segment_count
    }

    pub fn segments(&self) -> &[GbaPpuScanlineLayerSegment] {
        &self.segments[..self.segment_count]
    }

    pub fn segment_containing_pixel(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuScanlineLayerSegment> {
        self.segments()
            .iter()
            .copied()
            .find(|segment| segment.contains_pixel(pixel))
    }
}

impl GbaPpuScanlineVisibility {
    pub fn resolve_layer_plan(self) -> GbaPpuScanlineLayerPlan {
        GbaPpuScanlineLayerPlan::from_visibility(self)
    }
}

impl GbaPpuScanlinePreparation {
    pub fn resolve_layer_plan(self) -> GbaPpuScanlineLayerPlan {
        self.resolve_visibility().resolve_layer_plan()
    }
}

fn background_render_kind(
    scanline_preparation: GbaPpuScanlinePreparation,
    background_id: GbaBackgroundId,
) -> Option<GbaPpuBackgroundRenderKind> {
    match (scanline_preparation.display_control().display_mode(), background_id) {
        (0, _) => Some(GbaPpuBackgroundRenderKind::Text),
        (1, GbaBackgroundId::Background0 | GbaBackgroundId::Background1) => Some(GbaPpuBackgroundRenderKind::Text),
        (1, GbaBackgroundId::Background2) => Some(GbaPpuBackgroundRenderKind::Affine),
        (2, GbaBackgroundId::Background2 | GbaBackgroundId::Background3) => Some(GbaPpuBackgroundRenderKind::Affine),
        (3, GbaBackgroundId::Background2) => Some(GbaPpuBackgroundRenderKind::BitmapMode3),
        (4, GbaBackgroundId::Background2) => Some(GbaPpuBackgroundRenderKind::BitmapMode4),
        (5, GbaBackgroundId::Background2) => Some(GbaPpuBackgroundRenderKind::BitmapMode5),
        _ => None,
    }
}

fn affine_background_for_layer(
    scanline_preparation: GbaPpuScanlinePreparation,
    render_kind: GbaPpuBackgroundRenderKind,
    background_id: GbaBackgroundId,
) -> Option<GbaPpuPreparedAffineBackground> {
    if render_kind != GbaPpuBackgroundRenderKind::Affine {
        return None;
    }

    match background_id {
        GbaBackgroundId::Background2 => Some(scanline_preparation.affine_background(GbaAffineBackgroundId::Background2)),
        GbaBackgroundId::Background3 => Some(scanline_preparation.affine_background(GbaAffineBackgroundId::Background3)),
        _ => None,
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
