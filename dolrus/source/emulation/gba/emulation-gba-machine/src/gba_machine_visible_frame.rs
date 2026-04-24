use common_errors::DolrusError;
use common_types::ScratchVec;
use emulation_gba_ppu::{GbaPpuBitmapColorRun, GbaPpuColor};

const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const GBA_VISIBLE_SCANLINE_COUNT: usize = 160;
const GBA_CLEAR_VISIBLE_FRAME_COLOR: GbaPpuColor = GbaPpuColor::new(0);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaMachineVisibleFrame {
    pixels: [[GbaPpuColor; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]; GBA_VISIBLE_SCANLINE_COUNT],
    bitmap_scanline_runs: Vec<ScratchVec<GbaPpuBitmapColorRun>>,
    captured_scanlines: [bool; GBA_VISIBLE_SCANLINE_COUNT],
    captured_scanlines_use_bitmap_runs: [bool; GBA_VISIBLE_SCANLINE_COUNT],
    captured_scanline_count: u16,
}

impl Default for GbaMachineVisibleFrame {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaMachineVisibleFrame {
    pub const VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
    pub const VISIBLE_SCANLINE_COUNT: usize = GBA_VISIBLE_SCANLINE_COUNT;

    pub fn new() -> Self {
        Self {
            pixels: [[GBA_CLEAR_VISIBLE_FRAME_COLOR; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]; GBA_VISIBLE_SCANLINE_COUNT],
            bitmap_scanline_runs: std::iter::repeat_with(ScratchVec::new)
                .take(GBA_VISIBLE_SCANLINE_COUNT)
                .collect(),
            captured_scanlines: [false; GBA_VISIBLE_SCANLINE_COUNT],
            captured_scanlines_use_bitmap_runs: [false; GBA_VISIBLE_SCANLINE_COUNT],
            captured_scanline_count: 0,
        }
    }

    #[inline(always)]
    pub const fn captured_scanline_count(&self) -> u16 {
        self.captured_scanline_count
    }

    #[inline(always)]
    pub fn scanline_captured(
        &self,
        scanline: u16,
    ) -> bool {
        let scanline_index = usize::from(scanline);
        scanline_index < GBA_VISIBLE_SCANLINE_COUNT && self.captured_scanlines[scanline_index]
    }

    pub fn color(
        &self,
        scanline: u16,
        pixel: u16,
    ) -> Option<GbaPpuColor> {
        let scanline_index = usize::from(scanline);
        let pixel_index = usize::from(pixel);
        if scanline_index >= GBA_VISIBLE_SCANLINE_COUNT || pixel_index >= GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT || !self.captured_scanlines[scanline_index] {
            return None;
        }

        Some(self.pixels[scanline_index][pixel_index])
    }

    #[inline(always)]
    pub fn scanline_colors(
        &self,
        scanline: u16,
    ) -> Option<&[GbaPpuColor; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]> {
        let scanline_index = usize::from(scanline);
        if scanline_index >= GBA_VISIBLE_SCANLINE_COUNT || !self.captured_scanlines[scanline_index] {
            return None;
        }

        Some(&self.pixels[scanline_index])
    }

    #[inline(always)]
    pub fn captured_scanline_colors(
        &self,
        scanline_index: usize,
    ) -> &[GbaPpuColor; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT] {
        debug_assert!(scanline_index < GBA_VISIBLE_SCANLINE_COUNT);
        debug_assert!(self.captured_scanlines[scanline_index]);
        &self.pixels[scanline_index]
    }

    #[inline(always)]
    pub fn scanline_bitmap_color_runs(
        &self,
        scanline: u16,
    ) -> Option<&[GbaPpuBitmapColorRun]> {
        let scanline_index = usize::from(scanline);
        if scanline_index >= GBA_VISIBLE_SCANLINE_COUNT || !self.captured_scanlines[scanline_index] || !self.captured_scanlines_use_bitmap_runs[scanline_index]
        {
            return None;
        }

        Some(self.bitmap_scanline_runs[scanline_index].as_slice())
    }

    #[inline(always)]
    pub fn captured_scanline_bitmap_color_runs(
        &self,
        scanline_index: usize,
    ) -> Option<&[GbaPpuBitmapColorRun]> {
        if scanline_index >= GBA_VISIBLE_SCANLINE_COUNT || !self.captured_scanlines[scanline_index] || !self.captured_scanlines_use_bitmap_runs[scanline_index]
        {
            return None;
        }

        Some(self.bitmap_scanline_runs[scanline_index].as_slice())
    }

    pub(crate) fn clear(&mut self) {
        // Scanline visibility gates all reads, so the next frame only needs the capture markers reset.
        self.captured_scanlines = [false; GBA_VISIBLE_SCANLINE_COUNT];
        self.captured_scanlines_use_bitmap_runs = [false; GBA_VISIBLE_SCANLINE_COUNT];
        self.captured_scanline_count = 0;
        for bitmap_scanline_runs in &mut self.bitmap_scanline_runs {
            bitmap_scanline_runs.reset();
        }
    }

    pub(crate) fn scanline_pixels_mut(
        &mut self,
        scanline: u16,
    ) -> Result<&mut [GbaPpuColor; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT], DolrusError> {
        self.pixels
            .get_mut(scanline as usize)
            .ok_or_else(|| DolrusError::new(format!("gba machine visible frame cannot capture non-visible scanline {scanline}")))
    }

    pub(crate) fn scanline_capture_buffers_mut(
        &mut self,
        scanline: u16,
    ) -> Result<(&mut [GbaPpuColor; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT], &mut ScratchVec<GbaPpuBitmapColorRun>), DolrusError> {
        let scanline_index = scanline as usize;
        let Some(scanline_pixels) = self.pixels.get_mut(scanline_index) else {
            return Err(DolrusError::new(format!(
                "gba machine visible frame cannot capture non-visible scanline {scanline}"
            )));
        };
        let Some(scanline_bitmap_runs) = self.bitmap_scanline_runs.get_mut(scanline_index) else {
            return Err(DolrusError::new(format!(
                "gba machine visible frame cannot capture bitmap runs for non-visible scanline {scanline}"
            )));
        };

        Ok((scanline_pixels, scanline_bitmap_runs))
    }

    pub(crate) fn mark_scanline_captured(
        &mut self,
        scanline: u16,
        uses_bitmap_runs: bool,
    ) -> Result<(), DolrusError> {
        let scanline_index = scanline as usize;
        let Some(scanline_captured) = self.captured_scanlines.get_mut(scanline_index) else {
            return Err(DolrusError::new(format!(
                "gba machine visible frame cannot mark non-visible scanline {scanline} as captured"
            )));
        };

        self.captured_scanlines_use_bitmap_runs[scanline_index] = uses_bitmap_runs;
        if !*scanline_captured {
            *scanline_captured = true;
            self.captured_scanline_count += 1;
        }

        Ok(())
    }
}
