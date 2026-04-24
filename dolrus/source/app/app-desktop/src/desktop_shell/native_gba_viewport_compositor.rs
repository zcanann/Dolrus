use crate::desktop_shell::native_software_compositor::{NativeSoftwareCompositorRect, NativeSoftwareCompositorTarget};
use crate::views::viewport::viewport_frame_presentation::copy_raw_gba_scanline_row_to_packed_buffer;
use emulation_gba_machine::GbaMachineVisibleFrame;
use std::simd::Simd;

const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_HORIZONTAL_PIXEL_COUNT;
const GBA_VISIBLE_SCANLINE_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT;
const REPEATED_COLOR_SPAN_SIMD_LANE_COUNT: usize = 4;
const OPAQUE_BLACK_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);

pub(crate) struct NativeGbaViewportCompositorCache {
    scaled_destination_width: usize,
    scaled_destination_height: usize,
    source_column_destination_starts: [usize; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT + 1],
    source_row_indices: Vec<usize>,
    converted_source_row: [u32; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
    scaled_row: Vec<u32>,
    cached_source_row_index: Option<usize>,
}

impl Default for NativeGbaViewportCompositorCache {
    fn default() -> Self {
        Self {
            scaled_destination_width: 0,
            scaled_destination_height: 0,
            source_column_destination_starts: [0; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT + 1],
            source_row_indices: Vec::new(),
            converted_source_row: [OPAQUE_BLACK_COLOR32_PACKED; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
            scaled_row: Vec::new(),
            cached_source_row_index: None,
        }
    }
}

impl NativeGbaViewportCompositorCache {
    pub(crate) fn render_visible_frame_nearest(
        &mut self,
        target: &mut NativeSoftwareCompositorTarget<'_>,
        visible_frame: &GbaMachineVisibleFrame,
        destination_rect: NativeSoftwareCompositorRect,
    ) {
        let clipped_destination_rect = destination_rect.intersect(NativeSoftwareCompositorRect {
            left: 0,
            top: 0,
            right: target.width as i32,
            bottom: target.height as i32,
        });
        if clipped_destination_rect.is_empty() {
            return;
        }

        let destination_width = destination_rect.width().max(1) as usize;
        let destination_height = destination_rect.height().max(1) as usize;
        self.ensure_destination_maps(destination_width, destination_height);

        let clipped_left_offset = (clipped_destination_rect.left - destination_rect.left) as usize;
        let clipped_right_offset = clipped_left_offset + clipped_destination_rect.width() as usize;

        self.cached_source_row_index = None;
        let mut destination_row_index = clipped_destination_rect.top;
        while destination_row_index < clipped_destination_rect.bottom {
            let relative_destination_row_index = (destination_row_index - destination_rect.top) as usize;
            let source_row_index = self.source_row_indices[relative_destination_row_index];
            if self.cached_source_row_index != Some(source_row_index) {
                self.refresh_scaled_row(visible_frame, source_row_index);
            }

            let target_row_start = destination_row_index as usize * target.stride + clipped_destination_rect.left as usize;
            let target_row_end = target_row_start + clipped_destination_rect.width() as usize;
            target.pixels[target_row_start..target_row_end].copy_from_slice(&self.scaled_row[clipped_left_offset..clipped_right_offset]);
            destination_row_index += 1;
        }
    }

    fn ensure_destination_maps(
        &mut self,
        destination_width: usize,
        destination_height: usize,
    ) {
        if self.scaled_destination_width == destination_width && self.scaled_destination_height == destination_height {
            return;
        }

        self.scaled_destination_width = destination_width;
        self.scaled_destination_height = destination_height;
        self.source_row_indices.resize(destination_height, 0);
        self.scaled_row
            .resize(destination_width, OPAQUE_BLACK_COLOR32_PACKED);

        let mut source_column_index = 0;
        while source_column_index <= GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            self.source_column_destination_starts[source_column_index] = source_column_index * destination_width / GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
            source_column_index += 1;
        }

        let mut destination_row_index = 0;
        while destination_row_index < destination_height {
            self.source_row_indices[destination_row_index] = destination_row_index * GBA_VISIBLE_SCANLINE_COUNT / destination_height;
            destination_row_index += 1;
        }
    }

    fn refresh_scaled_row(
        &mut self,
        visible_frame: &GbaMachineVisibleFrame,
        source_row_index: usize,
    ) {
        if let Some(scanline_colors) = visible_frame.scanline_colors(source_row_index as u16) {
            // `GbaPpuColor` is a transparent wrapper over `u16`, so the whole row can be reinterpreted.
            let raw_scanline_colors = unsafe { &*(scanline_colors as *const _ as *const [u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]) };
            copy_raw_gba_scanline_row_to_packed_buffer(&mut self.converted_source_row, raw_scanline_colors);
        } else {
            self.converted_source_row.fill(OPAQUE_BLACK_COLOR32_PACKED);
        }

        if self.scaled_destination_width == GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            self.scaled_row.copy_from_slice(&self.converted_source_row);
            self.cached_source_row_index = Some(source_row_index);
            return;
        }

        let mut source_column_index = 0;
        while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            let destination_start = self.source_column_destination_starts[source_column_index];
            let destination_end = self.source_column_destination_starts[source_column_index + 1];
            if destination_end > destination_start {
                write_repeated_color_span(
                    &mut self.scaled_row[destination_start..destination_end],
                    self.converted_source_row[source_column_index],
                );
            }
            source_column_index += 1;
        }
        self.cached_source_row_index = Some(source_row_index);
    }
}

fn write_repeated_color_span(
    destination: &mut [u32],
    color: u32,
) {
    let repeated_color_quad = Simd::<u32, REPEATED_COLOR_SPAN_SIMD_LANE_COUNT>::splat(color);
    let destination_length = destination.len();
    let mut destination_index = 0;
    while destination_index + REPEATED_COLOR_SPAN_SIMD_LANE_COUNT <= destination_length {
        repeated_color_quad.copy_to_slice(&mut destination[destination_index..destination_index + REPEATED_COLOR_SPAN_SIMD_LANE_COUNT]);
        destination_index += REPEATED_COLOR_SPAN_SIMD_LANE_COUNT;
    }

    while destination_index < destination_length {
        destination[destination_index] = color;
        destination_index += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::{NativeGbaViewportCompositorCache, write_repeated_color_span};

    #[test]
    fn destination_maps_expand_source_pixels_into_contiguous_spans() {
        let mut cache = NativeGbaViewportCompositorCache::default();

        cache.ensure_destination_maps(480, 160);

        assert_eq!(cache.source_column_destination_starts[0], 0);
        assert_eq!(cache.source_column_destination_starts[1], 2);
        assert_eq!(cache.source_column_destination_starts[120], 240);
        assert_eq!(cache.source_column_destination_starts[240], 480);
    }

    #[test]
    fn destination_maps_allow_zero_width_spans_when_scaling_down() {
        let mut cache = NativeGbaViewportCompositorCache::default();

        cache.ensure_destination_maps(120, 160);

        assert_eq!(cache.source_column_destination_starts[0], 0);
        assert_eq!(cache.source_column_destination_starts[1], 0);
        assert_eq!(cache.source_column_destination_starts[2], 1);
        assert_eq!(cache.source_column_destination_starts[240], 120);
    }

    #[test]
    fn repeated_color_span_fills_short_and_long_runs() {
        let mut pixels = [0u32; 9];

        write_repeated_color_span(&mut pixels[0..1], 0x11);
        write_repeated_color_span(&mut pixels[1..5], 0x22);
        write_repeated_color_span(&mut pixels[5..9], 0x33);

        assert_eq!(pixels, [0x11, 0x22, 0x22, 0x22, 0x22, 0x33, 0x33, 0x33, 0x33]);
    }
}
