use emulation_gba_io::{GbaIoRegisterBank, GbaWindowControl, GbaWindowControlRegion, GbaWindowId};

use crate::{GbaPpuPreparedWindow, GbaPpuScanlinePreparation};

const GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT: u8 = 240;
const GBA_PPU_SCANLINE_WINDOW_BOUNDARY_COUNT: usize = 6;
const GBA_PPU_SCANLINE_WINDOW_SEGMENT_COUNT: usize = GBA_PPU_SCANLINE_WINDOW_BOUNDARY_COUNT - 1;
const GBA_PPU_EMPTY_WINDOW_SEGMENT: GbaPpuScanlineWindowSegment =
    GbaPpuScanlineWindowSegment::new(0, 0, GbaWindowControlRegion::OutsideWindow, GbaWindowControl::new(0));

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlineWindowSegment {
    start_pixel: u8,
    end_pixel: u8,
    control_region: GbaWindowControlRegion,
    control: GbaWindowControl,
}

impl GbaPpuScanlineWindowSegment {
    const fn new(
        start_pixel: u8,
        end_pixel: u8,
        control_region: GbaWindowControlRegion,
        control: GbaWindowControl,
    ) -> Self {
        Self {
            start_pixel,
            end_pixel,
            control_region,
            control,
        }
    }

    pub const fn start_pixel(self) -> u8 {
        self.start_pixel
    }

    pub const fn end_pixel(self) -> u8 {
        self.end_pixel
    }

    pub const fn control_region(self) -> GbaWindowControlRegion {
        self.control_region
    }

    pub const fn control(self) -> GbaWindowControl {
        self.control
    }

    pub fn contains_pixel(
        self,
        pixel: u16,
    ) -> bool {
        pixel >= u16::from(self.start_pixel) && pixel < u16::from(self.end_pixel)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuScanlineWindowLayout {
    scanline: u16,
    segments: [GbaPpuScanlineWindowSegment; GBA_PPU_SCANLINE_WINDOW_SEGMENT_COUNT],
    segment_count: usize,
}

impl GbaPpuScanlineWindowLayout {
    pub(crate) fn from_scanline_preparation(scanline_preparation: GbaPpuScanlinePreparation) -> Self {
        let window_0 = scanline_preparation.window(GbaWindowId::Window0);
        let window_1 = scanline_preparation.window(GbaWindowId::Window1);

        let mut boundary_points = [0; GBA_PPU_SCANLINE_WINDOW_BOUNDARY_COUNT];
        let mut boundary_count = 0;

        insert_boundary_point(&mut boundary_points, &mut boundary_count, 0);
        insert_boundary_point(&mut boundary_points, &mut boundary_count, GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT);
        insert_window_boundaries(&mut boundary_points, &mut boundary_count, window_0);
        insert_window_boundaries(&mut boundary_points, &mut boundary_count, window_1);

        let mut segments = [GBA_PPU_EMPTY_WINDOW_SEGMENT; GBA_PPU_SCANLINE_WINDOW_SEGMENT_COUNT];
        let mut segment_count = 0;

        for boundary_index in 0..boundary_count.saturating_sub(1) {
            let start_pixel = boundary_points[boundary_index];
            let end_pixel = boundary_points[boundary_index + 1];
            if start_pixel == end_pixel {
                continue;
            }

            let control_region = resolve_control_region_for_pixel(scanline_preparation, u16::from(start_pixel));
            let control = scanline_preparation.window_control(control_region);

            if segment_count != 0 {
                let previous_segment = segments[segment_count - 1];
                if previous_segment.end_pixel == start_pixel && previous_segment.control_region == control_region && previous_segment.control == control {
                    segments[segment_count - 1] = GbaPpuScanlineWindowSegment::new(previous_segment.start_pixel, end_pixel, control_region, control);
                    continue;
                }
            }

            segments[segment_count] = GbaPpuScanlineWindowSegment::new(start_pixel, end_pixel, control_region, control);
            segment_count += 1;
        }

        Self {
            scanline: scanline_preparation.scanline(),
            segments,
            segment_count,
        }
    }

    pub fn from_register_bank(register_bank: &GbaIoRegisterBank) -> Self {
        Self::from_scanline_preparation(GbaPpuScanlinePreparation::from_register_bank(register_bank))
    }

    pub const fn scanline(self) -> u16 {
        self.scanline
    }

    pub const fn segment_count(self) -> usize {
        self.segment_count
    }

    pub fn segments(&self) -> &[GbaPpuScanlineWindowSegment] {
        &self.segments[..self.segment_count]
    }

    pub fn segment_containing_pixel(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuScanlineWindowSegment> {
        if pixel >= u16::from(GBA_PPU_VISIBLE_HORIZONTAL_PIXEL_COUNT) {
            return None;
        }

        self.segments()
            .iter()
            .copied()
            .find(|segment| segment.contains_pixel(pixel))
    }
}

impl GbaPpuScanlinePreparation {
    pub fn resolve_window_layout(self) -> GbaPpuScanlineWindowLayout {
        GbaPpuScanlineWindowLayout::from_scanline_preparation(self)
    }
}

fn resolve_control_region_for_pixel(
    scanline_preparation: GbaPpuScanlinePreparation,
    pixel: u16,
) -> GbaWindowControlRegion {
    let window_0 = scanline_preparation.window(GbaWindowId::Window0);
    if window_0.active_on_scanline() && window_0.horizontal_range().contains_pixel(pixel) {
        return GbaWindowControlRegion::Window0;
    }

    let window_1 = scanline_preparation.window(GbaWindowId::Window1);
    if window_1.active_on_scanline() && window_1.horizontal_range().contains_pixel(pixel) {
        return GbaWindowControlRegion::Window1;
    }

    GbaWindowControlRegion::OutsideWindow
}

fn insert_window_boundaries(
    boundary_points: &mut [u8; GBA_PPU_SCANLINE_WINDOW_BOUNDARY_COUNT],
    boundary_count: &mut usize,
    window: GbaPpuPreparedWindow,
) {
    if !window.active_on_scanline() {
        return;
    }

    let horizontal_range = window.horizontal_range();
    insert_boundary_point(boundary_points, boundary_count, horizontal_range.start_pixel());
    insert_boundary_point(boundary_points, boundary_count, horizontal_range.end_pixel());
}

fn insert_boundary_point(
    boundary_points: &mut [u8; GBA_PPU_SCANLINE_WINDOW_BOUNDARY_COUNT],
    boundary_count: &mut usize,
    boundary_point: u8,
) {
    let insertion_index = boundary_points[..*boundary_count]
        .iter()
        .position(|existing_boundary_point| *existing_boundary_point >= boundary_point)
        .unwrap_or(*boundary_count);

    if insertion_index < *boundary_count && boundary_points[insertion_index] == boundary_point {
        return;
    }

    for shifted_boundary_index in (insertion_index..*boundary_count).rev() {
        boundary_points[shifted_boundary_index + 1] = boundary_points[shifted_boundary_index];
    }

    boundary_points[insertion_index] = boundary_point;
    *boundary_count += 1;
}
