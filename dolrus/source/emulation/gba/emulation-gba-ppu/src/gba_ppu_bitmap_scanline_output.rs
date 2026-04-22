use common_errors::DolrusError;
use emulation_gba_io::GbaBackgroundId;
use emulation_gba_memory::GbaMemoryMap;

use crate::{
    GbaPpuBitmapBackgroundPixel, GbaPpuColor, GbaPpuObjectPixel, GbaPpuScanlineBackdropPlan, GbaPpuScanlineCompositingCandidate, GbaPpuScanlineCompositingPlan,
    GbaPpuScanlineLayerPlan, GbaPpuScanlineObjectCache, GbaPpuScanlinePreparation, alpha_effect_is_active, object_pixel_can_alpha_blend,
    object_pixel_is_frontmost_over_candidate,
};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const GBA_PPU_BITMAP_SCANLINE_OUTPUT_CANDIDATE_COUNT: usize = 2;
const GBA_PPU_EMPTY_BITMAP_SCANLINE_OUTPUT_PIXEL: GbaPpuBitmapScanlineOutputPixel = GbaPpuBitmapScanlineOutputPixel::empty();
const GBA_PPU_FORCED_BLANK_COLOR: GbaPpuColor = GbaPpuColor::new(0x7FFF);
const GBA_PPU_FORCED_BLANK_BITMAP_SCANLINE_OUTPUT_PIXEL: GbaPpuBitmapScanlineOutputPixel =
    GbaPpuBitmapScanlineOutputPixel::from_backdrop_color(GBA_PPU_FORCED_BLANK_COLOR);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuBitmapScanlineOutputPixel {
    color: GbaPpuColor,
    frontmost_bitmap_background: Option<GbaPpuBitmapBackgroundPixel>,
    frontmost_object: Option<GbaPpuObjectPixel>,
    backdrop_color: GbaPpuColor,
    alpha_target_2_bitmap_background: Option<GbaPpuBitmapBackgroundPixel>,
    alpha_blended_with_backdrop: bool,
}

impl GbaPpuBitmapScanlineOutputPixel {
    const fn empty() -> Self {
        Self {
            color: GbaPpuColor::new(0),
            frontmost_bitmap_background: None,
            frontmost_object: None,
            backdrop_color: GbaPpuColor::new(0),
            alpha_target_2_bitmap_background: None,
            alpha_blended_with_backdrop: false,
        }
    }

    const fn from_backdrop_color(backdrop_color: GbaPpuColor) -> Self {
        Self {
            color: backdrop_color,
            frontmost_bitmap_background: None,
            frontmost_object: None,
            backdrop_color,
            alpha_target_2_bitmap_background: None,
            alpha_blended_with_backdrop: false,
        }
    }

    fn from_frontmost_bitmap_background(
        frontmost_bitmap_background: GbaPpuBitmapBackgroundPixel,
        backdrop_color: GbaPpuColor,
        alpha_target_2_bitmap_background: Option<GbaPpuBitmapBackgroundPixel>,
        alpha_blended_with_backdrop: bool,
        alpha_target_2_color: Option<GbaPpuColor>,
        alpha_coefficients: emulation_gba_io::GbaBlendAlphaCoefficients,
    ) -> Self {
        let color = match alpha_target_2_color {
            Some(alpha_target_2_color) => alpha_target_2_color.alpha_blend(frontmost_bitmap_background.color(), alpha_coefficients),
            None => frontmost_bitmap_background.color(),
        };

        Self {
            color,
            frontmost_bitmap_background: Some(frontmost_bitmap_background),
            frontmost_object: None,
            backdrop_color,
            alpha_target_2_bitmap_background,
            alpha_blended_with_backdrop,
        }
    }

    fn from_frontmost_object(
        frontmost_object: GbaPpuObjectPixel,
        backdrop_color: GbaPpuColor,
        alpha_target_2_bitmap_background: Option<GbaPpuBitmapBackgroundPixel>,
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
            frontmost_bitmap_background: None,
            frontmost_object: Some(frontmost_object),
            backdrop_color,
            alpha_target_2_bitmap_background,
            alpha_blended_with_backdrop,
        }
    }

    pub const fn color(self) -> GbaPpuColor {
        self.color
    }

    pub const fn frontmost_bitmap_background(self) -> Option<GbaPpuBitmapBackgroundPixel> {
        self.frontmost_bitmap_background
    }

    pub const fn bitmap_background_pixel(self) -> Option<GbaPpuBitmapBackgroundPixel> {
        self.frontmost_bitmap_background
    }

    pub const fn frontmost_object(self) -> Option<GbaPpuObjectPixel> {
        self.frontmost_object
    }

    pub const fn backdrop_color(self) -> GbaPpuColor {
        self.backdrop_color
    }

    pub const fn alpha_target_2_bitmap_background(self) -> Option<GbaPpuBitmapBackgroundPixel> {
        self.alpha_target_2_bitmap_background
    }

    pub const fn alpha_blended_with_backdrop(self) -> bool {
        self.alpha_blended_with_backdrop
    }

    pub const fn uses_backdrop_only(self) -> bool {
        self.frontmost_bitmap_background.is_none() && self.frontmost_object.is_none()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuBitmapScanlineOutput {
    scanline: u16,
    pixels: [GbaPpuBitmapScanlineOutputPixel; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    colors: [GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
}

impl GbaPpuBitmapScanlineOutput {
    const fn forced_blank(scanline: u16) -> Self {
        Self {
            scanline,
            pixels: [GBA_PPU_FORCED_BLANK_BITMAP_SCANLINE_OUTPUT_PIXEL; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            colors: [GBA_PPU_FORCED_BLANK_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
        }
    }

    pub const fn scanline(self) -> u16 {
        self.scanline
    }

    pub fn pixel(
        self,
        pixel: u16,
    ) -> Option<GbaPpuBitmapScanlineOutputPixel> {
        self.pixels.get(pixel as usize).copied()
    }

    pub fn pixels(&self) -> &[GbaPpuBitmapScanlineOutputPixel] {
        &self.pixels
    }

    pub fn colors(&self) -> &[GbaPpuColor] {
        &self.colors
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuResolvedBitmapOutputCandidate {
    compositing_candidate: GbaPpuScanlineCompositingCandidate,
    bitmap_background_pixel: Option<GbaPpuBitmapBackgroundPixel>,
    color: GbaPpuColor,
}

impl GbaPpuResolvedBitmapOutputCandidate {
    const fn from_bitmap_background_pixel(
        compositing_candidate: GbaPpuScanlineCompositingCandidate,
        bitmap_background_pixel: GbaPpuBitmapBackgroundPixel,
    ) -> Self {
        Self {
            compositing_candidate,
            bitmap_background_pixel: Some(bitmap_background_pixel),
            color: bitmap_background_pixel.color(),
        }
    }

    const fn from_backdrop(
        compositing_candidate: GbaPpuScanlineCompositingCandidate,
        backdrop_color: GbaPpuColor,
    ) -> Self {
        Self {
            compositing_candidate,
            bitmap_background_pixel: None,
            color: backdrop_color,
        }
    }

    const fn bitmap_background_pixel(self) -> Option<GbaPpuBitmapBackgroundPixel> {
        self.bitmap_background_pixel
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
    pub fn resolve_bitmap_scanline_output(
        self,
        memory_map: &GbaMemoryMap,
    ) -> Result<Option<GbaPpuBitmapScanlineOutput>, DolrusError> {
        if !matches!(self.display_control().display_mode(), 3 | 4 | 5) {
            return Ok(None);
        }
        if self.display_control().forced_blank() {
            return Ok(Some(GbaPpuBitmapScanlineOutput::forced_blank(self.scanline())));
        }

        let layer_plan = self.resolve_layer_plan();
        let compositing_plan = layer_plan.resolve_compositing_plan();
        let backdrop_plan = compositing_plan.resolve_backdrop_plan(memory_map.read_palette_entry(0)?);
        let object_cache = self.resolve_object_cache(memory_map)?;
        let mut pixels = [GBA_PPU_EMPTY_BITMAP_SCANLINE_OUTPUT_PIXEL; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        let mut colors = [GbaPpuColor::new(0); GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];

        for pixel in 0..GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
            let resolved_pixel = resolve_bitmap_scanline_output_pixel(self, memory_map, layer_plan, compositing_plan, backdrop_plan, &object_cache, pixel)?;
            let pixel_index = pixel as usize;
            colors[pixel_index] = resolved_pixel.color();
            pixels[pixel_index] = resolved_pixel;
        }

        Ok(Some(GbaPpuBitmapScanlineOutput {
            scanline: self.scanline(),
            pixels,
            colors,
        }))
    }
}

fn resolve_bitmap_scanline_output_pixel(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    layer_plan: GbaPpuScanlineLayerPlan,
    compositing_plan: GbaPpuScanlineCompositingPlan,
    backdrop_plan: GbaPpuScanlineBackdropPlan,
    object_cache: &GbaPpuScanlineObjectCache,
    pixel: u16,
) -> Result<GbaPpuBitmapScanlineOutputPixel, DolrusError> {
    let compositing_segment = compositing_plan
        .segment_containing_pixel(pixel)
        .ok_or_else(|| DolrusError::new(format!("bitmap scanline output could not find a compositing segment for pixel {pixel}")))?;
    let backdrop_segment = backdrop_plan
        .segment_containing_pixel(pixel)
        .ok_or_else(|| DolrusError::new(format!("bitmap scanline output could not find a backdrop segment for pixel {pixel}")))?;
    let backdrop_color = backdrop_segment.backdrop_color();
    let resolved_candidates = resolve_bitmap_output_candidates(scanline_preparation, memory_map, layer_plan, compositing_segment, backdrop_color, pixel)?;
    let frontmost_candidate = resolved_candidates
        .iter()
        .flatten()
        .copied()
        .next()
        .ok_or_else(|| DolrusError::new(format!("bitmap scanline output resolved no visible candidate for pixel {pixel}")))?;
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
            return Ok(GbaPpuBitmapScanlineOutputPixel::from_frontmost_object(
                frontmost_object,
                backdrop_color,
                None,
                false,
                None,
                scanline_preparation.blend_alpha_coefficients(),
            ));
        }

        let alpha_target_2_candidate = resolved_candidates
            .iter()
            .flatten()
            .copied()
            .find(|candidate| candidate.target_2_color_effect_enabled());

        return Ok(GbaPpuBitmapScanlineOutputPixel::from_frontmost_object(
            frontmost_object,
            backdrop_color,
            alpha_target_2_candidate.and_then(GbaPpuResolvedBitmapOutputCandidate::bitmap_background_pixel),
            alpha_target_2_candidate
                .map(GbaPpuResolvedBitmapOutputCandidate::bitmap_background_pixel)
                .flatten()
                .is_none()
                && alpha_target_2_candidate.is_some(),
            alpha_target_2_candidate.map(GbaPpuResolvedBitmapOutputCandidate::color),
            scanline_preparation.blend_alpha_coefficients(),
        ));
    }

    let Some(frontmost_bitmap_background) = frontmost_candidate.bitmap_background_pixel() else {
        return Ok(GbaPpuBitmapScanlineOutputPixel::from_backdrop_color(backdrop_color));
    };

    if !alpha_effect_is_active(scanline_preparation.blend_control().effect(), scanline_preparation.blend_alpha_coefficients())
        || !frontmost_candidate.target_1_color_effect_enabled()
    {
        return Ok(GbaPpuBitmapScanlineOutputPixel::from_frontmost_bitmap_background(
            frontmost_bitmap_background,
            backdrop_color,
            None,
            false,
            None,
            scanline_preparation.blend_alpha_coefficients(),
        ));
    }

    let alpha_target_2_candidate = resolved_candidates
        .iter()
        .flatten()
        .copied()
        .skip(1)
        .find(|candidate| candidate.target_2_color_effect_enabled());

    Ok(GbaPpuBitmapScanlineOutputPixel::from_frontmost_bitmap_background(
        frontmost_bitmap_background,
        backdrop_color,
        alpha_target_2_candidate.and_then(GbaPpuResolvedBitmapOutputCandidate::bitmap_background_pixel),
        alpha_target_2_candidate
            .map(GbaPpuResolvedBitmapOutputCandidate::bitmap_background_pixel)
            .flatten()
            .is_none()
            && alpha_target_2_candidate.is_some(),
        alpha_target_2_candidate.map(GbaPpuResolvedBitmapOutputCandidate::color),
        scanline_preparation.blend_alpha_coefficients(),
    ))
}

fn resolve_bitmap_output_candidates(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    layer_plan: GbaPpuScanlineLayerPlan,
    compositing_segment: crate::GbaPpuScanlineCompositingSegment,
    backdrop_color: GbaPpuColor,
    pixel: u16,
) -> Result<[Option<GbaPpuResolvedBitmapOutputCandidate>; GBA_PPU_BITMAP_SCANLINE_OUTPUT_CANDIDATE_COUNT], DolrusError> {
    let mut resolved_candidates = [None; GBA_PPU_BITMAP_SCANLINE_OUTPUT_CANDIDATE_COUNT];
    let mut resolved_candidate_count = 0;

    for compositing_candidate in compositing_segment.candidates() {
        match compositing_candidate {
            GbaPpuScanlineCompositingCandidate::Background(background_layer) => {
                if background_layer.background_id() != GbaBackgroundId::Background2
                    || !matches!(
                        background_layer.render_kind(),
                        crate::GbaPpuBackgroundRenderKind::BitmapMode3
                            | crate::GbaPpuBackgroundRenderKind::BitmapMode4
                            | crate::GbaPpuBackgroundRenderKind::BitmapMode5
                    )
                {
                    return Err(DolrusError::new("bitmap scanline output only supports GBA bitmap BG2 layers"));
                }

                let Some(bitmap_background_pixel) = scanline_preparation.resolve_bitmap_background_pixel_from_layer_plan(memory_map, layer_plan, pixel)? else {
                    continue;
                };

                resolved_candidates[resolved_candidate_count] = Some(GbaPpuResolvedBitmapOutputCandidate::from_bitmap_background_pixel(
                    compositing_candidate,
                    bitmap_background_pixel,
                ));
                resolved_candidate_count += 1;
            }
            GbaPpuScanlineCompositingCandidate::Backdrop(_) => {
                resolved_candidates[resolved_candidate_count] = Some(GbaPpuResolvedBitmapOutputCandidate::from_backdrop(compositing_candidate, backdrop_color));
                resolved_candidate_count += 1;
            }
        }
    }

    Ok(resolved_candidates)
}
