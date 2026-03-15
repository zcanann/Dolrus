use common_errors::DolrusError;
use emulation_gba_io::{GbaAffineBackgroundId, GbaBackgroundControl, GbaBackgroundId, GbaBlendEffect};
use emulation_gba_memory::GbaMemoryMap;

use crate::gba_ppu_affine_source_coordinates::resolve_affine_source_coordinates;
use crate::{GbaPpuColor, GbaPpuScanlineLayerPlan, GbaPpuScanlinePreparation};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: u16 = 240;
const GBA_PPU_AFFINE_BACKGROUND_BASE_SIZE_FIXED: i32 = 0x0000_8000;
const GBA_PPU_AFFINE_BACKGROUND_TILE_WIDTH: u16 = 8;
const GBA_PPU_AFFINE_BACKGROUND_TILE_BYTE_COUNT: u32 = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuAffineBackgroundPixel {
    source_x: u16,
    source_y: u16,
    color: GbaPpuColor,
    uses_variant_color: bool,
}

impl GbaPpuAffineBackgroundPixel {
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
    pub fn resolve_affine_background_pixel(
        self,
        memory_map: &GbaMemoryMap,
        background_id: GbaAffineBackgroundId,
        pixel: u16,
    ) -> Result<Option<GbaPpuAffineBackgroundPixel>, DolrusError> {
        let layer_plan = self.resolve_layer_plan();
        self.resolve_affine_background_pixel_from_layer_plan(memory_map, layer_plan, background_id, pixel)
    }

    pub(crate) fn resolve_affine_background_pixel_from_layer_plan(
        self,
        memory_map: &GbaMemoryMap,
        layer_plan: GbaPpuScanlineLayerPlan,
        background_id: GbaAffineBackgroundId,
        pixel: u16,
    ) -> Result<Option<GbaPpuAffineBackgroundPixel>, DolrusError> {
        if pixel >= GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            return Ok(None);
        }

        let Some(layer_segment) = layer_plan.segment_containing_pixel(pixel) else {
            return Ok(None);
        };
        let Some(background_layer) = layer_segment.background_layer(background_id_for_affine(background_id)) else {
            return Ok(None);
        };
        if background_layer.render_kind() != crate::GbaPpuBackgroundRenderKind::Affine {
            return Ok(None);
        }

        let (source_x_fixed, source_y_fixed) = resolve_affine_source_coordinates(self, background_id, background_layer.control().mosaic_enabled(), pixel);
        let Some((source_x, source_y)) = affine_source_pixel_coordinates(background_layer.control(), source_x_fixed, source_y_fixed) else {
            return Ok(None);
        };
        let Some(base_color) = affine_source_color(memory_map, background_layer.control(), source_x, source_y)? else {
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

        Ok(Some(GbaPpuAffineBackgroundPixel {
            source_x,
            source_y,
            color,
            uses_variant_color,
        }))
    }
}

const fn background_id_for_affine(background_id: GbaAffineBackgroundId) -> GbaBackgroundId {
    match background_id {
        GbaAffineBackgroundId::Background2 => GbaBackgroundId::Background2,
        GbaAffineBackgroundId::Background3 => GbaBackgroundId::Background3,
    }
}

fn affine_source_pixel_coordinates(
    background_control: GbaBackgroundControl,
    source_x_fixed: i32,
    source_y_fixed: i32,
) -> Option<(u16, u16)> {
    let size_adjusted = GBA_PPU_AFFINE_BACKGROUND_BASE_SIZE_FIXED << background_control.screen_size();
    let (source_x_fixed, source_y_fixed) = if background_control.wraparound_enabled() {
        (source_x_fixed.rem_euclid(size_adjusted), source_y_fixed.rem_euclid(size_adjusted))
    } else {
        if source_x_fixed < 0 || source_y_fixed < 0 || source_x_fixed >= size_adjusted || source_y_fixed >= size_adjusted {
            return None;
        }

        (source_x_fixed, source_y_fixed)
    };

    Some(((source_x_fixed >> 8) as u16, (source_y_fixed >> 8) as u16))
}

fn affine_source_color(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    source_x: u16,
    source_y: u16,
) -> Result<Option<GbaPpuColor>, DolrusError> {
    let tiles_per_dimension = 16u16 << background_control.screen_size();
    let tile_x = source_x / GBA_PPU_AFFINE_BACKGROUND_TILE_WIDTH;
    let tile_y = source_y / GBA_PPU_AFFINE_BACKGROUND_TILE_WIDTH;
    let tile_map_index = usize::from(tile_x) + (usize::from(tile_y) * usize::from(tiles_per_dimension));
    let tile_index = memory_map.read_video_ram_byte(background_control.screen_base_byte_offset() + tile_map_index as u32)?;
    let tile_byte_offset = background_control.character_base_byte_offset()
        + (u32::from(tile_index) * GBA_PPU_AFFINE_BACKGROUND_TILE_BYTE_COUNT)
        + (u32::from(source_y % GBA_PPU_AFFINE_BACKGROUND_TILE_WIDTH) * u32::from(GBA_PPU_AFFINE_BACKGROUND_TILE_WIDTH))
        + u32::from(source_x % GBA_PPU_AFFINE_BACKGROUND_TILE_WIDTH);
    let palette_entry_index = memory_map.read_video_ram_byte(tile_byte_offset)?;

    if palette_entry_index == 0 {
        return Ok(None);
    }

    Ok(Some(GbaPpuColor::new(memory_map.read_palette_entry(usize::from(palette_entry_index))?)))
}
