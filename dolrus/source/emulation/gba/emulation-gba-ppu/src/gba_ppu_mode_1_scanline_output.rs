use common_errors::DolrusError;
use emulation_gba_io::{GBA_BACKGROUND_COUNT, GbaAffineBackgroundId, GbaBackgroundId};
use emulation_gba_memory::GbaMemoryMap;

use crate::{
    GbaPpuAffineBackgroundPixel, GbaPpuColor, GbaPpuObjectPixel, GbaPpuScanlineBackdropSegment, GbaPpuScanlineCompositingCandidate,
    GbaPpuScanlineCompositingSegment, GbaPpuScanlineLayerPlan, GbaPpuScanlineObjectCache, GbaPpuScanlinePreparation, GbaPpuTextBackgroundPixel,
    GbaPpuTextBackgroundPixelCache, alpha_effect_is_active, object_pixel_can_alpha_blend, object_pixel_is_frontmost_over_candidate,
};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const GBA_PPU_MODE_1_SCANLINE_OUTPUT_CANDIDATE_COUNT: usize = 4;
const GBA_PPU_EMPTY_MODE_1_SCANLINE_OUTPUT_PIXEL: GbaPpuMode1ScanlineOutputPixel = GbaPpuMode1ScanlineOutputPixel::empty();
const GBA_PPU_FORCED_BLANK_COLOR: GbaPpuColor = GbaPpuColor::new(0x7FFF);
const GBA_PPU_FORCED_BLANK_MODE_1_SCANLINE_OUTPUT_PIXEL: GbaPpuMode1ScanlineOutputPixel =
    GbaPpuMode1ScanlineOutputPixel::from_backdrop_color(GBA_PPU_FORCED_BLANK_COLOR);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaPpuMode1ScanlineOutputBackgroundPixel {
    Text {
        background_id: GbaBackgroundId,
        background_pixel: GbaPpuTextBackgroundPixel,
    },
    Affine {
        background_id: GbaAffineBackgroundId,
        background_pixel: GbaPpuAffineBackgroundPixel,
    },
}

impl GbaPpuMode1ScanlineOutputBackgroundPixel {
    const fn from_text(
        background_id: GbaBackgroundId,
        background_pixel: GbaPpuTextBackgroundPixel,
    ) -> Self {
        Self::Text {
            background_id,
            background_pixel,
        }
    }

    const fn from_affine(
        background_id: GbaAffineBackgroundId,
        background_pixel: GbaPpuAffineBackgroundPixel,
    ) -> Self {
        Self::Affine {
            background_id,
            background_pixel,
        }
    }

    pub const fn background_id(self) -> GbaBackgroundId {
        match self {
            Self::Text { background_id, .. } => background_id,
            Self::Affine { background_id, .. } => match background_id {
                GbaAffineBackgroundId::Background2 => GbaBackgroundId::Background2,
                GbaAffineBackgroundId::Background3 => GbaBackgroundId::Background3,
            },
        }
    }

    pub const fn affine_background_id(self) -> Option<GbaAffineBackgroundId> {
        match self {
            Self::Text { .. } => None,
            Self::Affine { background_id, .. } => Some(background_id),
        }
    }

    pub const fn text_background_pixel(self) -> Option<GbaPpuTextBackgroundPixel> {
        match self {
            Self::Text { background_pixel, .. } => Some(background_pixel),
            Self::Affine { .. } => None,
        }
    }

    pub const fn affine_background_pixel(self) -> Option<GbaPpuAffineBackgroundPixel> {
        match self {
            Self::Text { .. } => None,
            Self::Affine { background_pixel, .. } => Some(background_pixel),
        }
    }

    pub const fn color(self) -> GbaPpuColor {
        match self {
            Self::Text { background_pixel, .. } => background_pixel.color(),
            Self::Affine { background_pixel, .. } => background_pixel.color(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuMode1ScanlineOutputPixel {
    color: GbaPpuColor,
    frontmost_background: Option<GbaPpuMode1ScanlineOutputBackgroundPixel>,
    frontmost_object: Option<GbaPpuObjectPixel>,
    backdrop_color: GbaPpuColor,
    alpha_target_2_background: Option<GbaPpuMode1ScanlineOutputBackgroundPixel>,
    alpha_blended_with_backdrop: bool,
}

impl GbaPpuMode1ScanlineOutputPixel {
    const fn empty() -> Self {
        Self {
            color: GbaPpuColor::new(0),
            frontmost_background: None,
            frontmost_object: None,
            backdrop_color: GbaPpuColor::new(0),
            alpha_target_2_background: None,
            alpha_blended_with_backdrop: false,
        }
    }

    const fn from_backdrop_color(backdrop_color: GbaPpuColor) -> Self {
        Self {
            color: backdrop_color,
            frontmost_background: None,
            frontmost_object: None,
            backdrop_color,
            alpha_target_2_background: None,
            alpha_blended_with_backdrop: false,
        }
    }

    fn from_frontmost_background(
        frontmost_background: GbaPpuMode1ScanlineOutputBackgroundPixel,
        backdrop_color: GbaPpuColor,
        alpha_target_2_background: Option<GbaPpuMode1ScanlineOutputBackgroundPixel>,
        alpha_blended_with_backdrop: bool,
        alpha_target_2_color: Option<GbaPpuColor>,
        alpha_coefficients: emulation_gba_io::GbaBlendAlphaCoefficients,
    ) -> Self {
        let color = match alpha_target_2_color {
            Some(alpha_target_2_color) => alpha_target_2_color.alpha_blend(frontmost_background.color(), alpha_coefficients),
            None => frontmost_background.color(),
        };

        Self {
            color,
            frontmost_background: Some(frontmost_background),
            frontmost_object: None,
            backdrop_color,
            alpha_target_2_background,
            alpha_blended_with_backdrop,
        }
    }

    fn from_frontmost_object(
        frontmost_object: GbaPpuObjectPixel,
        backdrop_color: GbaPpuColor,
        alpha_target_2_background: Option<GbaPpuMode1ScanlineOutputBackgroundPixel>,
        alpha_blended_with_backdrop: bool,
        alpha_target_2_color: Option<GbaPpuColor>,
        alpha_coefficients: emulation_gba_io::GbaBlendAlphaCoefficients,
    ) -> Self {
        let color = match alpha_target_2_color {
            Some(alpha_target_2_color) => alpha_target_2_color.alpha_blend(frontmost_object.color(), alpha_coefficients),
            None => frontmost_object.color(),
        };

        Self {
            color,
            frontmost_background: None,
            frontmost_object: Some(frontmost_object),
            backdrop_color,
            alpha_target_2_background,
            alpha_blended_with_backdrop,
        }
    }

    pub const fn color(self) -> GbaPpuColor {
        self.color
    }

    pub const fn frontmost_background(self) -> Option<GbaPpuMode1ScanlineOutputBackgroundPixel> {
        self.frontmost_background
    }

    pub const fn frontmost_object(self) -> Option<GbaPpuObjectPixel> {
        self.frontmost_object
    }

    pub const fn backdrop_color(self) -> GbaPpuColor {
        self.backdrop_color
    }

    pub const fn alpha_target_2_background(self) -> Option<GbaPpuMode1ScanlineOutputBackgroundPixel> {
        self.alpha_target_2_background
    }

    pub const fn alpha_blended_with_backdrop(self) -> bool {
        self.alpha_blended_with_backdrop
    }

    pub const fn uses_backdrop_only(self) -> bool {
        self.frontmost_background.is_none() && self.frontmost_object.is_none()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuMode1ScanlineOutput {
    scanline: u16,
    pixels: [GbaPpuMode1ScanlineOutputPixel; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
}

impl GbaPpuMode1ScanlineOutput {
    const fn forced_blank(scanline: u16) -> Self {
        Self {
            scanline,
            pixels: [GBA_PPU_FORCED_BLANK_MODE_1_SCANLINE_OUTPUT_PIXEL; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
        }
    }

    pub const fn scanline(self) -> u16 {
        self.scanline
    }

    pub fn pixel(
        self,
        pixel: u16,
    ) -> Option<GbaPpuMode1ScanlineOutputPixel> {
        self.pixels.get(pixel as usize).copied()
    }

    pub fn pixels(&self) -> &[GbaPpuMode1ScanlineOutputPixel] {
        &self.pixels
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuResolvedMode1OutputCandidate {
    compositing_candidate: GbaPpuScanlineCompositingCandidate,
    background: Option<GbaPpuMode1ScanlineOutputBackgroundPixel>,
    color: GbaPpuColor,
}

impl GbaPpuResolvedMode1OutputCandidate {
    const fn from_background(
        compositing_candidate: GbaPpuScanlineCompositingCandidate,
        background: GbaPpuMode1ScanlineOutputBackgroundPixel,
    ) -> Self {
        Self {
            compositing_candidate,
            background: Some(background),
            color: background.color(),
        }
    }

    const fn from_backdrop(
        compositing_candidate: GbaPpuScanlineCompositingCandidate,
        backdrop_color: GbaPpuColor,
    ) -> Self {
        Self {
            compositing_candidate,
            background: None,
            color: backdrop_color,
        }
    }

    const fn background(self) -> Option<GbaPpuMode1ScanlineOutputBackgroundPixel> {
        self.background
    }

    const fn color(self) -> GbaPpuColor {
        self.color
    }

    const fn target_1_color_effect_enabled(self) -> bool {
        self.compositing_candidate.target_1_color_effect_enabled()
    }

    const fn target_2_color_effect_enabled(self) -> bool {
        self.compositing_candidate.target_2_color_effect_enabled()
    }
}

impl GbaPpuScanlinePreparation {
    pub fn resolve_mode_1_scanline_output(
        self,
        memory_map: &GbaMemoryMap,
    ) -> Result<Option<GbaPpuMode1ScanlineOutput>, DolrusError> {
        if self.display_control().display_mode() != 1 {
            return Ok(None);
        }
        if self.display_control().forced_blank() {
            return Ok(Some(GbaPpuMode1ScanlineOutput::forced_blank(self.scanline())));
        }

        let layer_plan = self.resolve_layer_plan();
        let compositing_plan = layer_plan.resolve_compositing_plan();
        let backdrop_plan = compositing_plan.resolve_backdrop_plan(memory_map.read_palette_entry(0)?);
        let object_cache = self.resolve_object_cache(memory_map)?;
        let mut pixels = [GBA_PPU_EMPTY_MODE_1_SCANLINE_OUTPUT_PIXEL; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        let mut text_background_caches = [GbaPpuTextBackgroundPixelCache::new(); GBA_BACKGROUND_COUNT];
        let compositing_segments = compositing_plan.segments();
        let backdrop_segments = backdrop_plan.segments();
        let mut compositing_segment_index = 0;
        let mut backdrop_segment_index = 0;
        let mut pixel = 0;

        while pixel < GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
            let compositing_segment = compositing_segments
                .get(compositing_segment_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("mode 1 scanline output could not find a compositing segment for pixel {pixel}")))?;
            if pixel < compositing_segment.start_pixel() || pixel >= compositing_segment.end_pixel() {
                return Err(DolrusError::new(format!(
                    "mode 1 scanline output found an invalid compositing segment range {}..{} for pixel {pixel}",
                    compositing_segment.start_pixel(),
                    compositing_segment.end_pixel()
                )));
            }
            let backdrop_segment = backdrop_segments
                .get(backdrop_segment_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("mode 1 scanline output could not find a backdrop segment for pixel {pixel}")))?;
            if pixel < backdrop_segment.start_pixel() || pixel >= backdrop_segment.end_pixel() {
                return Err(DolrusError::new(format!(
                    "mode 1 scanline output found an invalid backdrop segment range {}..{} for pixel {pixel}",
                    backdrop_segment.start_pixel(),
                    backdrop_segment.end_pixel()
                )));
            }

            let span_end_pixel = compositing_segment
                .end_pixel()
                .min(backdrop_segment.end_pixel());
            if span_end_pixel <= pixel {
                return Err(DolrusError::new(format!(
                    "mode 1 scanline output found a non-advancing segment span at pixel {pixel}"
                )));
            }

            while pixel < span_end_pixel {
                pixels[pixel as usize] = resolve_mode_1_scanline_output_pixel(
                    self,
                    memory_map,
                    layer_plan,
                    compositing_segment,
                    backdrop_segment,
                    &object_cache,
                    &mut text_background_caches,
                    pixel,
                )?;
                pixel += 1;
            }

            if pixel == compositing_segment.end_pixel() {
                compositing_segment_index += 1;
            }
            if pixel == backdrop_segment.end_pixel() {
                backdrop_segment_index += 1;
            }
        }

        Ok(Some(GbaPpuMode1ScanlineOutput {
            scanline: self.scanline(),
            pixels,
        }))
    }
}

fn resolve_mode_1_scanline_output_pixel(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    layer_plan: GbaPpuScanlineLayerPlan,
    compositing_segment: GbaPpuScanlineCompositingSegment,
    backdrop_segment: GbaPpuScanlineBackdropSegment,
    object_cache: &GbaPpuScanlineObjectCache,
    text_background_caches: &mut [GbaPpuTextBackgroundPixelCache; GBA_BACKGROUND_COUNT],
    pixel: u16,
) -> Result<GbaPpuMode1ScanlineOutputPixel, DolrusError> {
    let backdrop_color = backdrop_segment.backdrop_color();
    let (resolved_candidates, resolved_candidate_count) = resolve_mode_1_output_candidates(
        scanline_preparation,
        memory_map,
        layer_plan,
        compositing_segment,
        backdrop_color,
        text_background_caches,
        pixel,
    )?;
    let Some(frontmost_candidate) = first_mode_1_resolved_candidate(&resolved_candidates, resolved_candidate_count) else {
        return Err(DolrusError::new(format!(
            "mode 1 scanline output resolved no visible candidate for pixel {pixel}"
        )));
    };
    let frontmost_object = scanline_preparation.resolve_object_pixel_from_visibility_with_cache(memory_map, layer_plan.visibility(), object_cache, pixel)?;

    if let Some(frontmost_object) =
        frontmost_object.filter(|frontmost_object| object_pixel_is_frontmost_over_candidate(*frontmost_object, frontmost_candidate.compositing_candidate))
    {
        if !object_pixel_can_alpha_blend(
            scanline_preparation.blend_control().effect(),
            scanline_preparation.blend_alpha_coefficients(),
            compositing_segment,
            frontmost_object,
        ) {
            return Ok(GbaPpuMode1ScanlineOutputPixel::from_frontmost_object(
                frontmost_object,
                backdrop_color,
                None,
                false,
                None,
                scanline_preparation.blend_alpha_coefficients(),
            ));
        }

        let alpha_target_2_candidate = next_mode_1_alpha_target_2_candidate(&resolved_candidates, resolved_candidate_count, 0);

        return Ok(GbaPpuMode1ScanlineOutputPixel::from_frontmost_object(
            frontmost_object,
            backdrop_color,
            alpha_target_2_candidate.and_then(GbaPpuResolvedMode1OutputCandidate::background),
            alpha_target_2_candidate
                .map(GbaPpuResolvedMode1OutputCandidate::background)
                .flatten()
                .is_none()
                && alpha_target_2_candidate.is_some(),
            alpha_target_2_candidate.map(GbaPpuResolvedMode1OutputCandidate::color),
            scanline_preparation.blend_alpha_coefficients(),
        ));
    }

    let Some(frontmost_background) = frontmost_candidate.background() else {
        return Ok(GbaPpuMode1ScanlineOutputPixel::from_backdrop_color(backdrop_color));
    };

    if !alpha_effect_is_active(scanline_preparation.blend_control().effect(), scanline_preparation.blend_alpha_coefficients())
        || !frontmost_candidate.target_1_color_effect_enabled()
    {
        return Ok(GbaPpuMode1ScanlineOutputPixel::from_frontmost_background(
            frontmost_background,
            backdrop_color,
            None,
            false,
            None,
            scanline_preparation.blend_alpha_coefficients(),
        ));
    }

    let alpha_target_2_candidate = next_mode_1_alpha_target_2_candidate(&resolved_candidates, resolved_candidate_count, 1);

    Ok(GbaPpuMode1ScanlineOutputPixel::from_frontmost_background(
        frontmost_background,
        backdrop_color,
        alpha_target_2_candidate.and_then(GbaPpuResolvedMode1OutputCandidate::background),
        alpha_target_2_candidate
            .map(GbaPpuResolvedMode1OutputCandidate::background)
            .flatten()
            .is_none()
            && alpha_target_2_candidate.is_some(),
        alpha_target_2_candidate.map(GbaPpuResolvedMode1OutputCandidate::color),
        scanline_preparation.blend_alpha_coefficients(),
    ))
}

fn resolve_mode_1_output_candidates(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    layer_plan: GbaPpuScanlineLayerPlan,
    compositing_segment: GbaPpuScanlineCompositingSegment,
    backdrop_color: GbaPpuColor,
    text_background_caches: &mut [GbaPpuTextBackgroundPixelCache; GBA_BACKGROUND_COUNT],
    pixel: u16,
) -> Result<
    (
        [Option<GbaPpuResolvedMode1OutputCandidate>; GBA_PPU_MODE_1_SCANLINE_OUTPUT_CANDIDATE_COUNT],
        usize,
    ),
    DolrusError,
> {
    let mut resolved_candidates = [None; GBA_PPU_MODE_1_SCANLINE_OUTPUT_CANDIDATE_COUNT];
    let mut resolved_candidate_count = 0;

    for compositing_candidate_index in 0..compositing_segment.candidate_count() {
        let Some(compositing_candidate) = compositing_segment.candidate(compositing_candidate_index) else {
            continue;
        };
        match compositing_candidate {
            GbaPpuScanlineCompositingCandidate::Background(background_layer) => {
                let background = match background_layer.render_kind() {
                    crate::GbaPpuBackgroundRenderKind::Text => scanline_preparation
                        .resolve_text_background_pixel_from_background_layer_with_cache(
                            memory_map,
                            background_layer,
                            pixel,
                            &mut text_background_caches[background_layer.background_id().index()],
                        )?
                        .map(|background_pixel| GbaPpuMode1ScanlineOutputBackgroundPixel::from_text(background_layer.background_id(), background_pixel)),
                    crate::GbaPpuBackgroundRenderKind::Affine => {
                        let Some(background_id) = affine_background_id(background_layer.background_id()) else {
                            continue;
                        };

                        scanline_preparation
                            .resolve_affine_background_pixel_from_layer_plan(memory_map, layer_plan, background_id, pixel)?
                            .map(|background_pixel| GbaPpuMode1ScanlineOutputBackgroundPixel::from_affine(background_id, background_pixel))
                    }
                    crate::GbaPpuBackgroundRenderKind::BitmapMode3
                    | crate::GbaPpuBackgroundRenderKind::BitmapMode4
                    | crate::GbaPpuBackgroundRenderKind::BitmapMode5 => {
                        return Err(DolrusError::new("mode 1 scanline output only supports text and affine background layers"));
                    }
                };
                let Some(background) = background else {
                    continue;
                };
                resolved_candidates[resolved_candidate_count] = Some(GbaPpuResolvedMode1OutputCandidate::from_background(compositing_candidate, background));
                resolved_candidate_count += 1;
            }
            GbaPpuScanlineCompositingCandidate::Backdrop(_) => {
                resolved_candidates[resolved_candidate_count] = Some(GbaPpuResolvedMode1OutputCandidate::from_backdrop(compositing_candidate, backdrop_color));
                resolved_candidate_count += 1;
            }
        }
    }

    Ok((resolved_candidates, resolved_candidate_count))
}

fn first_mode_1_resolved_candidate(
    resolved_candidates: &[Option<GbaPpuResolvedMode1OutputCandidate>; GBA_PPU_MODE_1_SCANLINE_OUTPUT_CANDIDATE_COUNT],
    resolved_candidate_count: usize,
) -> Option<GbaPpuResolvedMode1OutputCandidate> {
    next_mode_1_candidate_from_index(resolved_candidates, resolved_candidate_count, 0)
}

fn next_mode_1_alpha_target_2_candidate(
    resolved_candidates: &[Option<GbaPpuResolvedMode1OutputCandidate>; GBA_PPU_MODE_1_SCANLINE_OUTPUT_CANDIDATE_COUNT],
    resolved_candidate_count: usize,
    starting_candidate_index: usize,
) -> Option<GbaPpuResolvedMode1OutputCandidate> {
    let mut candidate_index = starting_candidate_index;
    while let Some(candidate) = next_mode_1_candidate_from_index(resolved_candidates, resolved_candidate_count, candidate_index) {
        if candidate.target_2_color_effect_enabled() {
            return Some(candidate);
        }
        candidate_index += 1;
    }

    None
}

fn next_mode_1_candidate_from_index(
    resolved_candidates: &[Option<GbaPpuResolvedMode1OutputCandidate>; GBA_PPU_MODE_1_SCANLINE_OUTPUT_CANDIDATE_COUNT],
    resolved_candidate_count: usize,
    candidate_index: usize,
) -> Option<GbaPpuResolvedMode1OutputCandidate> {
    if candidate_index >= resolved_candidate_count {
        return None;
    }

    resolved_candidates[candidate_index]
}

const fn affine_background_id(background_id: GbaBackgroundId) -> Option<GbaAffineBackgroundId> {
    match background_id {
        GbaBackgroundId::Background2 => Some(GbaAffineBackgroundId::Background2),
        GbaBackgroundId::Background3 => Some(GbaAffineBackgroundId::Background3),
        GbaBackgroundId::Background0 | GbaBackgroundId::Background1 => None,
    }
}
