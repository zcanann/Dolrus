use common_errors::DolrusError;
use common_types::ScratchVec;
use emulation_gba_ppu::{GbaPpuBitmapColorRun, GbaPpuColor};

const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const GBA_VISIBLE_SCANLINE_COUNT: usize = 160;
const GBA_CLEAR_VISIBLE_FRAME_COLOR: GbaPpuColor = GbaPpuColor::new(0);
const GBA_FORCED_BLANK_VISIBLE_FRAME_COLOR: GbaPpuColor = GbaPpuColor::new(0x7FFF);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaMachineVisibleFrame {
    pixels: Box<[[GbaPpuColor; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]; GBA_VISIBLE_SCANLINE_COUNT]>,
    scanline_known_solid_colors: [Option<GbaPpuColor>; GBA_VISIBLE_SCANLINE_COUNT],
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
            pixels: Self::new_clear_pixels(),
            scanline_known_solid_colors: [Some(GBA_CLEAR_VISIBLE_FRAME_COLOR); GBA_VISIBLE_SCANLINE_COUNT],
            bitmap_scanline_runs: std::iter::repeat_with(ScratchVec::new)
                .take(GBA_VISIBLE_SCANLINE_COUNT)
                .collect(),
            captured_scanlines: [false; GBA_VISIBLE_SCANLINE_COUNT],
            captured_scanlines_use_bitmap_runs: [false; GBA_VISIBLE_SCANLINE_COUNT],
            captured_scanline_count: 0,
        }
    }

    fn new_clear_pixels() -> Box<[[GbaPpuColor; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]; GBA_VISIBLE_SCANLINE_COUNT]> {
        let rows = vec![[GBA_CLEAR_VISIBLE_FRAME_COLOR; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]; GBA_VISIBLE_SCANLINE_COUNT];
        rows.into_boxed_slice()
            .try_into()
            .unwrap_or_else(|_| unreachable!("visible frame pixel allocation uses the visible scanline count"))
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
    pub fn scanline_known_solid_color(
        &self,
        scanline: u16,
    ) -> Option<GbaPpuColor> {
        let scanline_index = usize::from(scanline);
        if scanline_index >= GBA_VISIBLE_SCANLINE_COUNT || !self.captured_scanlines[scanline_index] {
            return None;
        }

        self.scanline_known_solid_colors[scanline_index]
    }

    #[inline(always)]
    pub fn captured_scanline_known_solid_color(
        &self,
        scanline_index: usize,
    ) -> Option<GbaPpuColor> {
        if scanline_index >= GBA_VISIBLE_SCANLINE_COUNT || !self.captured_scanlines[scanline_index] {
            return None;
        }

        self.scanline_known_solid_colors[scanline_index]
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

    pub fn copy_from_frame(
        &mut self,
        source: &Self,
    ) {
        for scanline_index in 0..GBA_VISIBLE_SCANLINE_COUNT {
            let source_known_solid_color = source.scanline_known_solid_colors[scanline_index];
            match source_known_solid_color {
                Some(source_known_solid_color) if self.scanline_known_solid_colors[scanline_index] == Some(source_known_solid_color) => {}
                Some(source_known_solid_color) => self.pixels[scanline_index].fill(source_known_solid_color),
                None => self.pixels[scanline_index] = source.pixels[scanline_index],
            }
            self.scanline_known_solid_colors[scanline_index] = source_known_solid_color;
        }
        self.captured_scanlines = source.captured_scanlines;
        self.captured_scanlines_use_bitmap_runs = source.captured_scanlines_use_bitmap_runs;
        self.captured_scanline_count = source.captured_scanline_count;

        debug_assert_eq!(self.bitmap_scanline_runs.len(), source.bitmap_scanline_runs.len());
        for (destination_runs, source_runs) in self
            .bitmap_scanline_runs
            .iter_mut()
            .zip(source.bitmap_scanline_runs.iter())
        {
            if source_runs.is_empty() {
                destination_runs.reset();
                continue;
            }

            destination_runs.reset_with_min_capacity(source_runs.len());
            destination_runs.extend_from_slice(source_runs.as_slice());
        }
    }

    pub(crate) fn scanline_pixels_mut(
        &mut self,
        scanline: u16,
    ) -> Result<&mut [GbaPpuColor; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT], DolrusError> {
        let scanline_index = scanline as usize;
        self.scanline_known_solid_colors
            .get_mut(scanline_index)
            .ok_or_else(|| DolrusError::new(format!("gba machine visible frame cannot capture non-visible scanline {scanline}")))
            .map(|known_solid_color| *known_solid_color = None)?;
        self.pixels
            .get_mut(scanline_index)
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
        let Some(known_solid_color) = self.scanline_known_solid_colors.get_mut(scanline_index) else {
            return Err(DolrusError::new(format!(
                "gba machine visible frame cannot track solid color state for non-visible scanline {scanline}"
            )));
        };
        *known_solid_color = None;
        let Some(scanline_bitmap_runs) = self.bitmap_scanline_runs.get_mut(scanline_index) else {
            return Err(DolrusError::new(format!(
                "gba machine visible frame cannot capture bitmap runs for non-visible scanline {scanline}"
            )));
        };

        Ok((scanline_pixels, scanline_bitmap_runs))
    }

    pub(crate) fn capture_forced_blank_scanline(
        &mut self,
        scanline: u16,
        uses_bitmap_runs: bool,
    ) -> Result<(), DolrusError> {
        let scanline_index = scanline as usize;
        let Some(scanline_pixels) = self.pixels.get_mut(scanline_index) else {
            return Err(DolrusError::new(format!(
                "gba machine visible frame cannot capture non-visible scanline {scanline}"
            )));
        };
        let Some(known_solid_color) = self.scanline_known_solid_colors.get_mut(scanline_index) else {
            return Err(DolrusError::new(format!(
                "gba machine visible frame cannot track solid color state for non-visible scanline {scanline}"
            )));
        };
        if *known_solid_color != Some(GBA_FORCED_BLANK_VISIBLE_FRAME_COLOR) {
            scanline_pixels.fill(GBA_FORCED_BLANK_VISIBLE_FRAME_COLOR);
            *known_solid_color = Some(GBA_FORCED_BLANK_VISIBLE_FRAME_COLOR);
        }

        if uses_bitmap_runs {
            let scanline_bitmap_runs = self
                .bitmap_scanline_runs
                .get_mut(scanline_index)
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba machine visible frame cannot capture bitmap runs for non-visible scanline {scanline}"
                    ))
                })?;
            scanline_bitmap_runs.reset_with_min_capacity(1);
            scanline_bitmap_runs.push(GbaPpuBitmapColorRun::new(
                0,
                GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT as u16,
                GBA_FORCED_BLANK_VISIBLE_FRAME_COLOR,
            ));
        }

        self.mark_scanline_captured(scanline, uses_bitmap_runs)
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

#[cfg(test)]
mod tests {
    use super::GbaMachineVisibleFrame;
    use emulation_gba_ppu::{GbaPpuBitmapColorRun, GbaPpuColor};

    #[test]
    fn copy_from_frame_preserves_bitmap_runs_and_pixels() {
        let mut source = GbaMachineVisibleFrame::new();
        let (source_scanline_pixels, source_scanline_runs) = source.scanline_capture_buffers_mut(0).unwrap();
        source_scanline_pixels[0] = GbaPpuColor::new(0x001F);
        source_scanline_pixels[1] = GbaPpuColor::new(0x03E0);
        source_scanline_runs.push(GbaPpuBitmapColorRun::new(0, 1, GbaPpuColor::new(0x001F)));
        source_scanline_runs.push(GbaPpuBitmapColorRun::new(1, 240, GbaPpuColor::new(0x03E0)));
        source.mark_scanline_captured(0, true).unwrap();

        let mut destination = GbaMachineVisibleFrame::new();
        destination.copy_from_frame(&source);

        assert_eq!(destination.captured_scanline_count(), 1);
        assert_eq!(destination.color(0, 0), Some(GbaPpuColor::new(0x001F)));
        assert_eq!(destination.color(0, 1), Some(GbaPpuColor::new(0x03E0)));
        assert_eq!(
            destination.scanline_bitmap_color_runs(0).unwrap(),
            &[
                GbaPpuBitmapColorRun::new(0, 1, GbaPpuColor::new(0x001F)),
                GbaPpuBitmapColorRun::new(1, 240, GbaPpuColor::new(0x03E0)),
            ]
        );
    }

    #[test]
    fn copy_from_frame_fills_solid_rows_from_metadata() {
        let mut source = GbaMachineVisibleFrame::new();
        source.capture_forced_blank_scanline(0, false).unwrap();

        let mut destination = GbaMachineVisibleFrame::new();
        destination.copy_from_frame(&source);

        assert_eq!(destination.captured_scanline_count(), 1);
        assert_eq!(destination.scanline_known_solid_color(0), Some(GbaPpuColor::new(0x7FFF)));
        assert_eq!(destination.color(0, 0), Some(GbaPpuColor::new(0x7FFF)));
        assert_eq!(destination.color(0, 239), Some(GbaPpuColor::new(0x7FFF)));
    }

    #[test]
    fn forced_blank_capture_repaints_after_normal_scanline_mutation() {
        let mut visible_frame = GbaMachineVisibleFrame::new();

        visible_frame.capture_forced_blank_scanline(0, false).unwrap();
        visible_frame.clear();

        let scanline_pixels = visible_frame.scanline_pixels_mut(0).unwrap();
        scanline_pixels[0] = GbaPpuColor::new(0x001F);
        visible_frame.mark_scanline_captured(0, false).unwrap();
        visible_frame.clear();

        visible_frame.capture_forced_blank_scanline(0, false).unwrap();

        assert_eq!(visible_frame.color(0, 0), Some(GbaPpuColor::new(0x7FFF)));
    }

    #[test]
    fn known_solid_scanline_color_is_available_only_for_captured_solid_rows() {
        let mut visible_frame = GbaMachineVisibleFrame::new();

        assert_eq!(visible_frame.scanline_known_solid_color(0), None);

        visible_frame.capture_forced_blank_scanline(0, false).unwrap();
        assert_eq!(visible_frame.scanline_known_solid_color(0), Some(GbaPpuColor::new(0x7FFF)));
        assert_eq!(visible_frame.captured_scanline_known_solid_color(0), Some(GbaPpuColor::new(0x7FFF)));

        visible_frame.clear();
        assert_eq!(visible_frame.scanline_known_solid_color(0), None);

        let scanline_pixels = visible_frame.scanline_pixels_mut(0).unwrap();
        scanline_pixels[0] = GbaPpuColor::new(0x001F);
        visible_frame.mark_scanline_captured(0, false).unwrap();

        assert_eq!(visible_frame.scanline_known_solid_color(0), None);
    }
}
