use common_errors::DolrusError;
use common_types::ScratchVec;
use emulation_gba_io::{GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent, GbaBackgroundId, GbaBlendEffect};
use emulation_gba_memory::GbaMemoryMap;

use crate::gba_ppu_affine_source_coordinates::resolve_affine_source_coordinates;
use crate::{
    GbaPpuBitmapBackgroundPixel, GbaPpuColor, GbaPpuObjectPixel, GbaPpuScanlineBackdropSegment, GbaPpuScanlineCompositingCandidate,
    GbaPpuScanlineCompositingSegment, GbaPpuScanlineLayerPlan, GbaPpuScanlineObjectCache, GbaPpuScanlinePreparation, GbaPpuScanlineWorkspace,
    alpha_effect_is_active, object_pixel_can_alpha_blend, object_pixel_is_frontmost_over_candidate, object_priority_is_frontmost_over_candidate,
};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const GBA_PPU_BITMAP_SCANLINE_OUTPUT_CANDIDATE_COUNT: usize = 2;
const GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT: usize = 256;
const GBA_PPU_EMPTY_BITMAP_SCANLINE_OUTPUT_PIXEL: GbaPpuBitmapScanlineOutputPixel = GbaPpuBitmapScanlineOutputPixel::empty();
const GBA_PPU_FORCED_BLANK_COLOR: GbaPpuColor = GbaPpuColor::new(0x7FFF);
const GBA_PPU_FORCED_BLANK_BITMAP_COLOR_RUN: GbaPpuBitmapColorRun =
    GbaPpuBitmapColorRun::new(0, GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16, GBA_PPU_FORCED_BLANK_COLOR);
const GBA_PPU_FORCED_BLANK_BITMAP_SCANLINE_OUTPUT_PIXEL: GbaPpuBitmapScanlineOutputPixel =
    GbaPpuBitmapScanlineOutputPixel::from_backdrop_color(GBA_PPU_FORCED_BLANK_COLOR);
const GBA_PPU_BITMAP_MODE_3_WIDTH: i32 = 240;
const GBA_PPU_BITMAP_MODE_3_HEIGHT: i32 = 160;
const GBA_PPU_BITMAP_MODE_4_WIDTH: i32 = 240;
const GBA_PPU_BITMAP_MODE_4_HEIGHT: i32 = 160;
const GBA_PPU_BITMAP_MODE_5_WIDTH: i32 = 160;
const GBA_PPU_BITMAP_MODE_5_HEIGHT: i32 = 128;
const GBA_PPU_BITMAP_PAGE_1_BYTE_OFFSET: u32 = 0x0000_A000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaPpuBitmapDirectScanlineMissReason {
    UnsupportedDisplayMode,
    Background2Disabled,
    WindowEnabled,
    BlendingEnabled,
    BackgroundMosaicEnabled,
    AffineTransformUnsupported,
    SubpixelSourceOrigin,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaPpuBitmapDirectScanlinePath {
    Mode3 { source_x: i32, source_y: i32 },
    Mode4 { source_x: i32, source_y: i32 },
    Mode5 { source_x: i32, source_y: i32 },
    Miss(GbaPpuBitmapDirectScanlineMissReason),
}

impl GbaPpuBitmapDirectScanlinePath {
    pub const fn is_hit(self) -> bool {
        matches!(self, Self::Mode3 { .. } | Self::Mode4 { .. } | Self::Mode5 { .. })
    }

    pub const fn miss_reason(self) -> Option<GbaPpuBitmapDirectScanlineMissReason> {
        match self {
            Self::Miss(miss_reason) => Some(miss_reason),
            Self::Mode3 { .. } | Self::Mode4 { .. } | Self::Mode5 { .. } => None,
        }
    }
}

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
pub struct GbaPpuBitmapColorRun {
    start_pixel: u16,
    end_pixel: u16,
    color: GbaPpuColor,
}

impl GbaPpuBitmapColorRun {
    pub const fn new(
        start_pixel: u16,
        end_pixel: u16,
        color: GbaPpuColor,
    ) -> Self {
        Self { start_pixel, end_pixel, color }
    }

    pub const fn start_pixel(self) -> u16 {
        self.start_pixel
    }

    pub const fn end_pixel(self) -> u16 {
        self.end_pixel
    }

    pub const fn color(self) -> GbaPpuColor {
        self.color
    }
}

impl Default for GbaPpuBitmapColorRun {
    fn default() -> Self {
        Self::new(0, 0, GbaPpuColor::new(0))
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
        let object_cache = self.resolve_object_cache_for_visibility(memory_map, layer_plan.visibility())?;
        let bitmap_background_pixels = build_bitmap_background_pixel_cache(self, memory_map, layer_plan)?;
        let mut pixels = [GBA_PPU_EMPTY_BITMAP_SCANLINE_OUTPUT_PIXEL; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        let mut colors = [GbaPpuColor::new(0); GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        let mut object_row_cache = crate::GbaPpuScanlineObjectRowCache::new();
        let compositing_segments = compositing_plan.segments();
        let backdrop_segments = backdrop_plan.segments();
        let mut compositing_segment_index = 0;
        let mut backdrop_segment_index = 0;
        let mut pixel = 0u16;

        while pixel < GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
            let (compositing_segment, backdrop_segment, span_end_pixel) = bitmap_output_segments_for_pixel_span(
                compositing_segments,
                backdrop_segments,
                &mut compositing_segment_index,
                &mut backdrop_segment_index,
                pixel,
            )?;

            while pixel < span_end_pixel {
                let resolved_pixel = resolve_bitmap_scanline_output_pixel(
                    self,
                    memory_map,
                    layer_plan,
                    compositing_segment,
                    backdrop_segment,
                    &object_cache,
                    &mut object_row_cache,
                    &bitmap_background_pixels,
                    pixel,
                )?;
                let pixel_index = pixel as usize;
                colors[pixel_index] = resolved_pixel.color();
                pixels[pixel_index] = resolved_pixel;
                pixel += 1;
            }
        }

        Ok(Some(GbaPpuBitmapScanlineOutput {
            scanline: self.scanline(),
            pixels,
            colors,
        }))
    }

    pub(crate) fn write_bitmap_scanline_colors_and_runs(
        self,
        memory_map: &GbaMemoryMap,
        expected_scanline: u16,
        workspace: &mut GbaPpuScanlineWorkspace,
        destination_colors: &mut [GbaPpuColor],
        destination_runs: &mut ScratchVec<GbaPpuBitmapColorRun>,
    ) -> Result<(), DolrusError> {
        if !matches!(self.display_control().display_mode(), 3 | 4 | 5) {
            return Err(DolrusError::new(format!(
                "bitmap scanline color/run write does not support display mode {}",
                self.display_control().display_mode()
            )));
        }
        if self.scanline() != expected_scanline {
            return Err(DolrusError::new(format!(
                "bitmap scanline color/run write expected scanline {expected_scanline} but resolved scanline {}",
                self.scanline()
            )));
        }

        debug_assert_eq!(destination_colors.len(), GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT);
        destination_runs.reset_with_min_capacity(1);

        if self.display_control().forced_blank() {
            destination_colors.fill(GBA_PPU_FORCED_BLANK_COLOR);
            destination_runs.push(GBA_PPU_FORCED_BLANK_BITMAP_COLOR_RUN);
            return Ok(());
        }
        match classify_direct_bitmap_scanline_path(self) {
            GbaPpuBitmapDirectScanlinePath::Mode3 { source_x, source_y } => {
                write_direct_mode_3_scanline_colors_and_runs(self, memory_map, workspace, destination_colors, destination_runs, source_x, source_y)?;
                return Ok(());
            }
            GbaPpuBitmapDirectScanlinePath::Mode4 { source_x, source_y } => {
                write_direct_mode_4_scanline_colors_and_runs(self, memory_map, workspace, destination_colors, destination_runs, source_x, source_y)?;
                return Ok(());
            }
            GbaPpuBitmapDirectScanlinePath::Mode5 { source_x, source_y } => {
                write_direct_mode_5_scanline_colors_and_runs(self, memory_map, workspace, destination_colors, destination_runs, source_x, source_y)?;
                return Ok(());
            }
            GbaPpuBitmapDirectScanlinePath::Miss(_) => {}
        }

        let layer_plan = self.resolve_layer_plan();
        let compositing_plan = layer_plan.resolve_compositing_plan();
        let backdrop_plan = compositing_plan.resolve_backdrop_plan(memory_map.read_palette_entry(0)?);
        let bitmap_background_pixels = build_bitmap_background_pixel_cache(self, memory_map, layer_plan)?;
        if !alpha_effect_is_active(self.blend_control().effect(), self.blend_alpha_coefficients()) {
            if !self.display_control().objects_enabled() {
                write_bitmap_scanline_colors_and_runs_without_objects_or_alpha(
                    compositing_plan.segments(),
                    backdrop_plan.segments(),
                    &bitmap_background_pixels,
                    destination_colors,
                    destination_runs,
                )?;
                return Ok(());
            }

            let object_cache = self.resolve_object_cache_for_visibility(memory_map, layer_plan.visibility())?;
            if object_cache.is_empty() {
                write_bitmap_scanline_colors_and_runs_without_objects_or_alpha(
                    compositing_plan.segments(),
                    backdrop_plan.segments(),
                    &bitmap_background_pixels,
                    destination_colors,
                    destination_runs,
                )?;
                return Ok(());
            }

            workspace.clear_frontmost_object_row();
            self.build_frontmost_object_row_with_cache(memory_map, layer_plan.visibility(), &object_cache, workspace)?;
            let (frontmost_object_pixels_visible, frontmost_object_priorities, frontmost_object_colors) = workspace.frontmost_object_overlay_components();
            write_bitmap_scanline_colors_and_runs_without_alpha(
                compositing_plan.segments(),
                backdrop_plan.segments(),
                &bitmap_background_pixels,
                frontmost_object_pixels_visible,
                frontmost_object_priorities,
                frontmost_object_colors,
                destination_colors,
                destination_runs,
            )?;
            return Ok(());
        }

        let object_cache = self.resolve_object_cache_for_visibility(memory_map, layer_plan.visibility())?;
        let mut object_row_cache = crate::GbaPpuScanlineObjectRowCache::new();
        let mut active_run_start = 0u16;
        let mut active_run_color = GbaPpuColor::new(0);
        let compositing_segments = compositing_plan.segments();
        let backdrop_segments = backdrop_plan.segments();
        let mut compositing_segment_index = 0;
        let mut backdrop_segment_index = 0;
        let mut pixel = 0u16;

        while pixel < GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
            let (compositing_segment, backdrop_segment, span_end_pixel) = bitmap_output_segments_for_pixel_span(
                compositing_segments,
                backdrop_segments,
                &mut compositing_segment_index,
                &mut backdrop_segment_index,
                pixel,
            )?;

            while pixel < span_end_pixel {
                let resolved_pixel = resolve_bitmap_scanline_output_pixel(
                    self,
                    memory_map,
                    layer_plan,
                    compositing_segment,
                    backdrop_segment,
                    &object_cache,
                    &mut object_row_cache,
                    &bitmap_background_pixels,
                    pixel,
                )?;
                let color = resolved_pixel.color();
                destination_colors[pixel as usize] = color;

                if pixel == 0 {
                    active_run_color = color;
                    pixel += 1;
                    continue;
                }

                if color != active_run_color {
                    destination_runs.push(GbaPpuBitmapColorRun::new(active_run_start, pixel, active_run_color));
                    active_run_start = pixel;
                    active_run_color = color;
                }
                pixel += 1;
            }
        }

        destination_runs.push(GbaPpuBitmapColorRun::new(
            active_run_start,
            GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16,
            active_run_color,
        ));
        Ok(())
    }
}

fn write_bitmap_scanline_colors_and_runs_without_alpha(
    compositing_segments: &[GbaPpuScanlineCompositingSegment],
    backdrop_segments: &[GbaPpuScanlineBackdropSegment],
    bitmap_background_pixels: &[Option<GbaPpuBitmapBackgroundPixel>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    frontmost_object_pixels_visible: &[bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    frontmost_object_priorities: &[u8; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    frontmost_object_colors: &[GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    destination_colors: &mut [GbaPpuColor],
    destination_runs: &mut ScratchVec<GbaPpuBitmapColorRun>,
) -> Result<(), DolrusError> {
    let mut active_run_start = 0u16;
    let mut active_run_color = GbaPpuColor::new(0);
    let mut compositing_segment_index = 0;
    let mut backdrop_segment_index = 0;
    let mut pixel = 0u16;

    while pixel < GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
        let (compositing_segment, backdrop_segment, span_end_pixel) = bitmap_output_segments_for_pixel_span(
            compositing_segments,
            backdrop_segments,
            &mut compositing_segment_index,
            &mut backdrop_segment_index,
            pixel,
        )?;

        while pixel < span_end_pixel {
            let (mut color, frontmost_candidate) = resolve_bitmap_scanline_color_candidate_without_objects_or_alpha(
                compositing_segment,
                backdrop_segment.backdrop_color(),
                bitmap_background_pixels,
                pixel,
            )?;
            let pixel_index = pixel as usize;
            if frontmost_object_pixels_visible[pixel_index]
                && object_priority_is_frontmost_over_candidate(frontmost_object_priorities[pixel_index], frontmost_candidate)
            {
                color = frontmost_object_colors[pixel_index];
            }
            destination_colors[pixel_index] = color;

            if pixel == 0 {
                active_run_color = color;
                pixel += 1;
                continue;
            }

            if color != active_run_color {
                destination_runs.push(GbaPpuBitmapColorRun::new(active_run_start, pixel, active_run_color));
                active_run_start = pixel;
                active_run_color = color;
            }
            pixel += 1;
        }
    }

    destination_runs.push(GbaPpuBitmapColorRun::new(
        active_run_start,
        GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16,
        active_run_color,
    ));
    Ok(())
}

fn write_bitmap_scanline_colors_and_runs_without_objects_or_alpha(
    compositing_segments: &[GbaPpuScanlineCompositingSegment],
    backdrop_segments: &[GbaPpuScanlineBackdropSegment],
    bitmap_background_pixels: &[Option<GbaPpuBitmapBackgroundPixel>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    destination_colors: &mut [GbaPpuColor],
    destination_runs: &mut ScratchVec<GbaPpuBitmapColorRun>,
) -> Result<(), DolrusError> {
    let mut active_run_start = 0u16;
    let mut active_run_color = GbaPpuColor::new(0);
    let mut compositing_segment_index = 0;
    let mut backdrop_segment_index = 0;
    let mut pixel = 0u16;

    while pixel < GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
        let (compositing_segment, backdrop_segment, span_end_pixel) = bitmap_output_segments_for_pixel_span(
            compositing_segments,
            backdrop_segments,
            &mut compositing_segment_index,
            &mut backdrop_segment_index,
            pixel,
        )?;

        while pixel < span_end_pixel {
            let color = resolve_bitmap_scanline_color_without_objects_or_alpha(
                compositing_segment,
                backdrop_segment.backdrop_color(),
                bitmap_background_pixels,
                pixel,
            )?;
            destination_colors[pixel as usize] = color;

            if pixel == 0 {
                active_run_color = color;
                pixel += 1;
                continue;
            }

            if color != active_run_color {
                destination_runs.push(GbaPpuBitmapColorRun::new(active_run_start, pixel, active_run_color));
                active_run_start = pixel;
                active_run_color = color;
            }
            pixel += 1;
        }
    }

    destination_runs.push(GbaPpuBitmapColorRun::new(
        active_run_start,
        GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16,
        active_run_color,
    ));
    Ok(())
}

fn resolve_bitmap_scanline_color_without_objects_or_alpha(
    compositing_segment: GbaPpuScanlineCompositingSegment,
    backdrop_color: GbaPpuColor,
    bitmap_background_pixels: &[Option<GbaPpuBitmapBackgroundPixel>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    pixel: u16,
) -> Result<GbaPpuColor, DolrusError> {
    Ok(resolve_bitmap_scanline_color_candidate_without_objects_or_alpha(
        compositing_segment,
        backdrop_color,
        bitmap_background_pixels,
        pixel,
    )?
    .0)
}

fn resolve_bitmap_scanline_color_candidate_without_objects_or_alpha(
    compositing_segment: GbaPpuScanlineCompositingSegment,
    backdrop_color: GbaPpuColor,
    bitmap_background_pixels: &[Option<GbaPpuBitmapBackgroundPixel>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    pixel: u16,
) -> Result<(GbaPpuColor, GbaPpuScanlineCompositingCandidate), DolrusError> {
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

                let Some(bitmap_background_pixel) = bitmap_background_pixels[pixel as usize] else {
                    continue;
                };

                return Ok((bitmap_background_pixel.color(), compositing_candidate));
            }
            GbaPpuScanlineCompositingCandidate::Backdrop(_) => return Ok((backdrop_color, compositing_candidate)),
        }
    }

    Err(DolrusError::new(format!("bitmap scanline output resolved no visible candidate for pixel {pixel}")))
}

fn write_direct_mode_3_scanline_colors_and_runs(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    workspace: &mut GbaPpuScanlineWorkspace,
    destination_colors: &mut [GbaPpuColor],
    destination_runs: &mut ScratchVec<GbaPpuBitmapColorRun>,
    source_x: i32,
    source_y: i32,
) -> Result<(), DolrusError> {
    let backdrop_color = GbaPpuColor::new(memory_map.read_palette_entry(0)?);
    destination_colors.fill(backdrop_color);
    let objects_enabled = scanline_preparation.display_control().objects_enabled();

    if !objects_enabled {
        destination_runs.reset_with_min_capacity(3);
        if source_y >= 0 && source_y < GBA_PPU_BITMAP_MODE_3_HEIGHT {
            if let Some((visible_start_pixel, visible_end_pixel)) = visible_bitmap_pixel_range(source_x, GBA_PPU_BITMAP_MODE_3_WIDTH) {
                push_bitmap_color_run(destination_runs, 0, visible_start_pixel as u16, backdrop_color);

                let valid_pixel_count = visible_end_pixel - visible_start_pixel;
                let source_x_start = source_x + visible_start_pixel as i32;
                let row_byte_offset =
                    (((source_y as u32 * GBA_PPU_BITMAP_MODE_3_WIDTH as u32) + source_x_start as u32) * 2) + bitmap_page_byte_offset(scanline_preparation);
                let mut raw_colors = [0u16; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
                memory_map.copy_video_ram_halfwords(row_byte_offset, &mut raw_colors[..valid_pixel_count])?;

                for pixel_offset in 0..valid_pixel_count {
                    let destination_pixel = visible_start_pixel + pixel_offset;
                    let color = GbaPpuColor::new(raw_colors[pixel_offset]);
                    destination_colors[destination_pixel] = color;
                    push_bitmap_color_run(destination_runs, destination_pixel as u16, destination_pixel as u16 + 1, color);
                }

                push_bitmap_color_run(
                    destination_runs,
                    visible_end_pixel as u16,
                    GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16,
                    backdrop_color,
                );
                return Ok(());
            }
        }

        destination_runs.push(GbaPpuBitmapColorRun::new(0, GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16, backdrop_color));
        return Ok(());
    }

    let mut bitmap_pixels_visible = [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];

    if source_y >= 0 && source_y < GBA_PPU_BITMAP_MODE_3_HEIGHT {
        if let Some((visible_start_pixel, visible_end_pixel)) = visible_bitmap_pixel_range(source_x, GBA_PPU_BITMAP_MODE_3_WIDTH) {
            let valid_pixel_count = visible_end_pixel - visible_start_pixel;
            let source_x_start = source_x + visible_start_pixel as i32;
            let row_byte_offset =
                (((source_y as u32 * GBA_PPU_BITMAP_MODE_3_WIDTH as u32) + source_x_start as u32) * 2) + bitmap_page_byte_offset(scanline_preparation);
            let mut raw_colors = [0u16; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
            memory_map.copy_video_ram_halfwords(row_byte_offset, &mut raw_colors[..valid_pixel_count])?;

            for pixel_offset in 0..valid_pixel_count {
                destination_colors[visible_start_pixel + pixel_offset] = GbaPpuColor::new(raw_colors[pixel_offset]);
                bitmap_pixels_visible[visible_start_pixel + pixel_offset] = true;
            }
        }
    }

    write_direct_bitmap_object_overlay(scanline_preparation, memory_map, workspace, destination_colors, &bitmap_pixels_visible)?;
    write_bitmap_color_runs_from_colors(destination_colors, destination_runs);
    Ok(())
}

fn write_direct_mode_4_scanline_colors_and_runs(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    workspace: &mut GbaPpuScanlineWorkspace,
    destination_colors: &mut [GbaPpuColor],
    destination_runs: &mut ScratchVec<GbaPpuBitmapColorRun>,
    source_x: i32,
    source_y: i32,
) -> Result<(), DolrusError> {
    let mut raw_palette_entries = [0u16; GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT];
    memory_map.copy_palette_entries(0, &mut raw_palette_entries)?;
    let mut palette_colors = [GbaPpuColor::new(0); GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT];
    let mut palette_entry_index = 0;
    while palette_entry_index < GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT {
        palette_colors[palette_entry_index] = GbaPpuColor::new(raw_palette_entries[palette_entry_index]);
        palette_entry_index += 1;
    }

    let backdrop_color = palette_colors[0];
    destination_colors.fill(backdrop_color);
    let objects_enabled = scanline_preparation.display_control().objects_enabled();

    if !objects_enabled {
        destination_runs.reset_with_min_capacity(3);
        if source_y >= 0 && source_y < GBA_PPU_BITMAP_MODE_4_HEIGHT {
            if let Some((visible_start_pixel, visible_end_pixel)) = visible_bitmap_pixel_range(source_x, GBA_PPU_BITMAP_MODE_4_WIDTH) {
                push_bitmap_color_run(destination_runs, 0, visible_start_pixel as u16, backdrop_color);

                let valid_pixel_count = visible_end_pixel - visible_start_pixel;
                let source_x_start = source_x + visible_start_pixel as i32;
                let row_byte_offset =
                    bitmap_page_byte_offset(scanline_preparation) + (source_y as u32 * GBA_PPU_BITMAP_MODE_4_WIDTH as u32) + source_x_start as u32;
                let mut palette_indices = [0u8; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
                memory_map.copy_video_ram_bytes(row_byte_offset, &mut palette_indices[..valid_pixel_count])?;

                for pixel_offset in 0..valid_pixel_count {
                    let destination_pixel = visible_start_pixel + pixel_offset;
                    let palette_index = usize::from(palette_indices[pixel_offset]);
                    let color = if palette_index == 0 { backdrop_color } else { palette_colors[palette_index] };
                    destination_colors[destination_pixel] = color;
                    push_bitmap_color_run(destination_runs, destination_pixel as u16, destination_pixel as u16 + 1, color);
                }

                push_bitmap_color_run(
                    destination_runs,
                    visible_end_pixel as u16,
                    GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16,
                    backdrop_color,
                );
                return Ok(());
            }
        }

        destination_runs.push(GbaPpuBitmapColorRun::new(0, GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16, backdrop_color));
        return Ok(());
    }

    let mut bitmap_pixels_visible = [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];

    if source_y >= 0 && source_y < GBA_PPU_BITMAP_MODE_4_HEIGHT {
        if let Some((visible_start_pixel, visible_end_pixel)) = visible_bitmap_pixel_range(source_x, GBA_PPU_BITMAP_MODE_4_WIDTH) {
            let valid_pixel_count = visible_end_pixel - visible_start_pixel;
            let source_x_start = source_x + visible_start_pixel as i32;
            let row_byte_offset =
                bitmap_page_byte_offset(scanline_preparation) + (source_y as u32 * GBA_PPU_BITMAP_MODE_4_WIDTH as u32) + source_x_start as u32;
            let mut palette_indices = [0u8; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
            memory_map.copy_video_ram_bytes(row_byte_offset, &mut palette_indices[..valid_pixel_count])?;

            for pixel_offset in 0..valid_pixel_count {
                let palette_index = usize::from(palette_indices[pixel_offset]);
                destination_colors[visible_start_pixel + pixel_offset] = if palette_index == 0 { backdrop_color } else { palette_colors[palette_index] };
                bitmap_pixels_visible[visible_start_pixel + pixel_offset] = palette_index != 0;
            }
        }
    }

    write_direct_bitmap_object_overlay(scanline_preparation, memory_map, workspace, destination_colors, &bitmap_pixels_visible)?;
    write_bitmap_color_runs_from_colors(destination_colors, destination_runs);
    Ok(())
}

fn write_direct_mode_5_scanline_colors_and_runs(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    workspace: &mut GbaPpuScanlineWorkspace,
    destination_colors: &mut [GbaPpuColor],
    destination_runs: &mut ScratchVec<GbaPpuBitmapColorRun>,
    source_x: i32,
    source_y: i32,
) -> Result<(), DolrusError> {
    let backdrop_color = GbaPpuColor::new(memory_map.read_palette_entry(0)?);
    destination_colors.fill(backdrop_color);
    let objects_enabled = scanline_preparation.display_control().objects_enabled();

    if !objects_enabled {
        destination_runs.reset_with_min_capacity(3);
        if source_y >= 0 && source_y < GBA_PPU_BITMAP_MODE_5_HEIGHT {
            if let Some((visible_start_pixel, visible_end_pixel)) = visible_bitmap_pixel_range(source_x, GBA_PPU_BITMAP_MODE_5_WIDTH) {
                push_bitmap_color_run(destination_runs, 0, visible_start_pixel as u16, backdrop_color);

                let valid_pixel_count = visible_end_pixel - visible_start_pixel;
                let source_x_start = source_x + visible_start_pixel as i32;
                let row_byte_offset =
                    bitmap_page_byte_offset(scanline_preparation) + (((source_y as u32 * GBA_PPU_BITMAP_MODE_5_WIDTH as u32) + source_x_start as u32) * 2);
                let mut raw_colors = [0u16; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
                memory_map.copy_video_ram_halfwords(row_byte_offset, &mut raw_colors[..valid_pixel_count])?;

                for pixel_offset in 0..valid_pixel_count {
                    let destination_pixel = visible_start_pixel + pixel_offset;
                    let color = GbaPpuColor::new(raw_colors[pixel_offset]);
                    destination_colors[destination_pixel] = color;
                    push_bitmap_color_run(destination_runs, destination_pixel as u16, destination_pixel as u16 + 1, color);
                }

                push_bitmap_color_run(
                    destination_runs,
                    visible_end_pixel as u16,
                    GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16,
                    backdrop_color,
                );
                return Ok(());
            }
        }

        destination_runs.push(GbaPpuBitmapColorRun::new(0, GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16, backdrop_color));
        return Ok(());
    }

    let mut bitmap_pixels_visible = [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];

    if source_y >= 0 && source_y < GBA_PPU_BITMAP_MODE_5_HEIGHT {
        if let Some((visible_start_pixel, visible_end_pixel)) = visible_bitmap_pixel_range(source_x, GBA_PPU_BITMAP_MODE_5_WIDTH) {
            let valid_pixel_count = visible_end_pixel - visible_start_pixel;
            let source_x_start = source_x + visible_start_pixel as i32;
            let row_byte_offset =
                bitmap_page_byte_offset(scanline_preparation) + (((source_y as u32 * GBA_PPU_BITMAP_MODE_5_WIDTH as u32) + source_x_start as u32) * 2);
            let mut raw_colors = [0u16; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
            memory_map.copy_video_ram_halfwords(row_byte_offset, &mut raw_colors[..valid_pixel_count])?;

            for pixel_offset in 0..valid_pixel_count {
                destination_colors[visible_start_pixel + pixel_offset] = GbaPpuColor::new(raw_colors[pixel_offset]);
                bitmap_pixels_visible[visible_start_pixel + pixel_offset] = true;
            }
        }
    }

    write_direct_bitmap_object_overlay(scanline_preparation, memory_map, workspace, destination_colors, &bitmap_pixels_visible)?;
    write_bitmap_color_runs_from_colors(destination_colors, destination_runs);
    Ok(())
}

pub(crate) fn classify_direct_bitmap_scanline_path(scanline_preparation: GbaPpuScanlinePreparation) -> GbaPpuBitmapDirectScanlinePath {
    let display_control = scanline_preparation.display_control();
    if !matches!(display_control.display_mode(), 3 | 4 | 5) {
        return GbaPpuBitmapDirectScanlinePath::Miss(GbaPpuBitmapDirectScanlineMissReason::UnsupportedDisplayMode);
    }
    if !display_control.background_enabled(GbaBackgroundId::Background2) {
        return GbaPpuBitmapDirectScanlinePath::Miss(GbaPpuBitmapDirectScanlineMissReason::Background2Disabled);
    }
    if display_control.window_0_enabled() || display_control.window_1_enabled() || display_control.object_window_enabled() {
        return GbaPpuBitmapDirectScanlinePath::Miss(GbaPpuBitmapDirectScanlineMissReason::WindowEnabled);
    }
    if scanline_preparation.blend_control().effect() != GbaBlendEffect::None {
        return GbaPpuBitmapDirectScanlinePath::Miss(GbaPpuBitmapDirectScanlineMissReason::BlendingEnabled);
    }
    if scanline_preparation
        .background_control(GbaBackgroundId::Background2)
        .mosaic_enabled()
    {
        return GbaPpuBitmapDirectScanlinePath::Miss(GbaPpuBitmapDirectScanlineMissReason::BackgroundMosaicEnabled);
    }

    let affine_background = scanline_preparation.affine_background(GbaAffineBackgroundId::Background2);
    if affine_background
        .parameter(GbaAffineBackgroundParameterComponent::Pa)
        .signed_value()
        != 0x0100
        || affine_background
            .parameter(GbaAffineBackgroundParameterComponent::Pc)
            .signed_value()
            != 0
    {
        return GbaPpuBitmapDirectScanlinePath::Miss(GbaPpuBitmapDirectScanlineMissReason::AffineTransformUnsupported);
    }

    let (source_x_fixed, source_y_fixed) = resolve_affine_source_coordinates(scanline_preparation, GbaAffineBackgroundId::Background2, false, 0);
    if (source_x_fixed & 0xFF) != 0 || (source_y_fixed & 0xFF) != 0 {
        return GbaPpuBitmapDirectScanlinePath::Miss(GbaPpuBitmapDirectScanlineMissReason::SubpixelSourceOrigin);
    }

    let source_x = source_x_fixed >> 8;
    let source_y = source_y_fixed >> 8;
    match display_control.display_mode() {
        3 => GbaPpuBitmapDirectScanlinePath::Mode3 { source_x, source_y },
        4 => GbaPpuBitmapDirectScanlinePath::Mode4 { source_x, source_y },
        5 => GbaPpuBitmapDirectScanlinePath::Mode5 { source_x, source_y },
        _ => GbaPpuBitmapDirectScanlinePath::Miss(GbaPpuBitmapDirectScanlineMissReason::UnsupportedDisplayMode),
    }
}

fn write_direct_bitmap_object_overlay(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    workspace: &mut GbaPpuScanlineWorkspace,
    destination_colors: &mut [GbaPpuColor],
    bitmap_pixels_visible: &[bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
) -> Result<(), DolrusError> {
    if !scanline_preparation.display_control().objects_enabled() {
        return Ok(());
    }

    let visibility = scanline_preparation.resolve_visibility();
    let object_cache = scanline_preparation.resolve_object_cache_for_visibility(memory_map, visibility)?;
    if object_cache.is_empty() {
        return Ok(());
    }
    workspace.clear_frontmost_object_row();
    scanline_preparation.build_frontmost_object_row_with_cache(memory_map, visibility, &object_cache, workspace)?;

    let background_layer = GbaPpuScanlineCompositingCandidate::Background(crate::GbaPpuBackgroundLayer::new(
        GbaBackgroundId::Background2,
        match scanline_preparation.display_control().display_mode() {
            3 => crate::GbaPpuBackgroundRenderKind::BitmapMode3,
            4 => crate::GbaPpuBackgroundRenderKind::BitmapMode4,
            5 => crate::GbaPpuBackgroundRenderKind::BitmapMode5,
            _ => return Ok(()),
        },
        scanline_preparation.background_control(GbaBackgroundId::Background2),
        scanline_preparation.background_offset(GbaBackgroundId::Background2, emulation_gba_io::GbaBackgroundOffsetAxis::Horizontal),
        scanline_preparation.background_offset(GbaBackgroundId::Background2, emulation_gba_io::GbaBackgroundOffsetAxis::Vertical),
        false,
        false,
        false,
    ));
    let backdrop_layer = GbaPpuScanlineCompositingCandidate::Backdrop(crate::GbaPpuBackdropLayer::empty());

    let (frontmost_object_pixels_visible, frontmost_object_priorities, frontmost_object_colors) = workspace.frontmost_object_overlay_components();
    for pixel_index in 0..GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT {
        if !frontmost_object_pixels_visible[pixel_index] {
            continue;
        }

        let frontmost_candidate = if bitmap_pixels_visible[pixel_index] {
            background_layer
        } else {
            backdrop_layer
        };
        if object_priority_is_frontmost_over_candidate(frontmost_object_priorities[pixel_index], frontmost_candidate) {
            destination_colors[pixel_index] = frontmost_object_colors[pixel_index];
        }
    }

    Ok(())
}

fn visible_bitmap_pixel_range(
    source_x: i32,
    bitmap_width: i32,
) -> Option<(usize, usize)> {
    let visible_start_pixel = 0.max(-source_x);
    let visible_end_pixel = (GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as i32).min(bitmap_width - source_x);

    if visible_start_pixel >= visible_end_pixel {
        return None;
    }

    Some((visible_start_pixel as usize, visible_end_pixel as usize))
}

fn write_bitmap_color_runs_from_colors(
    destination_colors: &[GbaPpuColor],
    destination_runs: &mut ScratchVec<GbaPpuBitmapColorRun>,
) {
    let mut active_run_start = 0u16;
    let mut active_run_color = GbaPpuColor::new(0);

    for pixel in 0..GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
        let color = destination_colors[pixel as usize];

        if pixel == 0 {
            active_run_color = color;
            continue;
        }

        if color != active_run_color {
            destination_runs.push(GbaPpuBitmapColorRun::new(active_run_start, pixel, active_run_color));
            active_run_start = pixel;
            active_run_color = color;
        }
    }

    destination_runs.push(GbaPpuBitmapColorRun::new(
        active_run_start,
        GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16,
        active_run_color,
    ));
}

fn push_bitmap_color_run(
    destination_runs: &mut ScratchVec<GbaPpuBitmapColorRun>,
    start_pixel: u16,
    end_pixel: u16,
    color: GbaPpuColor,
) {
    if start_pixel >= end_pixel {
        return;
    }

    if !destination_runs.is_empty() {
        let last_run = *destination_runs.last();
        if last_run.end_pixel() == start_pixel && last_run.color() == color {
            *destination_runs.last_mut() = GbaPpuBitmapColorRun::new(last_run.start_pixel(), end_pixel, color);
            return;
        }
    }

    destination_runs.push(GbaPpuBitmapColorRun::new(start_pixel, end_pixel, color));
}

fn resolve_bitmap_scanline_output_pixel(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    layer_plan: GbaPpuScanlineLayerPlan,
    compositing_segment: GbaPpuScanlineCompositingSegment,
    backdrop_segment: GbaPpuScanlineBackdropSegment,
    object_cache: &GbaPpuScanlineObjectCache,
    object_row_cache: &mut crate::GbaPpuScanlineObjectRowCache,
    bitmap_background_pixels: &[Option<GbaPpuBitmapBackgroundPixel>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    pixel: u16,
) -> Result<GbaPpuBitmapScanlineOutputPixel, DolrusError> {
    let backdrop_color = backdrop_segment.backdrop_color();
    let resolved_candidates = resolve_bitmap_output_candidates(
        scanline_preparation,
        memory_map,
        layer_plan,
        compositing_segment,
        backdrop_color,
        bitmap_background_pixels,
        pixel,
    )?;
    let frontmost_candidate = resolved_candidates
        .iter()
        .flatten()
        .copied()
        .next()
        .ok_or_else(|| DolrusError::new(format!("bitmap scanline output resolved no visible candidate for pixel {pixel}")))?;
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

fn bitmap_output_segments_for_pixel_span(
    compositing_segments: &[GbaPpuScanlineCompositingSegment],
    backdrop_segments: &[GbaPpuScanlineBackdropSegment],
    compositing_segment_index: &mut usize,
    backdrop_segment_index: &mut usize,
    pixel: u16,
) -> Result<(GbaPpuScanlineCompositingSegment, GbaPpuScanlineBackdropSegment, u16), DolrusError> {
    let compositing_segment = scanline_segment_for_pixel(compositing_segments, compositing_segment_index, pixel, "compositing")?;
    let backdrop_segment = scanline_segment_for_pixel(backdrop_segments, backdrop_segment_index, pixel, "backdrop")?;
    let span_end_pixel = compositing_segment
        .end_pixel()
        .min(backdrop_segment.end_pixel())
        .min(GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16);
    if span_end_pixel <= pixel {
        return Err(DolrusError::new(format!(
            "bitmap scanline output resolved an empty compositing/backdrop span for pixel {pixel}"
        )));
    }

    Ok((compositing_segment, backdrop_segment, span_end_pixel))
}

fn scanline_segment_for_pixel<Segment>(
    segments: &[Segment],
    segment_index: &mut usize,
    pixel: u16,
    segment_name: &str,
) -> Result<Segment, DolrusError>
where
    Segment: Copy + BitmapOutputSegment,
{
    while *segment_index + 1 < segments.len() && pixel >= segments[*segment_index].end_pixel() {
        *segment_index += 1;
    }

    let Some(segment) = segments.get(*segment_index).copied() else {
        return Err(DolrusError::new(format!(
            "bitmap scanline output could not find a {segment_name} segment for pixel {pixel}"
        )));
    };
    if !segment.contains_pixel(pixel) {
        return Err(DolrusError::new(format!(
            "bitmap scanline output could not find a {segment_name} segment for pixel {pixel}"
        )));
    }

    Ok(segment)
}

trait BitmapOutputSegment {
    fn end_pixel(self) -> u16;

    fn contains_pixel(
        self,
        pixel: u16,
    ) -> bool;
}

impl BitmapOutputSegment for GbaPpuScanlineCompositingSegment {
    fn end_pixel(self) -> u16 {
        self.end_pixel()
    }

    fn contains_pixel(
        self,
        pixel: u16,
    ) -> bool {
        self.contains_pixel(pixel)
    }
}

impl BitmapOutputSegment for GbaPpuScanlineBackdropSegment {
    fn end_pixel(self) -> u16 {
        self.end_pixel()
    }

    fn contains_pixel(
        self,
        pixel: u16,
    ) -> bool {
        self.contains_pixel(pixel)
    }
}

fn resolve_bitmap_output_candidates(
    _scanline_preparation: GbaPpuScanlinePreparation,
    _memory_map: &GbaMemoryMap,
    _layer_plan: GbaPpuScanlineLayerPlan,
    compositing_segment: crate::GbaPpuScanlineCompositingSegment,
    backdrop_color: GbaPpuColor,
    bitmap_background_pixels: &[Option<GbaPpuBitmapBackgroundPixel>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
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

                let Some(bitmap_background_pixel) = bitmap_background_pixels[pixel as usize] else {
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

fn build_bitmap_background_pixel_cache(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    layer_plan: GbaPpuScanlineLayerPlan,
) -> Result<[Option<GbaPpuBitmapBackgroundPixel>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT], DolrusError> {
    let mut bitmap_background_pixels = [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];

    for layer_segment in layer_plan.segments() {
        let Some(background_layer) = layer_segment.background_layer(GbaBackgroundId::Background2) else {
            continue;
        };

        if !matches!(
            background_layer.render_kind(),
            crate::GbaPpuBackgroundRenderKind::BitmapMode3 | crate::GbaPpuBackgroundRenderKind::BitmapMode4 | crate::GbaPpuBackgroundRenderKind::BitmapMode5
        ) {
            continue;
        }

        if fill_bitmap_background_segment_fast(
            scanline_preparation,
            memory_map,
            *layer_segment,
            background_layer,
            &mut bitmap_background_pixels,
        )? {
            continue;
        }

        for pixel in u16::from(layer_segment.start_pixel())..u16::from(layer_segment.end_pixel()) {
            bitmap_background_pixels[pixel as usize] = scanline_preparation.resolve_bitmap_background_pixel_from_layer_plan(memory_map, layer_plan, pixel)?;
        }
    }

    Ok(bitmap_background_pixels)
}

fn fill_bitmap_background_segment_fast(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    layer_segment: crate::GbaPpuScanlineLayerSegment,
    background_layer: crate::GbaPpuBackgroundLayer,
    bitmap_background_pixels: &mut [Option<GbaPpuBitmapBackgroundPixel>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
) -> Result<bool, DolrusError> {
    let render_kind = background_layer.render_kind();
    if !matches!(
        render_kind,
        crate::GbaPpuBackgroundRenderKind::BitmapMode3 | crate::GbaPpuBackgroundRenderKind::BitmapMode4 | crate::GbaPpuBackgroundRenderKind::BitmapMode5
    ) {
        return Ok(false);
    }
    if background_layer.control().mosaic_enabled() {
        return Ok(false);
    }

    let affine_background = scanline_preparation.affine_background(GbaAffineBackgroundId::Background2);
    if affine_background
        .parameter(GbaAffineBackgroundParameterComponent::Pa)
        .signed_value()
        != 0x0100
        || affine_background
            .parameter(GbaAffineBackgroundParameterComponent::Pc)
            .signed_value()
            != 0
    {
        return Ok(false);
    }

    let start_pixel = u16::from(layer_segment.start_pixel());
    let end_pixel = u16::from(layer_segment.end_pixel());
    let (source_x_fixed, source_y_fixed) = resolve_affine_source_coordinates(scanline_preparation, GbaAffineBackgroundId::Background2, false, start_pixel);
    if (source_x_fixed & 0xFF) != 0 || (source_y_fixed & 0xFF) != 0 {
        return Ok(false);
    }

    let source_x_start = source_x_fixed >> 8;
    let source_y = source_y_fixed >> 8;
    let (width, height) = bitmap_dimensions(render_kind);
    if source_y < 0 || source_y >= height {
        return Ok(true);
    }

    let segment_pixel_count = usize::from(end_pixel - start_pixel);
    let Some((visible_start_offset, visible_end_offset)) = visible_bitmap_segment_pixel_range(source_x_start, segment_pixel_count, width) else {
        return Ok(true);
    };
    let valid_pixel_count = visible_end_offset - visible_start_offset;
    let source_x_visible_start = source_x_start + visible_start_offset as i32;

    let uses_variant_color =
        background_layer.uses_variant_palette() && matches!(scanline_preparation.blend_control().effect(), GbaBlendEffect::Brighten | GbaBlendEffect::Darken);

    if render_kind == crate::GbaPpuBackgroundRenderKind::BitmapMode4 {
        let row_byte_offset = bitmap_page_byte_offset(scanline_preparation) + (source_y as u32 * width as u32) + source_x_visible_start as u32;
        let mut palette_indices = [0u8; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        memory_map.copy_video_ram_bytes(row_byte_offset, &mut palette_indices[..valid_pixel_count])?;

        let mut raw_palette_entries = [0u16; GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT];
        memory_map.copy_palette_entries(0, &mut raw_palette_entries)?;

        for pixel_offset in 0..valid_pixel_count {
            let palette_index = usize::from(palette_indices[pixel_offset]);
            if palette_index == 0 {
                continue;
            }

            let base_color = GbaPpuColor::new(raw_palette_entries[palette_index]);
            let color = bitmap_background_color_with_optional_variant(scanline_preparation, base_color, uses_variant_color);
            let visible_pixel_offset = visible_start_offset + pixel_offset;
            bitmap_background_pixels[start_pixel as usize + visible_pixel_offset] = Some(GbaPpuBitmapBackgroundPixel::new(
                (source_x_visible_start as u16) + pixel_offset as u16,
                source_y as u16,
                color,
                uses_variant_color,
            ));
        }

        return Ok(true);
    }

    let row_byte_offset = bitmap_page_byte_offset(scanline_preparation) + (((source_y as u32 * width as u32) + source_x_visible_start as u32) * 2);
    let mut raw_colors = [0u16; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
    memory_map.copy_video_ram_halfwords(row_byte_offset, &mut raw_colors[..valid_pixel_count])?;

    apply_bitmap_background_color_variant(scanline_preparation, uses_variant_color, &mut raw_colors[..valid_pixel_count]);

    for pixel_offset in 0..valid_pixel_count {
        let color = GbaPpuColor::new(raw_colors[pixel_offset]);
        let visible_pixel_offset = visible_start_offset + pixel_offset;

        bitmap_background_pixels[start_pixel as usize + visible_pixel_offset] = Some(GbaPpuBitmapBackgroundPixel::new(
            (source_x_visible_start as u16) + pixel_offset as u16,
            source_y as u16,
            color,
            uses_variant_color,
        ));
    }

    Ok(true)
}

const fn bitmap_dimensions(render_kind: crate::GbaPpuBackgroundRenderKind) -> (i32, i32) {
    match render_kind {
        crate::GbaPpuBackgroundRenderKind::BitmapMode3 => (GBA_PPU_BITMAP_MODE_3_WIDTH, GBA_PPU_BITMAP_MODE_3_HEIGHT),
        crate::GbaPpuBackgroundRenderKind::BitmapMode4 => (GBA_PPU_BITMAP_MODE_4_WIDTH, GBA_PPU_BITMAP_MODE_4_HEIGHT),
        crate::GbaPpuBackgroundRenderKind::BitmapMode5 => (GBA_PPU_BITMAP_MODE_5_WIDTH, GBA_PPU_BITMAP_MODE_5_HEIGHT),
        crate::GbaPpuBackgroundRenderKind::Text | crate::GbaPpuBackgroundRenderKind::Affine => (0, 0),
    }
}

fn visible_bitmap_segment_pixel_range(
    source_x_start: i32,
    segment_pixel_count: usize,
    bitmap_width: i32,
) -> Option<(usize, usize)> {
    let visible_start_offset = 0.max(-source_x_start);
    let visible_end_offset = (segment_pixel_count as i32).min(bitmap_width - source_x_start);

    if visible_start_offset >= visible_end_offset {
        return None;
    }

    Some((visible_start_offset as usize, visible_end_offset as usize))
}

fn apply_bitmap_background_color_variant(
    scanline_preparation: GbaPpuScanlinePreparation,
    uses_variant_color: bool,
    raw_colors: &mut [u16],
) {
    if !uses_variant_color {
        return;
    }

    match scanline_preparation.blend_control().effect() {
        GbaBlendEffect::Brighten => GbaPpuColor::brighten_raw_color_slice(raw_colors, scanline_preparation.brightness_coefficient()),
        GbaBlendEffect::Darken => GbaPpuColor::darken_raw_color_slice(raw_colors, scanline_preparation.brightness_coefficient()),
        GbaBlendEffect::None | GbaBlendEffect::Alpha => {}
    }
}

fn bitmap_background_color_with_optional_variant(
    scanline_preparation: GbaPpuScanlinePreparation,
    color: GbaPpuColor,
    uses_variant_color: bool,
) -> GbaPpuColor {
    if !uses_variant_color {
        return color;
    }

    match scanline_preparation.blend_control().effect() {
        GbaBlendEffect::Brighten => color.brighten(scanline_preparation.brightness_coefficient()),
        GbaBlendEffect::Darken => color.darken(scanline_preparation.brightness_coefficient()),
        GbaBlendEffect::None | GbaBlendEffect::Alpha => color,
    }
}

fn bitmap_page_byte_offset(scanline_preparation: GbaPpuScanlinePreparation) -> u32 {
    if scanline_preparation.display_control().frame_select() {
        GBA_PPU_BITMAP_PAGE_1_BYTE_OFFSET
    } else {
        0
    }
}
