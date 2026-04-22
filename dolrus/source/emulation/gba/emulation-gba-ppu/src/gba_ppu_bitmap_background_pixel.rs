use common_errors::DolrusError;
use emulation_gba_io::{GbaAffineBackgroundId, GbaBackgroundId, GbaBlendEffect};
use emulation_gba_memory::GbaMemoryMap;

use crate::gba_ppu_affine_source_coordinates::resolve_affine_source_coordinates;
use crate::{GbaPpuBackgroundRenderKind, GbaPpuColor, GbaPpuScanlineLayerPlan, GbaPpuScanlinePreparation};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: u16 = 240;
const GBA_PPU_BITMAP_MODE_3_WIDTH: i32 = 240;
const GBA_PPU_BITMAP_MODE_3_HEIGHT: i32 = 160;
const GBA_PPU_BITMAP_MODE_4_WIDTH: i32 = 240;
const GBA_PPU_BITMAP_MODE_4_HEIGHT: i32 = 160;
const GBA_PPU_BITMAP_MODE_5_WIDTH: i32 = 160;
const GBA_PPU_BITMAP_MODE_5_HEIGHT: i32 = 128;
const GBA_PPU_BITMAP_PAGE_1_BYTE_OFFSET: u32 = 0x0000_A000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuBitmapBackgroundPixel {
    source_x: u16,
    source_y: u16,
    color: GbaPpuColor,
    uses_variant_color: bool,
}

impl GbaPpuBitmapBackgroundPixel {
    pub(crate) const fn new(
        source_x: u16,
        source_y: u16,
        color: GbaPpuColor,
        uses_variant_color: bool,
    ) -> Self {
        Self {
            source_x,
            source_y,
            color,
            uses_variant_color,
        }
    }

    pub const fn source_x(self) -> u16 {
        self.source_x
    }

    pub const fn source_y(self) -> u16 {
        self.source_y
    }

    pub const fn color(self) -> GbaPpuColor {
        self.color
    }

    pub const fn uses_variant_color(self) -> bool {
        self.uses_variant_color
    }
}

impl GbaPpuScanlinePreparation {
    pub fn resolve_bitmap_background_pixel(
        self,
        memory_map: &GbaMemoryMap,
        pixel: u16,
    ) -> Result<Option<GbaPpuBitmapBackgroundPixel>, DolrusError> {
        let layer_plan = self.resolve_layer_plan();
        self.resolve_bitmap_background_pixel_from_layer_plan(memory_map, layer_plan, pixel)
    }

    pub(crate) fn resolve_bitmap_background_pixel_from_layer_plan(
        self,
        memory_map: &GbaMemoryMap,
        layer_plan: GbaPpuScanlineLayerPlan,
        pixel: u16,
    ) -> Result<Option<GbaPpuBitmapBackgroundPixel>, DolrusError> {
        if pixel >= GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            return Ok(None);
        }

        let Some(layer_segment) = layer_plan.segment_containing_pixel(pixel) else {
            return Ok(None);
        };
        let Some(background_layer) = layer_segment.background_layer(GbaBackgroundId::Background2) else {
            return Ok(None);
        };

        let render_kind = background_layer.render_kind();
        if !matches!(
            render_kind,
            GbaPpuBackgroundRenderKind::BitmapMode3 | GbaPpuBackgroundRenderKind::BitmapMode4 | GbaPpuBackgroundRenderKind::BitmapMode5
        ) {
            return Ok(None);
        }

        let (source_x_fixed, source_y_fixed) =
            resolve_affine_source_coordinates(self, GbaAffineBackgroundId::Background2, background_layer.control().mosaic_enabled(), pixel);
        let Some((source_x, source_y)) = bitmap_source_pixel_coordinates(render_kind, source_x_fixed, source_y_fixed) else {
            return Ok(None);
        };
        let Some(base_color) = bitmap_source_color(memory_map, self, render_kind, source_x, source_y)? else {
            return Ok(None);
        };

        let uses_variant_color =
            background_layer.uses_variant_palette() && matches!(self.blend_control().effect(), GbaBlendEffect::Brighten | GbaBlendEffect::Darken);
        let color = if !uses_variant_color {
            base_color
        } else {
            match self.blend_control().effect() {
                GbaBlendEffect::Brighten => base_color.brighten(self.brightness_coefficient()),
                GbaBlendEffect::Darken => base_color.darken(self.brightness_coefficient()),
                GbaBlendEffect::None | GbaBlendEffect::Alpha => base_color,
            }
        };

        Ok(Some(GbaPpuBitmapBackgroundPixel::new(source_x, source_y, color, uses_variant_color)))
    }
}

fn bitmap_source_pixel_coordinates(
    render_kind: GbaPpuBackgroundRenderKind,
    source_x_fixed: i32,
    source_y_fixed: i32,
) -> Option<(u16, u16)> {
    let source_x = source_x_fixed >> 8;
    let source_y = source_y_fixed >> 8;
    let (width, height) = bitmap_dimensions(render_kind);

    if source_x < 0 || source_y < 0 || source_x >= width || source_y >= height {
        return None;
    }

    Some((source_x as u16, source_y as u16))
}

fn bitmap_source_color(
    memory_map: &GbaMemoryMap,
    scanline_preparation: GbaPpuScanlinePreparation,
    render_kind: GbaPpuBackgroundRenderKind,
    source_x: u16,
    source_y: u16,
) -> Result<Option<GbaPpuColor>, DolrusError> {
    match render_kind {
        GbaPpuBackgroundRenderKind::BitmapMode3 => {
            let byte_offset = ((u32::from(source_y) * GBA_PPU_BITMAP_MODE_3_WIDTH as u32) + u32::from(source_x)) * 2;
            Ok(Some(GbaPpuColor::new(memory_map.read_video_ram_halfword(byte_offset)?)))
        }
        GbaPpuBackgroundRenderKind::BitmapMode4 => {
            let byte_offset = bitmap_page_byte_offset(scanline_preparation) + (u32::from(source_y) * GBA_PPU_BITMAP_MODE_4_WIDTH as u32) + u32::from(source_x);
            let palette_entry_index = memory_map.read_video_ram_byte(byte_offset)?;
            if palette_entry_index == 0 {
                return Ok(None);
            }

            Ok(Some(GbaPpuColor::new(memory_map.read_palette_entry(usize::from(palette_entry_index))?)))
        }
        GbaPpuBackgroundRenderKind::BitmapMode5 => {
            let byte_offset =
                bitmap_page_byte_offset(scanline_preparation) + ((u32::from(source_y) * GBA_PPU_BITMAP_MODE_5_WIDTH as u32) + u32::from(source_x)) * 2;
            Ok(Some(GbaPpuColor::new(memory_map.read_video_ram_halfword(byte_offset)?)))
        }
        GbaPpuBackgroundRenderKind::Text | GbaPpuBackgroundRenderKind::Affine => {
            Err(DolrusError::new("bitmap background pixel resolution only supports GBA bitmap BG2 modes"))
        }
    }
}

const fn bitmap_dimensions(render_kind: GbaPpuBackgroundRenderKind) -> (i32, i32) {
    match render_kind {
        GbaPpuBackgroundRenderKind::BitmapMode3 => (GBA_PPU_BITMAP_MODE_3_WIDTH, GBA_PPU_BITMAP_MODE_3_HEIGHT),
        GbaPpuBackgroundRenderKind::BitmapMode4 => (GBA_PPU_BITMAP_MODE_4_WIDTH, GBA_PPU_BITMAP_MODE_4_HEIGHT),
        GbaPpuBackgroundRenderKind::BitmapMode5 => (GBA_PPU_BITMAP_MODE_5_WIDTH, GBA_PPU_BITMAP_MODE_5_HEIGHT),
        GbaPpuBackgroundRenderKind::Text | GbaPpuBackgroundRenderKind::Affine => (0, 0),
    }
}

fn bitmap_page_byte_offset(scanline_preparation: GbaPpuScanlinePreparation) -> u32 {
    if scanline_preparation.display_control().frame_select() {
        GBA_PPU_BITMAP_PAGE_1_BYTE_OFFSET
    } else {
        0
    }
}
