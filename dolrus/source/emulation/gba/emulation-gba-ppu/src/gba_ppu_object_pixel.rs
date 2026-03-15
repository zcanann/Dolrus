use common_errors::DolrusError;
use emulation_gba_io::{GbaBlendEffect, GbaColorEffectTarget};
use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaPpuColor, GbaPpuScanlinePreparation, GbaPpuScanlineVisibility};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: u16 = 240;
const GBA_PPU_OBJECT_COUNT: usize = 128;
const GBA_PPU_OBJECT_ATTRIBUTE_STRIDE_BYTE_COUNT: u32 = 8;
const GBA_PPU_OBJECT_ATTRIBUTE_0_BYTE_OFFSET: u32 = 0;
const GBA_PPU_OBJECT_ATTRIBUTE_1_BYTE_OFFSET: u32 = 2;
const GBA_PPU_OBJECT_ATTRIBUTE_2_BYTE_OFFSET: u32 = 4;
const GBA_PPU_OBJECT_CHARACTER_VRAM_BASE_BYTE_OFFSET: u32 = 0x0001_0000;
const GBA_PPU_OBJECT_PALETTE_BASE_ENTRY_INDEX: usize = 256;
const GBA_PPU_OBJECT_ATTRIBUTE_0_Y_MASK: u16 = 0x00FF;
const GBA_PPU_OBJECT_ATTRIBUTE_0_TRANSFORMED_MASK: u16 = 0x0100;
const GBA_PPU_OBJECT_ATTRIBUTE_0_DOUBLE_SIZE_OR_DISABLE_MASK: u16 = 0x0200;
const GBA_PPU_OBJECT_ATTRIBUTE_0_MODE_MASK: u16 = 0x0C00;
const GBA_PPU_OBJECT_ATTRIBUTE_0_MOSAIC_MASK: u16 = 0x1000;
const GBA_PPU_OBJECT_ATTRIBUTE_0_256_COLOR_MASK: u16 = 0x2000;
const GBA_PPU_OBJECT_ATTRIBUTE_0_SHAPE_MASK: u16 = 0xC000;
const GBA_PPU_OBJECT_ATTRIBUTE_1_X_MASK: u16 = 0x01FF;
const GBA_PPU_OBJECT_ATTRIBUTE_1_HORIZONTAL_FLIP_MASK: u16 = 0x1000;
const GBA_PPU_OBJECT_ATTRIBUTE_1_VERTICAL_FLIP_MASK: u16 = 0x2000;
const GBA_PPU_OBJECT_ATTRIBUTE_1_SIZE_MASK: u16 = 0xC000;
const GBA_PPU_OBJECT_ATTRIBUTE_2_TILE_INDEX_MASK: u16 = 0x03FF;
const GBA_PPU_OBJECT_ATTRIBUTE_2_PRIORITY_MASK: u16 = 0x0C00;
const GBA_PPU_OBJECT_ATTRIBUTE_2_PALETTE_BANK_MASK: u16 = 0xF000;
const GBA_PPU_OBJECT_2D_TILE_ROW_BYTE_COUNT: u32 = 0x0400;
const GBA_PPU_OBJECT_SIZE_DIMENSIONS: [(u16, u16); 16] = [
    (8, 8),
    (16, 16),
    (32, 32),
    (64, 64),
    (16, 8),
    (32, 8),
    (32, 16),
    (64, 32),
    (8, 16),
    (8, 32),
    (16, 32),
    (32, 64),
    (0, 0),
    (0, 0),
    (0, 0),
    (0, 0),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaPpuObjectMode {
    Normal,
    SemiTransparent,
    ObjectWindow,
    Stereo,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuObjectPixel {
    object_index: u8,
    priority: u8,
    mode: GbaPpuObjectMode,
    source_x: u16,
    source_y: u16,
    color: GbaPpuColor,
    uses_variant_color: bool,
}

impl GbaPpuObjectPixel {
    pub const fn object_index(self) -> u8 {
        self.object_index
    }

    pub const fn priority(self) -> u8 {
        self.priority
    }

    pub const fn mode(self) -> GbaPpuObjectMode {
        self.mode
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuObjectAttributes {
    attribute_0: u16,
    attribute_1: u16,
    attribute_2: u16,
}

impl GbaPpuObjectAttributes {
    fn load(
        memory_map: &GbaMemoryMap,
        object_index: u8,
    ) -> Result<Self, DolrusError> {
        let object_byte_offset = u32::from(object_index) * GBA_PPU_OBJECT_ATTRIBUTE_STRIDE_BYTE_COUNT;

        Ok(Self {
            attribute_0: memory_map.read_object_attribute_halfword(object_byte_offset + GBA_PPU_OBJECT_ATTRIBUTE_0_BYTE_OFFSET)?,
            attribute_1: memory_map.read_object_attribute_halfword(object_byte_offset + GBA_PPU_OBJECT_ATTRIBUTE_1_BYTE_OFFSET)?,
            attribute_2: memory_map.read_object_attribute_halfword(object_byte_offset + GBA_PPU_OBJECT_ATTRIBUTE_2_BYTE_OFFSET)?,
        })
    }

    const fn y_position(self) -> u16 {
        self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_Y_MASK
    }

    const fn transformed(self) -> bool {
        (self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_TRANSFORMED_MASK) != 0
    }

    const fn disabled(self) -> bool {
        !self.transformed() && (self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_DOUBLE_SIZE_OR_DISABLE_MASK) != 0
    }

    const fn mode(self) -> GbaPpuObjectMode {
        match (self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_MODE_MASK) >> 10 {
            0 => GbaPpuObjectMode::Normal,
            1 => GbaPpuObjectMode::SemiTransparent,
            2 => GbaPpuObjectMode::ObjectWindow,
            _ => GbaPpuObjectMode::Stereo,
        }
    }

    const fn mosaic_enabled(self) -> bool {
        (self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_MOSAIC_MASK) != 0
    }

    const fn uses_256_color_tiles(self) -> bool {
        (self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_256_COLOR_MASK) != 0
    }

    const fn shape(self) -> usize {
        ((self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_SHAPE_MASK) >> 14) as usize
    }

    const fn x_position(self) -> i16 {
        (((self.attribute_1 & GBA_PPU_OBJECT_ATTRIBUTE_1_X_MASK) as i16) << 7) >> 7
    }

    const fn horizontal_flip(self) -> bool {
        !self.transformed() && (self.attribute_1 & GBA_PPU_OBJECT_ATTRIBUTE_1_HORIZONTAL_FLIP_MASK) != 0
    }

    const fn vertical_flip(self) -> bool {
        !self.transformed() && (self.attribute_1 & GBA_PPU_OBJECT_ATTRIBUTE_1_VERTICAL_FLIP_MASK) != 0
    }

    const fn size(self) -> usize {
        ((self.attribute_1 & GBA_PPU_OBJECT_ATTRIBUTE_1_SIZE_MASK) >> 14) as usize
    }

    const fn tile_index(self) -> u16 {
        self.attribute_2 & GBA_PPU_OBJECT_ATTRIBUTE_2_TILE_INDEX_MASK
    }

    const fn priority(self) -> u8 {
        ((self.attribute_2 & GBA_PPU_OBJECT_ATTRIBUTE_2_PRIORITY_MASK) >> 10) as u8
    }

    const fn palette_bank(self) -> u8 {
        ((self.attribute_2 & GBA_PPU_OBJECT_ATTRIBUTE_2_PALETTE_BANK_MASK) >> 12) as u8
    }

    const fn dimensions(self) -> (u16, u16) {
        GBA_PPU_OBJECT_SIZE_DIMENSIONS[self.shape() * 4 + self.size()]
    }
}

impl GbaPpuScanlinePreparation {
    pub fn resolve_object_pixel(
        self,
        memory_map: &GbaMemoryMap,
        pixel: u16,
    ) -> Result<Option<GbaPpuObjectPixel>, DolrusError> {
        let visibility = self.resolve_visibility();
        self.resolve_object_pixel_from_visibility(memory_map, visibility, pixel)
    }

    pub(crate) fn resolve_object_pixel_from_visibility(
        self,
        memory_map: &GbaMemoryMap,
        visibility: GbaPpuScanlineVisibility,
        pixel: u16,
    ) -> Result<Option<GbaPpuObjectPixel>, DolrusError> {
        if pixel >= GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            return Ok(None);
        }

        let Some(visibility_segment) = visibility.segment_containing_pixel(pixel) else {
            return Ok(None);
        };
        if !visibility_segment.objects_visible() {
            return Ok(None);
        }

        let uses_variant_color = visibility_segment.target_1_color_effect_enabled(GbaColorEffectTarget::Object)
            && matches!(self.blend_control().effect(), GbaBlendEffect::Brighten | GbaBlendEffect::Darken);
        let mut frontmost_object_pixel = None;

        for object_index in 0..GBA_PPU_OBJECT_COUNT as u8 {
            let object_attributes = GbaPpuObjectAttributes::load(memory_map, object_index)?;
            let Some(object_pixel) = resolve_object_pixel_from_attributes(self, memory_map, object_attributes, object_index, pixel, uses_variant_color)? else {
                continue;
            };

            if object_pixel_is_frontmost(object_pixel, frontmost_object_pixel) {
                frontmost_object_pixel = Some(object_pixel);
            }
        }

        Ok(frontmost_object_pixel)
    }
}

fn resolve_object_pixel_from_attributes(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    object_attributes: GbaPpuObjectAttributes,
    object_index: u8,
    pixel: u16,
    uses_variant_color: bool,
) -> Result<Option<GbaPpuObjectPixel>, DolrusError> {
    if object_attributes.transformed()
        || object_attributes.disabled()
        || matches!(object_attributes.mode(), GbaPpuObjectMode::ObjectWindow | GbaPpuObjectMode::Stereo)
    {
        return Ok(None);
    }

    let (width, height) = object_attributes.dimensions();
    if width == 0 || height == 0 {
        return Ok(None);
    }

    let Some(relative_x) = object_relative_x(pixel, object_attributes.x_position(), width) else {
        return Ok(None);
    };
    let Some(relative_y) = object_relative_y(scanline_preparation.scanline(), object_attributes.y_position(), height) else {
        return Ok(None);
    };
    let source_x = object_source_x(scanline_preparation, object_attributes, pixel, relative_x, width);
    let source_y = object_source_y(scanline_preparation, object_attributes, relative_y, height);
    let Some(base_color) = object_source_color(memory_map, scanline_preparation, object_attributes, source_x, source_y, width)? else {
        return Ok(None);
    };
    let color = if !uses_variant_color {
        base_color
    } else {
        match scanline_preparation.blend_control().effect() {
            GbaBlendEffect::Brighten => base_color.brighten(scanline_preparation.brightness_coefficient()),
            GbaBlendEffect::Darken => base_color.darken(scanline_preparation.brightness_coefficient()),
            GbaBlendEffect::None | GbaBlendEffect::Alpha => base_color,
        }
    };

    Ok(Some(GbaPpuObjectPixel {
        object_index,
        priority: object_attributes.priority(),
        mode: object_attributes.mode(),
        source_x,
        source_y,
        color,
        uses_variant_color,
    }))
}

const fn object_relative_x(
    pixel: u16,
    object_x_position: i16,
    width: u16,
) -> Option<u16> {
    let relative_x = pixel as i32 - object_x_position as i32;
    if relative_x < 0 || relative_x >= width as i32 {
        return None;
    }

    Some(relative_x as u16)
}

const fn object_relative_y(
    scanline: u16,
    object_y_position: u16,
    height: u16,
) -> Option<u16> {
    let effective_scanline = if scanline < object_y_position { scanline + 256 } else { scanline };
    let relative_y = effective_scanline - object_y_position;
    if relative_y >= height {
        return None;
    }

    Some(relative_y)
}

fn object_source_x(
    scanline_preparation: GbaPpuScanlinePreparation,
    object_attributes: GbaPpuObjectAttributes,
    pixel: u16,
    relative_x: u16,
    width: u16,
) -> u16 {
    let mut source_x = if object_attributes.horizontal_flip() {
        width - relative_x - 1
    } else {
        relative_x
    };

    if object_attributes.mosaic_enabled() {
        let mosaic_horizontal_span = u16::from(scanline_preparation.mosaic_control().object_horizontal_span());
        let mosaic_screen_offset = pixel % mosaic_horizontal_span;
        let adjusted_source_x = if object_attributes.horizontal_flip() {
            i32::from(source_x) + i32::from(mosaic_screen_offset)
        } else {
            i32::from(source_x) - i32::from(mosaic_screen_offset)
        };
        source_x = adjusted_source_x.clamp(0, i32::from(width) - 1) as u16;
    }

    source_x
}

fn object_source_y(
    scanline_preparation: GbaPpuScanlinePreparation,
    object_attributes: GbaPpuObjectAttributes,
    relative_y: u16,
    height: u16,
) -> u16 {
    let effective_relative_y = if object_attributes.mosaic_enabled() {
        let mosaic_vertical_span = u16::from(scanline_preparation.mosaic_control().object_vertical_span());
        relative_y - (relative_y % mosaic_vertical_span)
    } else {
        relative_y
    };

    if object_attributes.vertical_flip() {
        height - effective_relative_y - 1
    } else {
        effective_relative_y
    }
}

fn object_source_color(
    memory_map: &GbaMemoryMap,
    scanline_preparation: GbaPpuScanlinePreparation,
    object_attributes: GbaPpuObjectAttributes,
    source_x: u16,
    source_y: u16,
    width: u16,
) -> Result<Option<GbaPpuColor>, DolrusError> {
    if scanline_preparation.display_control().is_bitmap_mode() && object_attributes.tile_index() < 512 {
        return Ok(None);
    }

    let tile_row_halfword_offset = object_tile_row_halfword_offset(scanline_preparation, object_attributes, source_x, source_y, width);
    let tile_row_halfword = memory_map.read_video_ram_halfword(GBA_PPU_OBJECT_CHARACTER_VRAM_BASE_BYTE_OFFSET + tile_row_halfword_offset)?;
    let palette_entry_index = if object_attributes.uses_256_color_tiles() {
        ((tile_row_halfword >> ((source_x & 1) * 8)) & 0x00FF) as u8
    } else {
        ((tile_row_halfword >> ((source_x & 3) * 4)) & 0x000F) as u8
    };
    if palette_entry_index == 0 {
        return Ok(None);
    }

    let palette_index = if object_attributes.uses_256_color_tiles() {
        GBA_PPU_OBJECT_PALETTE_BASE_ENTRY_INDEX + usize::from(palette_entry_index)
    } else {
        GBA_PPU_OBJECT_PALETTE_BASE_ENTRY_INDEX + (usize::from(object_attributes.palette_bank()) * 16) + usize::from(palette_entry_index)
    };

    Ok(Some(GbaPpuColor::new(memory_map.read_palette_entry(palette_index)?)))
}

fn object_tile_row_halfword_offset(
    scanline_preparation: GbaPpuScanlinePreparation,
    object_attributes: GbaPpuObjectAttributes,
    source_x: u16,
    source_y: u16,
    width: u16,
) -> u32 {
    let one_dimensional_character_mapping = scanline_preparation
        .display_control()
        .objects_use_one_dimensional_character_mapping();
    let uses_256_color_tiles = object_attributes.uses_256_color_tiles();
    let align_tile_index = uses_256_color_tiles && !one_dimensional_character_mapping;
    let tile_index_mask = if align_tile_index { !1u16 } else { u16::MAX };
    let char_base = u32::from(object_attributes.tile_index() & tile_index_mask) * 0x20;
    let mask_lo = if one_dimensional_character_mapping { 0x7FFE } else { 0x03FE };
    let mask_hi = if one_dimensional_character_mapping { 0 } else { char_base & 0x7C00 };

    if uses_256_color_tiles {
        let stride = if one_dimensional_character_mapping {
            u32::from(width)
        } else {
            GBA_PPU_OBJECT_2D_TILE_ROW_BYTE_COUNT
        };
        let y_base = u32::from(source_y & !7) * stride + u32::from(source_y & 7) * 8 + mask_hi;
        let x_base = u32::from(source_x & !7) * 8 + u32::from(source_x & 6);

        return (y_base + ((x_base + char_base) & mask_lo)) & !1;
    }

    let stride = if one_dimensional_character_mapping {
        u32::from(width >> 1)
    } else {
        GBA_PPU_OBJECT_2D_TILE_ROW_BYTE_COUNT
    };
    let y_base = u32::from(source_y & !7) * stride + u32::from(source_y & 7) * 4 + mask_hi;
    let x_base = u32::from(source_x & !7) * 4 + u32::from((source_x >> 1) & 2);

    (y_base + ((x_base + char_base) & mask_lo)) & !1
}

const fn object_pixel_is_frontmost(
    candidate: GbaPpuObjectPixel,
    existing: Option<GbaPpuObjectPixel>,
) -> bool {
    let Some(existing) = existing else {
        return true;
    };

    object_pixel_sort_key(candidate) < object_pixel_sort_key(existing)
}

const fn object_pixel_sort_key(object_pixel: GbaPpuObjectPixel) -> u16 {
    ((object_pixel.priority as u16) << 8) | object_pixel.object_index as u16
}
