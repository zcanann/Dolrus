use emulation_gba_io::{GBA_BACKGROUND_COUNT, GbaBackgroundId};
use emulation_gba_memory::GbaMemoryMap;

#[cfg(test)]
use crate::GbaPpuMode0ScanlineOutputPixel;
use crate::{
    GbaPpuColor, GbaPpuObjectMode, GbaPpuObjectPixel, GbaPpuResolvedObjectTileRow, GbaPpuResolvedTextTileRow, GbaPpuScanlineObjectCache,
    GbaPpuScanlineObjectRowCache, GbaPpuTextBackgroundPixel, GbaPpuTextBackgroundPixelCache,
};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT: usize = 256;
const GBA_PPU_CLEAR_WORKSPACE_COLOR: GbaPpuColor = GbaPpuColor::new(0);
const GBA_PPU_EMPTY_MODE_0_COMPOSITION_KIND: GbaPpuMode0CompositionKind = GbaPpuMode0CompositionKind::BackdropOnly;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaPpuMode0CompositionKind {
    BackdropOnly,
    FrontmostObject,
    FrontmostObjectAlpha,
    FrontmostBackground,
    FrontmostBackgroundAlpha,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaPpuScanlineWorkspace {
    final_colors: [GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    backdrop_colors: [GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    frontmost_background_ids: [Option<GbaBackgroundId>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    frontmost_background_colors: [GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    frontmost_object_indices: [Option<u8>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    mode_0_frontmost_object_is_frontmost: [bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    mode_0_frontmost_object_is_semi_transparent: [bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    mode_0_object_target_1_color_effect_enabled: [bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    mode_0_frontmost_candidate_priority: [Option<u8>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    mode_0_frontmost_candidate_target_1_color_effect_enabled: [bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    mode_0_object_alpha_target_2_background_ids: [Option<GbaBackgroundId>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    mode_0_object_alpha_target_2_background_colors: [GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    mode_0_object_alpha_uses_backdrop: [bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    mode_0_background_alpha_target_2_background_ids: [Option<GbaBackgroundId>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    mode_0_background_alpha_target_2_background_colors: [GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    mode_0_background_alpha_uses_backdrop: [bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    mode_0_composition_kinds: [GbaPpuMode0CompositionKind; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    background_palette_colors: [GbaPpuColor; GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT],
    bitmap_raw_colors: [u16; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    bitmap_palette_indices: [u8; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    bitmap_pixels_visible: [bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    object_cache: GbaPpuScanlineObjectCache,
    object_row: GbaPpuObjectRowBuffer,
    object_row_cache: GbaPpuScanlineObjectRowCache,
    text_background_rows: [GbaPpuTextBackgroundRowBuffer; GBA_BACKGROUND_COUNT],
    text_background_caches: [GbaPpuTextBackgroundPixelCache; GBA_BACKGROUND_COUNT],
}

impl Default for GbaPpuScanlineWorkspace {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaPpuScanlineWorkspace {
    pub(crate) const fn new() -> Self {
        Self {
            final_colors: [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            backdrop_colors: [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            frontmost_background_ids: [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            frontmost_background_colors: [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            frontmost_object_indices: [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            mode_0_frontmost_object_is_frontmost: [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            mode_0_frontmost_object_is_semi_transparent: [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            mode_0_object_target_1_color_effect_enabled: [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            mode_0_frontmost_candidate_priority: [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            mode_0_frontmost_candidate_target_1_color_effect_enabled: [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            mode_0_object_alpha_target_2_background_ids: [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            mode_0_object_alpha_target_2_background_colors: [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            mode_0_object_alpha_uses_backdrop: [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            mode_0_background_alpha_target_2_background_ids: [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            mode_0_background_alpha_target_2_background_colors: [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            mode_0_background_alpha_uses_backdrop: [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            mode_0_composition_kinds: [GBA_PPU_EMPTY_MODE_0_COMPOSITION_KIND; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            background_palette_colors: [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT],
            bitmap_raw_colors: [0; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            bitmap_palette_indices: [0; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            bitmap_pixels_visible: [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            object_cache: GbaPpuScanlineObjectCache::new(),
            object_row: GbaPpuObjectRowBuffer::new(),
            object_row_cache: GbaPpuScanlineObjectRowCache::new(),
            text_background_rows: [GbaPpuTextBackgroundRowBuffer::new(); GBA_BACKGROUND_COUNT],
            text_background_caches: [GbaPpuTextBackgroundPixelCache::new(); GBA_BACKGROUND_COUNT],
        }
    }

    pub(crate) fn clear(&mut self) {
        self.final_colors = [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.backdrop_colors = [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.frontmost_background_ids = [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.frontmost_background_colors = [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.frontmost_object_indices = [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.mode_0_frontmost_object_is_frontmost = [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.mode_0_frontmost_object_is_semi_transparent = [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.mode_0_object_target_1_color_effect_enabled = [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.mode_0_frontmost_candidate_priority = [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.mode_0_frontmost_candidate_target_1_color_effect_enabled = [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.mode_0_object_alpha_target_2_background_ids = [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.mode_0_object_alpha_target_2_background_colors = [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.mode_0_object_alpha_uses_backdrop = [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.mode_0_background_alpha_target_2_background_ids = [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.mode_0_background_alpha_target_2_background_colors = [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.mode_0_background_alpha_uses_backdrop = [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.mode_0_composition_kinds = [GBA_PPU_EMPTY_MODE_0_COMPOSITION_KIND; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.background_palette_colors = [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT];
        self.bitmap_raw_colors = [0; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.bitmap_palette_indices = [0; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.bitmap_pixels_visible = [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.object_cache.clear();
        self.object_row = GbaPpuObjectRowBuffer::new();
        self.text_background_rows = [GbaPpuTextBackgroundRowBuffer::new(); GBA_BACKGROUND_COUNT];
        self.text_background_caches = [GbaPpuTextBackgroundPixelCache::new(); GBA_BACKGROUND_COUNT];
    }

    pub(crate) fn load_background_palette_colors(
        &mut self,
        memory_map: &GbaMemoryMap,
    ) -> Result<(), common_errors::DolrusError> {
        let mut palette_entry_values = [0u16; GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT];
        memory_map.copy_palette_entries(0, &mut palette_entry_values)?;

        let mut palette_entry_index = 0;
        while palette_entry_index < GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT {
            self.background_palette_colors[palette_entry_index] = GbaPpuColor::new(palette_entry_values[palette_entry_index]);
            palette_entry_index += 1;
        }

        Ok(())
    }

    pub(crate) fn background_palette_colors(&self) -> &[GbaPpuColor; GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT] {
        &self.background_palette_colors
    }

    pub(crate) fn bitmap_raw_colors_mut(&mut self) -> &mut [u16; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT] {
        &mut self.bitmap_raw_colors
    }

    pub(crate) fn bitmap_palette_indices_mut(&mut self) -> &mut [u8; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT] {
        &mut self.bitmap_palette_indices
    }

    pub(crate) fn bitmap_palette_indices(&self) -> &[u8; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT] {
        &self.bitmap_palette_indices
    }

    pub(crate) fn clear_bitmap_pixels_visible(&mut self) {
        self.bitmap_pixels_visible = [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
    }

    pub(crate) fn bitmap_pixels_visible_mut(&mut self) -> &mut [bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT] {
        &mut self.bitmap_pixels_visible
    }

    pub(crate) fn bitmap_pixels_visible(&self) -> &[bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT] {
        &self.bitmap_pixels_visible
    }

    pub(crate) fn text_background_cache_and_palette_colors(
        &mut self,
        background_id: GbaBackgroundId,
    ) -> (&mut GbaPpuTextBackgroundPixelCache, &[GbaPpuColor; GBA_PPU_BACKGROUND_PALETTE_ENTRY_COUNT]) {
        (&mut self.text_background_caches[background_id.index()], &self.background_palette_colors)
    }

    pub(crate) fn record_text_background_pixel(
        &mut self,
        background_id: GbaBackgroundId,
        pixel: u16,
        background_pixel: Option<GbaPpuTextBackgroundPixel>,
    ) {
        self.text_background_rows[background_id.index()].record_pixel(pixel, background_pixel);
    }

    pub(crate) fn record_text_background_pixel_components(
        &mut self,
        background_id: GbaBackgroundId,
        pixel: u16,
        source_x: u16,
        source_y: u16,
        color: GbaPpuColor,
        uses_variant_color: bool,
    ) {
        self.text_background_rows[background_id.index()].record_pixel_components(pixel, source_x, source_y, color, uses_variant_color);
    }

    pub(crate) fn clear_text_background_pixel(
        &mut self,
        background_id: GbaBackgroundId,
        pixel: u16,
    ) {
        self.text_background_rows[background_id.index()].clear_pixel(pixel);
    }

    pub(crate) fn record_text_background_row_span(
        &mut self,
        background_id: GbaBackgroundId,
        start_pixel: u16,
        source_x_start: u16,
        source_y: u16,
        resolved_row: GbaPpuResolvedTextTileRow,
        source_local_x_start: usize,
        span_len: usize,
        uses_variant_color: bool,
    ) {
        self.text_background_rows[background_id.index()].record_row_span(
            start_pixel,
            source_x_start,
            source_y,
            resolved_row,
            source_local_x_start,
            span_len,
            uses_variant_color,
        );
    }

    pub(crate) fn text_background_pixel(
        &self,
        background_id: GbaBackgroundId,
        pixel: u16,
    ) -> Option<GbaPpuTextBackgroundPixel> {
        self.text_background_rows[background_id.index()].pixel(pixel)
    }

    pub(crate) fn text_background_color(
        &self,
        background_id: GbaBackgroundId,
        pixel: u16,
    ) -> Option<GbaPpuColor> {
        self.text_background_rows[background_id.index()].color(pixel)
    }

    pub(crate) fn has_text_background_pixel(
        &self,
        background_id: GbaBackgroundId,
        pixel: u16,
    ) -> bool {
        self.text_background_rows[background_id.index()].has_pixel(pixel)
    }

    pub(crate) fn has_frontmost_object_pixel(
        &self,
        pixel: u16,
    ) -> bool {
        self.object_row.has_pixel(pixel)
    }

    pub(crate) fn frontmost_object_span_is_fully_covered(
        &self,
        start_pixel: u16,
        end_pixel: u16,
    ) -> bool {
        self.object_row.span_is_fully_covered(start_pixel, end_pixel)
    }

    pub(crate) fn clear_frontmost_object_row(&mut self) {
        self.object_row = GbaPpuObjectRowBuffer::new();
    }

    pub(crate) fn begin_frontmost_object_row_cache(&mut self) {
        self.object_row_cache.begin_scanline();
    }

    pub(crate) fn object_cache_mut(&mut self) -> &mut GbaPpuScanlineObjectCache {
        &mut self.object_cache
    }

    pub(crate) fn frontmost_object_row_cache_mut(&mut self) -> &mut GbaPpuScanlineObjectRowCache {
        &mut self.object_row_cache
    }

    pub(crate) fn object_cache_and_row_cache_mut(&mut self) -> (&GbaPpuScanlineObjectCache, &mut GbaPpuScanlineObjectRowCache) {
        (&self.object_cache, &mut self.object_row_cache)
    }

    pub(crate) fn begin_object_and_text_background_caches(&mut self) {
        self.object_row_cache.begin_scanline();
        self.text_background_caches = [GbaPpuTextBackgroundPixelCache::new(); GBA_BACKGROUND_COUNT];
    }

    pub(crate) fn object_cache_and_text_background_caches_mut(
        &mut self
    ) -> (
        &GbaPpuScanlineObjectCache,
        &mut GbaPpuScanlineObjectRowCache,
        &mut [GbaPpuTextBackgroundPixelCache; GBA_BACKGROUND_COUNT],
    ) {
        (&self.object_cache, &mut self.object_row_cache, &mut self.text_background_caches)
    }

    pub(crate) fn record_frontmost_object_pixel(
        &mut self,
        pixel: u16,
        object_pixel: Option<GbaPpuObjectPixel>,
    ) {
        self.object_row.record_pixel(pixel, object_pixel);
    }

    pub(crate) fn record_frontmost_object_row_span(
        &mut self,
        start_pixel: u16,
        object_index: u8,
        priority: u8,
        mode: GbaPpuObjectMode,
        source_x_start: u16,
        source_y: u16,
        resolved_row: GbaPpuResolvedObjectTileRow,
        source_local_x_start: usize,
        span_len: usize,
        source_x_descending: bool,
        uses_variant_color: bool,
    ) {
        self.object_row.record_row_span(
            start_pixel,
            object_index,
            priority,
            mode,
            source_x_start,
            source_y,
            resolved_row,
            source_local_x_start,
            span_len,
            source_x_descending,
            uses_variant_color,
        );
    }

    pub(crate) fn frontmost_object_pixel(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuObjectPixel> {
        self.object_row.pixel(pixel)
    }

    pub(crate) fn frontmost_object_color(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuColor> {
        self.object_row.color(pixel)
    }

    pub(crate) fn frontmost_object_priority(
        &self,
        pixel: u16,
    ) -> Option<u8> {
        self.object_row.priority(pixel)
    }

    pub(crate) fn frontmost_object_mode(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuObjectMode> {
        self.object_row.mode(pixel)
    }

    pub(crate) fn frontmost_object_overlay_components(
        &self
    ) -> (
        &[bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
        &[u8; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
        &[GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    ) {
        self.object_row.overlay_components()
    }

    pub(crate) fn record_mode_0_backdrop_span(
        &mut self,
        start_pixel: u16,
        end_pixel: u16,
        backdrop_color: GbaPpuColor,
    ) {
        self.backdrop_colors[usize::from(start_pixel)..usize::from(end_pixel)].fill(backdrop_color);
    }

    pub(crate) fn mode_0_staged_backdrop_color(
        &self,
        pixel: u16,
    ) -> GbaPpuColor {
        self.backdrop_colors[pixel as usize]
    }

    pub(crate) fn record_mode_0_composition_state(
        &mut self,
        pixel: u16,
        frontmost_background_id: Option<GbaBackgroundId>,
        frontmost_background_color: Option<GbaPpuColor>,
        object_target_1_color_effect_enabled: bool,
        frontmost_candidate_priority: Option<u8>,
        frontmost_candidate_target_1_color_effect_enabled: bool,
        object_alpha_target_2_background_id: Option<GbaBackgroundId>,
        object_alpha_target_2_background_color: Option<GbaPpuColor>,
        object_alpha_uses_backdrop: bool,
        background_alpha_target_2_background_id: Option<GbaBackgroundId>,
        background_alpha_target_2_background_color: Option<GbaPpuColor>,
        background_alpha_uses_backdrop: bool,
    ) {
        let pixel_index = pixel as usize;
        self.frontmost_background_ids[pixel_index] = frontmost_background_id;
        self.frontmost_background_colors[pixel_index] = frontmost_background_color.unwrap_or(GBA_PPU_CLEAR_WORKSPACE_COLOR);
        self.mode_0_object_target_1_color_effect_enabled[pixel_index] = object_target_1_color_effect_enabled;
        self.mode_0_frontmost_candidate_priority[pixel_index] = frontmost_candidate_priority;
        self.mode_0_frontmost_candidate_target_1_color_effect_enabled[pixel_index] = frontmost_candidate_target_1_color_effect_enabled;
        self.mode_0_object_alpha_target_2_background_ids[pixel_index] = object_alpha_target_2_background_id;
        self.mode_0_object_alpha_target_2_background_colors[pixel_index] = object_alpha_target_2_background_color.unwrap_or(GBA_PPU_CLEAR_WORKSPACE_COLOR);
        self.mode_0_object_alpha_uses_backdrop[pixel_index] = object_alpha_uses_backdrop;
        self.mode_0_background_alpha_target_2_background_ids[pixel_index] = background_alpha_target_2_background_id;
        self.mode_0_background_alpha_target_2_background_colors[pixel_index] =
            background_alpha_target_2_background_color.unwrap_or(GBA_PPU_CLEAR_WORKSPACE_COLOR);
        self.mode_0_background_alpha_uses_backdrop[pixel_index] = background_alpha_uses_backdrop;
    }

    pub(crate) fn record_mode_0_frontmost_object_is_frontmost(
        &mut self,
        pixel: u16,
        frontmost_object_is_frontmost: bool,
    ) {
        self.mode_0_frontmost_object_is_frontmost[pixel as usize] = frontmost_object_is_frontmost;
    }

    pub(crate) fn record_mode_0_frontmost_object_is_semi_transparent(
        &mut self,
        pixel: u16,
        frontmost_object_is_semi_transparent: bool,
    ) {
        self.mode_0_frontmost_object_is_semi_transparent[pixel as usize] = frontmost_object_is_semi_transparent;
    }

    pub(crate) fn mode_0_frontmost_object_is_frontmost(
        &self,
        pixel: u16,
    ) -> bool {
        self.mode_0_frontmost_object_is_frontmost[pixel as usize]
    }

    pub(crate) fn mode_0_frontmost_object_is_semi_transparent(
        &self,
        pixel: u16,
    ) -> bool {
        self.mode_0_frontmost_object_is_semi_transparent[pixel as usize]
    }

    pub(crate) fn mode_0_staged_frontmost_background_id(
        &self,
        pixel: u16,
    ) -> Option<GbaBackgroundId> {
        self.frontmost_background_ids[pixel as usize]
    }

    pub(crate) fn mode_0_staged_frontmost_background_color(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuColor> {
        self.frontmost_background_ids[pixel as usize].map(|_| self.frontmost_background_colors[pixel as usize])
    }

    pub(crate) fn mode_0_object_target_1_color_effect_enabled(
        &self,
        pixel: u16,
    ) -> bool {
        self.mode_0_object_target_1_color_effect_enabled[pixel as usize]
    }

    pub(crate) fn mode_0_frontmost_candidate_priority(
        &self,
        pixel: u16,
    ) -> Option<u8> {
        self.mode_0_frontmost_candidate_priority[pixel as usize]
    }

    pub(crate) fn mode_0_frontmost_candidate_target_1_color_effect_enabled(
        &self,
        pixel: u16,
    ) -> bool {
        self.mode_0_frontmost_candidate_target_1_color_effect_enabled[pixel as usize]
    }

    pub(crate) fn mode_0_object_alpha_target_2_background_id(
        &self,
        pixel: u16,
    ) -> Option<GbaBackgroundId> {
        self.mode_0_object_alpha_target_2_background_ids[pixel as usize]
    }

    pub(crate) fn mode_0_object_alpha_target_2_background_color(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuColor> {
        self.mode_0_object_alpha_target_2_background_ids[pixel as usize].map(|_| self.mode_0_object_alpha_target_2_background_colors[pixel as usize])
    }

    pub(crate) fn mode_0_object_alpha_uses_backdrop(
        &self,
        pixel: u16,
    ) -> bool {
        self.mode_0_object_alpha_uses_backdrop[pixel as usize]
    }

    pub(crate) fn mode_0_background_alpha_target_2_background_id(
        &self,
        pixel: u16,
    ) -> Option<GbaBackgroundId> {
        self.mode_0_background_alpha_target_2_background_ids[pixel as usize]
    }

    pub(crate) fn mode_0_background_alpha_target_2_background_color(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuColor> {
        self.mode_0_background_alpha_target_2_background_ids[pixel as usize].map(|_| self.mode_0_background_alpha_target_2_background_colors[pixel as usize])
    }

    pub(crate) fn mode_0_background_alpha_uses_backdrop(
        &self,
        pixel: u16,
    ) -> bool {
        self.mode_0_background_alpha_uses_backdrop[pixel as usize]
    }

    pub(crate) fn record_mode_0_composition_kind(
        &mut self,
        pixel: u16,
        composition_kind: GbaPpuMode0CompositionKind,
    ) {
        self.mode_0_composition_kinds[pixel as usize] = composition_kind;
    }

    pub(crate) fn mode_0_composition_kind(
        &self,
        pixel: u16,
    ) -> GbaPpuMode0CompositionKind {
        self.mode_0_composition_kinds[pixel as usize]
    }

    #[cfg(test)]
    pub(crate) fn record_mode_0_pixel(
        &mut self,
        pixel: u16,
        resolved_pixel: GbaPpuMode0ScanlineOutputPixel,
    ) {
        let pixel_index = pixel as usize;
        self.final_colors[pixel_index] = resolved_pixel.color();
        self.backdrop_colors[pixel_index] = resolved_pixel.backdrop_color();
        self.frontmost_background_ids[pixel_index] = resolved_pixel
            .frontmost_background()
            .map(|background| background.background_id());
        self.frontmost_background_colors[pixel_index] = resolved_pixel
            .frontmost_background()
            .map(|background| background.color())
            .unwrap_or(GBA_PPU_CLEAR_WORKSPACE_COLOR);
        self.frontmost_object_indices[pixel_index] = resolved_pixel
            .frontmost_object()
            .map(|object| object.object_index());
    }

    #[cfg(test)]
    pub(crate) fn final_color(
        &self,
        pixel: u16,
    ) -> GbaPpuColor {
        self.final_colors[pixel as usize]
    }

    #[cfg(test)]
    pub(crate) fn backdrop_color(
        &self,
        pixel: u16,
    ) -> GbaPpuColor {
        self.backdrop_colors[pixel as usize]
    }

    #[cfg(test)]
    pub(crate) fn frontmost_background_id(
        &self,
        pixel: u16,
    ) -> Option<GbaBackgroundId> {
        self.frontmost_background_ids[pixel as usize]
    }

    #[cfg(test)]
    pub(crate) fn frontmost_object_index(
        &self,
        pixel: u16,
    ) -> Option<u8> {
        self.frontmost_object_indices[pixel as usize]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuTextBackgroundRowBuffer {
    visible_pixels: [bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    source_x: [u16; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    source_y: [u16; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    colors: [GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    uses_variant_color: [bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaPpuObjectRowBuffer {
    visible_pixels: [bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    object_indices: [u8; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    priorities: [u8; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    modes: [GbaPpuObjectMode; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    source_x: [u16; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    source_y: [u16; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    colors: [GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    uses_variant_color: [bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
}

impl GbaPpuObjectRowBuffer {
    const fn new() -> Self {
        Self {
            visible_pixels: [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            object_indices: [0; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            priorities: [0; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            modes: [GbaPpuObjectMode::Normal; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            source_x: [0; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            source_y: [0; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            colors: [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            uses_variant_color: [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
        }
    }

    fn has_pixel(
        &self,
        pixel: u16,
    ) -> bool {
        self.visible_pixels[pixel as usize]
    }

    fn span_is_fully_covered(
        &self,
        start_pixel: u16,
        end_pixel: u16,
    ) -> bool {
        let mut pixel_index = usize::from(start_pixel);
        let end_pixel_index = usize::from(end_pixel);
        while pixel_index < end_pixel_index {
            if !self.visible_pixels[pixel_index] {
                return false;
            }
            pixel_index += 1;
        }

        true
    }

    fn record_pixel(
        &mut self,
        pixel: u16,
        object_pixel: Option<GbaPpuObjectPixel>,
    ) {
        let pixel_index = pixel as usize;
        match object_pixel {
            Some(object_pixel) => {
                self.visible_pixels[pixel_index] = true;
                self.object_indices[pixel_index] = object_pixel.object_index();
                self.priorities[pixel_index] = object_pixel.priority();
                self.modes[pixel_index] = object_pixel.mode();
                self.source_x[pixel_index] = object_pixel.source_x();
                self.source_y[pixel_index] = object_pixel.source_y();
                self.colors[pixel_index] = object_pixel.color();
                self.uses_variant_color[pixel_index] = object_pixel.uses_variant_color();
            }
            None => {
                self.visible_pixels[pixel_index] = false;
                self.object_indices[pixel_index] = 0;
                self.priorities[pixel_index] = 0;
                self.modes[pixel_index] = GbaPpuObjectMode::Normal;
                self.source_x[pixel_index] = 0;
                self.source_y[pixel_index] = 0;
                self.colors[pixel_index] = GBA_PPU_CLEAR_WORKSPACE_COLOR;
                self.uses_variant_color[pixel_index] = false;
            }
        }
    }

    fn record_row_span(
        &mut self,
        start_pixel: u16,
        object_index: u8,
        priority: u8,
        mode: GbaPpuObjectMode,
        source_x_start: u16,
        source_y: u16,
        resolved_row: GbaPpuResolvedObjectTileRow,
        source_local_x_start: usize,
        span_len: usize,
        source_x_descending: bool,
        uses_variant_color: bool,
    ) {
        let colors_by_source_x = resolved_row.colors_by_source_x();

        for lane_index in 0..span_len {
            let pixel_index = usize::from(start_pixel) + lane_index;
            if self.visible_pixels[pixel_index] {
                continue;
            }

            let source_local_x = if source_x_descending {
                source_local_x_start - lane_index
            } else {
                source_local_x_start + lane_index
            };
            if !resolved_row.source_x_visible(source_local_x) {
                continue;
            }

            self.visible_pixels[pixel_index] = true;
            self.object_indices[pixel_index] = object_index;
            self.priorities[pixel_index] = priority;
            self.modes[pixel_index] = mode;
            self.source_x[pixel_index] = if source_x_descending {
                source_x_start - lane_index as u16
            } else {
                source_x_start + lane_index as u16
            };
            self.source_y[pixel_index] = source_y;
            self.colors[pixel_index] = colors_by_source_x[source_local_x];
            self.uses_variant_color[pixel_index] = uses_variant_color;
        }
    }

    fn pixel(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuObjectPixel> {
        let pixel_index = pixel as usize;
        if !self.visible_pixels[pixel_index] {
            return None;
        }

        Some(GbaPpuObjectPixel::new(
            self.object_indices[pixel_index],
            self.priorities[pixel_index],
            self.modes[pixel_index],
            self.source_x[pixel_index],
            self.source_y[pixel_index],
            self.colors[pixel_index],
            self.uses_variant_color[pixel_index],
        ))
    }

    fn color(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuColor> {
        let pixel_index = pixel as usize;
        if !self.visible_pixels[pixel_index] {
            return None;
        }

        Some(self.colors[pixel_index])
    }

    fn priority(
        &self,
        pixel: u16,
    ) -> Option<u8> {
        let pixel_index = pixel as usize;
        if !self.visible_pixels[pixel_index] {
            return None;
        }

        Some(self.priorities[pixel_index])
    }

    fn mode(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuObjectMode> {
        let pixel_index = pixel as usize;
        if !self.visible_pixels[pixel_index] {
            return None;
        }

        Some(self.modes[pixel_index])
    }

    fn overlay_components(
        &self
    ) -> (
        &[bool; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
        &[u8; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
        &[GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    ) {
        (&self.visible_pixels, &self.priorities, &self.colors)
    }
}

impl GbaPpuTextBackgroundRowBuffer {
    const fn new() -> Self {
        Self {
            visible_pixels: [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            source_x: [0; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            source_y: [0; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            colors: [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            uses_variant_color: [false; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
        }
    }

    fn record_pixel(
        &mut self,
        pixel: u16,
        background_pixel: Option<GbaPpuTextBackgroundPixel>,
    ) {
        let pixel_index = pixel as usize;
        match background_pixel {
            Some(background_pixel) => {
                self.visible_pixels[pixel_index] = true;
                self.source_x[pixel_index] = background_pixel.source_x();
                self.source_y[pixel_index] = background_pixel.source_y();
                self.colors[pixel_index] = background_pixel.color();
                self.uses_variant_color[pixel_index] = background_pixel.uses_variant_color();
            }
            None => {
                self.visible_pixels[pixel_index] = false;
                self.source_x[pixel_index] = 0;
                self.source_y[pixel_index] = 0;
                self.colors[pixel_index] = GBA_PPU_CLEAR_WORKSPACE_COLOR;
                self.uses_variant_color[pixel_index] = false;
            }
        }
    }

    fn record_pixel_components(
        &mut self,
        pixel: u16,
        source_x: u16,
        source_y: u16,
        color: GbaPpuColor,
        uses_variant_color: bool,
    ) {
        let pixel_index = pixel as usize;
        self.visible_pixels[pixel_index] = true;
        self.source_x[pixel_index] = source_x;
        self.source_y[pixel_index] = source_y;
        self.colors[pixel_index] = color;
        self.uses_variant_color[pixel_index] = uses_variant_color;
    }

    fn clear_pixel(
        &mut self,
        pixel: u16,
    ) {
        let pixel_index = pixel as usize;
        self.visible_pixels[pixel_index] = false;
        self.source_x[pixel_index] = 0;
        self.source_y[pixel_index] = 0;
        self.colors[pixel_index] = GBA_PPU_CLEAR_WORKSPACE_COLOR;
        self.uses_variant_color[pixel_index] = false;
    }

    fn record_row_span(
        &mut self,
        start_pixel: u16,
        source_x_start: u16,
        source_y: u16,
        resolved_row: GbaPpuResolvedTextTileRow,
        source_local_x_start: usize,
        span_len: usize,
        uses_variant_color: bool,
    ) {
        let end_pixel_index = usize::from(start_pixel) + span_len;
        let colors_by_source_x = resolved_row.colors_by_source_x();
        self.source_y[usize::from(start_pixel)..end_pixel_index].fill(source_y);

        for lane_index in 0..span_len {
            let pixel_index = usize::from(start_pixel) + lane_index;
            let source_local_x = source_local_x_start + lane_index;
            self.source_x[pixel_index] = source_x_start + lane_index as u16;
            self.visible_pixels[pixel_index] = resolved_row.source_x_visible(source_local_x);
            self.colors[pixel_index] = colors_by_source_x[source_local_x];
            self.uses_variant_color[pixel_index] = uses_variant_color;
        }
    }

    fn pixel(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuTextBackgroundPixel> {
        let pixel_index = pixel as usize;
        if !self.visible_pixels[pixel_index] {
            return None;
        }

        Some(GbaPpuTextBackgroundPixel::new(
            self.source_x[pixel_index],
            self.source_y[pixel_index],
            self.colors[pixel_index],
            self.uses_variant_color[pixel_index],
        ))
    }

    fn color(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuColor> {
        let pixel_index = pixel as usize;
        if !self.visible_pixels[pixel_index] {
            return None;
        }

        Some(self.colors[pixel_index])
    }

    fn has_pixel(
        &self,
        pixel: u16,
    ) -> bool {
        self.visible_pixels[pixel as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::GbaPpuScanlineWorkspace;
    use crate::{GbaPpuColor, GbaPpuController};
    use emulation_gba_io::GbaBackgroundId;
    use emulation_gba_memory::GbaMemoryMap;

    #[test]
    fn clear_resets_recorded_mode_0_row_state() {
        let ppu_controller = GbaPpuController::new();
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let mut workspace = GbaPpuScanlineWorkspace::new();

        memory_map
            .with_io_register_bank_mut(|register_bank| {
                ppu_controller.write_display_control(register_bank, 0x0100)?;
                ppu_controller.write_background_control(register_bank, GbaBackgroundId::Background0, 0x0400)?;
                Ok(())
            })
            .unwrap();
        memory_map.write_palette_entry(0, 0x4210).unwrap();
        memory_map.write_palette_entry(1, 0x001F).unwrap();
        memory_map.write_video_ram_halfword(0x2000, 0x0000).unwrap();
        memory_map.write_video_ram_halfword(0x0000, 0x0001).unwrap();

        let resolved_pixel = ppu_controller
            .resolve_mode_0_scanline_output(&memory_map)
            .unwrap()
            .unwrap()
            .pixel(0)
            .unwrap();

        workspace.record_mode_0_pixel(0, resolved_pixel);
        assert_eq!(workspace.final_color(0), GbaPpuColor::new(0x001F));
        assert_eq!(workspace.backdrop_color(0), GbaPpuColor::new(0x4210));
        assert_eq!(workspace.frontmost_background_id(0), Some(GbaBackgroundId::Background0));
        assert_eq!(workspace.frontmost_object_index(0), None);

        workspace.clear();

        assert_eq!(workspace.final_color(0), GbaPpuColor::new(0));
        assert_eq!(workspace.backdrop_color(0), GbaPpuColor::new(0));
        assert_eq!(workspace.frontmost_background_id(0), None);
        assert_eq!(workspace.frontmost_object_index(0), None);
    }
}
