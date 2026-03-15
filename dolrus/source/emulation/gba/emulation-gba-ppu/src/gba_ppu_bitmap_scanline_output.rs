use common_errors::DolrusError;
use emulation_gba_io::GbaBackgroundId;
use emulation_gba_memory::GbaMemoryMap;

use crate::{
    GbaPpuBitmapBackgroundPixel, GbaPpuColor, GbaPpuScanlineBackdropPlan, GbaPpuScanlineColorEffectPlan, GbaPpuScanlineCompositingCandidate,
    GbaPpuScanlineLayerPlan, GbaPpuScanlinePreparation,
};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const GBA_PPU_EMPTY_BITMAP_SCANLINE_OUTPUT_PIXEL: GbaPpuBitmapScanlineOutputPixel = GbaPpuBitmapScanlineOutputPixel::empty();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuBitmapScanlineOutputPixel {
    color: GbaPpuColor,
    bitmap_background_pixel: Option<GbaPpuBitmapBackgroundPixel>,
    backdrop_color: GbaPpuColor,
    alpha_blended_with_backdrop: bool,
}

impl GbaPpuBitmapScanlineOutputPixel {
    const fn empty() -> Self {
        Self {
            color: GbaPpuColor::new(0),
            bitmap_background_pixel: None,
            backdrop_color: GbaPpuColor::new(0),
            alpha_blended_with_backdrop: false,
        }
    }

    const fn from_backdrop_color(backdrop_color: GbaPpuColor) -> Self {
        Self {
            color: backdrop_color,
            bitmap_background_pixel: None,
            backdrop_color,
            alpha_blended_with_backdrop: false,
        }
    }

    fn from_bitmap_background_pixel(
        bitmap_background_pixel: GbaPpuBitmapBackgroundPixel,
        backdrop_color: GbaPpuColor,
        alpha_blended_with_backdrop: bool,
        alpha_coefficients: emulation_gba_io::GbaBlendAlphaCoefficients,
    ) -> Self {
        let color = if alpha_blended_with_backdrop {
            backdrop_color.alpha_blend(bitmap_background_pixel.color(), alpha_coefficients)
        } else {
            bitmap_background_pixel.color()
        };

        Self {
            color,
            bitmap_background_pixel: Some(bitmap_background_pixel),
            backdrop_color,
            alpha_blended_with_backdrop,
        }
    }

    pub const fn color(self) -> GbaPpuColor {
        self.color
    }

    pub const fn bitmap_background_pixel(self) -> Option<GbaPpuBitmapBackgroundPixel> {
        self.bitmap_background_pixel
    }

    pub const fn backdrop_color(self) -> GbaPpuColor {
        self.backdrop_color
    }

    pub const fn alpha_blended_with_backdrop(self) -> bool {
        self.alpha_blended_with_backdrop
    }

    pub const fn uses_backdrop_only(self) -> bool {
        self.bitmap_background_pixel.is_none()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuBitmapScanlineOutput {
    scanline: u16,
    pixels: [GbaPpuBitmapScanlineOutputPixel; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
}

impl GbaPpuBitmapScanlineOutput {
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
}

impl GbaPpuScanlinePreparation {
    pub fn resolve_bitmap_scanline_output(
        self,
        memory_map: &GbaMemoryMap,
    ) -> Result<Option<GbaPpuBitmapScanlineOutput>, DolrusError> {
        if !matches!(self.display_control().display_mode(), 3 | 4 | 5) {
            return Ok(None);
        }

        let layer_plan = self.resolve_layer_plan();
        let color_effect_plan = layer_plan.resolve_color_effect_plan();
        let backdrop_plan = color_effect_plan.resolve_backdrop_plan(memory_map.read_palette_entry(0)?);
        let mut pixels = [GBA_PPU_EMPTY_BITMAP_SCANLINE_OUTPUT_PIXEL; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];

        for pixel in 0..GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
            pixels[pixel as usize] = resolve_bitmap_scanline_output_pixel(self, memory_map, layer_plan, color_effect_plan, backdrop_plan, pixel)?;
        }

        Ok(Some(GbaPpuBitmapScanlineOutput {
            scanline: self.scanline(),
            pixels,
        }))
    }
}

fn resolve_bitmap_scanline_output_pixel(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    layer_plan: GbaPpuScanlineLayerPlan,
    color_effect_plan: GbaPpuScanlineColorEffectPlan,
    backdrop_plan: GbaPpuScanlineBackdropPlan,
    pixel: u16,
) -> Result<GbaPpuBitmapScanlineOutputPixel, DolrusError> {
    let backdrop_segment = backdrop_plan
        .segment_containing_pixel(pixel)
        .ok_or_else(|| DolrusError::new(format!("bitmap scanline output could not find a backdrop segment for pixel {pixel}")))?;
    let backdrop_color = backdrop_segment.backdrop_color();
    let Some(bitmap_background_pixel) = scanline_preparation.resolve_bitmap_background_pixel_from_layer_plan(memory_map, layer_plan, pixel)? else {
        return Ok(GbaPpuBitmapScanlineOutputPixel::from_backdrop_color(backdrop_color));
    };
    let color_effect_segment = color_effect_plan
        .segment_containing_pixel(pixel)
        .ok_or_else(|| DolrusError::new(format!("bitmap scanline output could not find a color-effect segment for pixel {pixel}")))?;
    let alpha_blended_with_backdrop = bitmap_background_pixel_can_alpha_blend_with_backdrop(color_effect_segment);

    Ok(GbaPpuBitmapScanlineOutputPixel::from_bitmap_background_pixel(
        bitmap_background_pixel,
        backdrop_color,
        alpha_blended_with_backdrop,
        color_effect_plan.blend_alpha_coefficients(),
    ))
}

fn bitmap_background_pixel_can_alpha_blend_with_backdrop(color_effect_segment: crate::GbaPpuScanlineColorEffectSegment) -> bool {
    let Some(frontmost_candidate) = color_effect_segment.frontmost_candidate() else {
        return false;
    };
    let Some(background_layer) = frontmost_candidate.background_layer() else {
        return false;
    };
    if background_layer.background_id() != GbaBackgroundId::Background2 {
        return false;
    }

    matches!(
        color_effect_segment.alpha_target_2_candidate(0),
        Some(GbaPpuScanlineCompositingCandidate::Backdrop(_))
    )
}
