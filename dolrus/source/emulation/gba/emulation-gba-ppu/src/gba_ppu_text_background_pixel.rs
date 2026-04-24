use common_errors::DolrusError;
use emulation_gba_io::{GbaBackgroundControl, GbaBackgroundId, GbaBlendEffect};
use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaPpuBackgroundLayer, GbaPpuBackgroundRenderKind, GbaPpuColor, GbaPpuScanlineLayerPlan, GbaPpuScanlinePreparation};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: u16 = 240;
const GBA_PPU_TEXT_TILE_PIXEL_DIMENSION: u16 = 8;
const GBA_PPU_TEXT_SCREENBLOCK_TILE_DIMENSION: u16 = 32;
const GBA_PPU_TEXT_SCREENBLOCK_BYTE_COUNT: u32 = 0x0800;
const GBA_PPU_TEXT_MAP_ENTRY_TILE_INDEX_MASK: u16 = 0x03FF;
const GBA_PPU_TEXT_MAP_ENTRY_HORIZONTAL_FLIP_MASK: u16 = 0x0400;
const GBA_PPU_TEXT_MAP_ENTRY_VERTICAL_FLIP_MASK: u16 = 0x0800;
const GBA_PPU_TEXT_MAP_ENTRY_PALETTE_BANK_MASK: u16 = 0xF000;
const GBA_PPU_TEXT_TILE_16_COLOR_BYTE_COUNT: u32 = 32;
const GBA_PPU_TEXT_TILE_256_COLOR_BYTE_COUNT: u32 = 64;
const GBA_PPU_TEXT_TILE_16_COLOR_ROW_BYTE_COUNT: u32 = 4;
const GBA_PPU_TEXT_TILE_256_COLOR_ROW_BYTE_COUNT: u32 = 8;
const GBA_PPU_BACKGROUND_CHARACTER_VRAM_LIMIT: u32 = 0x0001_0000;
const GBA_PPU_TEXT_TILE_ROW_LANE_COUNT: usize = 8;
pub(crate) const GBA_PPU_TEXT_SCREENBLOCK_ROW_TILE_COUNT: usize = GBA_PPU_TEXT_SCREENBLOCK_TILE_DIMENSION as usize;
const GBA_PPU_TEXT_TILE_4BPP_ROW_BYTE_COUNT: usize = 4;
const GBA_PPU_TEXT_TILE_4BPP_NIBBLE_EXPANSION_LUT: [[u8; 2]; 256] = build_text_tile_4bpp_nibble_expansion_lut();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuTextBackgroundPixel {
    source_x: u16,
    source_y: u16,
    color: GbaPpuColor,
    uses_variant_color: bool,
}

impl GbaPpuTextBackgroundPixel {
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuTextBackgroundMapEntry {
    tile_index: u16,
    horizontal_flip: bool,
    vertical_flip: bool,
    palette_bank: u8,
}

impl GbaPpuTextBackgroundMapEntry {
    const fn new(raw_value: u16) -> Self {
        Self {
            tile_index: raw_value & GBA_PPU_TEXT_MAP_ENTRY_TILE_INDEX_MASK,
            horizontal_flip: (raw_value & GBA_PPU_TEXT_MAP_ENTRY_HORIZONTAL_FLIP_MASK) != 0,
            vertical_flip: (raw_value & GBA_PPU_TEXT_MAP_ENTRY_VERTICAL_FLIP_MASK) != 0,
            palette_bank: ((raw_value & GBA_PPU_TEXT_MAP_ENTRY_PALETTE_BANK_MASK) >> 12) as u8,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaPpuTextBackgroundPixelCache {
    tile_row: Option<GbaPpuTextBackgroundTileRowCache>,
}

impl GbaPpuTextBackgroundPixelCache {
    pub const fn new() -> Self {
        Self { tile_row: None }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaPpuResolvedTextTileRow {
    visible_mask: u8,
    colors_by_source_x: [GbaPpuColor; 8],
}

impl GbaPpuResolvedTextTileRow {
    pub(crate) const fn new(
        visible_mask: u8,
        colors_by_source_x: [GbaPpuColor; 8],
    ) -> Self {
        Self {
            visible_mask,
            colors_by_source_x,
        }
    }

    pub(crate) const fn visible_mask(self) -> u8 {
        self.visible_mask
    }

    pub(crate) const fn colors_by_source_x(self) -> [GbaPpuColor; 8] {
        self.colors_by_source_x
    }

    pub(crate) const fn source_x_visible(
        self,
        source_local_x: usize,
    ) -> bool {
        (self.visible_mask & (1 << source_local_x)) != 0
    }

    pub(crate) fn color(
        self,
        source_local_x: usize,
    ) -> Option<GbaPpuColor> {
        if !self.source_x_visible(source_local_x) {
            return None;
        }

        Some(self.colors_by_source_x[source_local_x])
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuTextTileRowPaletteIndices {
    visible_mask: u8,
    palette_entry_indices_by_source_x: [u8; GBA_PPU_TEXT_TILE_ROW_LANE_COUNT],
}

impl GbaPpuTextTileRowPaletteIndices {
    const fn new(
        visible_mask: u8,
        palette_entry_indices_by_source_x: [u8; GBA_PPU_TEXT_TILE_ROW_LANE_COUNT],
    ) -> Self {
        Self {
            visible_mask,
            palette_entry_indices_by_source_x,
        }
    }

    const fn visible_mask(self) -> u8 {
        self.visible_mask
    }

    const fn palette_entry_index(
        self,
        source_local_x: usize,
    ) -> u8 {
        self.palette_entry_indices_by_source_x[source_local_x]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuTextBackgroundTileRowCache {
    tile_x: u16,
    tile_y: u16,
    source_row_y: u16,
    base_row: GbaPpuResolvedTextTileRow,
    variant_row: GbaPpuResolvedTextTileRow,
    variant_row_valid: bool,
}

impl GbaPpuScanlinePreparation {
    pub(crate) fn text_background_source_pixel_coordinates(
        self,
        background_layer: GbaPpuBackgroundLayer,
        pixel: u16,
    ) -> Option<(u16, u16)> {
        if pixel >= GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT || background_layer.render_kind() != GbaPpuBackgroundRenderKind::Text {
            return None;
        }

        Some(text_source_pixel_coordinates(
            self,
            background_layer.control(),
            background_layer.horizontal_offset(),
            background_layer.vertical_offset(),
            pixel,
        ))
    }

    pub(crate) fn cached_text_background_output_row(
        self,
        memory_map: &GbaMemoryMap,
        background_layer: GbaPpuBackgroundLayer,
        source_x: u16,
        source_y: u16,
        cache: &mut GbaPpuTextBackgroundPixelCache,
    ) -> Result<(GbaPpuResolvedTextTileRow, bool), DolrusError> {
        let (tile_x, tile_y, source_row_y) = text_tile_row_coordinates(source_x, source_y);
        self.cached_text_background_output_row_for_tile_row(memory_map, background_layer, tile_x, tile_y, source_row_y, None, cache)
    }

    pub(crate) fn cached_text_background_output_row_with_palette(
        self,
        memory_map: &GbaMemoryMap,
        background_layer: GbaPpuBackgroundLayer,
        source_x: u16,
        source_y: u16,
        background_palette_colors: &[GbaPpuColor; 256],
        cache: &mut GbaPpuTextBackgroundPixelCache,
    ) -> Result<(GbaPpuResolvedTextTileRow, bool), DolrusError> {
        let (tile_x, tile_y, source_row_y) = text_tile_row_coordinates(source_x, source_y);
        self.cached_text_background_output_row_for_tile_row(
            memory_map,
            background_layer,
            tile_x,
            tile_y,
            source_row_y,
            Some(background_palette_colors),
            cache,
        )
    }

    pub(crate) fn cached_text_background_output_row_for_tile_row(
        self,
        memory_map: &GbaMemoryMap,
        background_layer: GbaPpuBackgroundLayer,
        tile_x: u16,
        tile_y: u16,
        source_row_y: u16,
        background_palette_colors: Option<&[GbaPpuColor; 256]>,
        cache: &mut GbaPpuTextBackgroundPixelCache,
    ) -> Result<(GbaPpuResolvedTextTileRow, bool), DolrusError> {
        if background_layer.render_kind() != GbaPpuBackgroundRenderKind::Text {
            return Ok((GbaPpuResolvedTextTileRow::new(0, [GbaPpuColor::new(0); 8]), false));
        }

        let uses_variant_color = text_background_uses_variant_color(self, background_layer);
        ensure_cached_text_tile_row_for_tile_row(
            memory_map,
            background_layer.control(),
            tile_x,
            tile_y,
            source_row_y,
            background_palette_colors,
            cache,
        )?;
        self.resolve_cached_text_background_output_row(uses_variant_color, cache)
    }

    pub(crate) fn cached_text_background_output_row_for_tile_row_with_raw_map_entry(
        self,
        memory_map: &GbaMemoryMap,
        background_layer: GbaPpuBackgroundLayer,
        tile_x: u16,
        tile_y: u16,
        source_row_y: u16,
        raw_map_entry: u16,
        background_palette_colors: &[GbaPpuColor; 256],
        cache: &mut GbaPpuTextBackgroundPixelCache,
    ) -> Result<(GbaPpuResolvedTextTileRow, bool), DolrusError> {
        if background_layer.render_kind() != GbaPpuBackgroundRenderKind::Text {
            return Ok((GbaPpuResolvedTextTileRow::new(0, [GbaPpuColor::new(0); 8]), false));
        }

        let uses_variant_color = text_background_uses_variant_color(self, background_layer);
        ensure_cached_text_tile_row_for_tile_row_with_map_entry(
            memory_map,
            background_layer.control(),
            tile_x,
            tile_y,
            source_row_y,
            raw_map_entry,
            background_palette_colors,
            cache,
        )?;
        self.resolve_cached_text_background_output_row(uses_variant_color, cache)
    }

    fn resolve_cached_text_background_output_row(
        self,
        uses_variant_color: bool,
        cache: &mut GbaPpuTextBackgroundPixelCache,
    ) -> Result<(GbaPpuResolvedTextTileRow, bool), DolrusError> {
        let tile_row = cache
            .tile_row
            .as_mut()
            .expect("text background tile row cache is always populated after a fill");

        if !uses_variant_color {
            return Ok((tile_row.base_row, false));
        }

        if !tile_row.variant_row_valid {
            let variant_row_colors = resolve_text_background_variant_row_colors(self, tile_row.base_row.colors_by_source_x());
            tile_row.variant_row = GbaPpuResolvedTextTileRow::new(tile_row.base_row.visible_mask(), variant_row_colors);
            tile_row.variant_row_valid = true;
        }

        Ok((tile_row.variant_row, true))
    }

    pub(crate) fn text_background_pixel_from_resolved_color(
        self,
        background_layer: GbaPpuBackgroundLayer,
        source_x: u16,
        source_y: u16,
        base_color: GbaPpuColor,
    ) -> GbaPpuTextBackgroundPixel {
        let (color, uses_variant_color) = resolve_text_background_output_color(self, background_layer, base_color);
        GbaPpuTextBackgroundPixel::new(source_x, source_y, color, uses_variant_color)
    }

    pub fn resolve_text_background_pixel(
        self,
        memory_map: &GbaMemoryMap,
        background_id: GbaBackgroundId,
        pixel: u16,
    ) -> Result<Option<GbaPpuTextBackgroundPixel>, DolrusError> {
        let layer_plan = self.resolve_layer_plan();
        self.resolve_text_background_pixel_from_layer_plan(memory_map, layer_plan, background_id, pixel)
    }

    pub(crate) fn resolve_text_background_pixel_from_layer_plan(
        self,
        memory_map: &GbaMemoryMap,
        layer_plan: GbaPpuScanlineLayerPlan,
        background_id: GbaBackgroundId,
        pixel: u16,
    ) -> Result<Option<GbaPpuTextBackgroundPixel>, DolrusError> {
        if pixel >= GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            return Ok(None);
        }

        let Some(layer_segment) = layer_plan.segment_containing_pixel(pixel) else {
            return Ok(None);
        };
        let Some(background_layer) = layer_segment.background_layer(background_id) else {
            return Ok(None);
        };

        self.resolve_text_background_pixel_from_background_layer(memory_map, background_layer, pixel)
    }

    pub(crate) fn resolve_text_background_pixel_from_background_layer(
        self,
        memory_map: &GbaMemoryMap,
        background_layer: GbaPpuBackgroundLayer,
        pixel: u16,
    ) -> Result<Option<GbaPpuTextBackgroundPixel>, DolrusError> {
        let Some((source_x, source_y)) = self.text_background_source_pixel_coordinates(background_layer, pixel) else {
            return Ok(None);
        };
        let Some(base_color) = text_source_color(memory_map, background_layer.control(), source_x, source_y)? else {
            return Ok(None);
        };

        Ok(Some(self.text_background_pixel_from_resolved_color(
            background_layer,
            source_x,
            source_y,
            base_color,
        )))
    }

    pub(crate) fn resolve_text_background_pixel_from_background_layer_with_cache(
        self,
        memory_map: &GbaMemoryMap,
        background_layer: GbaPpuBackgroundLayer,
        pixel: u16,
        cache: &mut GbaPpuTextBackgroundPixelCache,
    ) -> Result<Option<GbaPpuTextBackgroundPixel>, DolrusError> {
        let Some((source_x, source_y)) = self.text_background_source_pixel_coordinates(background_layer, pixel) else {
            return Ok(None);
        };
        let (resolved_row, uses_variant_color) = self.cached_text_background_output_row(memory_map, background_layer, source_x, source_y, cache)?;
        let Some(color) = resolved_row.color(usize::from(source_x % GBA_PPU_TEXT_TILE_PIXEL_DIMENSION)) else {
            return Ok(None);
        };

        Ok(Some(GbaPpuTextBackgroundPixel::new(source_x, source_y, color, uses_variant_color)))
    }
}

fn resolve_text_background_output_color(
    scanline_preparation: GbaPpuScanlinePreparation,
    background_layer: GbaPpuBackgroundLayer,
    base_color: GbaPpuColor,
) -> (GbaPpuColor, bool) {
    let uses_variant_color = text_background_uses_variant_color(scanline_preparation, background_layer);
    let color = if !uses_variant_color {
        base_color
    } else {
        match scanline_preparation.blend_control().effect() {
            GbaBlendEffect::Brighten => base_color.brighten(scanline_preparation.brightness_coefficient()),
            GbaBlendEffect::Darken => base_color.darken(scanline_preparation.brightness_coefficient()),
            GbaBlendEffect::None | GbaBlendEffect::Alpha => base_color,
        }
    };

    (color, uses_variant_color)
}

const fn text_background_uses_variant_color(
    scanline_preparation: GbaPpuScanlinePreparation,
    background_layer: GbaPpuBackgroundLayer,
) -> bool {
    background_layer.uses_variant_palette() && matches!(scanline_preparation.blend_control().effect(), GbaBlendEffect::Brighten | GbaBlendEffect::Darken)
}

fn resolve_text_background_variant_row_colors(
    scanline_preparation: GbaPpuScanlinePreparation,
    base_row_colors: [GbaPpuColor; GBA_PPU_TEXT_TILE_ROW_LANE_COUNT],
) -> [GbaPpuColor; GBA_PPU_TEXT_TILE_ROW_LANE_COUNT] {
    match scanline_preparation.blend_control().effect() {
        GbaBlendEffect::Brighten => GbaPpuColor::brighten_row(base_row_colors, scanline_preparation.brightness_coefficient()),
        GbaBlendEffect::Darken => GbaPpuColor::darken_row(base_row_colors, scanline_preparation.brightness_coefficient()),
        GbaBlendEffect::None | GbaBlendEffect::Alpha => base_row_colors,
    }
}

fn text_source_pixel_coordinates(
    scanline_preparation: GbaPpuScanlinePreparation,
    background_control: GbaBackgroundControl,
    horizontal_offset: emulation_gba_io::GbaBackgroundOffset,
    vertical_offset: emulation_gba_io::GbaBackgroundOffset,
    pixel: u16,
) -> (u16, u16) {
    let mosaic_enabled = background_control.mosaic_enabled();
    let horizontal_anchor_pixel = if mosaic_enabled {
        let background_horizontal_span = u16::from(
            scanline_preparation
                .mosaic_control()
                .background_horizontal_span(),
        );
        pixel - (pixel % background_horizontal_span)
    } else {
        pixel
    };
    let vertical_anchor_scanline = if mosaic_enabled {
        let background_vertical_span = u16::from(scanline_preparation.mosaic_control().background_vertical_span());
        scanline_preparation.scanline() - (scanline_preparation.scanline() % background_vertical_span)
    } else {
        scanline_preparation.scanline()
    };
    let (background_width_mask, background_height_mask) = text_background_wrap_masks(background_control);

    (
        (horizontal_anchor_pixel + horizontal_offset.pixel_offset()) & background_width_mask,
        (vertical_anchor_scanline + vertical_offset.pixel_offset()) & background_height_mask,
    )
}

fn text_source_color(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    source_x: u16,
    source_y: u16,
) -> Result<Option<GbaPpuColor>, DolrusError> {
    let map_entry = read_text_map_entry(memory_map, background_control, source_x, source_y)?;
    let mut local_x = source_x % GBA_PPU_TEXT_TILE_PIXEL_DIMENSION;
    let mut local_y = source_y % GBA_PPU_TEXT_TILE_PIXEL_DIMENSION;
    if map_entry.horizontal_flip {
        local_x = (GBA_PPU_TEXT_TILE_PIXEL_DIMENSION - 1) - local_x;
    }
    if map_entry.vertical_flip {
        local_y = (GBA_PPU_TEXT_TILE_PIXEL_DIMENSION - 1) - local_y;
    }

    let palette_entry_index = read_text_tile_palette_entry_index(memory_map, background_control, map_entry, local_x, local_y)?;
    if palette_entry_index == 0 {
        return Ok(None);
    }

    let palette_entry_index = if background_control.uses_256_color_tiles() {
        usize::from(palette_entry_index)
    } else {
        usize::from(map_entry.palette_bank) * 16 + usize::from(palette_entry_index)
    };

    Ok(Some(GbaPpuColor::new(memory_map.read_palette_entry(palette_entry_index)?)))
}

fn read_text_map_entry(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    source_x: u16,
    source_y: u16,
) -> Result<GbaPpuTextBackgroundMapEntry, DolrusError> {
    let (tile_x, tile_y, _) = text_tile_row_coordinates(source_x, source_y);
    read_text_map_entry_for_tile(memory_map, background_control, tile_x, tile_y)
}

fn read_text_map_entry_for_tile(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    tile_x: u16,
    tile_y: u16,
) -> Result<GbaPpuTextBackgroundMapEntry, DolrusError> {
    Ok(GbaPpuTextBackgroundMapEntry::new(read_text_map_entry_raw_for_tile(
        memory_map,
        background_control,
        tile_x,
        tile_y,
    )?))
}

pub(crate) fn text_screenblock_x_for_tile_x(tile_x: u16) -> u16 {
    tile_x / GBA_PPU_TEXT_SCREENBLOCK_TILE_DIMENSION
}

pub(crate) fn text_screenblock_local_tile_x(tile_x: u16) -> usize {
    usize::from(tile_x % GBA_PPU_TEXT_SCREENBLOCK_TILE_DIMENSION)
}

pub(crate) fn copy_text_screenblock_row_map_entries(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    screenblock_x: u16,
    tile_y: u16,
    destination: &mut [u16; GBA_PPU_TEXT_SCREENBLOCK_ROW_TILE_COUNT],
) -> Result<(), DolrusError> {
    let row_byte_offset = text_screenblock_row_map_entry_byte_offset(background_control, screenblock_x, tile_y);
    memory_map.copy_video_ram_halfwords(row_byte_offset, destination)?;
    Ok(())
}

fn read_text_map_entry_raw_for_tile(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    tile_x: u16,
    tile_y: u16,
) -> Result<u16, DolrusError> {
    let map_entry_byte_offset = text_map_entry_byte_offset(background_control, tile_x, tile_y);
    memory_map.read_video_ram_halfword(map_entry_byte_offset)
}

fn text_map_entry_byte_offset(
    background_control: GbaBackgroundControl,
    tile_x: u16,
    tile_y: u16,
) -> u32 {
    let screenblock_x = text_screenblock_x_for_tile_x(tile_x);
    let local_tile_x = tile_x % GBA_PPU_TEXT_SCREENBLOCK_TILE_DIMENSION;

    text_screenblock_row_map_entry_byte_offset(background_control, screenblock_x, tile_y) + (u32::from(local_tile_x) * 2)
}

fn text_screenblock_row_map_entry_byte_offset(
    background_control: GbaBackgroundControl,
    screenblock_x: u16,
    tile_y: u16,
) -> u32 {
    let screenblock_width = if (background_control.screen_size() & 1) != 0 { 2u32 } else { 1u32 };
    let screenblock_y = u32::from(tile_y / GBA_PPU_TEXT_SCREENBLOCK_TILE_DIMENSION);
    let local_tile_y = u32::from(tile_y % GBA_PPU_TEXT_SCREENBLOCK_TILE_DIMENSION);
    let screenblock_index = u32::from(screenblock_x) + (screenblock_y * screenblock_width);

    background_control.screen_base_byte_offset()
        + (screenblock_index * GBA_PPU_TEXT_SCREENBLOCK_BYTE_COUNT)
        + (local_tile_y * u32::from(GBA_PPU_TEXT_SCREENBLOCK_TILE_DIMENSION) * 2)
}

fn ensure_cached_text_tile_row_for_tile_row(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    tile_x: u16,
    tile_y: u16,
    source_row_y: u16,
    background_palette_colors: Option<&[GbaPpuColor; 256]>,
    cache: &mut GbaPpuTextBackgroundPixelCache,
) -> Result<(), DolrusError> {
    if matches!(
        cache.tile_row,
        Some(tile_row)
            if tile_row.tile_x == tile_x
                && tile_row.tile_y == tile_y
                && tile_row.source_row_y == source_row_y
    ) {
        return Ok(());
    }

    cache.tile_row = Some(load_text_tile_row_cache(
        memory_map,
        background_control,
        tile_x,
        tile_y,
        source_row_y,
        background_palette_colors,
    )?);
    Ok(())
}

fn ensure_cached_text_tile_row_for_tile_row_with_map_entry(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    tile_x: u16,
    tile_y: u16,
    source_row_y: u16,
    raw_map_entry: u16,
    background_palette_colors: &[GbaPpuColor; 256],
    cache: &mut GbaPpuTextBackgroundPixelCache,
) -> Result<(), DolrusError> {
    if matches!(
        cache.tile_row,
        Some(tile_row)
            if tile_row.tile_x == tile_x
                && tile_row.tile_y == tile_y
                && tile_row.source_row_y == source_row_y
    ) {
        return Ok(());
    }

    cache.tile_row = Some(load_text_tile_row_cache_with_map_entry(
        memory_map,
        background_control,
        tile_x,
        tile_y,
        source_row_y,
        GbaPpuTextBackgroundMapEntry::new(raw_map_entry),
        Some(background_palette_colors),
    )?);
    Ok(())
}

fn load_text_tile_row_from_map_entry(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    map_entry: GbaPpuTextBackgroundMapEntry,
    source_row_y: u16,
    background_palette_colors: Option<&[GbaPpuColor; 256]>,
) -> Result<GbaPpuResolvedTextTileRow, DolrusError> {
    let mut local_y = source_row_y;
    if map_entry.vertical_flip {
        local_y = (GBA_PPU_TEXT_TILE_PIXEL_DIMENSION - 1) - local_y;
    }
    let row_halfwords = read_text_tile_row_halfwords(memory_map, background_control, map_entry, local_y)?;
    resolve_text_tile_row_colors(memory_map, background_control, map_entry, row_halfwords, background_palette_colors)
}

fn load_text_tile_row_cache(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    tile_x: u16,
    tile_y: u16,
    source_row_y: u16,
    background_palette_colors: Option<&[GbaPpuColor; 256]>,
) -> Result<GbaPpuTextBackgroundTileRowCache, DolrusError> {
    let map_entry = read_text_map_entry_for_tile(memory_map, background_control, tile_x, tile_y)?;
    load_text_tile_row_cache_with_map_entry(
        memory_map,
        background_control,
        tile_x,
        tile_y,
        source_row_y,
        map_entry,
        background_palette_colors,
    )
}

fn load_text_tile_row_cache_with_map_entry(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    tile_x: u16,
    tile_y: u16,
    source_row_y: u16,
    map_entry: GbaPpuTextBackgroundMapEntry,
    background_palette_colors: Option<&[GbaPpuColor; 256]>,
) -> Result<GbaPpuTextBackgroundTileRowCache, DolrusError> {
    Ok(GbaPpuTextBackgroundTileRowCache {
        tile_x,
        tile_y,
        source_row_y,
        base_row: load_text_tile_row_from_map_entry(memory_map, background_control, map_entry, source_row_y, background_palette_colors)?,
        variant_row: GbaPpuResolvedTextTileRow::new(0, [GbaPpuColor::new(0); 8]),
        variant_row_valid: false,
    })
}

fn read_text_tile_row_halfwords(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    map_entry: GbaPpuTextBackgroundMapEntry,
    local_y: u16,
) -> Result<[u16; 4], DolrusError> {
    let tile_row_byte_offset = if background_control.uses_256_color_tiles() {
        background_control.character_base_byte_offset()
            + (u32::from(map_entry.tile_index) * GBA_PPU_TEXT_TILE_256_COLOR_BYTE_COUNT)
            + (u32::from(local_y) * GBA_PPU_TEXT_TILE_256_COLOR_ROW_BYTE_COUNT)
    } else {
        background_control.character_base_byte_offset()
            + (u32::from(map_entry.tile_index) * GBA_PPU_TEXT_TILE_16_COLOR_BYTE_COUNT)
            + (u32::from(local_y) * GBA_PPU_TEXT_TILE_16_COLOR_ROW_BYTE_COUNT)
    };
    if tile_row_byte_offset >= GBA_PPU_BACKGROUND_CHARACTER_VRAM_LIMIT {
        return Ok([0; 4]);
    }

    let mut row_halfwords = [0u16; 4];
    let halfword_count = if background_control.uses_256_color_tiles() { 4 } else { 2 };
    memory_map.copy_video_ram_halfwords(tile_row_byte_offset, &mut row_halfwords[..halfword_count])?;

    Ok(row_halfwords)
}

fn resolve_text_tile_row_colors(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    map_entry: GbaPpuTextBackgroundMapEntry,
    row_halfwords: [u16; 4],
    background_palette_colors: Option<&[GbaPpuColor; 256]>,
) -> Result<GbaPpuResolvedTextTileRow, DolrusError> {
    if let Some(background_palette_colors) = background_palette_colors {
        return Ok(resolve_text_tile_row_colors_from_palette(
            background_control,
            map_entry,
            row_halfwords,
            background_palette_colors,
        ));
    }

    let uses_256_color_tiles = background_control.uses_256_color_tiles();
    let row_bytes = text_tile_row_bytes_from_halfwords(row_halfwords, uses_256_color_tiles);
    let palette_indices = decode_text_tile_row_palette_indices(row_bytes, uses_256_color_tiles, map_entry.horizontal_flip);
    let mut colors_by_source_x = [GbaPpuColor::new(0); GBA_PPU_TEXT_TILE_ROW_LANE_COUNT];
    let mut remaining_visible_mask = palette_indices.visible_mask();

    if !uses_256_color_tiles && remaining_visible_mask != 0 {
        let mut palette_bank_entries = [0u16; 16];
        memory_map.copy_palette_entries(usize::from(map_entry.palette_bank) * 16, &mut palette_bank_entries)?;

        while remaining_visible_mask != 0 {
            let source_local_x = remaining_visible_mask.trailing_zeros() as usize;
            let palette_entry_index = usize::from(palette_indices.palette_entry_index(source_local_x));
            colors_by_source_x[source_local_x] = GbaPpuColor::new(palette_bank_entries[palette_entry_index]);
            remaining_visible_mask &= remaining_visible_mask - 1;
        }

        return Ok(GbaPpuResolvedTextTileRow::new(palette_indices.visible_mask(), colors_by_source_x));
    }

    while remaining_visible_mask != 0 {
        let source_local_x = remaining_visible_mask.trailing_zeros() as usize;
        let palette_entry_index = usize::from(palette_indices.palette_entry_index(source_local_x));
        colors_by_source_x[source_local_x] = GbaPpuColor::new(memory_map.read_palette_entry(palette_entry_index)?);
        remaining_visible_mask &= remaining_visible_mask - 1;
    }

    Ok(GbaPpuResolvedTextTileRow::new(palette_indices.visible_mask(), colors_by_source_x))
}

fn resolve_text_tile_row_colors_from_palette(
    background_control: GbaBackgroundControl,
    map_entry: GbaPpuTextBackgroundMapEntry,
    row_halfwords: [u16; 4],
    background_palette_colors: &[GbaPpuColor; 256],
) -> GbaPpuResolvedTextTileRow {
    let uses_256_color_tiles = background_control.uses_256_color_tiles();
    let row_bytes = text_tile_row_bytes_from_halfwords(row_halfwords, uses_256_color_tiles);
    let palette_indices = decode_text_tile_row_palette_indices(row_bytes, uses_256_color_tiles, map_entry.horizontal_flip);
    let mut colors_by_source_x = [GbaPpuColor::new(0); GBA_PPU_TEXT_TILE_ROW_LANE_COUNT];
    let mut remaining_visible_mask = palette_indices.visible_mask();
    let palette_bank_base = usize::from(map_entry.palette_bank) * 16;

    while remaining_visible_mask != 0 {
        let source_local_x = remaining_visible_mask.trailing_zeros() as usize;
        let palette_entry_index = usize::from(palette_indices.palette_entry_index(source_local_x));
        let palette_color_index = if uses_256_color_tiles {
            palette_entry_index
        } else {
            palette_bank_base + palette_entry_index
        };
        colors_by_source_x[source_local_x] = background_palette_colors[palette_color_index];
        remaining_visible_mask &= remaining_visible_mask - 1;
    }

    GbaPpuResolvedTextTileRow::new(palette_indices.visible_mask(), colors_by_source_x)
}

fn text_tile_row_bytes_from_halfwords(
    row_halfwords: [u16; 4],
    uses_256_color_tiles: bool,
) -> [u8; 8] {
    let mut row_bytes = [0u8; 8];
    let halfword_count = if uses_256_color_tiles { 4 } else { 2 };

    for halfword_index in 0..halfword_count {
        let [lower_byte, upper_byte] = row_halfwords[halfword_index].to_le_bytes();
        let byte_index = halfword_index * 2;
        row_bytes[byte_index] = lower_byte;
        row_bytes[byte_index + 1] = upper_byte;
    }

    row_bytes
}

fn read_text_tile_palette_entry_index(
    memory_map: &GbaMemoryMap,
    background_control: GbaBackgroundControl,
    map_entry: GbaPpuTextBackgroundMapEntry,
    local_x: u16,
    local_y: u16,
) -> Result<u8, DolrusError> {
    let tile_row_byte_offset = if background_control.uses_256_color_tiles() {
        background_control.character_base_byte_offset()
            + (u32::from(map_entry.tile_index) * GBA_PPU_TEXT_TILE_256_COLOR_BYTE_COUNT)
            + (u32::from(local_y) * GBA_PPU_TEXT_TILE_256_COLOR_ROW_BYTE_COUNT)
    } else {
        background_control.character_base_byte_offset()
            + (u32::from(map_entry.tile_index) * GBA_PPU_TEXT_TILE_16_COLOR_BYTE_COUNT)
            + (u32::from(local_y) * GBA_PPU_TEXT_TILE_16_COLOR_ROW_BYTE_COUNT)
    };
    if tile_row_byte_offset >= GBA_PPU_BACKGROUND_CHARACTER_VRAM_LIMIT {
        return Ok(0);
    }

    if background_control.uses_256_color_tiles() {
        return memory_map.read_video_ram_byte(tile_row_byte_offset + u32::from(local_x));
    }

    let tile_row_byte = memory_map.read_video_ram_byte(tile_row_byte_offset + u32::from(local_x / 2))?;

    Ok(if (local_x & 1) == 0 { tile_row_byte & 0x0F } else { tile_row_byte >> 4 })
}

const fn text_tile_row_coordinates(
    source_x: u16,
    source_y: u16,
) -> (u16, u16, u16) {
    (
        source_x / GBA_PPU_TEXT_TILE_PIXEL_DIMENSION,
        source_y / GBA_PPU_TEXT_TILE_PIXEL_DIMENSION,
        source_y % GBA_PPU_TEXT_TILE_PIXEL_DIMENSION,
    )
}

pub(crate) const fn text_background_horizontal_wrap_mask(background_control: GbaBackgroundControl) -> u16 {
    text_background_wrap_masks(background_control).0
}

const fn text_background_wrap_masks(background_control: GbaBackgroundControl) -> (u16, u16) {
    match background_control.screen_size() {
        0 => (0x00FF, 0x00FF),
        1 => (0x01FF, 0x00FF),
        2 => (0x00FF, 0x01FF),
        _ => (0x01FF, 0x01FF),
    }
}

fn decode_text_tile_row_palette_indices(
    row_bytes: [u8; GBA_PPU_TEXT_TILE_ROW_LANE_COUNT],
    uses_256_color_tiles: bool,
    horizontal_flip: bool,
) -> GbaPpuTextTileRowPaletteIndices {
    let mut palette_entry_indices_by_source_x = if uses_256_color_tiles {
        row_bytes
    } else {
        unpack_4bpp_text_tile_row_palette_indices(row_bytes)
    };

    if horizontal_flip {
        palette_entry_indices_by_source_x.reverse();
    }

    GbaPpuTextTileRowPaletteIndices::new(
        build_visible_mask_from_palette_entry_indices(palette_entry_indices_by_source_x),
        palette_entry_indices_by_source_x,
    )
}

fn unpack_4bpp_text_tile_row_palette_indices(row_bytes: [u8; GBA_PPU_TEXT_TILE_ROW_LANE_COUNT]) -> [u8; GBA_PPU_TEXT_TILE_ROW_LANE_COUNT] {
    let mut palette_entry_indices_by_source_x = [0; GBA_PPU_TEXT_TILE_ROW_LANE_COUNT];

    for packed_byte_index in 0..GBA_PPU_TEXT_TILE_4BPP_ROW_BYTE_COUNT {
        let unpacked_nibbles = GBA_PPU_TEXT_TILE_4BPP_NIBBLE_EXPANSION_LUT[row_bytes[packed_byte_index] as usize];
        let source_local_x = packed_byte_index * 2;
        palette_entry_indices_by_source_x[source_local_x] = unpacked_nibbles[0];
        palette_entry_indices_by_source_x[source_local_x + 1] = unpacked_nibbles[1];
    }

    palette_entry_indices_by_source_x
}

const fn build_visible_mask_from_palette_entry_indices(palette_entry_indices_by_source_x: [u8; GBA_PPU_TEXT_TILE_ROW_LANE_COUNT]) -> u8 {
    let mut visible_mask = 0u8;
    let mut source_local_x = 0usize;

    while source_local_x < GBA_PPU_TEXT_TILE_ROW_LANE_COUNT {
        if palette_entry_indices_by_source_x[source_local_x] != 0 {
            visible_mask |= 1 << source_local_x;
        }
        source_local_x += 1;
    }

    visible_mask
}

const fn build_text_tile_4bpp_nibble_expansion_lut() -> [[u8; 2]; 256] {
    let mut expansion_lut = [[0; 2]; 256];
    let mut packed_byte = 0usize;

    while packed_byte < 256 {
        expansion_lut[packed_byte] = [(packed_byte as u8) & 0x0F, (packed_byte as u8) >> 4];
        packed_byte += 1;
    }

    expansion_lut
}
