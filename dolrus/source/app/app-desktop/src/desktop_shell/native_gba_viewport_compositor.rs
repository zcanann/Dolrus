use crate::desktop_shell::native_software_compositor::{NativeSoftwareCompositorRect, NativeSoftwareCompositorTarget};
use crate::views::viewport::viewport_frame_presentation::copy_raw_gba_scanline_row_to_packed_buffer;
use emulation_gba_machine::GbaMachineVisibleFrame;

const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_HORIZONTAL_PIXEL_COUNT;
const GBA_VISIBLE_SCANLINE_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT;
const OPAQUE_BLACK_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);

pub(crate) struct NativeGbaViewportCompositorCache {
    scaled_destination_width: usize,
    scaled_destination_height: usize,
    horizontal_integer_scale_factor: Option<usize>,
    source_column_destination_starts: [usize; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT + 1],
    source_row_indices: Vec<usize>,
    converted_source_frame: Vec<u32>,
    scaled_source_rows: Vec<u32>,
    scaled_source_row_validity: [bool; GBA_VISIBLE_SCANLINE_COUNT],
    cached_visible_frame_identity: Option<usize>,
}

impl Default for NativeGbaViewportCompositorCache {
    fn default() -> Self {
        Self {
            scaled_destination_width: 0,
            scaled_destination_height: 0,
            horizontal_integer_scale_factor: None,
            source_column_destination_starts: [0; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT + 1],
            source_row_indices: Vec::new(),
            converted_source_frame: vec![OPAQUE_BLACK_COLOR32_PACKED; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * GBA_VISIBLE_SCANLINE_COUNT],
            scaled_source_rows: Vec::new(),
            scaled_source_row_validity: [false; GBA_VISIBLE_SCANLINE_COUNT],
            cached_visible_frame_identity: None,
        }
    }
}

impl NativeGbaViewportCompositorCache {
    pub(crate) fn render_visible_frame_nearest(
        &mut self,
        target: &mut NativeSoftwareCompositorTarget<'_>,
        visible_frame: &GbaMachineVisibleFrame,
        destination_rect: NativeSoftwareCompositorRect,
        clip_rect: NativeSoftwareCompositorRect,
    ) {
        let clipped_destination_rect = destination_rect
            .intersect(clip_rect)
            .intersect(NativeSoftwareCompositorRect {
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
        self.refresh_converted_source_frame_if_needed(visible_frame);

        let clipped_left_offset = (clipped_destination_rect.left - destination_rect.left) as usize;

        let mut destination_row_index = clipped_destination_rect.top;
        while destination_row_index < clipped_destination_rect.bottom {
            let relative_destination_row_index = (destination_row_index - destination_rect.top) as usize;
            let source_row_index = self.source_row_indices[relative_destination_row_index];
            if !self.scaled_source_row_validity[source_row_index] {
                self.refresh_scaled_source_row(source_row_index);
            }

            let target_row_start = destination_row_index as usize * target.stride + clipped_destination_rect.left as usize;
            let target_row_end = target_row_start + clipped_destination_rect.width() as usize;
            let scaled_source_row_start = source_row_index * self.scaled_destination_width + clipped_left_offset;
            let scaled_source_row_end = scaled_source_row_start + clipped_destination_rect.width() as usize;
            target.pixels[target_row_start..target_row_end].copy_from_slice(&self.scaled_source_rows[scaled_source_row_start..scaled_source_row_end]);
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
        self.horizontal_integer_scale_factor = (destination_width % GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT == 0)
            .then_some(destination_width / GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT)
            .filter(|&scale_factor| scale_factor > 1);
        self.source_row_indices.resize(destination_height, 0);
        self.scaled_source_rows
            .resize(destination_width * GBA_VISIBLE_SCANLINE_COUNT, OPAQUE_BLACK_COLOR32_PACKED);
        self.scaled_source_row_validity = [false; GBA_VISIBLE_SCANLINE_COUNT];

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

    fn refresh_converted_source_frame_if_needed(
        &mut self,
        visible_frame: &GbaMachineVisibleFrame,
    ) {
        let visible_frame_identity = visible_frame as *const GbaMachineVisibleFrame as usize;
        if self.cached_visible_frame_identity == Some(visible_frame_identity) {
            return;
        }

        let mut source_row_index = 0;
        while source_row_index < GBA_VISIBLE_SCANLINE_COUNT {
            let source_row_start = source_row_index * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
            let source_row_end = source_row_start + GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
            let converted_source_row = &mut self.converted_source_frame[source_row_start..source_row_end];

            if let Some(scanline_colors) = visible_frame.scanline_colors(source_row_index as u16) {
                // `GbaPpuColor` is a transparent wrapper over `u16`, so the whole row can be reinterpreted.
                let raw_scanline_colors = unsafe { &*(scanline_colors as *const _ as *const [u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]) };
                copy_raw_gba_scanline_row_to_packed_buffer(converted_source_row, raw_scanline_colors);
            } else {
                converted_source_row.fill(OPAQUE_BLACK_COLOR32_PACKED);
            }

            source_row_index += 1;
        }

        self.cached_visible_frame_identity = Some(visible_frame_identity);
        self.scaled_source_row_validity = [false; GBA_VISIBLE_SCANLINE_COUNT];
    }

    fn refresh_scaled_source_row(
        &mut self,
        source_row_index: usize,
    ) {
        let source_row_start = source_row_index * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let source_row_end = source_row_start + GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let converted_source_row = &self.converted_source_frame[source_row_start..source_row_end];
        let scaled_source_row_start = source_row_index * self.scaled_destination_width;
        let scaled_source_row_end = scaled_source_row_start + self.scaled_destination_width;
        let scaled_source_row = &mut self.scaled_source_rows[scaled_source_row_start..scaled_source_row_end];

        if self.scaled_destination_width == GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            scaled_source_row.copy_from_slice(converted_source_row);
            self.scaled_source_row_validity[source_row_index] = true;
            return;
        }

        if let Some(horizontal_integer_scale_factor) = self.horizontal_integer_scale_factor {
            write_integer_scaled_source_row(scaled_source_row, converted_source_row, horizontal_integer_scale_factor);
        } else {
            let mut source_column_index = 0;
            while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
                let destination_start = self.source_column_destination_starts[source_column_index];
                let destination_end = self.source_column_destination_starts[source_column_index + 1];
                if destination_end > destination_start {
                    write_repeated_color_span(
                        &mut scaled_source_row[destination_start..destination_end],
                        converted_source_row[source_column_index],
                    );
                }
                source_column_index += 1;
            }
        }
        self.scaled_source_row_validity[source_row_index] = true;
    }
}

fn write_repeated_color_span(
    destination: &mut [u32],
    color: u32,
) {
    let destination_length = destination.len();
    match destination_length {
        0 => {}
        1 => destination[0] = color,
        2 => {
            destination[0] = color;
            destination[1] = color;
        }
        3 => {
            destination[0] = color;
            destination[1] = color;
            destination[2] = color;
        }
        4 => {
            destination[0] = color;
            destination[1] = color;
            destination[2] = color;
            destination[3] = color;
        }
        5 => {
            destination[0] = color;
            destination[1] = color;
            destination[2] = color;
            destination[3] = color;
            destination[4] = color;
        }
        6 => {
            destination[0] = color;
            destination[1] = color;
            destination[2] = color;
            destination[3] = color;
            destination[4] = color;
            destination[5] = color;
        }
        7 => {
            destination[0] = color;
            destination[1] = color;
            destination[2] = color;
            destination[3] = color;
            destination[4] = color;
            destination[5] = color;
            destination[6] = color;
        }
        8 => {
            destination[0] = color;
            destination[1] = color;
            destination[2] = color;
            destination[3] = color;
            destination[4] = color;
            destination[5] = color;
            destination[6] = color;
            destination[7] = color;
        }
        _ => {
            let mut destination_index = 0;
            while destination_index < destination_length {
                destination[destination_index] = color;
                destination_index += 1;
            }
        }
    }
}

fn write_integer_scaled_source_row(
    destination: &mut [u32],
    source_row: &[u32],
    horizontal_integer_scale_factor: usize,
) {
    match horizontal_integer_scale_factor {
        2 => {
            let mut source_column_index = 0;
            let mut destination_index = 0;
            while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
                let color = source_row[source_column_index];
                destination[destination_index] = color;
                destination[destination_index + 1] = color;
                destination_index += 2;
                source_column_index += 1;
            }
        }
        3 => {
            let mut source_column_index = 0;
            let mut destination_index = 0;
            while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
                let color = source_row[source_column_index];
                destination[destination_index] = color;
                destination[destination_index + 1] = color;
                destination[destination_index + 2] = color;
                destination_index += 3;
                source_column_index += 1;
            }
        }
        4 => {
            let mut source_column_index = 0;
            let mut destination_index = 0;
            while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
                let color = source_row[source_column_index];
                destination[destination_index] = color;
                destination[destination_index + 1] = color;
                destination[destination_index + 2] = color;
                destination[destination_index + 3] = color;
                destination_index += 4;
                source_column_index += 1;
            }
        }
        _ => {
            let mut source_column_index = 0;
            let mut destination_index = 0;
            while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
                let color = source_row[source_column_index];
                let mut repeated_pixel_index = 0;
                while repeated_pixel_index < horizontal_integer_scale_factor {
                    destination[destination_index + repeated_pixel_index] = color;
                    repeated_pixel_index += 1;
                }
                destination_index += horizontal_integer_scale_factor;
                source_column_index += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, NativeGbaViewportCompositorCache, write_integer_scaled_source_row, write_repeated_color_span};
    use crate::views::viewport::viewport_frame_presentation::packed_gba_color_from_raw;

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

    #[test]
    fn integer_scaled_source_row_repeats_each_source_pixel_for_two_x() {
        let mut scaled_row = [0u32; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * 2];
        let mut source_row = [0u32; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        let mut source_column_index = 0;
        while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            source_row[source_column_index] = packed_gba_color_from_raw(source_column_index as u16);
            source_column_index += 1;
        }

        write_integer_scaled_source_row(&mut scaled_row, &source_row, 2);

        assert_eq!(scaled_row[0], source_row[0]);
        assert_eq!(scaled_row[1], source_row[0]);
        assert_eq!(scaled_row[2], source_row[1]);
        assert_eq!(scaled_row[3], source_row[1]);
    }
}
