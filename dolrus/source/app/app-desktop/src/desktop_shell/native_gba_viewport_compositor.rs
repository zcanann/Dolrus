use crate::desktop_shell::native_software_compositor::{NativeSoftwareCompositorRect, NativeSoftwareCompositorTarget};
use crate::models::desktop::desktop_gba_frame_buffer::{
    GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT, copy_raw_gba_scanline_row_to_packed_buffer,
};
use common_types::ScratchVec;
use emulation_gba_machine::GbaMachineVisibleFrame;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{__m128i, _mm_set1_epi32, _mm_storeu_si128};

const OPAQUE_BLACK_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);
const SPAN64_PIXEL_COUNT: usize = 64;
const SPAN32_PIXEL_COUNT: usize = 32;
const SPAN16_PIXEL_COUNT: usize = 16;
const SPAN8_PIXEL_COUNT: usize = 8;
const SPAN4_PIXEL_COUNT: usize = 4;
const SPAN2_PIXEL_COUNT: usize = 2;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct NativeGbaViewportPackedColorRun {
    source_start: usize,
    source_end: usize,
    packed_color: u32,
}

pub(crate) struct NativeGbaViewportCompositorCache {
    scaled_destination_width: usize,
    scaled_destination_height: usize,
    horizontal_integer_scale_factor: Option<usize>,
    source_row_indices: Vec<usize>,
    packed_source_row_runs: ScratchVec<NativeGbaViewportPackedColorRun>,
    packed_source_row_scratch: [u32; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
}

impl Default for NativeGbaViewportCompositorCache {
    fn default() -> Self {
        Self {
            scaled_destination_width: 0,
            scaled_destination_height: 0,
            horizontal_integer_scale_factor: None,
            source_row_indices: Vec::new(),
            packed_source_row_runs: ScratchVec::new(),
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
        self.ensure_destination_geometry(destination_width, destination_height);
        let visible_frame_fully_captured = visible_frame.captured_scanline_count() == GBA_VISIBLE_SCANLINE_COUNT as u16;

        let clipped_left_offset = (clipped_destination_rect.left - destination_rect.left) as usize;
        let clipped_width = clipped_destination_rect.width() as usize;
        let writes_full_destination_width = clipped_left_offset == 0 && clipped_width == destination_width;
        let mut last_source_row_index = None;

        let mut destination_row_index = clipped_destination_rect.top;
        while destination_row_index < clipped_destination_rect.bottom {
            let relative_destination_row_index = (destination_row_index - destination_rect.top) as usize;
            let source_row_index = self.source_row_indices[relative_destination_row_index];
            if last_source_row_index != Some(source_row_index) {
                self.refresh_packed_source_row_scratch(visible_frame, source_row_index, visible_frame_fully_captured);
                self.rebuild_packed_source_row_runs();
                last_source_row_index = Some(source_row_index);
            }

            let target_row_start = destination_row_index as usize * target.stride + clipped_destination_rect.left as usize;
            let target_row_end = target_row_start + clipped_width;
            let destination_row = &mut target.pixels[target_row_start..target_row_end];
            if writes_full_destination_width {
                write_scaled_source_row(
                    destination_row,
                    &self.packed_source_row_scratch,
                    self.horizontal_integer_scale_factor,
                    self.packed_source_row_runs.as_slice(),
                    destination_width,
                    0,
                );
            } else {
                write_scaled_source_row(
                    destination_row,
                    &self.packed_source_row_scratch,
                    self.horizontal_integer_scale_factor,
                    self.packed_source_row_runs.as_slice(),
                    destination_width,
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

        let raw_scanline_colors = unsafe { &*(scanline_colors as *const _ as *const [u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]) };
        copy_raw_gba_scanline_row_to_packed_buffer(&mut self.packed_source_row_scratch, raw_scanline_colors);
    }

    fn rebuild_packed_source_row_runs(&mut self) {
        self.packed_source_row_runs
            .reset_with_min_capacity(GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT);
        let mut source_start = 0usize;
        while source_start < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            let packed_color = self.packed_source_row_scratch[source_start];
            let mut source_end = source_start + 1;
            while source_end < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT && self.packed_source_row_scratch[source_end] == packed_color {
                source_end += 1;
            }

            self.packed_source_row_runs
                .push(NativeGbaViewportPackedColorRun {
                    source_start,
                    source_end,
                    packed_color,
                });
            source_start = source_end;
        }
    }

    fn ensure_destination_geometry(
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
    let destination_ptr = destination.as_mut_ptr();
    let mut destination_offset = 0usize;
    let mut remaining_pixel_count = destination.len();

    unsafe {
        while remaining_pixel_count >= SPAN64_PIXEL_COUNT {
            write_repeated_color_vectors::<16>(destination_ptr.add(destination_offset), color);
            destination_offset += SPAN64_PIXEL_COUNT;
            remaining_pixel_count -= SPAN64_PIXEL_COUNT;
        }

        if remaining_pixel_count >= SPAN32_PIXEL_COUNT {
            write_repeated_color_vectors::<8>(destination_ptr.add(destination_offset), color);
            destination_offset += SPAN32_PIXEL_COUNT;
            remaining_pixel_count -= SPAN32_PIXEL_COUNT;
        }

        if remaining_pixel_count >= SPAN16_PIXEL_COUNT {
            write_repeated_color_vectors::<4>(destination_ptr.add(destination_offset), color);
            destination_offset += SPAN16_PIXEL_COUNT;
            remaining_pixel_count -= SPAN16_PIXEL_COUNT;
        }

        if remaining_pixel_count >= SPAN8_PIXEL_COUNT {
            write_repeated_color_vectors::<2>(destination_ptr.add(destination_offset), color);
            destination_offset += SPAN8_PIXEL_COUNT;
            remaining_pixel_count -= SPAN8_PIXEL_COUNT;
        }

        if remaining_pixel_count >= SPAN4_PIXEL_COUNT {
            write_repeated_color_vectors::<1>(destination_ptr.add(destination_offset), color);
            destination_offset += SPAN4_PIXEL_COUNT;
            remaining_pixel_count -= SPAN4_PIXEL_COUNT;
        }

        if remaining_pixel_count >= SPAN2_PIXEL_COUNT {
            *destination_ptr.add(destination_offset) = color;
            *destination_ptr.add(destination_offset + 1) = color;
            destination_offset += SPAN2_PIXEL_COUNT;
            remaining_pixel_count -= SPAN2_PIXEL_COUNT;
        }

        if remaining_pixel_count == 1 {
            *destination_ptr.add(destination_offset) = color;
        }
    }
}

fn write_scaled_source_row(
    destination: &mut [u32],
    source_row: &[u32],
    horizontal_integer_scale_factor: Option<usize>,
    packed_source_row_runs: &[NativeGbaViewportPackedColorRun],
    destination_width: usize,
    clipped_destination_start: usize,
) {
    if destination.len() == GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
        destination.copy_from_slice(source_row);
        return;
    }

    if let Some(horizontal_integer_scale_factor) = horizontal_integer_scale_factor {
        write_integer_scaled_source_row(destination, source_row, horizontal_integer_scale_factor);
        return;
    }

    write_scaled_source_row_from_packed_runs(destination, packed_source_row_runs, destination_width, clipped_destination_start);
}

fn write_scaled_source_row_from_packed_runs(
    destination: &mut [u32],
    packed_source_row_runs: &[NativeGbaViewportPackedColorRun],
    destination_width: usize,
    clipped_destination_start: usize,
) {
    let clipped_destination_end = clipped_destination_start + destination.len();
    for packed_source_row_run in packed_source_row_runs {
        let destination_start = ceil_divide(packed_source_row_run.source_start * destination_width, GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT);
        let destination_end = ceil_divide(packed_source_row_run.source_end * destination_width, GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT);
        let write_start = destination_start.max(clipped_destination_start);
        let write_end = destination_end.min(clipped_destination_end);
        if write_start >= write_end {
            continue;
        }

        write_repeated_color_span(
            &mut destination[write_start - clipped_destination_start..write_end - clipped_destination_start],
            packed_source_row_run.packed_color,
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
                write_repeated_color_span(&mut destination[destination_index..destination_index + horizontal_integer_scale_factor], color);
                destination_index += horizontal_integer_scale_factor;
                source_column_index += 1;
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn write_repeated_color_vectors<const VECTOR_COUNT: usize>(
    destination_ptr: *mut u32,
    color: u32,
) {
    let repeated_color_vector = unsafe { _mm_set1_epi32(color as i32) };
    let mut destination_ptr = destination_ptr;
    let mut vector_index = 0;
    while vector_index < VECTOR_COUNT {
        unsafe {
            _mm_storeu_si128(destination_ptr.cast::<__m128i>(), repeated_color_vector);
            destination_ptr = destination_ptr.add(4);
        }
        vector_index += 1;
    }
}

#[cfg(not(target_arch = "x86_64"))]
#[inline(always)]
unsafe fn write_repeated_color_vectors<const VECTOR_COUNT: usize>(
    destination_ptr: *mut u32,
    color: u32,
) {
    let mut destination_ptr = destination_ptr;
    let mut vector_index = 0;
    while vector_index < VECTOR_COUNT {
        unsafe {
            *destination_ptr = color;
            *destination_ptr.add(1) = color;
            *destination_ptr.add(2) = color;
            *destination_ptr.add(3) = color;
            destination_ptr = destination_ptr.add(4);
        }
        vector_index += 1;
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
            *destination_ptr = color;
            *destination_ptr.add(1) = color;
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
            *destination_ptr = color;
            *destination_ptr.add(1) = color;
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
        let color = unsafe { *source_row.get_unchecked(source_column_index) };
        unsafe {
            write_repeated_color_vectors::<1>(destination_ptr, color);
            destination_ptr = destination_ptr.add(4);
        }
        source_column_index += 1;
    }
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
        GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, NativeGbaViewportCompositorCache, NativeGbaViewportPackedColorRun, write_integer_scaled_source_row,
        write_repeated_color_span, write_scaled_source_row_from_packed_runs,
    };
    use crate::models::desktop::desktop_gba_frame_buffer::packed_gba_color_from_raw;

    #[test]
    fn packed_source_row_runs_collapse_uniform_rows() {
        let mut cache = NativeGbaViewportCompositorCache::default();
        cache.packed_source_row_scratch.fill(0x11);

        cache.rebuild_packed_source_row_runs();

        assert_eq!(
            cache.packed_source_row_runs.as_slice(),
            &[NativeGbaViewportPackedColorRun {
                source_start: 0,
                source_end: GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT,
                packed_color: 0x11,
            }]
        );
    }

    #[test]
    fn packed_source_row_runs_split_when_color_changes() {
        let mut cache = NativeGbaViewportCompositorCache::default();
        cache.packed_source_row_scratch.fill(0x11);
        cache.packed_source_row_scratch[48..64].fill(0x22);

        cache.rebuild_packed_source_row_runs();

        assert_eq!(
            cache.packed_source_row_runs.as_slice(),
            &[
                NativeGbaViewportPackedColorRun {
                    source_start: 0,
                    source_end: 48,
                    packed_color: 0x11,
                },
                NativeGbaViewportPackedColorRun {
                    source_start: 48,
                    source_end: 64,
                    packed_color: 0x22,
                },
                NativeGbaViewportPackedColorRun {
                    source_start: 64,
                    source_end: GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT,
                    packed_color: 0x11,
                },
            ]
        );
    }

    #[test]
    fn repeated_color_span_fills_short_and_long_runs() {
        let mut pixels = [0u32; 97];

        write_repeated_color_span(&mut pixels[0..1], 0x11);
        write_repeated_color_span(&mut pixels[1..33], 0x22);
        write_repeated_color_span(&mut pixels[33..97], 0x33);

        assert_eq!(pixels[0], 0x11);
        assert!(pixels[1..33].iter().all(|&pixel| pixel == 0x22));
        assert!(pixels[33..97].iter().all(|&pixel| pixel == 0x33));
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
    fn scaled_source_row_from_packed_runs_reads_only_the_requested_clipped_columns() {
        let packed_source_row_runs = [
            NativeGbaViewportPackedColorRun {
                source_start: 0,
                source_end: 1,
                packed_color: 0x11,
            },
            NativeGbaViewportPackedColorRun {
                source_start: 1,
                source_end: 2,
                packed_color: 0x22,
            },
            NativeGbaViewportPackedColorRun {
                source_start: 2,
                source_end: 3,
                packed_color: 0x33,
            },
        ];
        let mut destination = [0u32; 4];

        write_scaled_source_row_from_packed_runs(&mut destination, &packed_source_row_runs, 480, 1);

        assert_eq!(destination, [0x11, 0x22, 0x22, 0x33]);
    }

    #[test]
    fn scaled_source_row_from_packed_runs_turns_uniform_rows_into_single_large_write() {
        let packed_source_row_runs = [NativeGbaViewportPackedColorRun {
            source_start: 0,
            source_end: GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT,
            packed_color: 0xAA55AA55,
        }];
        let mut destination = [0u32; 640];

        write_scaled_source_row_from_packed_runs(&mut destination, &packed_source_row_runs, 640, 0);

        assert!(destination.iter().all(|&pixel| pixel == 0xAA55AA55));
    }
}
