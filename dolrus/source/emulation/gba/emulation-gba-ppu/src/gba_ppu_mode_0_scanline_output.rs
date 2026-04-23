use common_errors::DolrusError;
use emulation_gba_io::{GBA_BACKGROUND_COUNT, GbaBackgroundId, GbaBlendEffect};
use emulation_gba_memory::GbaMemoryMap;

use crate::{
    GbaPpuBackdropLayer, GbaPpuBackgroundLayer, GbaPpuColor, GbaPpuMode0CompositionKind, GbaPpuObjectPixel, GbaPpuScanlineCompositingCandidate,
    GbaPpuScanlinePreparation, GbaPpuScanlineWorkspace, GbaPpuTextBackgroundPixel, alpha_effect_is_active, object_priority_is_frontmost_over_candidate,
};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const GBA_PPU_TEXT_TILE_PIXEL_DIMENSION: u16 = 8;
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
    object_target_1_color_effect_enabled: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuMode0CommonSpan {
    start_pixel: u16,
    end_pixel: u16,
    background_layers: [Option<GbaPpuBackgroundLayer>; GBA_BACKGROUND_COUNT],
    background_layer_count: usize,
    backdrop_layer: GbaPpuBackdropLayer,
    backdrop_color: GbaPpuColor,
    object_target_1_color_effect_enabled: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuMode0CommonRenderState {
    scanline_preparation: GbaPpuScanlinePreparation,
    visibility: crate::GbaPpuScanlineVisibility,
    spans: [GbaPpuMode0CommonSpan; GBA_BACKGROUND_COUNT + 1],
    span_count: usize,
    object_cache: crate::GbaPpuScanlineObjectCache,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaPpuMode0VisibleBackgroundState {
    frontmost_background: Option<(usize, GbaPpuBackgroundLayer)>,
    object_alpha_target_2_background: Option<(usize, GbaPpuBackgroundLayer)>,
    background_alpha_target_2_background: Option<(usize, GbaPpuBackgroundLayer)>,
}

impl GbaPpuMode0SpanCompositionContext {
    const fn from_common_span(common_span: GbaPpuMode0CommonSpan) -> Self {
        Self {
            background_layers: common_span.background_layers,
            background_layer_count: common_span.background_layer_count,
            backdrop_layer: common_span.backdrop_layer,
            object_target_1_color_effect_enabled: common_span.object_target_1_color_effect_enabled,
        }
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

        let common_render_state = self.prepare_mode_0_common_render_state(memory_map)?;
        workspace.clear();
        build_mode_0_text_background_rows(common_render_state.scanline_preparation(), common_render_state.spans(), memory_map, workspace)?;
        build_mode_0_visible_background_state_rows(common_render_state.spans(), workspace)?;
        common_render_state
            .scanline_preparation()
            .build_frontmost_object_row_with_cache(memory_map, common_render_state.visibility(), common_render_state.object_cache(), workspace)?;
        build_mode_0_frontmost_object_rows(common_render_state.spans(), workspace)?;
        build_mode_0_composition_kind_rows(common_render_state.scanline_preparation(), common_render_state.spans(), workspace)?;
        let mut pixels = [GBA_PPU_EMPTY_MODE_0_SCANLINE_OUTPUT_PIXEL; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        let mut colors = [GbaPpuColor::new(0); GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        let spans = common_render_state.spans();
        let mut span_index = 0;
        let mut pixel = 0;

        while pixel < GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
            let span = spans
                .get(span_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("mode 0 scanline output could not find a common span for pixel {pixel}")))?;
            if pixel < span.start_pixel() || pixel >= span.end_pixel() {
                return Err(DolrusError::new(format!(
                    "mode 0 scanline output found an invalid common span range {}..{} for pixel {pixel}",
                    span.start_pixel(),
                    span.end_pixel()
                )));
            }

            let span_end_pixel = span.end_pixel();
            if span_end_pixel <= pixel {
                return Err(DolrusError::new(format!(
                    "mode 0 scanline output found a non-advancing segment span at pixel {pixel}"
                )));
            }

            let span_context = GbaPpuMode0SpanCompositionContext::from_common_span(span);
            match span.background_layer_count {
                0 => {
                    while pixel < span_end_pixel {
                        let resolved_pixel = resolve_mode_0_scanline_output_pixel_from_backdrop_only_span(
                            common_render_state.scanline_preparation(),
                            &span_context,
                            span,
                            workspace,
                            pixel,
                        )?;
                        let pixel_index = pixel as usize;
                        colors[pixel_index] = resolved_pixel.color();
                        pixels[pixel_index] = resolved_pixel;
                        workspace.record_mode_0_pixel(pixel, resolved_pixel);
                        pixel += 1;
                    }
                }
                1 => {
                    let background_layer = span.background_layers[0]
                        .ok_or_else(|| DolrusError::new("mode 0 single-background span unexpectedly missing its frontmost background layer"))?;
                    while pixel < span_end_pixel {
                        let resolved_pixel = resolve_mode_0_scanline_output_pixel_from_single_background_span(
                            common_render_state.scanline_preparation(),
                            &span_context,
                            span,
                            background_layer,
                            workspace,
                            pixel,
                        )?;
                        let pixel_index = pixel as usize;
                        colors[pixel_index] = resolved_pixel.color();
                        pixels[pixel_index] = resolved_pixel;
                        workspace.record_mode_0_pixel(pixel, resolved_pixel);
                        pixel += 1;
                    }
                }
                _ => {
                    while pixel < span_end_pixel {
                        let resolved_pixel = resolve_mode_0_scanline_output_pixel_from_common_span(
                            common_render_state.scanline_preparation(),
                            &span_context,
                            span,
                            workspace,
                            pixel,
                        )?;
                        let pixel_index = pixel as usize;
                        colors[pixel_index] = resolved_pixel.color();
                        pixels[pixel_index] = resolved_pixel;
                        workspace.record_mode_0_pixel(pixel, resolved_pixel);
                        pixel += 1;
                    }
                }
            }

            if pixel == span.end_pixel() {
                span_index += 1;
            }
        }

        Ok(Some(GbaPpuMode0ScanlineOutput {
            scanline: common_render_state.scanline_preparation().scanline(),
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
        build_mode_0_text_background_rows(common_render_state.scanline_preparation, common_render_state.spans(), memory_map, workspace)?;
        build_mode_0_visible_background_state_rows(common_render_state.spans(), workspace)?;
        common_render_state
            .scanline_preparation()
            .build_frontmost_object_row_with_cache(memory_map, common_render_state.visibility(), common_render_state.object_cache(), workspace)?;
        build_mode_0_frontmost_object_rows(common_render_state.spans(), workspace)?;
        build_mode_0_composition_kind_rows(common_render_state.scanline_preparation(), common_render_state.spans(), workspace)?;
        let spans = common_render_state.spans();
        let mut span_index = 0;
        let mut pixel = 0;

        while pixel < GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
            let span = spans
                .get(span_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("mode 0 scanline color write could not find a common span for pixel {pixel}")))?;
            if pixel < span.start_pixel() || pixel >= span.end_pixel() {
                return Err(DolrusError::new(format!(
                    "mode 0 scanline color write found an invalid common span range {}..{} for pixel {pixel}",
                    span.start_pixel(),
                    span.end_pixel()
                )));
            }

            let span_end_pixel = span.end_pixel();
            if span_end_pixel <= pixel {
                return Err(DolrusError::new(format!(
                    "mode 0 scanline color write found a non-advancing segment span at pixel {pixel}"
                )));
            }

            let span_context = GbaPpuMode0SpanCompositionContext::from_common_span(span);
            match span.background_layer_count {
                0 => {
                    while pixel < span_end_pixel {
                        destination[pixel as usize] = resolve_mode_0_scanline_color_from_backdrop_only_span(
                            common_render_state.scanline_preparation(),
                            &span_context,
                            span,
                            workspace,
                            pixel,
                        )?;
                        pixel += 1;
                    }
                }
                1 => {
                    let background_layer = span.background_layers[0]
                        .ok_or_else(|| DolrusError::new("mode 0 single-background span unexpectedly missing its frontmost background layer"))?;
                    while pixel < span_end_pixel {
                        destination[pixel as usize] = resolve_mode_0_scanline_color_from_single_background_span(
                            common_render_state.scanline_preparation(),
                            &span_context,
                            span,
                            background_layer,
                            workspace,
                            pixel,
                        )?;
                        pixel += 1;
                    }
                }
                _ => {
                    while pixel < span_end_pixel {
                        destination[pixel as usize] =
                            resolve_mode_0_scanline_color_from_common_span(common_render_state.scanline_preparation(), &span_context, span, workspace, pixel)?;
                        pixel += 1;
                    }
                }
            }

            if pixel == span.end_pixel() {
                span_index += 1;
            }
        }

        Ok(())
    }

    fn prepare_mode_0_common_render_state(
        self,
        memory_map: &GbaMemoryMap,
    ) -> Result<GbaPpuMode0CommonRenderState, DolrusError> {
        let visibility = self.resolve_visibility();
        let backdrop_palette_color_value = memory_map.read_palette_entry(0)?;
        let spans = build_mode_0_common_spans(self, visibility, backdrop_palette_color_value)?;
        let object_cache = self.resolve_object_cache_for_visibility(memory_map, visibility)?;

        Ok(GbaPpuMode0CommonRenderState {
            scanline_preparation: self,
            visibility,
            spans: spans.0,
            span_count: spans.1,
            object_cache,
        })
    }
}

impl GbaPpuMode0CommonRenderState {
    const fn scanline_preparation(self) -> GbaPpuScanlinePreparation {
        self.scanline_preparation
    }

    const fn visibility(self) -> crate::GbaPpuScanlineVisibility {
        self.visibility
    }

    fn object_cache(&self) -> &crate::GbaPpuScanlineObjectCache {
        &self.object_cache
    }

    fn spans(&self) -> &[GbaPpuMode0CommonSpan] {
        &self.spans[..self.span_count]
    }
}

fn build_mode_0_text_background_rows(
    scanline_preparation: GbaPpuScanlinePreparation,
    common_spans: &[GbaPpuMode0CommonSpan],
    memory_map: &GbaMemoryMap,
    workspace: &mut GbaPpuScanlineWorkspace,
) -> Result<(), DolrusError> {
    for background_id in GbaBackgroundId::ALL {
        let mut active_run: Option<(GbaPpuBackgroundLayer, u16, u16)> = None;

        for common_span in common_spans {
            let current_layer = common_span.background_layer(background_id);

            match (active_run, current_layer) {
                (Some((active_layer, active_start_pixel, active_end_pixel)), Some(current_layer))
                    if active_layer == current_layer && active_end_pixel == common_span.start_pixel() =>
                {
                    active_run = Some((active_layer, active_start_pixel, common_span.end_pixel()));
                }
                (Some((active_layer, active_start_pixel, active_end_pixel)), current_layer) => {
                    build_mode_0_text_background_row_pixels(
                        scanline_preparation,
                        memory_map,
                        workspace,
                        background_id,
                        active_layer,
                        active_start_pixel,
                        active_end_pixel,
                    )?;
                    active_run = current_layer.map(|current_layer| (current_layer, common_span.start_pixel(), common_span.end_pixel()));
                }
                (None, Some(current_layer)) => {
                    active_run = Some((current_layer, common_span.start_pixel(), common_span.end_pixel()));
                }
                (None, None) => {}
            }
        }

        if let Some((active_layer, active_start_pixel, active_end_pixel)) = active_run {
            build_mode_0_text_background_row_pixels(
                scanline_preparation,
                memory_map,
                workspace,
                background_id,
                active_layer,
                active_start_pixel,
                active_end_pixel,
            )?;
        }
    }

    Ok(())
}

fn build_mode_0_text_background_row_pixels(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    workspace: &mut GbaPpuScanlineWorkspace,
    background_id: GbaBackgroundId,
    background_layer: GbaPpuBackgroundLayer,
    start_pixel: u16,
    end_pixel: u16,
) -> Result<(), DolrusError> {
    if background_layer.control().mosaic_enabled() {
        build_mode_0_text_background_row_pixels_with_source_queries(
            scanline_preparation,
            memory_map,
            workspace,
            background_id,
            background_layer,
            start_pixel,
            end_pixel,
        )
    } else {
        build_mode_0_text_background_row_pixels_without_mosaic(
            scanline_preparation,
            memory_map,
            workspace,
            background_id,
            background_layer,
            start_pixel,
            end_pixel,
        )
    }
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
    let background_control = background_layer.control();
    let horizontal_wrap_mask = crate::gba_ppu_text_background_pixel::text_background_horizontal_wrap_mask(background_control);
    let (mut source_x, source_y) = scanline_preparation
        .text_background_source_pixel_coordinates(background_layer, start_pixel)
        .ok_or_else(|| DolrusError::new("mode 0 non-mosaic text background source coordinates unexpectedly disappeared"))?;
    let source_row_y = source_y % GBA_PPU_TEXT_TILE_PIXEL_DIMENSION;
    let tile_y = source_y / GBA_PPU_TEXT_TILE_PIXEL_DIMENSION;
    let mut pixel = start_pixel;

    while pixel < end_pixel {
        let tile_x = source_x / GBA_PPU_TEXT_TILE_PIXEL_DIMENSION;
        let source_local_x = usize::from(source_x % GBA_PPU_TEXT_TILE_PIXEL_DIMENSION);
        let (resolved_row, uses_variant_color) =
            scanline_preparation.load_text_background_output_row_for_tile_row(memory_map, background_layer, tile_x, tile_y, source_row_y)?;
        let span_len_pixels = (GBA_PPU_TEXT_TILE_PIXEL_DIMENSION - (source_local_x as u16)).min(end_pixel - pixel);
        let span_end_pixel = pixel + span_len_pixels;
        let span_len = usize::from(span_len_pixels);
        workspace.record_text_background_row_span(
            background_id,
            pixel,
            source_x,
            source_y,
            resolved_row,
            source_local_x,
            span_len,
            uses_variant_color,
        );
        pixel = span_end_pixel;
        source_x = (source_x + span_len_pixels) & horizontal_wrap_mask;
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
        let (resolved_row, uses_variant_color) = {
            let background_cache = &mut workspace.text_background_caches_mut()[background_id.index()];
            scanline_preparation.cached_text_background_output_row(memory_map, background_layer, source_x, source_y, background_cache)?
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
            match resolved_row.color(source_local_x) {
                Some(resolved_color) => {
                    workspace.record_text_background_pixel_components(background_id, pixel, span_source_x, span_source_y, resolved_color, uses_variant_color)
                }
                None => workspace.clear_text_background_pixel(background_id, pixel),
            }
            pixel += 1;
        }
    }

    Ok(())
}

fn build_mode_0_visible_background_state_rows(
    common_spans: &[GbaPpuMode0CommonSpan],
    workspace: &mut GbaPpuScanlineWorkspace,
) -> Result<(), DolrusError> {
    for common_span in common_spans {
        match common_span.background_layer_count {
            0 => {}
            1 => {
                let background_layer = common_span.background_layers[0].ok_or_else(|| {
                    DolrusError::new("mode 0 single-background span unexpectedly missing its visible background layer while building composition state")
                })?;
                let span_context = GbaPpuMode0SpanCompositionContext::from_common_span(*common_span);
                let background_layer_index = Some(0u8);

                for pixel in common_span.start_pixel()..common_span.end_pixel() {
                    let frontmost_background_layer_index = workspace
                        .has_text_background_pixel(background_layer.background_id(), pixel)
                        .then_some(0u8);
                    let frontmost_candidate_target_1_color_effect_enabled = frontmost_background_layer_index
                        .is_some_and(|_| background_layer.target_1_color_effect_enabled())
                        || (frontmost_background_layer_index.is_none() && span_context.backdrop_layer.target_1_color_effect_enabled());
                    let object_alpha_target_2_background_layer_index =
                        if frontmost_background_layer_index.is_some() && background_layer.target_2_color_effect_enabled() {
                            background_layer_index
                        } else {
                            None
                        };
                    workspace.record_mode_0_composition_state(
                        pixel,
                        frontmost_background_layer_index,
                        frontmost_candidate_target_1_color_effect_enabled,
                        object_alpha_target_2_background_layer_index,
                        object_alpha_target_2_background_layer_index.is_none() && span_context.backdrop_layer.target_2_color_effect_enabled(),
                        None,
                        span_context.backdrop_layer.target_2_color_effect_enabled(),
                    );
                }
            }
            _ => {
                let span_context = GbaPpuMode0SpanCompositionContext::from_common_span(*common_span);
                for pixel in common_span.start_pixel()..common_span.end_pixel() {
                    let visible_background_state = span_context.visible_background_state(workspace, pixel);
                    let frontmost_background_layer_index = visible_background_state
                        .frontmost_background
                        .map(|(background_layer_index, _)| background_layer_index as u8);
                    let object_alpha_target_2_background_layer_index = visible_background_state
                        .object_alpha_target_2_background
                        .map(|(background_layer_index, _)| background_layer_index as u8);
                    let background_alpha_target_2_background_layer_index = visible_background_state
                        .background_alpha_target_2_background
                        .map(|(background_layer_index, _)| background_layer_index as u8);
                    workspace.record_mode_0_composition_state(
                        pixel,
                        frontmost_background_layer_index,
                        visible_background_state
                            .frontmost_background
                            .map(|(_, frontmost_background_layer)| frontmost_background_layer.target_1_color_effect_enabled())
                            .unwrap_or_else(|| span_context.backdrop_layer.target_1_color_effect_enabled()),
                        object_alpha_target_2_background_layer_index,
                        object_alpha_target_2_background_layer_index.is_none() && span_context.backdrop_layer.target_2_color_effect_enabled(),
                        background_alpha_target_2_background_layer_index,
                        background_alpha_target_2_background_layer_index.is_none() && span_context.backdrop_layer.target_2_color_effect_enabled(),
                    );
                }
            }
        }
    }

    Ok(())
}

fn build_mode_0_frontmost_object_rows(
    common_spans: &[GbaPpuMode0CommonSpan],
    workspace: &mut GbaPpuScanlineWorkspace,
) -> Result<(), DolrusError> {
    for common_span in common_spans {
        let span_context = GbaPpuMode0SpanCompositionContext::from_common_span(*common_span);

        for pixel in common_span.start_pixel()..common_span.end_pixel() {
            let frontmost_candidate = match mode_0_frontmost_background_layer_from_workspace(*common_span, workspace, pixel)? {
                Some(frontmost_background_layer) => GbaPpuScanlineCompositingCandidate::Background(frontmost_background_layer),
                None => GbaPpuScanlineCompositingCandidate::Backdrop(span_context.backdrop_layer),
            };
            let frontmost_object_is_frontmost = workspace
                .frontmost_object_priority(pixel)
                .map(|frontmost_object_priority| object_priority_is_frontmost_over_candidate(frontmost_object_priority, frontmost_candidate))
                .unwrap_or(false);
            workspace.record_mode_0_frontmost_object_is_frontmost(pixel, frontmost_object_is_frontmost);
        }
    }

    Ok(())
}

fn build_mode_0_composition_kind_rows(
    scanline_preparation: GbaPpuScanlinePreparation,
    common_spans: &[GbaPpuMode0CommonSpan],
    workspace: &mut GbaPpuScanlineWorkspace,
) -> Result<(), DolrusError> {
    let alpha_effect_active = alpha_effect_is_active(scanline_preparation.blend_control().effect(), scanline_preparation.blend_alpha_coefficients());

    for common_span in common_spans {
        let span_context = GbaPpuMode0SpanCompositionContext::from_common_span(*common_span);

        for pixel in common_span.start_pixel()..common_span.end_pixel() {
            let composition_kind = if workspace.mode_0_frontmost_object_is_frontmost(pixel) {
                let frontmost_object_mode = workspace
                    .frontmost_object_mode(pixel)
                    .ok_or_else(|| DolrusError::new("mode 0 frontmost object mode unexpectedly missing while building composition kinds"))?;

                if alpha_effect_active
                    && (span_context.object_target_1_color_effect_enabled || matches!(frontmost_object_mode, crate::GbaPpuObjectMode::SemiTransparent))
                {
                    GbaPpuMode0CompositionKind::FrontmostObjectAlpha
                } else {
                    GbaPpuMode0CompositionKind::FrontmostObject
                }
            } else if workspace
                .mode_0_frontmost_background_layer_index(pixel)
                .is_none()
            {
                GbaPpuMode0CompositionKind::BackdropOnly
            } else if alpha_effect_active && workspace.mode_0_frontmost_candidate_target_1_color_effect_enabled(pixel) {
                GbaPpuMode0CompositionKind::FrontmostBackgroundAlpha
            } else {
                GbaPpuMode0CompositionKind::FrontmostBackground
            };

            workspace.record_mode_0_composition_kind(pixel, composition_kind);
        }
    }

    Ok(())
}

fn mode_0_background_layer_from_workspace_index(
    common_span: GbaPpuMode0CommonSpan,
    background_layer_index: u8,
) -> Result<GbaPpuBackgroundLayer, DolrusError> {
    common_span.background_layers[background_layer_index as usize].ok_or_else(|| {
        DolrusError::new(format!(
            "mode 0 composition state pointed at missing background layer index {background_layer_index}"
        ))
    })
}

fn mode_0_frontmost_background_layer_from_workspace(
    common_span: GbaPpuMode0CommonSpan,
    workspace: &GbaPpuScanlineWorkspace,
    pixel: u16,
) -> Result<Option<GbaPpuBackgroundLayer>, DolrusError> {
    workspace
        .mode_0_frontmost_background_layer_index(pixel)
        .map(|background_layer_index| mode_0_background_layer_from_workspace_index(common_span, background_layer_index))
        .transpose()
}

fn mode_0_alpha_target_2_background_layer_from_workspace(
    common_span: GbaPpuMode0CommonSpan,
    background_layer_index: Option<u8>,
) -> Result<Option<GbaPpuBackgroundLayer>, DolrusError> {
    background_layer_index
        .map(|background_layer_index| mode_0_background_layer_from_workspace_index(common_span, background_layer_index))
        .transpose()
}

fn resolve_mode_0_scanline_color_from_common_span(
    scanline_preparation: GbaPpuScanlinePreparation,
    _span_context: &GbaPpuMode0SpanCompositionContext,
    common_span: GbaPpuMode0CommonSpan,
    workspace: &GbaPpuScanlineWorkspace,
    pixel: u16,
) -> Result<GbaPpuColor, DolrusError> {
    let backdrop_color = common_span.backdrop_color;
    Ok(match workspace.mode_0_composition_kind(pixel) {
        GbaPpuMode0CompositionKind::BackdropOnly => backdrop_color,
        GbaPpuMode0CompositionKind::FrontmostObject => workspace
            .frontmost_object_color(pixel)
            .ok_or_else(|| DolrusError::new("mode 0 frontmost object color unexpectedly disappeared while resolving scanline color"))?,
        GbaPpuMode0CompositionKind::FrontmostObjectAlpha => {
            let frontmost_object_color = workspace
                .frontmost_object_color(pixel)
                .ok_or_else(|| DolrusError::new("mode 0 frontmost object color unexpectedly disappeared while resolving scanline color"))?;
            let alpha_target_2_color =
                match mode_0_alpha_target_2_background_layer_from_workspace(common_span, workspace.mode_0_object_alpha_target_2_background_layer_index(pixel))?
                {
                    Some(alpha_target_2_background_layer) => Some(
                        workspace
                            .text_background_color(alpha_target_2_background_layer.background_id(), pixel)
                            .ok_or_else(|| {
                                DolrusError::new("mode 0 object alpha target-2 background color unexpectedly disappeared while resolving scanline color")
                            })?,
                    ),
                    None => workspace
                        .mode_0_object_alpha_uses_backdrop(pixel)
                        .then_some(backdrop_color),
                };

            match alpha_target_2_color {
                Some(alpha_target_2_color) => alpha_target_2_color.alpha_blend(frontmost_object_color, scanline_preparation.blend_alpha_coefficients()),
                None => frontmost_object_color,
            }
        }
        GbaPpuMode0CompositionKind::FrontmostBackground => {
            let frontmost_background_layer = mode_0_frontmost_background_layer_from_workspace(common_span, workspace, pixel)?
                .ok_or_else(|| DolrusError::new("mode 0 frontmost background unexpectedly missing while resolving scanline color"))?;
            workspace
                .text_background_color(frontmost_background_layer.background_id(), pixel)
                .ok_or_else(|| DolrusError::new("mode 0 frontmost background color unexpectedly disappeared while resolving scanline color"))?
        }
        GbaPpuMode0CompositionKind::FrontmostBackgroundAlpha => {
            let frontmost_background_layer = mode_0_frontmost_background_layer_from_workspace(common_span, workspace, pixel)?
                .ok_or_else(|| DolrusError::new("mode 0 frontmost background unexpectedly missing while resolving scanline color"))?;
            let frontmost_background_color = workspace
                .text_background_color(frontmost_background_layer.background_id(), pixel)
                .ok_or_else(|| DolrusError::new("mode 0 frontmost background color unexpectedly disappeared while resolving scanline color"))?;
            let alpha_target_2_color = match mode_0_alpha_target_2_background_layer_from_workspace(
                common_span,
                workspace.mode_0_background_alpha_target_2_background_layer_index(pixel),
            )? {
                Some(alpha_target_2_background_layer) => Some(
                    workspace
                        .text_background_color(alpha_target_2_background_layer.background_id(), pixel)
                        .ok_or_else(|| DolrusError::new("mode 0 background alpha target-2 color unexpectedly disappeared while resolving scanline color"))?,
                ),
                None => workspace
                    .mode_0_background_alpha_uses_backdrop(pixel)
                    .then_some(backdrop_color),
            };

            match alpha_target_2_color {
                Some(alpha_target_2_color) => alpha_target_2_color.alpha_blend(frontmost_background_color, scanline_preparation.blend_alpha_coefficients()),
                None => frontmost_background_color,
            }
        }
    })
}

fn resolve_mode_0_scanline_color_from_backdrop_only_span(
    scanline_preparation: GbaPpuScanlinePreparation,
    _span_context: &GbaPpuMode0SpanCompositionContext,
    common_span: GbaPpuMode0CommonSpan,
    workspace: &GbaPpuScanlineWorkspace,
    pixel: u16,
) -> Result<GbaPpuColor, DolrusError> {
    let backdrop_color = common_span.backdrop_color;
    Ok(match workspace.mode_0_composition_kind(pixel) {
        GbaPpuMode0CompositionKind::BackdropOnly => backdrop_color,
        GbaPpuMode0CompositionKind::FrontmostObject => workspace
            .frontmost_object_color(pixel)
            .ok_or_else(|| DolrusError::new("mode 0 frontmost object color unexpectedly disappeared while resolving backdrop-only scanline color"))?,
        GbaPpuMode0CompositionKind::FrontmostObjectAlpha => {
            let frontmost_object_color = workspace
                .frontmost_object_color(pixel)
                .ok_or_else(|| DolrusError::new("mode 0 frontmost object color unexpectedly disappeared while resolving backdrop-only scanline color"))?;

            if workspace.mode_0_object_alpha_uses_backdrop(pixel) {
                backdrop_color.alpha_blend(frontmost_object_color, scanline_preparation.blend_alpha_coefficients())
            } else {
                frontmost_object_color
            }
        }
        GbaPpuMode0CompositionKind::FrontmostBackground | GbaPpuMode0CompositionKind::FrontmostBackgroundAlpha => {
            return Err(DolrusError::new(
                "mode 0 backdrop-only span unexpectedly resolved a background composition kind",
            ));
        }
    })
}

fn resolve_mode_0_scanline_color_from_single_background_span(
    scanline_preparation: GbaPpuScanlinePreparation,
    _span_context: &GbaPpuMode0SpanCompositionContext,
    common_span: GbaPpuMode0CommonSpan,
    background_layer: GbaPpuBackgroundLayer,
    workspace: &GbaPpuScanlineWorkspace,
    pixel: u16,
) -> Result<GbaPpuColor, DolrusError> {
    let backdrop_color = common_span.backdrop_color;
    let background_id = background_layer.background_id();
    Ok(match workspace.mode_0_composition_kind(pixel) {
        GbaPpuMode0CompositionKind::BackdropOnly => backdrop_color,
        GbaPpuMode0CompositionKind::FrontmostObject => workspace
            .frontmost_object_color(pixel)
            .ok_or_else(|| DolrusError::new("mode 0 frontmost object color unexpectedly disappeared while resolving single-background scanline color"))?,
        GbaPpuMode0CompositionKind::FrontmostObjectAlpha => {
            let frontmost_object_color = workspace
                .frontmost_object_color(pixel)
                .ok_or_else(|| DolrusError::new("mode 0 frontmost object color unexpectedly disappeared while resolving single-background scanline color"))?;
            let alpha_target_2_color =
                match mode_0_alpha_target_2_background_layer_from_workspace(common_span, workspace.mode_0_object_alpha_target_2_background_layer_index(pixel))?
                {
                    Some(_) => Some(
                        workspace
                            .text_background_color(background_id, pixel)
                            .ok_or_else(|| DolrusError::new("mode 0 single-background target-2 color unexpectedly disappeared while resolving object alpha"))?,
                    ),
                    None => workspace
                        .mode_0_object_alpha_uses_backdrop(pixel)
                        .then_some(backdrop_color),
                };

            match alpha_target_2_color {
                Some(alpha_target_2_color) => alpha_target_2_color.alpha_blend(frontmost_object_color, scanline_preparation.blend_alpha_coefficients()),
                None => frontmost_object_color,
            }
        }
        GbaPpuMode0CompositionKind::FrontmostBackground => workspace
            .text_background_color(background_id, pixel)
            .ok_or_else(|| DolrusError::new("mode 0 single-background color unexpectedly disappeared while resolving scanline color"))?,
        GbaPpuMode0CompositionKind::FrontmostBackgroundAlpha => {
            let frontmost_background_color = workspace
                .text_background_color(background_id, pixel)
                .ok_or_else(|| DolrusError::new("mode 0 single-background color unexpectedly disappeared while resolving scanline color"))?;

            if workspace.mode_0_background_alpha_uses_backdrop(pixel) {
                backdrop_color.alpha_blend(frontmost_background_color, scanline_preparation.blend_alpha_coefficients())
            } else {
                frontmost_background_color
            }
        }
    })
}

fn resolve_mode_0_scanline_output_pixel_from_common_span(
    scanline_preparation: GbaPpuScanlinePreparation,
    _span_context: &GbaPpuMode0SpanCompositionContext,
    common_span: GbaPpuMode0CommonSpan,
    workspace: &GbaPpuScanlineWorkspace,
    pixel: u16,
) -> Result<GbaPpuMode0ScanlineOutputPixel, DolrusError> {
    let backdrop_color = common_span.backdrop_color;
    Ok(match workspace.mode_0_composition_kind(pixel) {
        GbaPpuMode0CompositionKind::BackdropOnly => GbaPpuMode0ScanlineOutputPixel::from_backdrop_color(backdrop_color),
        GbaPpuMode0CompositionKind::FrontmostObject => GbaPpuMode0ScanlineOutputPixel::from_frontmost_object(
            workspace
                .frontmost_object_pixel(pixel)
                .ok_or_else(|| DolrusError::new("mode 0 frontmost object unexpectedly disappeared while resolving span composition"))?,
            backdrop_color,
            None,
            false,
            None,
            scanline_preparation.blend_alpha_coefficients(),
        ),
        GbaPpuMode0CompositionKind::FrontmostObjectAlpha => {
            let frontmost_object = workspace
                .frontmost_object_pixel(pixel)
                .ok_or_else(|| DolrusError::new("mode 0 frontmost object unexpectedly disappeared while resolving span composition"))?;
            let alpha_target_2 =
                match mode_0_alpha_target_2_background_layer_from_workspace(common_span, workspace.mode_0_object_alpha_target_2_background_layer_index(pixel))?
                {
                    Some(alpha_target_2_background_layer) => Some(GbaPpuMode0AlphaTarget2::from_background(GbaPpuMode0ScanlineOutputBackgroundPixel::new(
                        alpha_target_2_background_layer.background_id(),
                        workspace
                            .text_background_pixel(alpha_target_2_background_layer.background_id(), pixel)
                            .ok_or_else(|| {
                                DolrusError::new("mode 0 object alpha target-2 background unexpectedly disappeared while resolving span composition")
                            })?,
                    ))),
                    None => workspace
                        .mode_0_object_alpha_uses_backdrop(pixel)
                        .then_some(GbaPpuMode0AlphaTarget2::from_backdrop(backdrop_color)),
                };

            GbaPpuMode0ScanlineOutputPixel::from_frontmost_object(
                frontmost_object,
                backdrop_color,
                alpha_target_2.and_then(|alpha_target_2| alpha_target_2.background),
                alpha_target_2
                    .map(|alpha_target_2| alpha_target_2.blended_with_backdrop)
                    .unwrap_or(false),
                alpha_target_2.and_then(|alpha_target_2| alpha_target_2.color),
                scanline_preparation.blend_alpha_coefficients(),
            )
        }
        GbaPpuMode0CompositionKind::FrontmostBackground => {
            let frontmost_background_layer = mode_0_frontmost_background_layer_from_workspace(common_span, workspace, pixel)?
                .ok_or_else(|| DolrusError::new("mode 0 visible background unexpectedly missing while resolving span composition"))?;
            let frontmost_background = GbaPpuMode0ScanlineOutputBackgroundPixel::new(
                frontmost_background_layer.background_id(),
                workspace
                    .text_background_pixel(frontmost_background_layer.background_id(), pixel)
                    .ok_or_else(|| DolrusError::new("mode 0 visible background unexpectedly missing while resolving span composition"))?,
            );

            GbaPpuMode0ScanlineOutputPixel::from_frontmost_background(
                frontmost_background,
                backdrop_color,
                None,
                false,
                None,
                scanline_preparation.blend_alpha_coefficients(),
            )
        }
        GbaPpuMode0CompositionKind::FrontmostBackgroundAlpha => {
            let frontmost_background_layer = mode_0_frontmost_background_layer_from_workspace(common_span, workspace, pixel)?
                .ok_or_else(|| DolrusError::new("mode 0 visible background unexpectedly missing while resolving span composition"))?;
            let frontmost_background = GbaPpuMode0ScanlineOutputBackgroundPixel::new(
                frontmost_background_layer.background_id(),
                workspace
                    .text_background_pixel(frontmost_background_layer.background_id(), pixel)
                    .ok_or_else(|| DolrusError::new("mode 0 visible background unexpectedly missing while resolving span composition"))?,
            );
            let background_alpha_target_2 = match mode_0_alpha_target_2_background_layer_from_workspace(
                common_span,
                workspace.mode_0_background_alpha_target_2_background_layer_index(pixel),
            )? {
                Some(alpha_target_2_background_layer) => Some(GbaPpuMode0AlphaTarget2::from_background(GbaPpuMode0ScanlineOutputBackgroundPixel::new(
                    alpha_target_2_background_layer.background_id(),
                    workspace
                        .text_background_pixel(alpha_target_2_background_layer.background_id(), pixel)
                        .ok_or_else(|| DolrusError::new("mode 0 background alpha target-2 unexpectedly disappeared while resolving span composition"))?,
                ))),
                None => workspace
                    .mode_0_background_alpha_uses_backdrop(pixel)
                    .then_some(GbaPpuMode0AlphaTarget2::from_backdrop(backdrop_color)),
            };

            GbaPpuMode0ScanlineOutputPixel::from_frontmost_background(
                frontmost_background,
                backdrop_color,
                background_alpha_target_2.and_then(|alpha_target_2| alpha_target_2.background),
                background_alpha_target_2
                    .map(|alpha_target_2| alpha_target_2.blended_with_backdrop)
                    .unwrap_or(false),
                background_alpha_target_2.and_then(|alpha_target_2| alpha_target_2.color),
                scanline_preparation.blend_alpha_coefficients(),
            )
        }
    })
}

fn resolve_mode_0_scanline_output_pixel_from_backdrop_only_span(
    scanline_preparation: GbaPpuScanlinePreparation,
    _span_context: &GbaPpuMode0SpanCompositionContext,
    common_span: GbaPpuMode0CommonSpan,
    workspace: &GbaPpuScanlineWorkspace,
    pixel: u16,
) -> Result<GbaPpuMode0ScanlineOutputPixel, DolrusError> {
    let backdrop_color = common_span.backdrop_color;
    Ok(match workspace.mode_0_composition_kind(pixel) {
        GbaPpuMode0CompositionKind::BackdropOnly => GbaPpuMode0ScanlineOutputPixel::from_backdrop_color(backdrop_color),
        GbaPpuMode0CompositionKind::FrontmostObject => GbaPpuMode0ScanlineOutputPixel::from_frontmost_object(
            workspace
                .frontmost_object_pixel(pixel)
                .ok_or_else(|| DolrusError::new("mode 0 frontmost object unexpectedly disappeared while resolving backdrop-only span composition"))?,
            backdrop_color,
            None,
            false,
            None,
            scanline_preparation.blend_alpha_coefficients(),
        ),
        GbaPpuMode0CompositionKind::FrontmostObjectAlpha => GbaPpuMode0ScanlineOutputPixel::from_frontmost_object(
            workspace
                .frontmost_object_pixel(pixel)
                .ok_or_else(|| DolrusError::new("mode 0 frontmost object unexpectedly disappeared while resolving backdrop-only span composition"))?,
            backdrop_color,
            None,
            workspace.mode_0_object_alpha_uses_backdrop(pixel),
            workspace
                .mode_0_object_alpha_uses_backdrop(pixel)
                .then_some(backdrop_color),
            scanline_preparation.blend_alpha_coefficients(),
        ),
        GbaPpuMode0CompositionKind::FrontmostBackground | GbaPpuMode0CompositionKind::FrontmostBackgroundAlpha => {
            return Err(DolrusError::new(
                "mode 0 backdrop-only span unexpectedly resolved a background composition kind",
            ));
        }
    })
}

fn resolve_mode_0_scanline_output_pixel_from_single_background_span(
    scanline_preparation: GbaPpuScanlinePreparation,
    _span_context: &GbaPpuMode0SpanCompositionContext,
    common_span: GbaPpuMode0CommonSpan,
    background_layer: GbaPpuBackgroundLayer,
    workspace: &GbaPpuScanlineWorkspace,
    pixel: u16,
) -> Result<GbaPpuMode0ScanlineOutputPixel, DolrusError> {
    let backdrop_color = common_span.backdrop_color;
    let background_id = background_layer.background_id();
    Ok(match workspace.mode_0_composition_kind(pixel) {
        GbaPpuMode0CompositionKind::BackdropOnly => GbaPpuMode0ScanlineOutputPixel::from_backdrop_color(backdrop_color),
        GbaPpuMode0CompositionKind::FrontmostObject => GbaPpuMode0ScanlineOutputPixel::from_frontmost_object(
            workspace
                .frontmost_object_pixel(pixel)
                .ok_or_else(|| DolrusError::new("mode 0 frontmost object unexpectedly disappeared while resolving single-background span composition"))?,
            backdrop_color,
            None,
            false,
            None,
            scanline_preparation.blend_alpha_coefficients(),
        ),
        GbaPpuMode0CompositionKind::FrontmostObjectAlpha => {
            let frontmost_object = workspace
                .frontmost_object_pixel(pixel)
                .ok_or_else(|| DolrusError::new("mode 0 frontmost object unexpectedly disappeared while resolving single-background span composition"))?;
            let alpha_target_2_background =
                match mode_0_alpha_target_2_background_layer_from_workspace(common_span, workspace.mode_0_object_alpha_target_2_background_layer_index(pixel))?
                {
                    Some(_) => Some(GbaPpuMode0ScanlineOutputBackgroundPixel::new(
                        background_id,
                        workspace
                            .text_background_pixel(background_id, pixel)
                            .ok_or_else(|| DolrusError::new("mode 0 single-background target-2 pixel unexpectedly disappeared while resolving object alpha"))?,
                    )),
                    None => None,
                };
            let alpha_blended_with_backdrop = alpha_target_2_background.is_none() && workspace.mode_0_object_alpha_uses_backdrop(pixel);
            let alpha_target_2_color = match alpha_target_2_background {
                Some(alpha_target_2_background) => Some(alpha_target_2_background.color()),
                None => workspace
                    .mode_0_object_alpha_uses_backdrop(pixel)
                    .then_some(backdrop_color),
            };

            GbaPpuMode0ScanlineOutputPixel::from_frontmost_object(
                frontmost_object,
                backdrop_color,
                alpha_target_2_background,
                alpha_blended_with_backdrop,
                alpha_target_2_color,
                scanline_preparation.blend_alpha_coefficients(),
            )
        }
        GbaPpuMode0CompositionKind::FrontmostBackground => GbaPpuMode0ScanlineOutputPixel::from_frontmost_background(
            GbaPpuMode0ScanlineOutputBackgroundPixel::new(
                background_id,
                workspace
                    .text_background_pixel(background_id, pixel)
                    .ok_or_else(|| DolrusError::new("mode 0 single-background pixel unexpectedly disappeared while resolving span composition"))?,
            ),
            backdrop_color,
            None,
            false,
            None,
            scanline_preparation.blend_alpha_coefficients(),
        ),
        GbaPpuMode0CompositionKind::FrontmostBackgroundAlpha => GbaPpuMode0ScanlineOutputPixel::from_frontmost_background(
            GbaPpuMode0ScanlineOutputBackgroundPixel::new(
                background_id,
                workspace
                    .text_background_pixel(background_id, pixel)
                    .ok_or_else(|| DolrusError::new("mode 0 single-background pixel unexpectedly disappeared while resolving span composition"))?,
            ),
            backdrop_color,
            None,
            workspace.mode_0_background_alpha_uses_backdrop(pixel),
            workspace
                .mode_0_background_alpha_uses_backdrop(pixel)
                .then_some(backdrop_color),
            scanline_preparation.blend_alpha_coefficients(),
        ),
    })
}

fn build_mode_0_common_spans(
    scanline_preparation: GbaPpuScanlinePreparation,
    visibility: crate::GbaPpuScanlineVisibility,
    backdrop_palette_color_value: u16,
) -> Result<([GbaPpuMode0CommonSpan; GBA_BACKGROUND_COUNT + 1], usize), DolrusError> {
    let normal_backdrop_color = GbaPpuColor::new(backdrop_palette_color_value);
    let blend_effect = scanline_preparation.blend_control().effect();
    let variant_backdrop_color = match blend_effect {
        GbaBlendEffect::Brighten => normal_backdrop_color.brighten(scanline_preparation.brightness_coefficient()),
        GbaBlendEffect::Darken => normal_backdrop_color.darken(scanline_preparation.brightness_coefficient()),
        GbaBlendEffect::None | GbaBlendEffect::Alpha => normal_backdrop_color,
    };
    let mut spans = [GbaPpuMode0CommonSpan::empty(); GBA_BACKGROUND_COUNT + 1];
    let mut span_count = 0;

    for visibility_segment in visibility.segments() {
        spans[span_count] =
            GbaPpuMode0CommonSpan::from_visibility_segment(scanline_preparation, *visibility_segment, normal_backdrop_color, variant_backdrop_color)?;
        span_count += 1;
    }

    Ok((spans, span_count))
}

impl GbaPpuMode0CommonSpan {
    const fn empty() -> Self {
        Self {
            start_pixel: 0,
            end_pixel: 0,
            background_layers: [None; GBA_BACKGROUND_COUNT],
            background_layer_count: 0,
            backdrop_layer: GbaPpuBackdropLayer::new(false, false, false),
            backdrop_color: GbaPpuColor::new(0),
            object_target_1_color_effect_enabled: false,
        }
    }

    fn from_visibility_segment(
        scanline_preparation: GbaPpuScanlinePreparation,
        visibility_segment: crate::GbaPpuScanlineVisibilitySegment,
        normal_backdrop_color: GbaPpuColor,
        variant_backdrop_color: GbaPpuColor,
    ) -> Result<Self, DolrusError> {
        let mut background_layers = [None; GBA_BACKGROUND_COUNT];
        let mut background_layer_count = 0;

        for background_id in GbaBackgroundId::ALL {
            if !visibility_segment.background_visible(background_id) {
                continue;
            }

            let background_layer = GbaPpuBackgroundLayer::new(
                background_id,
                crate::GbaPpuBackgroundRenderKind::Text,
                scanline_preparation.background_control(background_id),
                scanline_preparation.background_offset(background_id, emulation_gba_io::GbaBackgroundOffsetAxis::Horizontal),
                scanline_preparation.background_offset(background_id, emulation_gba_io::GbaBackgroundOffsetAxis::Vertical),
                visibility_segment.target_1_color_effect_enabled(background_color_effect_target(background_id)),
                visibility_segment.target_2_color_effect_enabled(background_color_effect_target(background_id)),
                visibility_segment.target_1_color_effect_enabled(background_color_effect_target(background_id))
                    && matches!(scanline_preparation.blend_control().effect(), GbaBlendEffect::Brighten | GbaBlendEffect::Darken),
            );
            insert_mode_0_common_background_layer(&mut background_layers, &mut background_layer_count, background_layer)?;
        }

        let backdrop_target_1_color_effect_enabled = visibility_segment.target_1_color_effect_enabled(emulation_gba_io::GbaColorEffectTarget::Backdrop);
        let backdrop_layer = GbaPpuBackdropLayer::new(
            backdrop_target_1_color_effect_enabled,
            visibility_segment.target_2_color_effect_enabled(emulation_gba_io::GbaColorEffectTarget::Backdrop),
            backdrop_target_1_color_effect_enabled
                && matches!(scanline_preparation.blend_control().effect(), GbaBlendEffect::Brighten | GbaBlendEffect::Darken),
        );

        Ok(Self {
            start_pixel: u16::from(visibility_segment.start_pixel()),
            end_pixel: u16::from(visibility_segment.end_pixel()),
            background_layers,
            background_layer_count,
            backdrop_layer,
            backdrop_color: if backdrop_layer.uses_variant_palette() {
                variant_backdrop_color
            } else {
                normal_backdrop_color
            },
            object_target_1_color_effect_enabled: visibility_segment.target_1_color_effect_enabled(emulation_gba_io::GbaColorEffectTarget::Object),
        })
    }

    const fn start_pixel(self) -> u16 {
        self.start_pixel
    }

    const fn end_pixel(self) -> u16 {
        self.end_pixel
    }

    fn background_layer(
        self,
        background_id: GbaBackgroundId,
    ) -> Option<GbaPpuBackgroundLayer> {
        self.background_layers[..self.background_layer_count]
            .iter()
            .flatten()
            .find(|background_layer| background_layer.background_id() == background_id)
            .copied()
    }
}

fn insert_mode_0_common_background_layer(
    ordered_background_layers: &mut [Option<GbaPpuBackgroundLayer>; GBA_BACKGROUND_COUNT],
    background_layer_count: &mut usize,
    background_layer: GbaPpuBackgroundLayer,
) -> Result<(), DolrusError> {
    if *background_layer_count >= GBA_BACKGROUND_COUNT {
        return Err(DolrusError::new("mode 0 common span exceeded the maximum background layer count"));
    }

    let insert_index = ordered_background_layers[..*background_layer_count]
        .iter()
        .position(|existing_layer| {
            existing_layer
                .map(|existing_layer| mode_0_common_background_sort_key(background_layer) < mode_0_common_background_sort_key(existing_layer))
                .unwrap_or(false)
        })
        .unwrap_or(*background_layer_count);

    for shift_index in (insert_index..*background_layer_count).rev() {
        ordered_background_layers[shift_index + 1] = ordered_background_layers[shift_index];
    }

    ordered_background_layers[insert_index] = Some(background_layer);
    *background_layer_count += 1;
    Ok(())
}

const fn mode_0_common_background_sort_key(background_layer: GbaPpuBackgroundLayer) -> u16 {
    ((background_layer.priority() as u16) << 8) | (background_layer.background_id().index() as u16)
}

const fn background_color_effect_target(background_id: GbaBackgroundId) -> emulation_gba_io::GbaColorEffectTarget {
    match background_id {
        GbaBackgroundId::Background0 => emulation_gba_io::GbaColorEffectTarget::Background0,
        GbaBackgroundId::Background1 => emulation_gba_io::GbaColorEffectTarget::Background1,
        GbaBackgroundId::Background2 => emulation_gba_io::GbaColorEffectTarget::Background2,
        GbaBackgroundId::Background3 => emulation_gba_io::GbaColorEffectTarget::Background3,
    }
}
