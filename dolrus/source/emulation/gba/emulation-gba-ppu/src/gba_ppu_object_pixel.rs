use common_errors::DolrusError;
use emulation_gba_io::{GbaBlendEffect, GbaColorEffectTarget};
use emulation_gba_memory::GbaMemoryMap;

use crate::{GbaPpuColor, GbaPpuScanlinePreparation, GbaPpuScanlineVisibility, GbaPpuScanlineWorkspace};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: u16 = 240;
const GBA_PPU_OBJECT_COUNT: usize = 128;
#[cfg(test)]
const GBA_PPU_OBJECT_PRIORITY_COUNT: usize = 4;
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
const GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT: usize = 8;
const GBA_PPU_OBJECT_TILE_4BPP_ROW_BYTE_COUNT: usize = 4;
const GBA_PPU_OBJECT_TILE_4BPP_NIBBLE_EXPANSION_LUT: [[u8; 2]; 256] = build_object_tile_4bpp_nibble_expansion_lut();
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
    pub(crate) const fn new(
        object_index: u8,
        priority: u8,
        mode: GbaPpuObjectMode,
        source_x: u16,
        source_y: u16,
        color: GbaPpuColor,
        uses_variant_color: bool,
    ) -> Self {
        Self {
            object_index,
            priority,
            mode,
            source_x,
            source_y,
            color,
            uses_variant_color,
        }
    }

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
    #[cfg(test)]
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

    #[cfg(test)]
    const fn y_position(self) -> u16 {
        self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_Y_MASK
    }

    const fn transformed(self) -> bool {
        (self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_TRANSFORMED_MASK) != 0
    }

    #[cfg(test)]
    const fn disabled(self) -> bool {
        !self.transformed() && (self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_DOUBLE_SIZE_OR_DISABLE_MASK) != 0
    }

    #[cfg(test)]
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

    #[cfg(test)]
    const fn uses_256_color_tiles(self) -> bool {
        (self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_256_COLOR_MASK) != 0
    }

    #[cfg(test)]
    const fn shape(self) -> usize {
        ((self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_SHAPE_MASK) >> 14) as usize
    }

    #[cfg(test)]
    const fn x_position(self) -> i16 {
        (((self.attribute_1 & GBA_PPU_OBJECT_ATTRIBUTE_1_X_MASK) as i16) << 7) >> 7
    }

    #[cfg(test)]
    const fn horizontal_flip(self) -> bool {
        !self.transformed() && (self.attribute_1 & GBA_PPU_OBJECT_ATTRIBUTE_1_HORIZONTAL_FLIP_MASK) != 0
    }

    const fn vertical_flip(self) -> bool {
        !self.transformed() && (self.attribute_1 & GBA_PPU_OBJECT_ATTRIBUTE_1_VERTICAL_FLIP_MASK) != 0
    }

    #[cfg(test)]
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

    #[cfg(test)]
    const fn dimensions(self) -> (u16, u16) {
        GBA_PPU_OBJECT_SIZE_DIMENSIONS[self.shape() * 4 + self.size()]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuObjectAttributesHeader {
    attribute_0: u16,
}

impl GbaPpuObjectAttributesHeader {
    fn load(
        memory_map: &GbaMemoryMap,
        object_index: u8,
    ) -> Result<Self, DolrusError> {
        let object_byte_offset = u32::from(object_index) * GBA_PPU_OBJECT_ATTRIBUTE_STRIDE_BYTE_COUNT;

        Ok(Self {
            attribute_0: memory_map.read_object_attribute_halfword(object_byte_offset + GBA_PPU_OBJECT_ATTRIBUTE_0_BYTE_OFFSET)?,
        })
    }

    const fn into_attributes_with_attribute_1(
        self,
        attribute_1: u16,
    ) -> GbaPpuObjectAttributesWithAttribute1 {
        GbaPpuObjectAttributesWithAttribute1 {
            attribute_0: self.attribute_0,
            attribute_1,
        }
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
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuObjectAttributesWithAttribute1 {
    attribute_0: u16,
    attribute_1: u16,
}

impl GbaPpuObjectAttributesWithAttribute1 {
    fn load(
        memory_map: &GbaMemoryMap,
        object_index: u8,
        header: GbaPpuObjectAttributesHeader,
    ) -> Result<Self, DolrusError> {
        let object_byte_offset = u32::from(object_index) * GBA_PPU_OBJECT_ATTRIBUTE_STRIDE_BYTE_COUNT;

        Ok(header.into_attributes_with_attribute_1(memory_map.read_object_attribute_halfword(object_byte_offset + GBA_PPU_OBJECT_ATTRIBUTE_1_BYTE_OFFSET)?))
    }

    const fn into_attributes_with_attribute_2(
        self,
        attribute_2: u16,
    ) -> GbaPpuObjectAttributes {
        GbaPpuObjectAttributes {
            attribute_0: self.attribute_0,
            attribute_1: self.attribute_1,
            attribute_2,
        }
    }

    const fn y_position(self) -> u16 {
        self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_Y_MASK
    }

    const fn transformed(self) -> bool {
        (self.attribute_0 & GBA_PPU_OBJECT_ATTRIBUTE_0_TRANSFORMED_MASK) != 0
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

    const fn size(self) -> usize {
        ((self.attribute_1 & GBA_PPU_OBJECT_ATTRIBUTE_1_SIZE_MASK) >> 14) as usize
    }

    const fn dimensions(self) -> (u16, u16) {
        GBA_PPU_OBJECT_SIZE_DIMENSIONS[self.shape() * 4 + self.size()]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaPpuScanlineObjectCache {
    objects: [GbaPpuCachedObject; GBA_PPU_OBJECT_COUNT],
    object_count: usize,
}

impl GbaPpuScanlineObjectCache {
    pub(crate) const fn new() -> Self {
        Self {
            objects: [GbaPpuCachedObject::empty(); GBA_PPU_OBJECT_COUNT],
            object_count: 0,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.object_count = 0;
    }

    fn push(
        &mut self,
        object: GbaPpuCachedObject,
    ) {
        self.objects[self.object_count] = object;
        self.object_count += 1;
    }

    fn objects(&self) -> &[GbaPpuCachedObject] {
        &self.objects[..self.object_count]
    }

    fn sort_by_priority_and_index(&mut self) {
        self.objects[..self.object_count].sort_unstable_by_key(|object| (object.priority, object.object_index));
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.object_count == 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaPpuScanlineObjectRowCache {
    generation: u32,
    rows: [GbaPpuCachedResolvedObjectRow; GBA_PPU_OBJECT_COUNT],
}

impl GbaPpuScanlineObjectRowCache {
    pub(crate) const fn new() -> Self {
        Self {
            generation: 1,
            rows: [GbaPpuCachedResolvedObjectRow::new(); GBA_PPU_OBJECT_COUNT],
        }
    }

    pub(crate) fn begin_scanline(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            self.rows = [GbaPpuCachedResolvedObjectRow::new(); GBA_PPU_OBJECT_COUNT];
            self.generation = 1;
        }
    }

    fn resolved_row(
        &mut self,
        memory_map: &GbaMemoryMap,
        scanline_preparation: GbaPpuScanlinePreparation,
        cached_object: GbaPpuCachedObject,
        source_x: u16,
        uses_variant_color: bool,
    ) -> Result<GbaPpuResolvedObjectTileRow, DolrusError> {
        let source_tile_x_start = source_x & !7;
        let row_cache_entry = &mut self.rows[usize::from(cached_object.object_index)];

        if row_cache_entry.generation != self.generation || row_cache_entry.source_tile_x_start != source_tile_x_start {
            row_cache_entry.generation = self.generation;
            row_cache_entry.source_tile_x_start = source_tile_x_start;
            row_cache_entry.base_row = resolve_cached_object_row(memory_map, scanline_preparation, cached_object, source_tile_x_start)?;
            row_cache_entry.base_row_valid = true;
            row_cache_entry.variant_row_valid = false;
        } else if !row_cache_entry.base_row_valid {
            row_cache_entry.base_row = resolve_cached_object_row(memory_map, scanline_preparation, cached_object, source_tile_x_start)?;
            row_cache_entry.base_row_valid = true;
        }

        if !uses_variant_color {
            return Ok(row_cache_entry.base_row);
        }

        if !row_cache_entry.variant_row_valid {
            row_cache_entry.variant_row = resolve_cached_object_row_output_colors(scanline_preparation, row_cache_entry.base_row, true);
            row_cache_entry.variant_row_valid = true;
        }

        Ok(row_cache_entry.variant_row)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuCachedObject {
    object_index: u8,
    priority: u8,
    mode: GbaPpuObjectMode,
    x_position: i16,
    width: u16,
    source_y: u16,
    tile_index: u16,
    palette_bank: u8,
    uses_256_color_tiles: bool,
    horizontal_flip: bool,
    mosaic_enabled: bool,
}

impl GbaPpuCachedObject {
    const fn empty() -> Self {
        Self {
            object_index: 0,
            priority: 0,
            mode: GbaPpuObjectMode::Normal,
            x_position: 0,
            width: 0,
            source_y: 0,
            tile_index: 0,
            palette_bank: 0,
            uses_256_color_tiles: false,
            horizontal_flip: false,
            mosaic_enabled: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuCachedResolvedObjectRow {
    generation: u32,
    source_tile_x_start: u16,
    base_row_valid: bool,
    variant_row_valid: bool,
    base_row: GbaPpuResolvedObjectTileRow,
    variant_row: GbaPpuResolvedObjectTileRow,
}

impl GbaPpuCachedResolvedObjectRow {
    const fn new() -> Self {
        let empty_row = GbaPpuResolvedObjectTileRow::new(0, [GbaPpuColor::new(0); GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT]);

        Self {
            generation: 0,
            source_tile_x_start: 0,
            base_row_valid: false,
            variant_row_valid: false,
            base_row: empty_row,
            variant_row: empty_row,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaPpuResolvedObjectTileRow {
    visible_mask: u8,
    colors_by_source_x: [GbaPpuColor; GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT],
}

impl GbaPpuResolvedObjectTileRow {
    const fn new(
        visible_mask: u8,
        colors_by_source_x: [GbaPpuColor; GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT],
    ) -> Self {
        Self {
            visible_mask,
            colors_by_source_x,
        }
    }

    pub(crate) const fn visible_mask(self) -> u8 {
        self.visible_mask
    }

    pub(crate) const fn colors_by_source_x(self) -> [GbaPpuColor; GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT] {
        self.colors_by_source_x
    }

    pub(crate) const fn source_x_visible(
        self,
        source_local_x: usize,
    ) -> bool {
        (self.visible_mask & (1 << source_local_x)) != 0
    }

    fn color(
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
struct GbaPpuObjectTileRowPaletteIndices {
    visible_mask: u8,
    palette_entry_indices_by_source_x: [u8; GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT],
}

impl GbaPpuObjectTileRowPaletteIndices {
    const fn new(
        visible_mask: u8,
        palette_entry_indices_by_source_x: [u8; GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT],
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

impl GbaPpuScanlinePreparation {
    pub(crate) fn resolve_object_cache_for_visibility(
        self,
        memory_map: &GbaMemoryMap,
        visibility: GbaPpuScanlineVisibility,
    ) -> Result<GbaPpuScanlineObjectCache, DolrusError> {
        let mut object_cache = GbaPpuScanlineObjectCache::new();
        self.resolve_object_cache_for_visibility_into(memory_map, visibility, &mut object_cache)?;
        Ok(object_cache)
    }

    pub(crate) fn resolve_object_cache_for_visibility_into(
        self,
        memory_map: &GbaMemoryMap,
        visibility: GbaPpuScanlineVisibility,
        object_cache: &mut GbaPpuScanlineObjectCache,
    ) -> Result<(), DolrusError> {
        object_cache.clear();
        if !self.object_rendering_enabled() || !visibility.any_objects_visible() {
            return Ok(());
        }

        self.resolve_object_cache_with_visibility_into(memory_map, visibility, object_cache)
    }

    pub(crate) fn resolve_object_cache(
        self,
        memory_map: &GbaMemoryMap,
    ) -> Result<GbaPpuScanlineObjectCache, DolrusError> {
        if !self.object_rendering_enabled() {
            return Ok(GbaPpuScanlineObjectCache::new());
        }

        let mut object_cache = GbaPpuScanlineObjectCache::new();

        for object_index in 0..GBA_PPU_OBJECT_COUNT as u8 {
            let Some(cached_object) = cache_object_for_scanline_fast(self, memory_map, object_index)? else {
                continue;
            };

            object_cache.push(cached_object);
        }
        object_cache.sort_by_priority_and_index();

        Ok(object_cache)
    }

    fn resolve_object_cache_with_visibility_into(
        self,
        memory_map: &GbaMemoryMap,
        visibility: GbaPpuScanlineVisibility,
        object_cache: &mut GbaPpuScanlineObjectCache,
    ) -> Result<(), DolrusError> {
        object_cache.clear();

        for object_index in 0..GBA_PPU_OBJECT_COUNT as u8 {
            let Some(cached_object) = cache_object_for_scanline_fast_with_visibility(self, memory_map, visibility, object_index)? else {
                continue;
            };

            object_cache.push(cached_object);
        }
        object_cache.sort_by_priority_and_index();

        Ok(())
    }

    pub fn resolve_object_pixel(
        self,
        memory_map: &GbaMemoryMap,
        pixel: u16,
    ) -> Result<Option<GbaPpuObjectPixel>, DolrusError> {
        let visibility = self.resolve_visibility();
        let object_cache = self.resolve_object_cache(memory_map)?;
        let mut object_row_cache = GbaPpuScanlineObjectRowCache::new();

        self.resolve_object_pixel_from_visibility_with_row_cache(memory_map, visibility, &object_cache, &mut object_row_cache, pixel)
    }

    #[cfg(test)]
    pub(crate) fn resolve_object_pixel_from_visibility_with_cache(
        self,
        memory_map: &GbaMemoryMap,
        visibility: GbaPpuScanlineVisibility,
        object_cache: &GbaPpuScanlineObjectCache,
        pixel: u16,
    ) -> Result<Option<GbaPpuObjectPixel>, DolrusError> {
        let mut object_row_cache = GbaPpuScanlineObjectRowCache::new();

        self.resolve_object_pixel_from_visibility_with_row_cache(memory_map, visibility, object_cache, &mut object_row_cache, pixel)
    }

    pub(crate) fn resolve_object_pixel_from_visibility_with_row_cache(
        self,
        memory_map: &GbaMemoryMap,
        visibility: GbaPpuScanlineVisibility,
        object_cache: &GbaPpuScanlineObjectCache,
        object_row_cache: &mut GbaPpuScanlineObjectRowCache,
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
        for cached_object in object_cache.objects() {
            if let Some(object_pixel) = resolve_object_pixel_from_cached_object(self, memory_map, *cached_object, object_row_cache, pixel, uses_variant_color)?
            {
                return Ok(Some(object_pixel));
            }
        }

        Ok(None)
    }

    pub(crate) fn build_frontmost_object_row_with_cache(
        self,
        memory_map: &GbaMemoryMap,
        visibility: GbaPpuScanlineVisibility,
        object_cache: &GbaPpuScanlineObjectCache,
        workspace: &mut GbaPpuScanlineWorkspace,
    ) -> Result<(), DolrusError> {
        workspace.begin_frontmost_object_row_cache();

        for visibility_segment in visibility.segments() {
            if !visibility_segment.objects_visible() {
                continue;
            }

            let segment_start_pixel = u16::from(visibility_segment.start_pixel());
            let segment_end_pixel = u16::from(visibility_segment.end_pixel());
            let uses_variant_color = visibility_segment.target_1_color_effect_enabled(GbaColorEffectTarget::Object)
                && matches!(self.blend_control().effect(), GbaBlendEffect::Brighten | GbaBlendEffect::Darken);

            for cached_object in object_cache.objects() {
                let object_start_pixel = cached_object.x_position.max(0) as u16;
                let object_end_pixel =
                    (i32::from(cached_object.x_position) + i32::from(cached_object.width)).clamp(0, i32::from(GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT)) as u16;
                let overlap_start_pixel = segment_start_pixel.max(object_start_pixel);
                let overlap_end_pixel = segment_end_pixel.min(object_end_pixel);
                if overlap_start_pixel >= overlap_end_pixel {
                    continue;
                }
                if workspace.frontmost_object_span_is_fully_covered(overlap_start_pixel, overlap_end_pixel) {
                    continue;
                }

                let mut pixel = overlap_start_pixel;

                while pixel < overlap_end_pixel {
                    let relative_x = object_relative_x(pixel, cached_object.x_position, cached_object.width)
                        .ok_or_else(|| DolrusError::new("object row staging lost a valid relative x inside an overlap span"))?;
                    let source_x = cached_object_source_x(self, *cached_object, pixel, relative_x);
                    let source_tile_x = source_x / 8;
                    let mut span_end_pixel = pixel + 1;

                    while span_end_pixel < overlap_end_pixel {
                        let next_relative_x = object_relative_x(span_end_pixel, cached_object.x_position, cached_object.width)
                            .ok_or_else(|| DolrusError::new("object row staging lost a valid relative x while extending an overlap span"))?;
                        let next_source_x = cached_object_source_x(self, *cached_object, span_end_pixel, next_relative_x);
                        if (next_source_x / 8) != source_tile_x {
                            break;
                        }
                        span_end_pixel += 1;
                    }
                    if workspace.frontmost_object_span_is_fully_covered(pixel, span_end_pixel) {
                        pixel = span_end_pixel;
                        continue;
                    }

                    let resolved_row =
                        workspace
                            .frontmost_object_row_cache_mut()
                            .resolved_row(memory_map, self, *cached_object, source_x, uses_variant_color)?;

                    if !cached_object.mosaic_enabled {
                        let source_local_x_start = usize::from(source_x % 8);
                        let span_len = usize::from(span_end_pixel - pixel);
                        workspace.record_frontmost_object_row_span(
                            pixel,
                            cached_object.object_index,
                            cached_object.priority,
                            cached_object.mode,
                            source_x,
                            cached_object.source_y,
                            resolved_row,
                            source_local_x_start,
                            span_len,
                            cached_object.horizontal_flip,
                            uses_variant_color,
                        );
                        pixel = span_end_pixel;
                        continue;
                    }

                    while pixel < span_end_pixel {
                        if workspace.has_frontmost_object_pixel(pixel) {
                            pixel += 1;
                            continue;
                        }

                        let source_local_x = usize::from(
                            cached_object_source_x(
                                self,
                                *cached_object,
                                pixel,
                                object_relative_x(pixel, cached_object.x_position, cached_object.width)
                                    .ok_or_else(|| DolrusError::new("object row staging lost a valid relative x while emitting a span"))?,
                            ) % 8,
                        );
                        let object_pixel = resolved_row.color(source_local_x).map(|resolved_color| {
                            object_pixel_from_resolved_color(*cached_object, source_local_x as u16 + (source_tile_x * 8), resolved_color, uses_variant_color)
                        });
                        workspace.record_frontmost_object_pixel(pixel, object_pixel);
                        pixel += 1;
                    }
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
fn cache_object_for_scanline(
    scanline_preparation: GbaPpuScanlinePreparation,
    object_attributes: GbaPpuObjectAttributes,
    object_index: u8,
) -> Option<GbaPpuCachedObject> {
    if object_attributes.transformed()
        || object_attributes.disabled()
        || matches!(object_attributes.mode(), GbaPpuObjectMode::ObjectWindow | GbaPpuObjectMode::Stereo)
    {
        return None;
    }

    let (width, height) = object_attributes.dimensions();
    if width == 0 || height == 0 {
        return None;
    }

    let relative_y = object_relative_y(scanline_preparation.scanline(), object_attributes.y_position(), height)?;
    let source_y = object_source_y(scanline_preparation, object_attributes, relative_y, height);

    Some(GbaPpuCachedObject {
        object_index,
        priority: object_attributes.priority(),
        mode: object_attributes.mode(),
        x_position: object_attributes.x_position(),
        width,
        source_y,
        tile_index: object_attributes.tile_index(),
        palette_bank: object_attributes.palette_bank(),
        uses_256_color_tiles: object_attributes.uses_256_color_tiles(),
        horizontal_flip: object_attributes.horizontal_flip(),
        mosaic_enabled: object_attributes.mosaic_enabled(),
    })
}

fn cache_object_for_scanline_fast(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    object_index: u8,
) -> Result<Option<GbaPpuCachedObject>, DolrusError> {
    let object_header = GbaPpuObjectAttributesHeader::load(memory_map, object_index)?;
    if object_header.transformed() || object_header.disabled() || matches!(object_header.mode(), GbaPpuObjectMode::ObjectWindow | GbaPpuObjectMode::Stereo) {
        return Ok(None);
    }

    let object_attributes_with_attribute_1 = GbaPpuObjectAttributesWithAttribute1::load(memory_map, object_index, object_header)?;
    let (width, height) = object_attributes_with_attribute_1.dimensions();
    if width == 0 || height == 0 {
        return Ok(None);
    }

    let Some(relative_y) = object_relative_y(scanline_preparation.scanline(), object_attributes_with_attribute_1.y_position(), height) else {
        return Ok(None);
    };

    let x_position = object_attributes_with_attribute_1.x_position();
    let object_end_x = i32::from(x_position) + i32::from(width);
    if x_position >= GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as i16 || object_end_x <= 0 {
        return Ok(None);
    }

    let object_byte_offset = u32::from(object_index) * GBA_PPU_OBJECT_ATTRIBUTE_STRIDE_BYTE_COUNT;
    let attribute_2 = memory_map.read_object_attribute_halfword(object_byte_offset + GBA_PPU_OBJECT_ATTRIBUTE_2_BYTE_OFFSET)?;
    let object_attributes = object_attributes_with_attribute_1.into_attributes_with_attribute_2(attribute_2);

    Ok(Some(GbaPpuCachedObject {
        object_index,
        priority: object_attributes.priority(),
        mode: object_header.mode(),
        x_position,
        width,
        source_y: object_source_y(scanline_preparation, object_attributes, relative_y, height),
        tile_index: object_attributes.tile_index(),
        palette_bank: object_attributes.palette_bank(),
        uses_256_color_tiles: object_attributes_with_attribute_1.uses_256_color_tiles(),
        horizontal_flip: object_attributes_with_attribute_1.horizontal_flip(),
        mosaic_enabled: object_attributes_with_attribute_1.mosaic_enabled(),
    }))
}

fn cache_object_for_scanline_fast_with_visibility(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    visibility: GbaPpuScanlineVisibility,
    object_index: u8,
) -> Result<Option<GbaPpuCachedObject>, DolrusError> {
    let object_header = GbaPpuObjectAttributesHeader::load(memory_map, object_index)?;
    if object_header.transformed() || object_header.disabled() || matches!(object_header.mode(), GbaPpuObjectMode::ObjectWindow | GbaPpuObjectMode::Stereo) {
        return Ok(None);
    }

    let object_attributes_with_attribute_1 = GbaPpuObjectAttributesWithAttribute1::load(memory_map, object_index, object_header)?;
    let (width, height) = object_attributes_with_attribute_1.dimensions();
    if width == 0 || height == 0 {
        return Ok(None);
    }

    let Some(relative_y) = object_relative_y(scanline_preparation.scanline(), object_attributes_with_attribute_1.y_position(), height) else {
        return Ok(None);
    };

    let x_position = object_attributes_with_attribute_1.x_position();
    let object_end_x = i32::from(x_position) + i32::from(width);
    if x_position >= GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT as i16 || object_end_x <= 0 {
        return Ok(None);
    }

    let overlap_start_pixel = x_position.max(0) as u16;
    let overlap_end_pixel = object_end_x.min(i32::from(GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT)) as u16;
    if !visibility.objects_visible_in_pixel_range(overlap_start_pixel, overlap_end_pixel) {
        return Ok(None);
    }

    let object_byte_offset = u32::from(object_index) * GBA_PPU_OBJECT_ATTRIBUTE_STRIDE_BYTE_COUNT;
    let attribute_2 = memory_map.read_object_attribute_halfword(object_byte_offset + GBA_PPU_OBJECT_ATTRIBUTE_2_BYTE_OFFSET)?;
    let object_attributes = object_attributes_with_attribute_1.into_attributes_with_attribute_2(attribute_2);

    Ok(Some(GbaPpuCachedObject {
        object_index,
        priority: object_attributes.priority(),
        mode: object_header.mode(),
        x_position,
        width,
        source_y: object_source_y(scanline_preparation, object_attributes, relative_y, height),
        tile_index: object_attributes.tile_index(),
        palette_bank: object_attributes.palette_bank(),
        uses_256_color_tiles: object_attributes_with_attribute_1.uses_256_color_tiles(),
        horizontal_flip: object_attributes_with_attribute_1.horizontal_flip(),
        mosaic_enabled: object_attributes_with_attribute_1.mosaic_enabled(),
    }))
}

fn resolve_object_pixel_from_cached_object(
    scanline_preparation: GbaPpuScanlinePreparation,
    memory_map: &GbaMemoryMap,
    cached_object: GbaPpuCachedObject,
    object_row_cache: &mut GbaPpuScanlineObjectRowCache,
    pixel: u16,
    uses_variant_color: bool,
) -> Result<Option<GbaPpuObjectPixel>, DolrusError> {
    let Some(relative_x) = object_relative_x(pixel, cached_object.x_position, cached_object.width) else {
        return Ok(None);
    };
    let source_x = cached_object_source_x(scanline_preparation, cached_object, pixel, relative_x);
    let resolved_row = object_row_cache.resolved_row(memory_map, scanline_preparation, cached_object, source_x, uses_variant_color)?;
    let Some(color) = resolved_row.color(usize::from(source_x % 8)) else {
        return Ok(None);
    };
    Ok(Some(object_pixel_from_resolved_color(cached_object, source_x, color, uses_variant_color)))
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

fn cached_object_source_x(
    scanline_preparation: GbaPpuScanlinePreparation,
    cached_object: GbaPpuCachedObject,
    pixel: u16,
    relative_x: u16,
) -> u16 {
    let mut source_x = if cached_object.horizontal_flip {
        cached_object.width - relative_x - 1
    } else {
        relative_x
    };

    if cached_object.mosaic_enabled {
        let mosaic_horizontal_span = u16::from(scanline_preparation.mosaic_control().object_horizontal_span());
        let mosaic_screen_offset = pixel % mosaic_horizontal_span;
        let adjusted_source_x = if cached_object.horizontal_flip {
            i32::from(source_x) + i32::from(mosaic_screen_offset)
        } else {
            i32::from(source_x) - i32::from(mosaic_screen_offset)
        };
        source_x = adjusted_source_x.clamp(0, i32::from(cached_object.width) - 1) as u16;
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

fn resolve_cached_object_row(
    memory_map: &GbaMemoryMap,
    scanline_preparation: GbaPpuScanlinePreparation,
    cached_object: GbaPpuCachedObject,
    source_x: u16,
) -> Result<GbaPpuResolvedObjectTileRow, DolrusError> {
    if scanline_preparation.display_control().is_bitmap_mode() && cached_object.tile_index < 512 {
        return Ok(GbaPpuResolvedObjectTileRow::new(0, [GbaPpuColor::new(0); GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT]));
    }

    let tile_row_halfword_offset = cached_object_tile_row_halfword_offset(scanline_preparation, cached_object, source_x & !7);
    let mut row_bytes = [0u8; 8];

    if cached_object.uses_256_color_tiles {
        for halfword_index in 0..4u32 {
            let row_halfword =
                memory_map.read_video_ram_halfword(GBA_PPU_OBJECT_CHARACTER_VRAM_BASE_BYTE_OFFSET + tile_row_halfword_offset + (halfword_index * 2))?;
            let byte_index = (halfword_index as usize) * 2;
            row_bytes[byte_index] = row_halfword as u8;
            row_bytes[byte_index + 1] = (row_halfword >> 8) as u8;
        }
    } else {
        for halfword_index in 0..2u32 {
            let row_halfword =
                memory_map.read_video_ram_halfword(GBA_PPU_OBJECT_CHARACTER_VRAM_BASE_BYTE_OFFSET + tile_row_halfword_offset + (halfword_index * 2))?;
            let byte_index = (halfword_index as usize) * 2;
            row_bytes[byte_index] = row_halfword as u8;
            row_bytes[byte_index + 1] = (row_halfword >> 8) as u8;
        }
    }

    let palette_indices = decode_object_tile_row_palette_indices(row_bytes, cached_object.uses_256_color_tiles);
    let mut colors_by_source_x = [GbaPpuColor::new(0); GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT];
    let palette_entry_index_base = if cached_object.uses_256_color_tiles {
        GBA_PPU_OBJECT_PALETTE_BASE_ENTRY_INDEX
    } else {
        GBA_PPU_OBJECT_PALETTE_BASE_ENTRY_INDEX + (usize::from(cached_object.palette_bank) * 16)
    };
    let mut remaining_visible_mask = palette_indices.visible_mask();

    while remaining_visible_mask != 0 {
        let source_local_x = remaining_visible_mask.trailing_zeros() as usize;
        let palette_index = palette_entry_index_base + usize::from(palette_indices.palette_entry_index(source_local_x));
        colors_by_source_x[source_local_x] = GbaPpuColor::new(memory_map.read_palette_entry(palette_index)?);
        remaining_visible_mask &= remaining_visible_mask - 1;
    }

    Ok(GbaPpuResolvedObjectTileRow::new(palette_indices.visible_mask(), colors_by_source_x))
}

fn resolve_cached_object_row_output_colors(
    scanline_preparation: GbaPpuScanlinePreparation,
    resolved_row: GbaPpuResolvedObjectTileRow,
    uses_variant_color: bool,
) -> GbaPpuResolvedObjectTileRow {
    if !uses_variant_color {
        return resolved_row;
    }

    let resolved_row_colors = match scanline_preparation.blend_control().effect() {
        GbaBlendEffect::Brighten => GbaPpuColor::brighten_row(resolved_row.colors_by_source_x(), scanline_preparation.brightness_coefficient()),
        GbaBlendEffect::Darken => GbaPpuColor::darken_row(resolved_row.colors_by_source_x(), scanline_preparation.brightness_coefficient()),
        GbaBlendEffect::None | GbaBlendEffect::Alpha => resolved_row.colors_by_source_x(),
    };

    GbaPpuResolvedObjectTileRow::new(resolved_row.visible_mask(), resolved_row_colors)
}

fn object_pixel_from_resolved_color(
    cached_object: GbaPpuCachedObject,
    source_x: u16,
    color: GbaPpuColor,
    uses_variant_color: bool,
) -> GbaPpuObjectPixel {
    GbaPpuObjectPixel::new(
        cached_object.object_index,
        cached_object.priority,
        cached_object.mode,
        source_x,
        cached_object.source_y,
        color,
        uses_variant_color,
    )
}

fn decode_object_tile_row_palette_indices(
    row_bytes: [u8; GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT],
    uses_256_color_tiles: bool,
) -> GbaPpuObjectTileRowPaletteIndices {
    let palette_entry_indices_by_source_x = if uses_256_color_tiles {
        row_bytes
    } else {
        unpack_4bpp_object_tile_row_palette_indices(row_bytes)
    };

    GbaPpuObjectTileRowPaletteIndices::new(
        build_object_tile_row_visible_mask(palette_entry_indices_by_source_x),
        palette_entry_indices_by_source_x,
    )
}

fn unpack_4bpp_object_tile_row_palette_indices(row_bytes: [u8; GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT]) -> [u8; GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT] {
    let mut palette_entry_indices_by_source_x = [0; GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT];

    for packed_byte_index in 0..GBA_PPU_OBJECT_TILE_4BPP_ROW_BYTE_COUNT {
        let unpacked_nibbles = GBA_PPU_OBJECT_TILE_4BPP_NIBBLE_EXPANSION_LUT[row_bytes[packed_byte_index] as usize];
        let source_local_x = packed_byte_index * 2;
        palette_entry_indices_by_source_x[source_local_x] = unpacked_nibbles[0];
        palette_entry_indices_by_source_x[source_local_x + 1] = unpacked_nibbles[1];
    }

    palette_entry_indices_by_source_x
}

const fn build_object_tile_row_visible_mask(palette_entry_indices_by_source_x: [u8; GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT]) -> u8 {
    let mut visible_mask = 0u8;
    let mut source_local_x = 0usize;

    while source_local_x < GBA_PPU_OBJECT_TILE_ROW_LANE_COUNT {
        if palette_entry_indices_by_source_x[source_local_x] != 0 {
            visible_mask |= 1 << source_local_x;
        }
        source_local_x += 1;
    }

    visible_mask
}

const fn build_object_tile_4bpp_nibble_expansion_lut() -> [[u8; 2]; 256] {
    let mut expansion_lut = [[0; 2]; 256];
    let mut packed_byte = 0usize;

    while packed_byte < 256 {
        expansion_lut[packed_byte] = [(packed_byte as u8) & 0x0F, (packed_byte as u8) >> 4];
        packed_byte += 1;
    }

    expansion_lut
}

fn cached_object_tile_row_halfword_offset(
    scanline_preparation: GbaPpuScanlinePreparation,
    cached_object: GbaPpuCachedObject,
    source_x: u16,
) -> u32 {
    let one_dimensional_character_mapping = scanline_preparation
        .display_control()
        .objects_use_one_dimensional_character_mapping();
    let uses_256_color_tiles = cached_object.uses_256_color_tiles;
    let align_tile_index = uses_256_color_tiles && !one_dimensional_character_mapping;
    let tile_index_mask = if align_tile_index { !1u16 } else { u16::MAX };
    let char_base = u32::from(cached_object.tile_index & tile_index_mask) * 0x20;
    let mask_lo = if one_dimensional_character_mapping { 0x7FFE } else { 0x03FE };
    let mask_hi = if one_dimensional_character_mapping { 0 } else { char_base & 0x7C00 };

    if uses_256_color_tiles {
        let stride = if one_dimensional_character_mapping {
            u32::from(cached_object.width)
        } else {
            GBA_PPU_OBJECT_2D_TILE_ROW_BYTE_COUNT
        };
        let y_base = u32::from(cached_object.source_y & !7) * stride + u32::from(cached_object.source_y & 7) * 8 + mask_hi;
        let x_base = u32::from(source_x & !7) * 8 + u32::from(source_x & 6);

        return (y_base + ((x_base + char_base) & mask_lo)) & !1;
    }

    let stride = if one_dimensional_character_mapping {
        u32::from(cached_object.width >> 1)
    } else {
        GBA_PPU_OBJECT_2D_TILE_ROW_BYTE_COUNT
    };
    let y_base = u32::from(cached_object.source_y & !7) * stride + u32::from(cached_object.source_y & 7) * 4 + mask_hi;
    let x_base = u32::from(source_x & !7) * 4 + u32::from((source_x >> 1) & 2);

    (y_base + ((x_base + char_base) & mask_lo)) & !1
}

#[cfg(test)]
mod cache_equivalence_tests {
    use super::*;
    use crate::{GbaPpuController, GbaPpuScanlineWorkspace};
    use emulation_gba_memory::GbaMemoryMap;

    const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;

    #[test]
    fn cached_object_resolution_matches_uncached_resolution_across_a_prepared_scanline() {
        let mut ppu_controller = GbaPpuController::new();
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .with_io_register_bank_mut(|register_bank| {
                ppu_controller.write_display_control(register_bank, 0x1040)?;
                ppu_controller.write_mosaic_control(register_bank, 0x3300)?;
                ppu_controller.step(register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 3)?;
                Ok(())
            })
            .unwrap();

        write_object_attributes(&mut memory_map, 0, 0x1000, 0x0018, 0x1000);
        write_object_attributes(&mut memory_map, 1, 0x1400, 0x101C, 0x2001);
        write_object_attributes(&mut memory_map, 2, 0x0001, 0x001A, 0x0002);
        write_object_attributes(&mut memory_map, 3, 0x0800, 0x0020, 0x0003);
        write_object_attributes(&mut memory_map, 4, 0x0300, 0x0024, 0x0004);

        memory_map.write_palette_entry(257, 0x001F).unwrap();
        memory_map.write_palette_entry(273, 0x03E0).unwrap();
        memory_map.write_palette_entry(289, 0x7C00).unwrap();
        memory_map.write_palette_entry(305, 0x4210).unwrap();

        memory_map
            .write_video_ram_halfword(0x0001_0000, 0x1111)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0004, 0x2222)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0020, 0x0003)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0024, 0x0003)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0040, 0x4444)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0044, 0x4444)
            .unwrap();

        let (scanline_preparation, visibility) = memory_map
            .with_io_register_bank(|register_bank| {
                let scanline_preparation = ppu_controller.prepare_scanline(register_bank)?;
                Ok::<_, DolrusError>((scanline_preparation, scanline_preparation.resolve_visibility()))
            })
            .unwrap();
        let object_cache = scanline_preparation.resolve_object_cache(&memory_map).unwrap();

        for pixel in 0..GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            let cached = scanline_preparation
                .resolve_object_pixel_from_visibility_with_cache(&memory_map, visibility, &object_cache, pixel)
                .unwrap();
            let uncached = resolve_object_pixel_from_visibility_uncached(scanline_preparation, &memory_map, visibility, pixel).unwrap();

            assert_eq!(cached, uncached, "cached object resolution diverged at pixel {pixel}");
        }
    }

    #[test]
    fn fast_object_cache_matches_full_attribute_load_cache_behavior() {
        let mut ppu_controller = GbaPpuController::new();
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .with_io_register_bank_mut(|register_bank| {
                ppu_controller.write_display_control(register_bank, 0x1040)?;
                ppu_controller.write_mosaic_control(register_bank, 0x3300)?;
                ppu_controller.step(register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 3)?;
                Ok(())
            })
            .unwrap();

        write_object_attributes(&mut memory_map, 0, 0x1000, 0x0018, 0x1000);
        write_object_attributes(&mut memory_map, 1, 0x1400, 0x101C, 0x2001);
        write_object_attributes(&mut memory_map, 2, 0x0001, 0x001A, 0x0002);
        write_object_attributes(&mut memory_map, 3, 0x0800, 0x0020, 0x0003);
        write_object_attributes(&mut memory_map, 4, 0x0300, 0x0024, 0x0004);
        write_object_attributes(&mut memory_map, 5, 0x0001, 0x01F8, 0x0005);
        write_object_attributes(&mut memory_map, 6, 0x0001, 0x0070, 0x0006);
        write_object_attributes(&mut memory_map, 7, 0x0001, 0x01F0, 0x0007);

        let scanline_preparation = memory_map
            .with_io_register_bank(|register_bank| ppu_controller.prepare_scanline(register_bank))
            .unwrap();
        let fast_object_cache = scanline_preparation.resolve_object_cache(&memory_map).unwrap();
        let full_load_object_cache = resolve_object_cache_via_full_attribute_load(scanline_preparation, &memory_map).unwrap();
        let visibility = scanline_preparation.resolve_visibility();

        for pixel in 0..GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            let fast = scanline_preparation
                .resolve_object_pixel_from_visibility_with_cache(&memory_map, visibility, &fast_object_cache, pixel)
                .unwrap();
            let full_load = scanline_preparation
                .resolve_object_pixel_from_visibility_with_cache(&memory_map, visibility, &full_load_object_cache, pixel)
                .unwrap();

            assert_eq!(fast, full_load, "fast object cache diverged from the full-load cache at pixel {pixel}");
        }
    }

    #[test]
    fn staged_frontmost_object_row_matches_cached_per_pixel_resolution_across_a_prepared_scanline() {
        let mut ppu_controller = GbaPpuController::new();
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .with_io_register_bank_mut(|register_bank| {
                ppu_controller.write_display_control(register_bank, 0x3040)?;
                ppu_controller.write_window_bounds(
                    register_bank,
                    emulation_gba_io::GbaWindowId::Window0,
                    emulation_gba_io::GbaWindowAxis::Horizontal,
                    0x1020,
                )?;
                ppu_controller.write_window_bounds(
                    register_bank,
                    emulation_gba_io::GbaWindowId::Window0,
                    emulation_gba_io::GbaWindowAxis::Vertical,
                    0x00A0,
                )?;
                ppu_controller.write_window_control_register(register_bank, emulation_gba_io::GBA_IO_REGISTER_WININ_OFFSET, 0x0000)?;
                ppu_controller.write_window_control_register(register_bank, emulation_gba_io::GBA_IO_REGISTER_WINOUT_OFFSET, 0x0010)?;
                ppu_controller.write_mosaic_control(register_bank, 0x3300)?;
                ppu_controller.step(register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 3)?;
                Ok(())
            })
            .unwrap();

        write_object_attributes(&mut memory_map, 0, 0x1000, 0x0005, 0x0000);
        write_object_attributes(&mut memory_map, 1, 0x0000, 0x0018, 0x1400);
        write_object_attributes(&mut memory_map, 2, 0x0000, 0x0018, 0x2001);
        memory_map.write_palette_entry(262, 0x56B5).unwrap();
        memory_map.write_palette_entry(275, 0x001F).unwrap();
        memory_map.write_palette_entry(289, 0x4210).unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0000, 0x0006)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0002, 0x0007)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0020, 0x0030)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0040, 0x0040)
            .unwrap();

        let (scanline_preparation, visibility) = memory_map
            .with_io_register_bank(|register_bank| {
                let scanline_preparation = ppu_controller.prepare_scanline(register_bank)?;
                Ok::<_, DolrusError>((scanline_preparation, scanline_preparation.resolve_visibility()))
            })
            .unwrap();
        let object_cache = scanline_preparation.resolve_object_cache(&memory_map).unwrap();
        let mut workspace = GbaPpuScanlineWorkspace::new();

        scanline_preparation
            .build_frontmost_object_row_with_cache(&memory_map, visibility, &object_cache, &mut workspace)
            .unwrap();

        for pixel in 0..GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            let staged = workspace.frontmost_object_pixel(pixel);
            let cached = scanline_preparation
                .resolve_object_pixel_from_visibility_with_cache(&memory_map, visibility, &object_cache, pixel)
                .unwrap();

            assert_eq!(staged, cached, "staged object row diverged at pixel {pixel}");
        }
    }

    #[test]
    fn staged_frontmost_object_row_cache_invalidates_between_workspace_uses() {
        let ppu_controller = GbaPpuController::new();
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .with_io_register_bank_mut(|register_bank| {
                ppu_controller.write_display_control(register_bank, 0x1040)?;
                Ok(())
            })
            .unwrap();

        write_object_attributes(&mut memory_map, 0, 0x1000, 0x0005, 0x0000);
        memory_map.write_palette_entry(262, 0x001F).unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0000, 0x0006)
            .unwrap();

        let (scanline_preparation, visibility) = memory_map
            .with_io_register_bank(|register_bank| {
                let scanline_preparation = ppu_controller.prepare_scanline(register_bank)?;
                Ok::<_, DolrusError>((scanline_preparation, scanline_preparation.resolve_visibility()))
            })
            .unwrap();
        let object_cache = scanline_preparation
            .resolve_object_cache_for_visibility(&memory_map, visibility)
            .unwrap();
        let mut workspace = GbaPpuScanlineWorkspace::new();

        scanline_preparation
            .build_frontmost_object_row_with_cache(&memory_map, visibility, &object_cache, &mut workspace)
            .unwrap();
        assert_eq!(workspace.frontmost_object_color(5), Some(GbaPpuColor::new(0x001F)));

        memory_map.write_palette_entry(262, 0x03E0).unwrap();
        workspace.clear_frontmost_object_row();
        scanline_preparation
            .build_frontmost_object_row_with_cache(&memory_map, visibility, &object_cache, &mut workspace)
            .unwrap();

        assert_eq!(workspace.frontmost_object_color(5), Some(GbaPpuColor::new(0x03E0)));
    }

    #[test]
    fn shared_object_row_cache_matches_fresh_cached_resolution_across_a_prepared_scanline() {
        let mut ppu_controller = GbaPpuController::new();
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .with_io_register_bank_mut(|register_bank| {
                ppu_controller.write_display_control(register_bank, 0x3040)?;
                ppu_controller.write_blend_control(register_bank, 0x0090)?;
                ppu_controller.write_brightness_coefficient(register_bank, 0x0008)?;
                ppu_controller.write_window_bounds(
                    register_bank,
                    emulation_gba_io::GbaWindowId::Window0,
                    emulation_gba_io::GbaWindowAxis::Horizontal,
                    0x1020,
                )?;
                ppu_controller.write_window_bounds(
                    register_bank,
                    emulation_gba_io::GbaWindowId::Window0,
                    emulation_gba_io::GbaWindowAxis::Vertical,
                    0x00A0,
                )?;
                ppu_controller.write_window_control_register(register_bank, emulation_gba_io::GBA_IO_REGISTER_WININ_OFFSET, 0x0010)?;
                ppu_controller.write_window_control_register(register_bank, emulation_gba_io::GBA_IO_REGISTER_WINOUT_OFFSET, 0x0000)?;
                ppu_controller.write_mosaic_control(register_bank, 0x3300)?;
                ppu_controller.step(register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 3)?;
                Ok(())
            })
            .unwrap();

        write_object_attributes(&mut memory_map, 0, 0x1000, 0x0005, 0x0000);
        write_object_attributes(&mut memory_map, 1, 0x2400, 0x0018, 0x0001);
        write_object_attributes(&mut memory_map, 2, 0x2000, 0x1028, 0x0002);
        memory_map.write_palette_entry(262, 0x56B5).unwrap();
        memory_map.write_palette_entry(265, 0x001F).unwrap();
        memory_map.write_palette_entry(271, 0x4210).unwrap();
        for palette_index in 1..=8usize {
            memory_map
                .write_palette_entry(256 + palette_index, 0x0300 + palette_index as u16)
                .unwrap();
        }
        memory_map
            .write_video_ram_halfword(0x0001_0000, 0x0006)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0020, 0x0900)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0040, 0x4321)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0042, 0x8765)
            .unwrap();

        let (scanline_preparation, visibility) = memory_map
            .with_io_register_bank(|register_bank| {
                let scanline_preparation = ppu_controller.prepare_scanline(register_bank)?;
                Ok::<_, DolrusError>((scanline_preparation, scanline_preparation.resolve_visibility()))
            })
            .unwrap();
        let object_cache = scanline_preparation
            .resolve_object_cache_for_visibility(&memory_map, visibility)
            .unwrap();
        let mut object_row_cache = GbaPpuScanlineObjectRowCache::new();

        for pixel in 0..GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            let fresh = scanline_preparation
                .resolve_object_pixel_from_visibility_with_cache(&memory_map, visibility, &object_cache, pixel)
                .unwrap();
            let reused = scanline_preparation
                .resolve_object_pixel_from_visibility_with_row_cache(&memory_map, visibility, &object_cache, &mut object_row_cache, pixel)
                .unwrap();

            assert_eq!(fresh, reused, "shared object row cache diverged at pixel {pixel}");
        }
    }

    #[test]
    fn object_cache_orders_visible_objects_by_priority_then_object_index() {
        let mut ppu_controller = GbaPpuController::new();
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .with_io_register_bank_mut(|register_bank| {
                ppu_controller.write_display_control(register_bank, 0x1040)?;
                ppu_controller.step(register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 9)?;
                Ok(())
            })
            .unwrap();

        write_object_attributes(&mut memory_map, 0, 0x0009, 0x0000, 0x0800);
        write_object_attributes(&mut memory_map, 1, 0x0009, 0x0008, 0x0000);
        write_object_attributes(&mut memory_map, 2, 0x0009, 0x0010, 0x0800);
        write_object_attributes(&mut memory_map, 3, 0x0009, 0x0018, 0x0400);

        let scanline_preparation = memory_map
            .with_io_register_bank(|register_bank| ppu_controller.prepare_scanline(register_bank))
            .unwrap();
        let object_cache = scanline_preparation.resolve_object_cache(&memory_map).unwrap();
        let ordered_objects = object_cache.objects();

        assert_eq!(ordered_objects.len(), 4);
        assert_eq!(ordered_objects[0].priority, 0);
        assert_eq!(ordered_objects[0].object_index, 1);
        assert_eq!(ordered_objects[1].priority, 1);
        assert_eq!(ordered_objects[1].object_index, 3);
        assert_eq!(ordered_objects[2].priority, 2);
        assert_eq!(ordered_objects[2].object_index, 0);
        assert_eq!(ordered_objects[3].priority, 2);
        assert_eq!(ordered_objects[3].object_index, 2);
    }

    #[test]
    fn object_cache_for_visibility_is_empty_when_scanline_windows_hide_objects_everywhere() {
        let ppu_controller = GbaPpuController::new();
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .with_io_register_bank_mut(|register_bank| {
                ppu_controller.write_display_control(register_bank, 0x2040)?;
                ppu_controller.write_window_control_register(register_bank, emulation_gba_io::GBA_IO_REGISTER_WINOUT_OFFSET, 0x0000)?;
                Ok(())
            })
            .unwrap();

        write_object_attributes(&mut memory_map, 0, 0x0000, 0x0000, 0x0000);
        write_object_attributes(&mut memory_map, 1, 0x0000, 0x0008, 0x0400);

        let (scanline_preparation, visibility) = memory_map
            .with_io_register_bank(|register_bank| {
                let scanline_preparation = ppu_controller.prepare_scanline(register_bank)?;
                Ok::<_, DolrusError>((scanline_preparation, scanline_preparation.resolve_visibility()))
            })
            .unwrap();
        let object_cache = scanline_preparation
            .resolve_object_cache_for_visibility(&memory_map, visibility)
            .unwrap();

        assert!(!visibility.any_objects_visible());
        assert!(object_cache.objects().is_empty());
    }

    #[test]
    fn visibility_aware_object_cache_matches_full_cache_behavior_when_windows_hide_objects_outside_a_small_span() {
        let mut ppu_controller = GbaPpuController::new();
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .with_io_register_bank_mut(|register_bank| {
                ppu_controller.write_display_control(register_bank, 0x3040)?;
                ppu_controller.write_window_bounds(
                    register_bank,
                    emulation_gba_io::GbaWindowId::Window0,
                    emulation_gba_io::GbaWindowAxis::Horizontal,
                    0x2840,
                )?;
                ppu_controller.write_window_bounds(
                    register_bank,
                    emulation_gba_io::GbaWindowId::Window0,
                    emulation_gba_io::GbaWindowAxis::Vertical,
                    0x00A0,
                )?;
                ppu_controller.write_window_control_register(register_bank, emulation_gba_io::GBA_IO_REGISTER_WININ_OFFSET, 0x0010)?;
                ppu_controller.write_window_control_register(register_bank, emulation_gba_io::GBA_IO_REGISTER_WINOUT_OFFSET, 0x0000)?;
                ppu_controller.step(register_bank, GBA_PPU_SCANLINE_CYCLE_COUNT * 3)?;
                Ok(())
            })
            .unwrap();

        write_object_attributes(&mut memory_map, 0, 0x0001, 0x0010, 0x0000);
        write_object_attributes(&mut memory_map, 1, 0x0001, 0x0030, 0x0400);
        write_object_attributes(&mut memory_map, 2, 0x0001, 0x0050, 0x0800);
        memory_map.write_palette_entry(257, 0x001F).unwrap();
        memory_map.write_palette_entry(273, 0x03E0).unwrap();
        memory_map.write_palette_entry(289, 0x7C00).unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0000, 0x1111)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0020, 0x2222)
            .unwrap();
        memory_map
            .write_video_ram_halfword(0x0001_0040, 0x3333)
            .unwrap();

        let (scanline_preparation, visibility) = memory_map
            .with_io_register_bank(|register_bank| {
                let scanline_preparation = ppu_controller.prepare_scanline(register_bank)?;
                Ok::<_, DolrusError>((scanline_preparation, scanline_preparation.resolve_visibility()))
            })
            .unwrap();
        let visibility_aware_cache = scanline_preparation
            .resolve_object_cache_for_visibility(&memory_map, visibility)
            .unwrap();
        let full_load_cache = resolve_object_cache_via_full_attribute_load(scanline_preparation, &memory_map).unwrap();

        for pixel in 0..GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            let visibility_aware = scanline_preparation
                .resolve_object_pixel_from_visibility_with_cache(&memory_map, visibility, &visibility_aware_cache, pixel)
                .unwrap();
            let full_load = scanline_preparation
                .resolve_object_pixel_from_visibility_with_cache(&memory_map, visibility, &full_load_cache, pixel)
                .unwrap();

            assert_eq!(
                visibility_aware, full_load,
                "visibility-aware object cache diverged from the full-load cache at pixel {pixel}"
            );
        }
    }

    fn resolve_object_pixel_from_visibility_uncached(
        scanline_preparation: GbaPpuScanlinePreparation,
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
            && matches!(scanline_preparation.blend_control().effect(), GbaBlendEffect::Brighten | GbaBlendEffect::Darken);
        let mut frontmost_object_pixel = None;

        for object_index in 0..GBA_PPU_OBJECT_COUNT as u8 {
            let object_attributes = GbaPpuObjectAttributes::load(memory_map, object_index)?;
            let Some(object_pixel) =
                resolve_object_pixel_from_attributes_uncached(scanline_preparation, memory_map, object_attributes, object_index, pixel, uses_variant_color)?
            else {
                continue;
            };

            if object_pixel_is_frontmost_uncached(object_pixel, frontmost_object_pixel) {
                frontmost_object_pixel = Some(object_pixel);
            }
        }

        Ok(frontmost_object_pixel)
    }

    fn resolve_object_cache_via_full_attribute_load(
        scanline_preparation: GbaPpuScanlinePreparation,
        memory_map: &GbaMemoryMap,
    ) -> Result<GbaPpuScanlineObjectCache, DolrusError> {
        let mut priority_buckets = [[GbaPpuCachedObject::empty(); GBA_PPU_OBJECT_COUNT]; GBA_PPU_OBJECT_PRIORITY_COUNT];
        let mut priority_bucket_counts = [0usize; GBA_PPU_OBJECT_PRIORITY_COUNT];

        for object_index in 0..GBA_PPU_OBJECT_COUNT as u8 {
            let object_attributes = GbaPpuObjectAttributes::load(memory_map, object_index)?;
            let Some(cached_object) = cache_object_for_scanline(scanline_preparation, object_attributes, object_index) else {
                continue;
            };

            let priority_index = usize::from(cached_object.priority);
            let bucket_count = priority_bucket_counts[priority_index];
            priority_buckets[priority_index][bucket_count] = cached_object;
            priority_bucket_counts[priority_index] += 1;
        }

        let mut object_cache = GbaPpuScanlineObjectCache::new();
        for priority_index in 0..GBA_PPU_OBJECT_PRIORITY_COUNT {
            for bucket_index in 0..priority_bucket_counts[priority_index] {
                object_cache.push(priority_buckets[priority_index][bucket_index]);
            }
        }

        Ok(object_cache)
    }

    fn resolve_object_pixel_from_attributes_uncached(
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
        let source_x = object_source_x_uncached(scanline_preparation, object_attributes, pixel, relative_x, width);
        let source_y = object_source_y(scanline_preparation, object_attributes, relative_y, height);
        let Some(base_color) = object_source_color_uncached(memory_map, scanline_preparation, object_attributes, source_x, source_y, width)? else {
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

    fn object_source_x_uncached(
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

    fn object_source_color_uncached(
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

        let tile_row_halfword_offset = object_tile_row_halfword_offset_uncached(scanline_preparation, object_attributes, source_x, source_y, width);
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

    fn object_tile_row_halfword_offset_uncached(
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

    const fn object_pixel_is_frontmost_uncached(
        candidate: GbaPpuObjectPixel,
        existing: Option<GbaPpuObjectPixel>,
    ) -> bool {
        let Some(existing) = existing else {
            return true;
        };

        (((candidate.priority as u16) << 8) | candidate.object_index as u16) < (((existing.priority as u16) << 8) | existing.object_index as u16)
    }

    fn write_object_attributes(
        memory_map: &mut GbaMemoryMap,
        object_index: u8,
        attribute_0: u16,
        attribute_1: u16,
        attribute_2: u16,
    ) {
        let object_byte_offset = u32::from(object_index) * 8;

        memory_map
            .write_object_attribute_halfword(object_byte_offset, attribute_0)
            .unwrap();
        memory_map
            .write_object_attribute_halfword(object_byte_offset + 2, attribute_1)
            .unwrap();
        memory_map
            .write_object_attribute_halfword(object_byte_offset + 4, attribute_2)
            .unwrap();
    }
}
