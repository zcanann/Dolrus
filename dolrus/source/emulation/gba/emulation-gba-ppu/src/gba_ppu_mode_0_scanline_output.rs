use common_errors::DolrusError;
use emulation_gba_io::GbaBackgroundId;
use emulation_gba_memory::GbaMemoryMap;

use crate::{
    GbaPpuColor, GbaPpuMode0RenderContext, GbaPpuObjectPixel, GbaPpuScanlineBackdropSegment, GbaPpuScanlineCompositingCandidate,
    GbaPpuScanlineCompositingSegment, GbaPpuScanlinePreparation, GbaPpuScanlineWorkspace, GbaPpuTextBackgroundPixel, alpha_effect_is_active,
    object_pixel_can_alpha_blend, object_pixel_is_frontmost_over_candidate,
};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const GBA_PPU_EMPTY_MODE_0_SCANLINE_OUTPUT_PIXEL: GbaPpuMode0ScanlineOutputPixel = GbaPpuMode0ScanlineOutputPixel::empty();
const GBA_PPU_FORCED_BLANK_COLOR: GbaPpuColor = GbaPpuColor::new(0x7FFF);
const GBA_PPU_FORCED_BLANK_MODE_0_SCANLINE_OUTPUT_PIXEL: GbaPpuMode0ScanlineOutputPixel =
    GbaPpuMode0ScanlineOutputPixel::from_backdrop_color(GBA_PPU_FORCED_BLANK_COLOR);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuMode0ScanlineOutputBackgroundPixel {
    background_id: GbaBackgroundId,
    background_pixel: GbaPpuTextBackgroundPixel,
}

impl GbaPpuMode0ScanlineOutputBackgroundPixel {
    const fn new(
        background_id: GbaBackgroundId,
        background_pixel: GbaPpuTextBackgroundPixel,
    ) -> Self {
        Self {
            background_id,
            background_pixel,
        }
    }

    pub const fn background_id(self) -> GbaBackgroundId {
        self.background_id
    }

    pub const fn background_pixel(self) -> GbaPpuTextBackgroundPixel {
        self.background_pixel
    }

    pub const fn color(self) -> GbaPpuColor {
        self.background_pixel.color()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuMode0ScanlineOutputPixel {
    color: GbaPpuColor,
    frontmost_background: Option<GbaPpuMode0ScanlineOutputBackgroundPixel>,
    frontmost_object: Option<GbaPpuObjectPixel>,
    backdrop_color: GbaPpuColor,
    alpha_target_2_background: Option<GbaPpuMode0ScanlineOutputBackgroundPixel>,
    alpha_blended_with_backdrop: bool,
}

impl GbaPpuMode0ScanlineOutputPixel {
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
        frontmost_background: GbaPpuMode0ScanlineOutputBackgroundPixel,
        backdrop_color: GbaPpuColor,
        alpha_target_2_background: Option<GbaPpuMode0ScanlineOutputBackgroundPixel>,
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
        alpha_target_2_background: Option<GbaPpuMode0ScanlineOutputBackgroundPixel>,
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

    pub const fn frontmost_background(self) -> Option<GbaPpuMode0ScanlineOutputBackgroundPixel> {
        self.frontmost_background
    }

    pub const fn frontmost_object(self) -> Option<GbaPpuObjectPixel> {
        self.frontmost_object
    }

    pub const fn backdrop_color(self) -> GbaPpuColor {
        self.backdrop_color
    }

    pub const fn alpha_target_2_background(self) -> Option<GbaPpuMode0ScanlineOutputBackgroundPixel> {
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
pub struct GbaPpuMode0ScanlineOutput {
    scanline: u16,
    pixels: [GbaPpuMode0ScanlineOutputPixel; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    colors: [GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
}

impl GbaPpuMode0ScanlineOutput {
    const fn forced_blank(scanline: u16) -> Self {
        Self {
            scanline,
            pixels: [GBA_PPU_FORCED_BLANK_MODE_0_SCANLINE_OUTPUT_PIXEL; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            colors: [GBA_PPU_FORCED_BLANK_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
        }
    }

    pub const fn scanline(self) -> u16 {
        self.scanline
    }

    pub fn pixel(
        self,
        pixel: u16,
    ) -> Option<GbaPpuMode0ScanlineOutputPixel> {
        self.pixels.get(pixel as usize).copied()
    }

    pub fn pixels(&self) -> &[GbaPpuMode0ScanlineOutputPixel] {
        &self.pixels
    }

    pub fn colors(&self) -> &[GbaPpuColor] {
        &self.colors
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuResolvedMode0OutputCandidate {
    compositing_candidate: GbaPpuScanlineCompositingCandidate,
    background: Option<GbaPpuMode0ScanlineOutputBackgroundPixel>,
    color: GbaPpuColor,
}

impl GbaPpuResolvedMode0OutputCandidate {
    const fn from_background(
        compositing_candidate: GbaPpuScanlineCompositingCandidate,
        background: GbaPpuMode0ScanlineOutputBackgroundPixel,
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

    const fn background(self) -> Option<GbaPpuMode0ScanlineOutputBackgroundPixel> {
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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaPpuResolvedMode0Candidates {
    frontmost: Option<GbaPpuResolvedMode0OutputCandidate>,
    object_alpha_target_2: Option<GbaPpuResolvedMode0OutputCandidate>,
    background_alpha_target_2: Option<GbaPpuResolvedMode0OutputCandidate>,
}

impl GbaPpuScanlinePreparation {
    pub fn resolve_mode_0_scanline_output(
        self,
        memory_map: &GbaMemoryMap,
    ) -> Result<Option<GbaPpuMode0ScanlineOutput>, DolrusError> {
        let mut workspace = GbaPpuScanlineWorkspace::new();
        self.resolve_mode_0_scanline_output_with_workspace(memory_map, &mut workspace)
    }

    pub(crate) fn resolve_mode_0_scanline_output_with_workspace(
        self,
        memory_map: &GbaMemoryMap,
        workspace: &mut GbaPpuScanlineWorkspace,
    ) -> Result<Option<GbaPpuMode0ScanlineOutput>, DolrusError> {
        if self.display_control().display_mode() != 0 {
            return Ok(None);
        }
        if self.display_control().forced_blank() {
            return Ok(Some(GbaPpuMode0ScanlineOutput::forced_blank(self.scanline())));
        }

        let render_context = self
            .prepare_mode_0_render_context(memory_map)?
            .ok_or_else(|| DolrusError::new("mode 0 render context unexpectedly missing for a non-blank mode 0 scanline"))?;
        workspace.clear();
        build_mode_0_text_background_rows(&render_context, memory_map, workspace)?;
        render_context
            .scanline_preparation()
            .build_frontmost_object_row_with_cache(memory_map, render_context.visibility(), render_context.object_cache(), workspace)?;
        let mut pixels = [GBA_PPU_EMPTY_MODE_0_SCANLINE_OUTPUT_PIXEL; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        let mut colors = [GbaPpuColor::new(0); GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        let compositing_segments = render_context.compositing_segments();
        let backdrop_segments = render_context.backdrop_segments();
        let mut compositing_segment_index = 0;
        let mut backdrop_segment_index = 0;
        let mut pixel = 0;

        while pixel < GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
            let compositing_segment = compositing_segments
                .get(compositing_segment_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("mode 0 scanline output could not find a compositing segment for pixel {pixel}")))?;
            if pixel < compositing_segment.start_pixel() || pixel >= compositing_segment.end_pixel() {
                return Err(DolrusError::new(format!(
                    "mode 0 scanline output found an invalid compositing segment range {}..{} for pixel {pixel}",
                    compositing_segment.start_pixel(),
                    compositing_segment.end_pixel()
                )));
            }
            let backdrop_segment = backdrop_segments
                .get(backdrop_segment_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("mode 0 scanline output could not find a backdrop segment for pixel {pixel}")))?;
            if pixel < backdrop_segment.start_pixel() || pixel >= backdrop_segment.end_pixel() {
                return Err(DolrusError::new(format!(
                    "mode 0 scanline output found an invalid backdrop segment range {}..{} for pixel {pixel}",
                    backdrop_segment.start_pixel(),
                    backdrop_segment.end_pixel()
                )));
            }

            let span_end_pixel = compositing_segment
                .end_pixel()
                .min(backdrop_segment.end_pixel());
            if span_end_pixel <= pixel {
                return Err(DolrusError::new(format!(
                    "mode 0 scanline output found a non-advancing segment span at pixel {pixel}"
                )));
            }

            while pixel < span_end_pixel {
                let resolved_pixel = resolve_mode_0_scanline_output_pixel(&render_context, compositing_segment, backdrop_segment, workspace, pixel)?;
                let pixel_index = pixel as usize;
                colors[pixel_index] = resolved_pixel.color();
                pixels[pixel_index] = resolved_pixel;
                workspace.record_mode_0_pixel(pixel, resolved_pixel);
                pixel += 1;
            }

            if pixel == compositing_segment.end_pixel() {
                compositing_segment_index += 1;
            }
            if pixel == backdrop_segment.end_pixel() {
                backdrop_segment_index += 1;
            }
        }

        Ok(Some(GbaPpuMode0ScanlineOutput {
            scanline: render_context.scanline(),
            pixels,
            colors,
        }))
    }
}

fn build_mode_0_text_background_rows(
    render_context: &GbaPpuMode0RenderContext,
    memory_map: &GbaMemoryMap,
    workspace: &mut GbaPpuScanlineWorkspace,
) -> Result<(), DolrusError> {
    let scanline_preparation = render_context.scanline_preparation();

    for layer_segment in render_context.layer_segments() {
        let start_pixel = u16::from(layer_segment.start_pixel());
        let end_pixel = u16::from(layer_segment.end_pixel());

        for background_id in GbaBackgroundId::ALL {
            let Some(background_layer) = layer_segment.background_layer(background_id) else {
                continue;
            };
            if background_layer.render_kind() != crate::GbaPpuBackgroundRenderKind::Text {
                return Err(DolrusError::new("mode 0 render context only supports text background layers"));
            }

            let mut pixel = start_pixel;

            while pixel < end_pixel {
                let Some((source_x, source_y)) = scanline_preparation.text_background_source_pixel_coordinates(background_layer, pixel) else {
                    workspace.record_text_background_pixel(background_id, pixel, None);
                    pixel += 1;
                    continue;
                };
                let source_tile_x = source_x / 8;
                let source_tile_y = source_y / 8;
                let source_row_y = source_y % 8;
                let row_colors = {
                    let background_cache = &mut workspace.text_background_caches_mut()[background_id.index()];
                    scanline_preparation.cached_text_background_row_colors(memory_map, background_layer, source_x, source_y, background_cache)?
                };
                let mut span_end_pixel = pixel + 1;

                while span_end_pixel < end_pixel {
                    let Some((next_source_x, next_source_y)) = scanline_preparation.text_background_source_pixel_coordinates(background_layer, span_end_pixel)
                    else {
                        break;
                    };
                    if (next_source_x / 8) != source_tile_x || (next_source_y / 8) != source_tile_y || (next_source_y % 8) != source_row_y {
                        break;
                    }
                    span_end_pixel += 1;
                }

                while pixel < span_end_pixel {
                    let (span_source_x, span_source_y) = scanline_preparation
                        .text_background_source_pixel_coordinates(background_layer, pixel)
                        .ok_or_else(|| DolrusError::new("mode 0 text background source coordinates unexpectedly disappeared inside a row span"))?;
                    let source_local_x = usize::from(span_source_x % 8);
                    let background_pixel = row_colors[source_local_x].map(|base_color| {
                        scanline_preparation.text_background_pixel_from_resolved_color(background_layer, span_source_x, span_source_y, base_color)
                    });
                    workspace.record_text_background_pixel(background_id, pixel, background_pixel);
                    pixel += 1;
                }
            }
        }
    }

    Ok(())
}

fn resolve_mode_0_scanline_output_pixel(
    render_context: &GbaPpuMode0RenderContext,
    compositing_segment: GbaPpuScanlineCompositingSegment,
    backdrop_segment: GbaPpuScanlineBackdropSegment,
    workspace: &GbaPpuScanlineWorkspace,
    pixel: u16,
) -> Result<GbaPpuMode0ScanlineOutputPixel, DolrusError> {
    let backdrop_color = backdrop_segment.backdrop_color();
    let resolved_candidates = resolve_mode_0_output_candidates(render_context, compositing_segment, backdrop_color, workspace, pixel)?;
    let Some(frontmost_candidate) = resolved_candidates.frontmost else {
        return Err(DolrusError::new(format!(
            "mode 0 scanline output resolved no visible candidate for pixel {pixel}"
        )));
    };
    let frontmost_object = workspace.frontmost_object_pixel(pixel);

    if let Some(frontmost_object) =
        frontmost_object.filter(|frontmost_object| object_pixel_is_frontmost_over_candidate(*frontmost_object, frontmost_candidate.compositing_candidate))
    {
        if !object_pixel_can_alpha_blend(
            render_context.blend_control().effect(),
            render_context.blend_alpha_coefficients(),
            compositing_segment,
            frontmost_object,
        ) {
            return Ok(GbaPpuMode0ScanlineOutputPixel::from_frontmost_object(
                frontmost_object,
                backdrop_color,
                None,
                false,
                None,
                render_context.blend_alpha_coefficients(),
            ));
        }

        let alpha_target_2_candidate = resolved_candidates.object_alpha_target_2;

        return Ok(GbaPpuMode0ScanlineOutputPixel::from_frontmost_object(
            frontmost_object,
            backdrop_color,
            alpha_target_2_candidate.and_then(GbaPpuResolvedMode0OutputCandidate::background),
            alpha_target_2_candidate
                .map(GbaPpuResolvedMode0OutputCandidate::background)
                .flatten()
                .is_none()
                && alpha_target_2_candidate.is_some(),
            alpha_target_2_candidate.map(GbaPpuResolvedMode0OutputCandidate::color),
            render_context.blend_alpha_coefficients(),
        ));
    }

    let Some(frontmost_background) = frontmost_candidate.background() else {
        return Ok(GbaPpuMode0ScanlineOutputPixel::from_backdrop_color(backdrop_color));
    };

    if !alpha_effect_is_active(render_context.blend_control().effect(), render_context.blend_alpha_coefficients())
        || !frontmost_candidate.target_1_color_effect_enabled()
    {
        return Ok(GbaPpuMode0ScanlineOutputPixel::from_frontmost_background(
            frontmost_background,
            backdrop_color,
            None,
            false,
            None,
            render_context.blend_alpha_coefficients(),
        ));
    }

    let alpha_target_2_candidate = resolved_candidates.background_alpha_target_2;

    Ok(GbaPpuMode0ScanlineOutputPixel::from_frontmost_background(
        frontmost_background,
        backdrop_color,
        alpha_target_2_candidate.and_then(GbaPpuResolvedMode0OutputCandidate::background),
        alpha_target_2_candidate
            .map(GbaPpuResolvedMode0OutputCandidate::background)
            .flatten()
            .is_none()
            && alpha_target_2_candidate.is_some(),
        alpha_target_2_candidate.map(GbaPpuResolvedMode0OutputCandidate::color),
        render_context.blend_alpha_coefficients(),
    ))
}

fn resolve_mode_0_output_candidates(
    _render_context: &GbaPpuMode0RenderContext,
    compositing_segment: GbaPpuScanlineCompositingSegment,
    backdrop_color: GbaPpuColor,
    workspace: &GbaPpuScanlineWorkspace,
    pixel: u16,
) -> Result<GbaPpuResolvedMode0Candidates, DolrusError> {
    let mut resolved_candidates = GbaPpuResolvedMode0Candidates::default();

    for compositing_candidate_index in 0..compositing_segment.candidate_count() {
        let Some(compositing_candidate) = compositing_segment.candidate(compositing_candidate_index) else {
            continue;
        };
        let resolved_candidate = match compositing_candidate {
            GbaPpuScanlineCompositingCandidate::Background(background_layer) => {
                if background_layer.render_kind() != crate::GbaPpuBackgroundRenderKind::Text {
                    return Err(DolrusError::new("mode 0 scanline output only supports text background layers"));
                }

                let Some(background_pixel) = workspace.text_background_pixel(background_layer.background_id(), pixel) else {
                    continue;
                };
                GbaPpuResolvedMode0OutputCandidate::from_background(
                    compositing_candidate,
                    GbaPpuMode0ScanlineOutputBackgroundPixel::new(background_layer.background_id(), background_pixel),
                )
            }
            GbaPpuScanlineCompositingCandidate::Backdrop(_) => GbaPpuResolvedMode0OutputCandidate::from_backdrop(compositing_candidate, backdrop_color),
        };

        if resolved_candidates.frontmost.is_none() {
            resolved_candidates.frontmost = Some(resolved_candidate);
        } else if resolved_candidate.target_2_color_effect_enabled() && resolved_candidates.background_alpha_target_2.is_none() {
            resolved_candidates.background_alpha_target_2 = Some(resolved_candidate);
        }

        if resolved_candidate.target_2_color_effect_enabled() && resolved_candidates.object_alpha_target_2.is_none() {
            resolved_candidates.object_alpha_target_2 = Some(resolved_candidate);
        }
    }

    Ok(resolved_candidates)
}
