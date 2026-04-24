use crate::desktop_shell::native_software_compositor::{NativeSoftwareCompositorRect, NativeSoftwareCompositorTarget};
use crate::models::desktop::desktop_gba_frame_buffer::{
    GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT, copy_raw_gba_scanline_row_to_packed_buffer,
};
use common_types::ScratchVec;
use emulation_gba_machine::GbaMachineVisibleFrame;
use std::simd::Simd;

const OPAQUE_BLACK_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);
const REPEATED_COLOR_SPAN_SIMD_LANE_COUNT: usize = 16;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct NativeGbaViewportScaledRowRun {
    destination_start: usize,
    destination_end: usize,
    source_column_index: usize,
}

pub(crate) struct NativeGbaViewportCompositorCache {
    scaled_destination_width: usize,
    scaled_destination_height: usize,
    horizontal_integer_scale_factor: Option<usize>,
    source_row_indices: Vec<usize>,
    destination_column_source_runs: ScratchVec<NativeGbaViewportScaledRowRun>,
    packed_source_row_scratch: [u32; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
}

impl Default for NativeGbaViewportCompositorCache {
    fn default() -> Self {
        Self {
            scaled_destination_width: 0,
            scaled_destination_height: 0,
            horizontal_integer_scale_factor: None,
            source_row_indices: Vec::new(),
            destination_column_source_runs: ScratchVec::new(),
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
        let writes_full_destination_width = clipped_left_offset == 0 && clipped_destination_rect.width() as usize == destination_width;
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
                    self.horizontal_integer_scale_factor,
                    self.destination_column_source_runs.as_slice(),
                );
            } else {
                write_scaled_source_row_generic(
                    destination_row,
                    &self.packed_source_row_scratch,
                    self.destination_column_source_runs.as_slice(),
                    clipped_left_offset,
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

        self.destination_column_source_runs
            .reset_with_min_capacity(GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT);
        let mut source_column_index = 0;
        while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            let destination_start = ceil_divide(source_column_index * destination_width, GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT);
            let destination_end = ceil_divide((source_column_index + 1) * destination_width, GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT);
            if destination_start < destination_end {
                self.destination_column_source_runs
                    .push(NativeGbaViewportScaledRowRun {
                        destination_start,
                        destination_end,
                        source_column_index,
                    });
            }

            source_column_index += 1;
        }

        let mut destination_row_index = 0;
        while destination_row_index < destination_height {
            self.source_row_indices[destination_row_index] = destination_row_index * GBA_VISIBLE_SCANLINE_COUNT / destination_height;
            destination_row_index += 1;
        }
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn write_repeated_color_span(
    destination: &mut [u32],
    color: u32,
) {
    let repeated_color_lane = Simd::<u32, REPEATED_COLOR_SPAN_SIMD_LANE_COUNT>::splat(color).to_array();
    let (destination_chunks, destination_tail) = destination.as_chunks_mut::<REPEATED_COLOR_SPAN_SIMD_LANE_COUNT>();
    for destination_chunk in destination_chunks {
        *destination_chunk = repeated_color_lane;
    }

    let mut destination_tail_index = 0;
    while destination_tail_index < destination_tail.len() {
        destination_tail[destination_tail_index] = color;
        destination_tail_index += 1;
    }
}

fn write_scaled_source_row(
    destination: &mut [u32],
    source_row: &[u32],
    horizontal_integer_scale_factor: Option<usize>,
    destination_column_source_runs: &[NativeGbaViewportScaledRowRun],
) {
    if destination.len() == GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
        destination.copy_from_slice(source_row);
        return;
    }

    if let Some(horizontal_integer_scale_factor) = horizontal_integer_scale_factor {
        write_integer_scaled_source_row(destination, source_row, horizontal_integer_scale_factor);
        return;
    }

    write_scaled_source_row_generic(destination, source_row, destination_column_source_runs, 0);
}

fn write_scaled_source_row_generic(
    destination: &mut [u32],
    source_row: &[u32],
    destination_column_source_runs: &[NativeGbaViewportScaledRowRun],
    clipped_destination_start: usize,
) {
    let clipped_destination_end = clipped_destination_start + destination.len();
    for destination_column_source_run in destination_column_source_runs {
        let write_start = destination_column_source_run
            .destination_start
            .max(clipped_destination_start);
        let write_end = destination_column_source_run
            .destination_end
            .min(clipped_destination_end);
        if write_start >= write_end {
            continue;
        }

        let destination_start = write_start - clipped_destination_start;
        let destination_end = write_end - clipped_destination_start;
        write_repeated_color_span(
            &mut destination[destination_start..destination_end],
            source_row[destination_column_source_run.source_column_index],
        );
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
        let color = unsafe { *source_row.get_unchecked(source_column_index) };
        unsafe {
            std::ptr::write_unaligned(destination_ptr.cast::<u64>(), repeat_color_pair(color));
            destination_ptr = destination_ptr.add(2);
        }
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
        let color = unsafe { *source_row.get_unchecked(source_column_index) };
        unsafe {
            std::ptr::write_unaligned(destination_ptr.cast::<u64>(), repeat_color_pair(color));
            *destination_ptr.add(2) = color;
            destination_ptr = destination_ptr.add(3);
        }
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
        let repeated_color_pair = repeat_color_pair(unsafe { *source_row.get_unchecked(source_column_index) });
        unsafe {
            std::ptr::write_unaligned(destination_ptr.cast::<u64>(), repeated_color_pair);
            std::ptr::write_unaligned(destination_ptr.add(2).cast::<u64>(), repeated_color_pair);
            destination_ptr = destination_ptr.add(4);
        }
        source_column_index += 1;
    }
}

#[inline(always)]
const fn repeat_color_pair(color: u32) -> u64 {
    color as u64 | ((color as u64) << 32)
}

#[inline(always)]
fn ceil_divide(
    dividend: usize,
    divisor: usize,
) -> usize {
    dividend.div_ceil(divisor)
}

#[cfg(test)]
mod tests {
    use super::{
        GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, NativeGbaViewportCompositorCache, NativeGbaViewportScaledRowRun, write_integer_scaled_source_row,
        write_repeated_color_span, write_scaled_source_row_generic,
    };
    use crate::models::desktop::desktop_gba_frame_buffer::packed_gba_color_from_raw;

    #[test]
    fn destination_maps_expand_source_pixels_into_repeated_source_runs() {
        let mut cache = NativeGbaViewportCompositorCache::default();

        cache.ensure_destination_maps(480, 160);

        assert_eq!(
            cache.destination_column_source_runs.as_slice()[0],
            NativeGbaViewportScaledRowRun {
                destination_start: 0,
                destination_end: 2,
                source_column_index: 0,
            }
        );
        assert_eq!(
            cache.destination_column_source_runs.as_slice()[1],
            NativeGbaViewportScaledRowRun {
                destination_start: 2,
                destination_end: 4,
                source_column_index: 1,
            }
        );
        assert_eq!(
            *cache.destination_column_source_runs.last(),
            NativeGbaViewportScaledRowRun {
                destination_start: 478,
                destination_end: 480,
                source_column_index: 239,
            }
        );
    }

    #[test]
    fn destination_maps_allow_sparse_source_runs_when_scaling_down() {
        let mut cache = NativeGbaViewportCompositorCache::default();

        cache.ensure_destination_maps(120, 160);

        assert_eq!(cache.destination_column_source_runs.len(), 120);
        assert_eq!(
            cache.destination_column_source_runs.as_slice()[0],
            NativeGbaViewportScaledRowRun {
                destination_start: 0,
                destination_end: 1,
                source_column_index: 0,
            }
        );
        assert_eq!(
            cache.destination_column_source_runs.as_slice()[1],
            NativeGbaViewportScaledRowRun {
                destination_start: 1,
                destination_end: 2,
                source_column_index: 2,
            }
        );
        assert_eq!(
            *cache.destination_column_source_runs.last(),
            NativeGbaViewportScaledRowRun {
                destination_start: 119,
                destination_end: 120,
                source_column_index: 238,
            }
        );
    }

    #[test]
    fn repeated_color_span_fills_short_and_long_runs() {
        let mut pixels = [0u32; 33];

        write_repeated_color_span(&mut pixels[0..1], 0x11);
        write_repeated_color_span(&mut pixels[1..17], 0x22);
        write_repeated_color_span(&mut pixels[17..33], 0x33);

        assert_eq!(pixels[0], 0x11);
        assert!(pixels[1..17].iter().all(|&pixel| pixel == 0x22));
        assert!(pixels[17..33].iter().all(|&pixel| pixel == 0x33));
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
    fn scaled_source_row_generic_reads_only_the_requested_clipped_columns() {
        let mut cache = NativeGbaViewportCompositorCache::default();
        cache.ensure_destination_maps(480, 160);

        let mut source_row = [0u32; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        source_row[0] = 0x11;
        source_row[1] = 0x22;
        source_row[2] = 0x33;

        let mut destination = [0u32; 4];
        write_scaled_source_row_generic(&mut destination, &source_row, cache.destination_column_source_runs.as_slice(), 1);

        assert_eq!(destination, [0x11, 0x22, 0x22, 0x33]);
    }
}
