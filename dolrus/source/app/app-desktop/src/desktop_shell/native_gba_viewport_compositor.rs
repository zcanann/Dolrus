use crate::desktop_shell::native_software_compositor::{NativeSoftwareCompositorRect, NativeSoftwareCompositorTarget};
use crate::models::desktop::desktop_gba_frame_buffer::{
    GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT, copy_raw_gba_scanline_row_to_packed_buffer,
};
use emulation_gba_machine::GbaMachineVisibleFrame;

const OPAQUE_BLACK_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);

pub(crate) struct NativeGbaViewportCompositorCache {
    scaled_destination_width: usize,
    scaled_destination_height: usize,
    horizontal_integer_scale_factor: Option<usize>,
    source_column_destination_starts: [usize; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT + 1],
    source_row_indices: Vec<usize>,
    packed_source_row_scratch: [u32; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
}

impl Default for NativeGbaViewportCompositorCache {
    fn default() -> Self {
        Self {
            scaled_destination_width: 0,
            scaled_destination_height: 0,
            horizontal_integer_scale_factor: None,
            source_column_destination_starts: [0; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT + 1],
            source_row_indices: Vec::new(),
            packed_source_row_scratch: [OPAQUE_BLACK_COLOR32_PACKED; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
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
        let visible_frame_fully_captured = visible_frame.captured_scanline_count() == GBA_VISIBLE_SCANLINE_COUNT as u16;

        let clipped_left_offset = (clipped_destination_rect.left - destination_rect.left) as usize;
        let clipped_right_offset = clipped_left_offset + clipped_destination_rect.width() as usize;
        let writes_full_destination_width = clipped_left_offset == 0 && clipped_right_offset == destination_width;
        let mut last_source_row_index = None;

        let mut destination_row_index = clipped_destination_rect.top;
        while destination_row_index < clipped_destination_rect.bottom {
            let relative_destination_row_index = (destination_row_index - destination_rect.top) as usize;
            let source_row_index = self.source_row_indices[relative_destination_row_index];
            if last_source_row_index != Some(source_row_index) {
                self.refresh_packed_source_row_scratch(visible_frame, source_row_index, visible_frame_fully_captured);
                last_source_row_index = Some(source_row_index);
            }
            let target_row_start = destination_row_index as usize * target.stride + clipped_destination_rect.left as usize;
            let target_row_end = target_row_start + clipped_destination_rect.width() as usize;
            let destination_row = &mut target.pixels[target_row_start..target_row_end];
            if writes_full_destination_width {
                write_scaled_source_row(
                    destination_row,
                    &self.packed_source_row_scratch,
                    destination_width,
                    self.horizontal_integer_scale_factor,
                    &self.source_column_destination_starts,
                );
            } else {
                write_scaled_source_row_range(
                    destination_row,
                    &self.packed_source_row_scratch,
                    clipped_left_offset,
                    clipped_right_offset,
                    &self.source_column_destination_starts,
                );
            }
            destination_row_index += 1;
        }
    }

    fn refresh_packed_source_row_scratch(
        &mut self,
        visible_frame: &GbaMachineVisibleFrame,
        source_row_index: usize,
        visible_frame_fully_captured: bool,
    ) {
        let scanline_colors = if visible_frame_fully_captured {
            Some(visible_frame.captured_scanline_colors(source_row_index))
        } else {
            visible_frame.scanline_colors(source_row_index as u16)
        };
        let Some(scanline_colors) = scanline_colors else {
            self.packed_source_row_scratch.fill(OPAQUE_BLACK_COLOR32_PACKED);
            return;
        };

        // Visible frame scanline storage is a contiguous `[repr(transparent)]` wrapper over `u16`,
        // so the compositor can convert one raw row at a time without going through the packed frame
        // publication path.
        let raw_scanline_colors = unsafe { &*(scanline_colors as *const _ as *const [u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]) };
        copy_raw_gba_scanline_row_to_packed_buffer(&mut self.packed_source_row_scratch, raw_scanline_colors);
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
}

fn write_repeated_color_span(
    destination: &mut [u32],
    color: u32,
) {
    destination.fill(color);
}

fn write_scaled_source_row(
    destination: &mut [u32],
    source_row: &[u32],
    destination_width: usize,
    horizontal_integer_scale_factor: Option<usize>,
    source_column_destination_starts: &[usize; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT + 1],
) {
    if destination_width == GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
        destination.copy_from_slice(source_row);
        return;
    }

    if let Some(horizontal_integer_scale_factor) = horizontal_integer_scale_factor {
        write_integer_scaled_source_row(destination, source_row, horizontal_integer_scale_factor);
        return;
    }

    write_scaled_source_row_range(destination, source_row, 0, destination_width, source_column_destination_starts);
}

fn write_scaled_source_row_range(
    destination: &mut [u32],
    source_row: &[u32],
    clipped_left_offset: usize,
    clipped_right_offset: usize,
    source_column_destination_starts: &[usize; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT + 1],
) {
    let mut source_column_index = 0;
    while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
        let destination_start = source_column_destination_starts[source_column_index].max(clipped_left_offset);
        let destination_end = source_column_destination_starts[source_column_index + 1].min(clipped_right_offset);
        if destination_end > destination_start {
            write_repeated_color_span(
                &mut destination[destination_start - clipped_left_offset..destination_end - clipped_left_offset],
                source_row[source_column_index],
            );
        }
        source_column_index += 1;
    }
}

fn write_integer_scaled_source_row(
    destination: &mut [u32],
    source_row: &[u32],
    horizontal_integer_scale_factor: usize,
) {
    match horizontal_integer_scale_factor {
        2 => unsafe { write_integer_scaled_source_row_2x(destination, source_row) },
        3 => unsafe { write_integer_scaled_source_row_3x(destination, source_row) },
        4 => unsafe { write_integer_scaled_source_row_4x(destination, source_row) },
        _ => {
            let mut source_column_index = 0;
            let mut destination_index = 0;
            while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
                let color = source_row[source_column_index];
                destination[destination_index..destination_index + horizontal_integer_scale_factor].fill(color);
                destination_index += horizontal_integer_scale_factor;
                source_column_index += 1;
            }
        }
    }
}

#[inline(always)]
unsafe fn write_integer_scaled_source_row_2x(
    destination: &mut [u32],
    source_row: &[u32],
) {
    let mut source_column_index = 0usize;
    let mut destination_ptr = destination.as_mut_ptr();
    while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
        let color = *source_row.get_unchecked(source_column_index);
        std::ptr::write_unaligned(destination_ptr.cast::<u64>(), repeat_color_pair(color));
        destination_ptr = destination_ptr.add(2);
        source_column_index += 1;
    }
}

#[inline(always)]
unsafe fn write_integer_scaled_source_row_3x(
    destination: &mut [u32],
    source_row: &[u32],
) {
    let mut source_column_index = 0usize;
    let mut destination_ptr = destination.as_mut_ptr();
    while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
        let color = *source_row.get_unchecked(source_column_index);
        std::ptr::write_unaligned(destination_ptr.cast::<u64>(), repeat_color_pair(color));
        *destination_ptr.add(2) = color;
        destination_ptr = destination_ptr.add(3);
        source_column_index += 1;
    }
}

#[inline(always)]
unsafe fn write_integer_scaled_source_row_4x(
    destination: &mut [u32],
    source_row: &[u32],
) {
    let mut source_column_index = 0usize;
    let mut destination_ptr = destination.as_mut_ptr();
    while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
        let repeated_color_pair = repeat_color_pair(*source_row.get_unchecked(source_column_index));
        std::ptr::write_unaligned(destination_ptr.cast::<u64>(), repeated_color_pair);
        std::ptr::write_unaligned(destination_ptr.add(2).cast::<u64>(), repeated_color_pair);
        destination_ptr = destination_ptr.add(4);
        source_column_index += 1;
    }
}

#[inline(always)]
const fn repeat_color_pair(color: u32) -> u64 {
    color as u64 | ((color as u64) << 32)
}

#[cfg(test)]
mod tests {
    use super::{
        GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, NativeGbaViewportCompositorCache, write_integer_scaled_source_row, write_repeated_color_span,
        write_scaled_source_row_range,
    };
    use crate::models::desktop::desktop_gba_frame_buffer::packed_gba_color_from_raw;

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

    #[test]
    fn scaled_source_row_range_fills_only_the_requested_clipped_span() {
        let mut cache = NativeGbaViewportCompositorCache::default();
        cache.ensure_destination_maps(480, 160);

        let mut source_row = [0u32; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        source_row[0] = 0x11;
        source_row[1] = 0x22;
        source_row[2] = 0x33;

        let mut destination = [0u32; 4];
        write_scaled_source_row_range(&mut destination, &source_row, 1, 5, &cache.source_column_destination_starts);

        assert_eq!(destination, [0x11, 0x22, 0x22, 0x33]);
    }
}
