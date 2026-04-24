use common_errors::DolrusError;
use emulation_gba_ppu::GbaPpuColor;

const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const GBA_VISIBLE_SCANLINE_COUNT: usize = 160;
const GBA_CLEAR_VISIBLE_FRAME_COLOR: GbaPpuColor = GbaPpuColor::new(0);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaMachineVisibleFrame {
    pixels: [[GbaPpuColor; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]; GBA_VISIBLE_SCANLINE_COUNT],
    captured_scanlines: [bool; GBA_VISIBLE_SCANLINE_COUNT],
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

    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            pixels: [[GBA_CLEAR_VISIBLE_FRAME_COLOR; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]; GBA_VISIBLE_SCANLINE_COUNT],
            captured_scanlines: [false; GBA_VISIBLE_SCANLINE_COUNT],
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

    pub(crate) fn clear(&mut self) {
        // Scanline visibility gates all reads, so the next frame only needs the capture markers reset.
        self.captured_scanlines = [false; GBA_VISIBLE_SCANLINE_COUNT];
        self.captured_scanline_count = 0;
    }

    pub(crate) fn scanline_pixels_mut(
        &mut self,
        scanline: u16,
    ) -> Result<&mut [GbaPpuColor; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT], DolrusError> {
        self.pixels
            .get_mut(scanline as usize)
            .ok_or_else(|| DolrusError::new(format!("gba machine visible frame cannot capture non-visible scanline {scanline}")))
    }

    pub(crate) fn mark_scanline_captured(
        &mut self,
        scanline: u16,
    ) -> Result<(), DolrusError> {
        let Some(scanline_captured) = self.captured_scanlines.get_mut(scanline as usize) else {
            return Err(DolrusError::new(format!(
                "gba machine visible frame cannot mark non-visible scanline {scanline} as captured"
            )));
        };

        if !*scanline_captured {
            *scanline_captured = true;
            self.captured_scanline_count += 1;
        }

        Ok(())
    }
}
