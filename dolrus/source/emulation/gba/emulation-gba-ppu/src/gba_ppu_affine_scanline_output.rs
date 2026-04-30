use common_errors::DolrusError;
use emulation_gba_io::{GbaAffineBackgroundId, GbaBackgroundId};
use emulation_gba_memory::GbaMemoryMap;

use crate::{
    GbaPpuAffineBackgroundPixel, GbaPpuColor, GbaPpuObjectPixel, GbaPpuScanlineBackdropPlan, GbaPpuScanlineCompositingCandidate, GbaPpuScanlineCompositingPlan,
    GbaPpuScanlineLayerPlan, GbaPpuScanlineObjectCache, GbaPpuScanlinePreparation, GbaPpuScanlineWorkspace, alpha_effect_is_active,
    object_pixel_can_alpha_blend, object_pixel_is_frontmost_over_candidate,
};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const GBA_PPU_AFFINE_SCANLINE_OUTPUT_CANDIDATE_COUNT: usize = 3;
const GBA_PPU_EMPTY_AFFINE_SCANLINE_OUTPUT_PIXEL: GbaPpuAffineScanlineOutputPixel = GbaPpuAffineScanlineOutputPixel::empty();
const GBA_PPU_FORCED_BLANK_COLOR: GbaPpuColor = GbaPpuColor::new(0x7FFF);
const GBA_PPU_FORCED_BLANK_AFFINE_SCANLINE_OUTPUT_PIXEL: GbaPpuAffineScanlineOutputPixel =
    GbaPpuAffineScanlineOutputPixel::from_backdrop_color(GBA_PPU_FORCED_BLANK_COLOR);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuAffineScanlineOutputBackgroundPixel {
    background_id: GbaAffineBackgroundId,
    background_pixel: GbaPpuAffineBackgroundPixel,
}

impl GbaPpuAffineScanlineOutputBackgroundPixel {
    const fn new(
        background_id: GbaAffineBackgroundId,
        background_pixel: GbaPpuAffineBackgroundPixel,
    ) -> Self {
        Self {
            background_id,
            background_pixel,
        }
    }

    pub const fn background_id(self) -> GbaAffineBackgroundId {
        self.background_id
    }

    pub const fn background_pixel(self) -> GbaPpuAffineBackgroundPixel {
        self.background_pixel
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuAffineScanlineOutputPixel {
    color: GbaPpuColor,
    frontmost_background: Option<GbaPpuAffineScanlineOutputBackgroundPixel>,
    frontmost_object: Option<GbaPpuObjectPixel>,
    backdrop_color: GbaPpuColor,
    alpha_target_2_background: Option<GbaPpuAffineScanlineOutputBackgroundPixel>,
    alpha_blended_with_backdrop: bool,
}

impl GbaPpuAffineScanlineOutputPixel {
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
        frontmost_background: GbaPpuAffineScanlineOutputBackgroundPixel,
        backdrop_color: GbaPpuColor,
        alpha_target_2_background: Option<GbaPpuAffineScanlineOutputBackgroundPixel>,
        alpha_blended_with_backdrop: bool,
        alpha_target_2_color: Option<GbaPpuColor>,
        alpha_coefficients: emulation_gba_io::GbaBlendAlphaCoefficients,
    ) -> Self {
        let color = match alpha_target_2_color {
            Some(alpha_target_2_color) => alpha_target_2_color.alpha_blend(frontmost_background.background_pixel().color(), alpha_coefficients),
            None => frontmost_background.background_pixel().color(),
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
        alpha_target_2_background: Option<GbaPpuAffineScanlineOutputBackgroundPixel>,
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

    pub const fn frontmost_background(self) -> Option<GbaPpuAffineScanlineOutputBackgroundPixel> {
        self.frontmost_background
    }

    pub const fn frontmost_object(self) -> Option<GbaPpuObjectPixel> {
        self.frontmost_object
    }

    pub const fn backdrop_color(self) -> GbaPpuColor {
        self.backdrop_color
    }

    pub const fn alpha_target_2_background(self) -> Option<GbaPpuAffineScanlineOutputBackgroundPixel> {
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
pub struct GbaPpuAffineScanlineOutput {
    scanline: u16,
    pixels: [GbaPpuAffineScanlineOutputPixel; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    colors: [GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
}

impl GbaPpuAffineScanlineOutput {
    const fn forced_blank(scanline: u16) -> Self {
        Self {
            scanline,
            pixels: [GBA_PPU_FORCED_BLANK_AFFINE_SCANLINE_OUTPUT_PIXEL; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            colors: [GBA_PPU_FORCED_BLANK_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
        }
    }

    pub const fn scanline(self) -> u16 {
        self.scanline
    }

    pub fn pixel(
        self,
        pixel: u16,
    ) -> Option<GbaPpuAffineScanlineOutputPixel> {
        self.pixels.get(pixel as usize).copied()
    }

    pub fn pixels(&self) -> &[GbaPpuAffineScanlineOutputPixel] {
        &self.pixels
    }

    pub fn colors(&self) -> &[GbaPpuColor] {
        &self.colors
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuResolvedAffineOutputCandidate {
    compositing_candidate: GbaPpuScanlineCompositingCandidate,
    background: Option<GbaPpuAffineScanlineOutputBackgroundPixel>,
    color: GbaPpuColor,
}

impl GbaPpuResolvedAffineOutputCandidate {
    const fn from_background(
        compositing_candidate: GbaPpuScanlineCompositingCandidate,
        background: GbaPpuAffineScanlineOutputBackgroundPixel,
    ) -> Self {
        Self {
            compositing_candidate,
            background: Some(background),
            color: background.background_pixel().color(),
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

    const fn background(self) -> Option<GbaPpuAffineScanlineOutputBackgroundPixel> {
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
    pub fn resolve_affine_scanline_output(
        self,
        memory_map: &GbaMemoryMap,
    ) -> Result<Option<GbaPpuAffineScanlineOutput>, DolrusError> {
        if self.display_control().display_mode() != 2 {
            return Ok(None);
        }
        if self.display_control().forced_blank() {
            return Ok(Some(GbaPpuAffineScanlineOutput::forced_blank(self.scanline())));
        }

        let layer_plan = self.resolve_layer_plan();
        let compositing_plan = layer_plan.resolve_compositing_plan();
        let backdrop_plan = compositing_plan.resolve_backdrop_plan(memory_map.read_palette_entry(0)?);
        let object_cache = self.resolve_object_cache_for_visibility(memory_map, layer_plan.visibility())?;
        let mut pixels = [GBA_PPU_EMPTY_AFFINE_SCANLINE_OUTPUT_PIXEL; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        let mut colors = [GbaPpuColor::new(0); GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        let mut object_row_cache = crate::GbaPpuScanlineObjectRowCache::new();

        for pixel in 0..GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
            let resolved_pixel = resolve_affine_scanline_output_pixel(
                self,
                memory_map,
                layer_plan,
                compositing_plan,
                backdrop_plan,
                &object_cache,
                &mut object_row_cache,
                pixel,
            )?;
            let pixel_index = pixel as usize;
            colors[pixel_index] = resolved_pixel.color();
            pixels[pixel_index] = resolved_pixel;
        }

        Ok(Some(GbaPpuAffineScanlineOutput {
            scanline: self.scanline(),
            pixels,
            colors,
        }))
    }

    pub(crate) fn write_affine_scanline_colors_with_workspace(
        self,
        memory_map: &GbaMemoryMap,
        expected_scanline: u16,
        workspace: &mut GbaPpuScanlineWorkspace,
        destination: &mut [GbaPpuColor],
    ) -> Result<(), DolrusError> {
        if self.display_control().display_mode() != 2 {
            return Err(DolrusError::new("affine color writer requires display mode 2"));
        }
        if self.scanline() != expected_scanline {
            return Err(DolrusError::new(format!(
                "gba affine color write expected scanline {expected_scanline} but resolved scanline {}",
                self.scanline()
            )));
        }
        debug_assert_eq!(destination.len(), GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT);

        if self.display_control().forced_blank() {
            destination.fill(GBA_PPU_FORCED_BLANK_COLOR);
            return Ok(());
        }

        let layer_plan = self.resolve_layer_plan();
        let compositing_plan = layer_plan.resolve_compositing_plan();
        let backdrop_plan = compositing_plan.resolve_backdrop_plan(memory_map.read_palette_entry(0)?);
        self.resolve_object_cache_for_visibility_into(memory_map, layer_plan.visibility(), workspace.object_cache_mut())?;
        workspace.begin_frontmost_object_row_cache();
        let (object_cache, object_row_cache) = workspace.object_cache_and_row_cache_mut();

        for pixel in 0..GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
            destination[pixel as usize] = resolve_affine_scanline_output_pixel(
                self,
                memory_map,
                layer_plan,
                compositing_plan,
                backdrop_plan,
                object_cache,
                object_row_cache,
                pixel,
            )?
            .color();
        }

        Ok(())
    }
}

fn resolve_affine_scanline_output_pixel(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    layer_plan: GbaPpuScanlineLayerPlan,
    compositing_plan: GbaPpuScanlineCompositingPlan,
    backdrop_plan: GbaPpuScanlineBackdropPlan,
    object_cache: &GbaPpuScanlineObjectCache,
    object_row_cache: &mut crate::GbaPpuScanlineObjectRowCache,
    pixel: u16,
) -> Result<GbaPpuAffineScanlineOutputPixel, DolrusError> {
    let compositing_segment = compositing_plan
        .segment_containing_pixel(pixel)
        .ok_or_else(|| DolrusError::new(format!("affine scanline output could not find a compositing segment for pixel {pixel}")))?;
    let backdrop_segment = backdrop_plan
        .segment_containing_pixel(pixel)
        .ok_or_else(|| DolrusError::new(format!("affine scanline output could not find a backdrop segment for pixel {pixel}")))?;
    let backdrop_color = backdrop_segment.backdrop_color();
    let resolved_candidates = resolve_affine_output_candidates(scanline_preparation, memory_map, layer_plan, compositing_segment, backdrop_color, pixel)?;
    let frontmost_candidate = resolved_candidates
        .iter()
        .flatten()
        .copied()
        .next()
        .ok_or_else(|| DolrusError::new(format!("affine scanline output resolved no visible candidate for pixel {pixel}")))?;
    let frontmost_object =
        scanline_preparation.resolve_object_pixel_from_visibility_with_row_cache(memory_map, layer_plan.visibility(), object_cache, object_row_cache, pixel)?;

    if let Some(frontmost_object) =
        frontmost_object.filter(|frontmost_object| object_pixel_is_frontmost_over_candidate(*frontmost_object, frontmost_candidate.compositing_candidate))
    {
        if !object_pixel_can_alpha_blend(
            scanline_preparation.blend_control().effect(),
            scanline_preparation.blend_alpha_coefficients(),
            compositing_segment,
            frontmost_object,
        ) {
            return Ok(GbaPpuAffineScanlineOutputPixel::from_frontmost_object(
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

        return Ok(GbaPpuAffineScanlineOutputPixel::from_frontmost_object(
            frontmost_object,
            backdrop_color,
            alpha_target_2_candidate.and_then(GbaPpuResolvedAffineOutputCandidate::background),
            alpha_target_2_candidate
                .map(GbaPpuResolvedAffineOutputCandidate::background)
                .flatten()
                .is_none()
                && alpha_target_2_candidate.is_some(),
            alpha_target_2_candidate.map(GbaPpuResolvedAffineOutputCandidate::color),
            scanline_preparation.blend_alpha_coefficients(),
        ));
    }

    let Some(frontmost_background) = frontmost_candidate.background() else {
        return Ok(GbaPpuAffineScanlineOutputPixel::from_backdrop_color(backdrop_color));
    };

    if !alpha_effect_is_active(scanline_preparation.blend_control().effect(), scanline_preparation.blend_alpha_coefficients())
        || !frontmost_candidate.target_1_color_effect_enabled()
    {
        return Ok(GbaPpuAffineScanlineOutputPixel::from_frontmost_background(
            frontmost_background,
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

    Ok(GbaPpuAffineScanlineOutputPixel::from_frontmost_background(
        frontmost_background,
        backdrop_color,
        alpha_target_2_candidate.and_then(GbaPpuResolvedAffineOutputCandidate::background),
        alpha_target_2_candidate
            .map(GbaPpuResolvedAffineOutputCandidate::background)
            .flatten()
            .is_none()
            && alpha_target_2_candidate.is_some(),
        alpha_target_2_candidate.map(GbaPpuResolvedAffineOutputCandidate::color),
        scanline_preparation.blend_alpha_coefficients(),
    ))
}

fn resolve_affine_output_candidates(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    layer_plan: GbaPpuScanlineLayerPlan,
    compositing_segment: crate::GbaPpuScanlineCompositingSegment,
    backdrop_color: GbaPpuColor,
    pixel: u16,
) -> Result<[Option<GbaPpuResolvedAffineOutputCandidate>; GBA_PPU_AFFINE_SCANLINE_OUTPUT_CANDIDATE_COUNT], DolrusError> {
    let mut resolved_candidates = [None; GBA_PPU_AFFINE_SCANLINE_OUTPUT_CANDIDATE_COUNT];
    let mut resolved_candidate_count = 0;

    for compositing_candidate in compositing_segment.candidates() {
        match compositing_candidate {
            GbaPpuScanlineCompositingCandidate::Background(background_layer) => {
                let Some(background_id) = affine_background_id(background_layer.background_id()) else {
                    continue;
                };
                let Some(background_pixel) =
                    scanline_preparation.resolve_affine_background_pixel_from_layer_plan(memory_map, layer_plan, background_id, pixel)?
                else {
                    continue;
                };
                resolved_candidates[resolved_candidate_count] = Some(GbaPpuResolvedAffineOutputCandidate::from_background(
                    compositing_candidate,
                    GbaPpuAffineScanlineOutputBackgroundPixel::new(background_id, background_pixel),
                ));
                resolved_candidate_count += 1;
            }
            GbaPpuScanlineCompositingCandidate::Backdrop(_) => {
                resolved_candidates[resolved_candidate_count] = Some(GbaPpuResolvedAffineOutputCandidate::from_backdrop(compositing_candidate, backdrop_color));
                resolved_candidate_count += 1;
            }
        }
    }

    Ok(resolved_candidates)
}

const fn affine_background_id(background_id: GbaBackgroundId) -> Option<GbaAffineBackgroundId> {
    match background_id {
        GbaBackgroundId::Background2 => Some(GbaAffineBackgroundId::Background2),
        GbaBackgroundId::Background3 => Some(GbaAffineBackgroundId::Background3),
        GbaBackgroundId::Background0 | GbaBackgroundId::Background1 => None,
    }
}
