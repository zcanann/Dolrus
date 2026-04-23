use common_errors::DolrusError;
use emulation_gba_io::{GBA_BACKGROUND_COUNT, GbaBackgroundId};
use emulation_gba_memory::GbaMemoryMap;

use crate::{
    GbaPpuBackdropLayer, GbaPpuBackgroundLayer, GbaPpuColor, GbaPpuMode0RenderContext, GbaPpuObjectPixel, GbaPpuScanlineBackdropSegment,
    GbaPpuScanlineCompositingCandidate, GbaPpuScanlineCompositingSegment, GbaPpuScanlinePreparation, GbaPpuScanlineWorkspace, GbaPpuTextBackgroundPixel,
    alpha_effect_is_active, object_mode_can_alpha_blend, object_priority_is_frontmost_over_candidate,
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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaPpuMode0AlphaTarget2 {
    background: Option<GbaPpuMode0ScanlineOutputBackgroundPixel>,
    color: Option<GbaPpuColor>,
    blended_with_backdrop: bool,
}

impl GbaPpuMode0AlphaTarget2 {
    const fn from_background(background: GbaPpuMode0ScanlineOutputBackgroundPixel) -> Self {
        Self {
            background: Some(background),
            color: Some(background.color()),
            blended_with_backdrop: false,
        }
    }

    const fn from_backdrop(backdrop_color: GbaPpuColor) -> Self {
        Self {
            background: None,
            color: Some(backdrop_color),
            blended_with_backdrop: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuMode0SpanCompositionContext {
    background_layers: [Option<GbaPpuBackgroundLayer>; GBA_BACKGROUND_COUNT],
    background_layer_count: usize,
    backdrop_layer: GbaPpuBackdropLayer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuMode0CommonRenderState {
    scanline_preparation: GbaPpuScanlinePreparation,
    layer_plan: crate::GbaPpuScanlineLayerPlan,
    compositing_plan: crate::GbaPpuScanlineCompositingPlan,
    backdrop_plan: crate::GbaPpuScanlineBackdropPlan,
    object_cache: crate::GbaPpuScanlineObjectCache,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaPpuMode0VisibleBackgroundState {
    frontmost_background: Option<(usize, GbaPpuBackgroundLayer)>,
    object_alpha_target_2_background: Option<(usize, GbaPpuBackgroundLayer)>,
    background_alpha_target_2_background: Option<(usize, GbaPpuBackgroundLayer)>,
}

impl GbaPpuMode0VisibleBackgroundState {
    fn frontmost_background_color(
        self,
        workspace: &GbaPpuScanlineWorkspace,
        pixel: u16,
    ) -> Result<Option<GbaPpuColor>, DolrusError> {
        let Some((_, frontmost_background_layer)) = self.frontmost_background else {
            return Ok(None);
        };

        let frontmost_background_color = workspace
            .text_background_color(frontmost_background_layer.background_id(), pixel)
            .ok_or_else(|| DolrusError::new("mode 0 visible background color unexpectedly disappeared while resolving span composition"))?;

        Ok(Some(frontmost_background_color))
    }

    fn frontmost_background_pixel(
        self,
        workspace: &GbaPpuScanlineWorkspace,
        pixel: u16,
    ) -> Result<Option<GbaPpuMode0ScanlineOutputBackgroundPixel>, DolrusError> {
        let Some((_, frontmost_background_layer)) = self.frontmost_background else {
            return Ok(None);
        };

        let frontmost_background_pixel = workspace
            .text_background_pixel(frontmost_background_layer.background_id(), pixel)
            .ok_or_else(|| DolrusError::new("mode 0 visible background unexpectedly disappeared while resolving span composition"))?;

        Ok(Some(GbaPpuMode0ScanlineOutputBackgroundPixel::new(
            frontmost_background_layer.background_id(),
            frontmost_background_pixel,
        )))
    }

    fn object_alpha_target_2(
        self,
        span_context: GbaPpuMode0SpanCompositionContext,
        workspace: &GbaPpuScanlineWorkspace,
        pixel: u16,
        backdrop_color: GbaPpuColor,
    ) -> Result<Option<GbaPpuMode0AlphaTarget2>, DolrusError> {
        let Some((_, target_2_background_layer)) = self.object_alpha_target_2_background else {
            return Ok(if span_context.backdrop_layer.target_2_color_effect_enabled() {
                Some(GbaPpuMode0AlphaTarget2::from_backdrop(backdrop_color))
            } else {
                None
            });
        };

        let target_2_background_pixel = workspace
            .text_background_pixel(target_2_background_layer.background_id(), pixel)
            .ok_or_else(|| DolrusError::new("mode 0 target-2 background unexpectedly disappeared while resolving span composition"))?;

        Ok(Some(GbaPpuMode0AlphaTarget2::from_background(GbaPpuMode0ScanlineOutputBackgroundPixel::new(
            target_2_background_layer.background_id(),
            target_2_background_pixel,
        ))))
    }

    fn object_alpha_target_2_color(
        self,
        span_context: GbaPpuMode0SpanCompositionContext,
        workspace: &GbaPpuScanlineWorkspace,
        pixel: u16,
        backdrop_color: GbaPpuColor,
    ) -> Result<Option<GbaPpuColor>, DolrusError> {
        let Some((_, target_2_background_layer)) = self.object_alpha_target_2_background else {
            return Ok(if span_context.backdrop_layer.target_2_color_effect_enabled() {
                Some(backdrop_color)
            } else {
                None
            });
        };

        let target_2_background_color = workspace
            .text_background_color(target_2_background_layer.background_id(), pixel)
            .ok_or_else(|| DolrusError::new("mode 0 target-2 background color unexpectedly disappeared while resolving span composition"))?;

        Ok(Some(target_2_background_color))
    }

    fn background_alpha_target_2(
        self,
        span_context: GbaPpuMode0SpanCompositionContext,
        workspace: &GbaPpuScanlineWorkspace,
        pixel: u16,
        backdrop_color: GbaPpuColor,
    ) -> Result<Option<GbaPpuMode0AlphaTarget2>, DolrusError> {
        let Some((_, target_2_background_layer)) = self.background_alpha_target_2_background else {
            return Ok(if span_context.backdrop_layer.target_2_color_effect_enabled() {
                Some(GbaPpuMode0AlphaTarget2::from_backdrop(backdrop_color))
            } else {
                None
            });
        };

        let target_2_background_pixel = workspace
            .text_background_pixel(target_2_background_layer.background_id(), pixel)
            .ok_or_else(|| DolrusError::new("mode 0 target-2 background unexpectedly disappeared while resolving span composition"))?;

        Ok(Some(GbaPpuMode0AlphaTarget2::from_background(GbaPpuMode0ScanlineOutputBackgroundPixel::new(
            target_2_background_layer.background_id(),
            target_2_background_pixel,
        ))))
    }

    fn background_alpha_target_2_color(
        self,
        span_context: GbaPpuMode0SpanCompositionContext,
        workspace: &GbaPpuScanlineWorkspace,
        pixel: u16,
        backdrop_color: GbaPpuColor,
    ) -> Result<Option<GbaPpuColor>, DolrusError> {
        let Some((_, target_2_background_layer)) = self.background_alpha_target_2_background else {
            return Ok(if span_context.backdrop_layer.target_2_color_effect_enabled() {
                Some(backdrop_color)
            } else {
                None
            });
        };

        let target_2_background_color = workspace
            .text_background_color(target_2_background_layer.background_id(), pixel)
            .ok_or_else(|| DolrusError::new("mode 0 target-2 background color unexpectedly disappeared while resolving span composition"))?;

        Ok(Some(target_2_background_color))
    }
}

impl GbaPpuMode0SpanCompositionContext {
    fn from_compositing_segment(compositing_segment: GbaPpuScanlineCompositingSegment) -> Result<Self, DolrusError> {
        let mut background_layers = [None; GBA_BACKGROUND_COUNT];
        let mut background_layer_count = 0;
        let backdrop_layer = compositing_segment
            .backdrop_candidate()
            .and_then(|candidate| match candidate {
                GbaPpuScanlineCompositingCandidate::Backdrop(backdrop_layer) => Some(backdrop_layer),
                GbaPpuScanlineCompositingCandidate::Background(_) => None,
            })
            .ok_or_else(|| DolrusError::new("mode 0 span composition context could not resolve a backdrop candidate"))?;

        for compositing_candidate in compositing_segment.candidates() {
            let GbaPpuScanlineCompositingCandidate::Background(background_layer) = compositing_candidate else {
                continue;
            };
            if background_layer.render_kind() != crate::GbaPpuBackgroundRenderKind::Text {
                return Err(DolrusError::new("mode 0 span composition context only supports text background layers"));
            }
            background_layers[background_layer_count] = Some(background_layer);
            background_layer_count += 1;
        }

        Ok(Self {
            background_layers,
            background_layer_count,
            backdrop_layer,
        })
    }

    fn visible_background_state(
        self,
        workspace: &GbaPpuScanlineWorkspace,
        pixel: u16,
    ) -> GbaPpuMode0VisibleBackgroundState {
        let mut visible_background_state = GbaPpuMode0VisibleBackgroundState::default();

        for background_layer_index in 0..self.background_layer_count {
            let Some(background_layer) = self.background_layers[background_layer_index] else {
                continue;
            };
            if !workspace.has_text_background_pixel(background_layer.background_id(), pixel) {
                continue;
            }

            if visible_background_state.frontmost_background.is_none() {
                visible_background_state.frontmost_background = Some((background_layer_index, background_layer));
            }
            if !background_layer.target_2_color_effect_enabled() {
                continue;
            }
            if visible_background_state
                .object_alpha_target_2_background
                .is_none()
            {
                visible_background_state.object_alpha_target_2_background = Some((background_layer_index, background_layer));
            }
            if visible_background_state.frontmost_background.is_some()
                && visible_background_state
                    .frontmost_background
                    .map(|(frontmost_background_layer_index, _)| background_layer_index > frontmost_background_layer_index)
                    .unwrap_or(false)
                && visible_background_state
                    .background_alpha_target_2_background
                    .is_none()
            {
                visible_background_state.background_alpha_target_2_background = Some((background_layer_index, background_layer));
            }
        }

        visible_background_state
    }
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
        build_mode_0_text_background_rows(render_context.scanline_preparation(), render_context.layer_segments(), memory_map, workspace)?;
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

            let span_context = GbaPpuMode0SpanCompositionContext::from_compositing_segment(compositing_segment)?;
            while pixel < span_end_pixel {
                let resolved_pixel =
                    resolve_mode_0_scanline_output_pixel(&render_context, &span_context, compositing_segment, backdrop_segment, workspace, pixel)?;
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

    pub(crate) fn write_mode_0_scanline_colors_with_workspace(
        self,
        memory_map: &GbaMemoryMap,
        expected_scanline: u16,
        workspace: &mut GbaPpuScanlineWorkspace,
        destination: &mut [GbaPpuColor],
    ) -> Result<(), DolrusError> {
        if self.display_control().display_mode() != 0 {
            return Err(DolrusError::new("mode 0 color writer requires display mode 0"));
        }
        if self.scanline() != expected_scanline {
            return Err(DolrusError::new(format!(
                "gba mode 0 color write expected scanline {expected_scanline} but resolved scanline {}",
                self.scanline()
            )));
        }
        if self.display_control().forced_blank() {
            destination.copy_from_slice(&[GBA_PPU_FORCED_BLANK_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT]);
            return Ok(());
        }

        let common_render_state = self.prepare_mode_0_common_render_state(memory_map)?;
        workspace.clear();
        build_mode_0_text_background_rows(
            common_render_state.scanline_preparation,
            common_render_state.layer_plan.segments(),
            memory_map,
            workspace,
        )?;
        common_render_state
            .scanline_preparation()
            .build_frontmost_object_row_with_cache(memory_map, common_render_state.visibility(), common_render_state.object_cache(), workspace)?;
        let compositing_segments = common_render_state.compositing_segments();
        let backdrop_segments = common_render_state.backdrop_segments();
        let mut compositing_segment_index = 0;
        let mut backdrop_segment_index = 0;
        let mut pixel = 0;

        while pixel < GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
            let compositing_segment = compositing_segments
                .get(compositing_segment_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("mode 0 scanline color write could not find a compositing segment for pixel {pixel}")))?;
            if pixel < compositing_segment.start_pixel() || pixel >= compositing_segment.end_pixel() {
                return Err(DolrusError::new(format!(
                    "mode 0 scanline color write found an invalid compositing segment range {}..{} for pixel {pixel}",
                    compositing_segment.start_pixel(),
                    compositing_segment.end_pixel()
                )));
            }
            let backdrop_segment = backdrop_segments
                .get(backdrop_segment_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("mode 0 scanline color write could not find a backdrop segment for pixel {pixel}")))?;
            if pixel < backdrop_segment.start_pixel() || pixel >= backdrop_segment.end_pixel() {
                return Err(DolrusError::new(format!(
                    "mode 0 scanline color write found an invalid backdrop segment range {}..{} for pixel {pixel}",
                    backdrop_segment.start_pixel(),
                    backdrop_segment.end_pixel()
                )));
            }

            let span_end_pixel = compositing_segment
                .end_pixel()
                .min(backdrop_segment.end_pixel());
            if span_end_pixel <= pixel {
                return Err(DolrusError::new(format!(
                    "mode 0 scanline color write found a non-advancing segment span at pixel {pixel}"
                )));
            }

            let span_context = GbaPpuMode0SpanCompositionContext::from_compositing_segment(compositing_segment)?;
            while pixel < span_end_pixel {
                destination[pixel as usize] = resolve_mode_0_scanline_color(
                    common_render_state.scanline_preparation(),
                    &span_context,
                    compositing_segment,
                    backdrop_segment,
                    workspace,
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

        Ok(())
    }

    fn prepare_mode_0_common_render_state(
        self,
        memory_map: &GbaMemoryMap,
    ) -> Result<GbaPpuMode0CommonRenderState, DolrusError> {
        let layer_plan = self.resolve_layer_plan();
        let compositing_plan = layer_plan.resolve_compositing_plan();
        let backdrop_plan = compositing_plan.resolve_backdrop_plan(memory_map.read_palette_entry(0)?);
        let object_cache = self.resolve_object_cache_for_visibility(memory_map, layer_plan.visibility())?;

        Ok(GbaPpuMode0CommonRenderState {
            scanline_preparation: self,
            layer_plan,
            compositing_plan,
            backdrop_plan,
            object_cache,
        })
    }
}

impl GbaPpuMode0CommonRenderState {
    const fn scanline_preparation(self) -> GbaPpuScanlinePreparation {
        self.scanline_preparation
    }

    const fn visibility(self) -> crate::GbaPpuScanlineVisibility {
        self.layer_plan.visibility()
    }

    fn compositing_segments(&self) -> &[crate::GbaPpuScanlineCompositingSegment] {
        self.compositing_plan.segments()
    }

    fn backdrop_segments(&self) -> &[crate::GbaPpuScanlineBackdropSegment] {
        self.backdrop_plan.segments()
    }

    fn object_cache(&self) -> &crate::GbaPpuScanlineObjectCache {
        &self.object_cache
    }
}

fn build_mode_0_text_background_rows(
    scanline_preparation: GbaPpuScanlinePreparation,
    layer_segments: &[crate::GbaPpuScanlineLayerSegment],
    memory_map: &GbaMemoryMap,
    workspace: &mut GbaPpuScanlineWorkspace,
) -> Result<(), DolrusError> {
    for layer_segment in layer_segments {
        let start_pixel = u16::from(layer_segment.start_pixel());
        let end_pixel = u16::from(layer_segment.end_pixel());

        for background_id in GbaBackgroundId::ALL {
            let Some(background_layer) = layer_segment.background_layer(background_id) else {
                continue;
            };
            if background_layer.render_kind() != crate::GbaPpuBackgroundRenderKind::Text {
                return Err(DolrusError::new("mode 0 render context only supports text background layers"));
            }

            if background_layer.control().mosaic_enabled() {
                build_mode_0_text_background_row_pixels_with_source_queries(
                    scanline_preparation,
                    memory_map,
                    workspace,
                    background_id,
                    background_layer,
                    start_pixel,
                    end_pixel,
                )?;
            } else {
                build_mode_0_text_background_row_pixels_without_mosaic(
                    scanline_preparation,
                    memory_map,
                    workspace,
                    background_id,
                    background_layer,
                    start_pixel,
                    end_pixel,
                )?;
            }
        }
    }

    Ok(())
}

fn build_mode_0_text_background_row_pixels_without_mosaic(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    workspace: &mut GbaPpuScanlineWorkspace,
    background_id: GbaBackgroundId,
    background_layer: GbaPpuBackgroundLayer,
    start_pixel: u16,
    end_pixel: u16,
) -> Result<(), DolrusError> {
    let background_width_mask = mode_0_text_background_width_mask(background_layer);
    let mut pixel = start_pixel;

    while pixel < end_pixel {
        let (mut source_x, source_y) = scanline_preparation
            .text_background_source_pixel_coordinates(background_layer, pixel)
            .ok_or_else(|| DolrusError::new("mode 0 non-mosaic text background source coordinates unexpectedly disappeared"))?;
        let row_colors = {
            let background_cache = &mut workspace.text_background_caches_mut()[background_id.index()];
            scanline_preparation.cached_text_background_row_colors(memory_map, background_layer, source_x, source_y, background_cache)?
        };
        let span_end_pixel = (pixel + (8 - (source_x % 8))).min(end_pixel);
        let mut source_local_x = usize::from(source_x % 8);

        while pixel < span_end_pixel {
            let background_pixel = row_colors[source_local_x]
                .map(|base_color| scanline_preparation.text_background_pixel_from_resolved_color(background_layer, source_x, source_y, base_color));
            workspace.record_text_background_pixel(background_id, pixel, background_pixel);
            pixel += 1;
            source_x = source_x.wrapping_add(1) & background_width_mask;
            source_local_x += 1;
        }
    }

    Ok(())
}

fn build_mode_0_text_background_row_pixels_with_source_queries(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    workspace: &mut GbaPpuScanlineWorkspace,
    background_id: GbaBackgroundId,
    background_layer: GbaPpuBackgroundLayer,
    start_pixel: u16,
    end_pixel: u16,
) -> Result<(), DolrusError> {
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
            let Some((next_source_x, next_source_y)) = scanline_preparation.text_background_source_pixel_coordinates(background_layer, span_end_pixel) else {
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
            let background_pixel = row_colors[source_local_x]
                .map(|base_color| scanline_preparation.text_background_pixel_from_resolved_color(background_layer, span_source_x, span_source_y, base_color));
            workspace.record_text_background_pixel(background_id, pixel, background_pixel);
            pixel += 1;
        }
    }

    Ok(())
}

const fn mode_0_text_background_width_mask(background_layer: GbaPpuBackgroundLayer) -> u16 {
    match background_layer.control().screen_size() {
        0 | 2 => 0x00FF,
        _ => 0x01FF,
    }
}

fn resolve_mode_0_scanline_color(
    scanline_preparation: GbaPpuScanlinePreparation,
    span_context: &GbaPpuMode0SpanCompositionContext,
    compositing_segment: GbaPpuScanlineCompositingSegment,
    backdrop_segment: GbaPpuScanlineBackdropSegment,
    workspace: &GbaPpuScanlineWorkspace,
    pixel: u16,
) -> Result<GbaPpuColor, DolrusError> {
    let backdrop_color = backdrop_segment.backdrop_color();
    let visible_background_state = span_context.visible_background_state(workspace, pixel);
    let frontmost_candidate = match visible_background_state.frontmost_background {
        Some((_, frontmost_background_layer)) => GbaPpuScanlineCompositingCandidate::Background(frontmost_background_layer),
        None => GbaPpuScanlineCompositingCandidate::Backdrop(span_context.backdrop_layer),
    };
    let frontmost_object_is_frontmost = workspace
        .frontmost_object_priority(pixel)
        .map(|frontmost_object_priority| object_priority_is_frontmost_over_candidate(frontmost_object_priority, frontmost_candidate))
        .unwrap_or(false);

    if frontmost_object_is_frontmost {
        let frontmost_object_mode = workspace
            .frontmost_object_mode(pixel)
            .ok_or_else(|| DolrusError::new("mode 0 frontmost object mode unexpectedly missing while resolving scanline color"))?;
        let frontmost_object_color = workspace
            .frontmost_object_color(pixel)
            .ok_or_else(|| DolrusError::new("mode 0 frontmost object color unexpectedly disappeared while resolving scanline color"))?;

        if !object_mode_can_alpha_blend(
            scanline_preparation.blend_control().effect(),
            scanline_preparation.blend_alpha_coefficients(),
            compositing_segment,
            frontmost_object_mode,
        ) {
            return Ok(frontmost_object_color);
        }

        return Ok(
            match visible_background_state.object_alpha_target_2_color(*span_context, workspace, pixel, backdrop_color)? {
                Some(alpha_target_2_color) => alpha_target_2_color.alpha_blend(frontmost_object_color, scanline_preparation.blend_alpha_coefficients()),
                None => frontmost_object_color,
            },
        );
    }

    let Some(frontmost_background_color) = visible_background_state.frontmost_background_color(workspace, pixel)? else {
        return Ok(backdrop_color);
    };

    if !alpha_effect_is_active(scanline_preparation.blend_control().effect(), scanline_preparation.blend_alpha_coefficients())
        || !frontmost_candidate.target_1_color_effect_enabled()
    {
        return Ok(frontmost_background_color);
    }

    Ok(
        match visible_background_state.background_alpha_target_2_color(*span_context, workspace, pixel, backdrop_color)? {
            Some(alpha_target_2_color) => alpha_target_2_color.alpha_blend(frontmost_background_color, scanline_preparation.blend_alpha_coefficients()),
            None => frontmost_background_color,
        },
    )
}

fn resolve_mode_0_scanline_output_pixel(
    render_context: &GbaPpuMode0RenderContext,
    span_context: &GbaPpuMode0SpanCompositionContext,
    compositing_segment: GbaPpuScanlineCompositingSegment,
    backdrop_segment: GbaPpuScanlineBackdropSegment,
    workspace: &GbaPpuScanlineWorkspace,
    pixel: u16,
) -> Result<GbaPpuMode0ScanlineOutputPixel, DolrusError> {
    let backdrop_color = backdrop_segment.backdrop_color();
    let visible_background_state = span_context.visible_background_state(workspace, pixel);
    let frontmost_candidate = match visible_background_state.frontmost_background {
        Some((_, frontmost_background_layer)) => GbaPpuScanlineCompositingCandidate::Background(frontmost_background_layer),
        None => GbaPpuScanlineCompositingCandidate::Backdrop(span_context.backdrop_layer),
    };
    let frontmost_object_is_frontmost = workspace
        .frontmost_object_priority(pixel)
        .map(|frontmost_object_priority| object_priority_is_frontmost_over_candidate(frontmost_object_priority, frontmost_candidate))
        .unwrap_or(false);

    if frontmost_object_is_frontmost {
        let frontmost_object_mode = workspace
            .frontmost_object_mode(pixel)
            .ok_or_else(|| DolrusError::new("mode 0 frontmost object mode unexpectedly missing while resolving span composition"))?;
        let frontmost_object = workspace
            .frontmost_object_pixel(pixel)
            .ok_or_else(|| DolrusError::new("mode 0 frontmost object unexpectedly disappeared while resolving span composition"))?;

        if !object_mode_can_alpha_blend(
            render_context.blend_control().effect(),
            render_context.blend_alpha_coefficients(),
            compositing_segment,
            frontmost_object_mode,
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

        let alpha_target_2 = visible_background_state.object_alpha_target_2(*span_context, workspace, pixel, backdrop_color)?;

        return Ok(GbaPpuMode0ScanlineOutputPixel::from_frontmost_object(
            frontmost_object,
            backdrop_color,
            alpha_target_2.and_then(|alpha_target_2| alpha_target_2.background),
            alpha_target_2
                .map(|alpha_target_2| alpha_target_2.blended_with_backdrop)
                .unwrap_or(false),
            alpha_target_2.and_then(|alpha_target_2| alpha_target_2.color),
            render_context.blend_alpha_coefficients(),
        ));
    }

    let Some(_) = visible_background_state.frontmost_background else {
        return Ok(GbaPpuMode0ScanlineOutputPixel::from_backdrop_color(backdrop_color));
    };

    if !alpha_effect_is_active(render_context.blend_control().effect(), render_context.blend_alpha_coefficients())
        || !frontmost_candidate.target_1_color_effect_enabled()
    {
        let frontmost_background = visible_background_state
            .frontmost_background_pixel(workspace, pixel)?
            .ok_or_else(|| DolrusError::new("mode 0 visible background unexpectedly missing while resolving span composition"))?;

        return Ok(GbaPpuMode0ScanlineOutputPixel::from_frontmost_background(
            frontmost_background,
            backdrop_color,
            None,
            false,
            None,
            render_context.blend_alpha_coefficients(),
        ));
    }

    let frontmost_background = visible_background_state
        .frontmost_background_pixel(workspace, pixel)?
        .ok_or_else(|| DolrusError::new("mode 0 visible background unexpectedly missing while resolving span composition"))?;
    let background_alpha_target_2 = visible_background_state.background_alpha_target_2(*span_context, workspace, pixel, backdrop_color)?;

    Ok(GbaPpuMode0ScanlineOutputPixel::from_frontmost_background(
        frontmost_background,
        backdrop_color,
        background_alpha_target_2.and_then(|alpha_target_2| alpha_target_2.background),
        background_alpha_target_2
            .map(|alpha_target_2| alpha_target_2.blended_with_backdrop)
            .unwrap_or(false),
        background_alpha_target_2.and_then(|alpha_target_2| alpha_target_2.color),
        render_context.blend_alpha_coefficients(),
    ))
}
