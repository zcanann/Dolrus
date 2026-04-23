use emulation_gba_io::{GBA_BACKGROUND_COUNT, GbaBackgroundId};

use crate::{GbaPpuColor, GbaPpuMode0ScanlineOutputPixel, GbaPpuTextBackgroundPixelCache};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const GBA_PPU_CLEAR_WORKSPACE_COLOR: GbaPpuColor = GbaPpuColor::new(0);

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaPpuScanlineWorkspace {
    final_colors: [GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    backdrop_colors: [GbaPpuColor; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    frontmost_background_ids: [Option<GbaBackgroundId>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    frontmost_object_indices: [Option<u8>; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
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
            frontmost_object_indices: [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            text_background_caches: [GbaPpuTextBackgroundPixelCache::new(); GBA_BACKGROUND_COUNT],
        }
    }

    pub(crate) fn clear(&mut self) {
        self.final_colors = [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.backdrop_colors = [GBA_PPU_CLEAR_WORKSPACE_COLOR; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.frontmost_background_ids = [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.frontmost_object_indices = [None; GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        self.text_background_caches = [GbaPpuTextBackgroundPixelCache::new(); GBA_BACKGROUND_COUNT];
    }

    pub(crate) fn text_background_caches_mut(&mut self) -> &mut [GbaPpuTextBackgroundPixelCache; GBA_BACKGROUND_COUNT] {
        &mut self.text_background_caches
    }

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
