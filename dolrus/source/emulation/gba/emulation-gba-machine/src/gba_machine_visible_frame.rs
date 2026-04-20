use common_errors::DolrusError;
use emulation_gba_ppu::{GbaPpuColor, GbaPpuScanlineOutput};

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
        self.captured_scanlines
            .get(scanline as usize)
            .copied()
            .unwrap_or(false)
    }

    pub fn color(
        &self,
        scanline: u16,
        pixel: u16,
    ) -> Option<GbaPpuColor> {
        if !self.scanline_captured(scanline) {
            return None;
        }

        self.pixels
            .get(scanline as usize)
            .and_then(|scanline_pixels| scanline_pixels.get(pixel as usize))
            .copied()
    }

    #[inline(always)]
    pub fn scanline_colors(
        &self,
        scanline: u16,
    ) -> Option<&[GbaPpuColor; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]> {
        if !self.scanline_captured(scanline) {
            return None;
        }

        self.pixels.get(scanline as usize)
    }

    pub(crate) fn clear(&mut self) {
        // Scanline visibility gates all reads, so the next frame only needs the capture markers reset.
        self.captured_scanlines = [false; GBA_VISIBLE_SCANLINE_COUNT];
        self.captured_scanline_count = 0;
    }

    pub(crate) fn capture_scanline_output(
        &mut self,
        scanline_output: GbaPpuScanlineOutput,
    ) -> Result<(), DolrusError> {
        let scanline = scanline_output.scanline();
        let Some(scanline_pixels) = self.pixels.get_mut(scanline as usize) else {
            return Err(DolrusError::new(format!(
                "gba machine visible frame cannot capture non-visible scanline {scanline}"
            )));
        };

        for pixel in 0..GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16 {
            let color = scanline_output.color(pixel).ok_or_else(|| {
                DolrusError::new(format!(
                    "gba machine visible frame capture expected a color for scanline {scanline} pixel {pixel} in display mode {}",
                    scanline_output.display_mode()
                ))
            })?;
            scanline_pixels[pixel as usize] = color;
        }

        let scanline_captured = &mut self.captured_scanlines[scanline as usize];
        if !*scanline_captured {
            *scanline_captured = true;
            self.captured_scanline_count += 1;
        }

        Ok(())
    }
}
