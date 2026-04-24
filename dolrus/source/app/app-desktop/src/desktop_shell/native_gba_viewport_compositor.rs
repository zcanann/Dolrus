use crate::desktop_shell::native_software_compositor::{NativeSoftwareCompositorRect, NativeSoftwareCompositorTarget};
use crate::models::desktop::desktop_gba_frame_buffer::{GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT};
use crate::models::desktop::desktop_gba_session::DesktopGbaSessionPublishedPackedFrame;

const OPAQUE_BLACK_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);

pub(crate) struct NativeGbaViewportCompositorCache {
    scaled_destination_width: usize,
    scaled_destination_height: usize,
    exact_integer_scale_factor: Option<usize>,
    horizontal_integer_scale_factor: Option<usize>,
    source_column_destination_starts: [usize; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT + 1],
    source_row_indices: Vec<usize>,
    scaled_source_rows: Vec<u32>,
    integer_scaled_source_row_scratch: Vec<u32>,
    scaled_source_row_validity: [bool; GBA_VISIBLE_SCANLINE_COUNT],
    cached_frame_serial: Option<u64>,
}

impl Default for NativeGbaViewportCompositorCache {
    fn default() -> Self {
        Self {
            scaled_destination_width: 0,
            scaled_destination_height: 0,
            exact_integer_scale_factor: None,
            horizontal_integer_scale_factor: None,
            source_column_destination_starts: [0; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT + 1],
            source_row_indices: Vec::new(),
            scaled_source_rows: Vec::new(),
            integer_scaled_source_row_scratch: Vec::new(),
            scaled_source_row_validity: [false; GBA_VISIBLE_SCANLINE_COUNT],
            cached_frame_serial: None,
        }
    }
}

impl NativeGbaViewportCompositorCache {
    pub(crate) fn render_visible_frame_nearest(
        &mut self,
        target: &mut NativeSoftwareCompositorTarget<'_>,
        packed_frame: &DesktopGbaSessionPublishedPackedFrame,
        frame_serial: u64,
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
        self.refresh_source_frame_if_needed(frame_serial);

        if let Some(exact_integer_scale_factor) = self.exact_integer_scale_factor {
            self.render_visible_frame_exact_integer_scale(target, packed_frame, destination_rect, clipped_destination_rect, exact_integer_scale_factor);
            return;
        }

        let clipped_left_offset = (clipped_destination_rect.left - destination_rect.left) as usize;

        let mut destination_row_index = clipped_destination_rect.top;
        while destination_row_index < clipped_destination_rect.bottom {
            let relative_destination_row_index = (destination_row_index - destination_rect.top) as usize;
            let source_row_index = self.source_row_indices[relative_destination_row_index];
            if !self.scaled_source_row_validity[source_row_index] {
                self.refresh_scaled_source_row(source_row_index, packed_frame);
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
        self.exact_integer_scale_factor = exact_integer_scale_factor(destination_width, destination_height);
        self.horizontal_integer_scale_factor = (destination_width % GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT == 0)
            .then_some(destination_width / GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT)
            .filter(|&scale_factor| scale_factor > 1);
        self.source_row_indices.resize(destination_height, 0);
        self.scaled_source_rows
            .resize(destination_width * GBA_VISIBLE_SCANLINE_COUNT, OPAQUE_BLACK_COLOR32_PACKED);
        self.integer_scaled_source_row_scratch
            .resize(destination_width, OPAQUE_BLACK_COLOR32_PACKED);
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

    fn refresh_source_frame_if_needed(
        &mut self,
        frame_serial: u64,
    ) {
        if self.cached_frame_serial == Some(frame_serial) {
            return;
        }

        self.cached_frame_serial = Some(frame_serial);
        self.scaled_source_row_validity = [false; GBA_VISIBLE_SCANLINE_COUNT];
    }

    fn refresh_scaled_source_row(
        &mut self,
        source_row_index: usize,
        packed_frame: &DesktopGbaSessionPublishedPackedFrame,
    ) {
        let packed_source_row = packed_frame.scanline_pixels(source_row_index);
        let scaled_source_row_start = source_row_index * self.scaled_destination_width;
        let scaled_source_row_end = scaled_source_row_start + self.scaled_destination_width;
        let scaled_source_row = &mut self.scaled_source_rows[scaled_source_row_start..scaled_source_row_end];

        if self.scaled_destination_width == GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            scaled_source_row.copy_from_slice(packed_source_row);
            self.scaled_source_row_validity[source_row_index] = true;
            return;
        }

        if let Some(horizontal_integer_scale_factor) = self.horizontal_integer_scale_factor {
            write_integer_scaled_source_row(scaled_source_row, packed_source_row, horizontal_integer_scale_factor);
        } else {
            let mut source_column_index = 0;
            while source_column_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
                let destination_start = self.source_column_destination_starts[source_column_index];
                let destination_end = self.source_column_destination_starts[source_column_index + 1];
                if destination_end > destination_start {
                    write_repeated_color_span(
                        &mut scaled_source_row[destination_start..destination_end],
                        packed_source_row[source_column_index],
                    );
                }
                source_column_index += 1;
            }
        }
        self.scaled_source_row_validity[source_row_index] = true;
    }

    fn render_visible_frame_exact_integer_scale(
        &mut self,
        target: &mut NativeSoftwareCompositorTarget<'_>,
        packed_frame: &DesktopGbaSessionPublishedPackedFrame,
        destination_rect: NativeSoftwareCompositorRect,
        clipped_destination_rect: NativeSoftwareCompositorRect,
        integer_scale_factor: usize,
    ) {
        let clipped_left_offset = (clipped_destination_rect.left - destination_rect.left) as usize;
        let clipped_width = clipped_destination_rect.width() as usize;

        let mut source_row_index = 0usize;
        while source_row_index < GBA_VISIBLE_SCANLINE_COUNT {
            let source_row_destination_top = destination_rect.top + (source_row_index * integer_scale_factor) as i32;
            let source_row_destination_bottom = source_row_destination_top + integer_scale_factor as i32;
            if source_row_destination_bottom <= clipped_destination_rect.top {
                source_row_index += 1;
                continue;
            }
            if source_row_destination_top >= clipped_destination_rect.bottom {
                break;
            }

            let packed_source_row = packed_frame.scanline_pixels(source_row_index);
            let scratch_row = &mut self.integer_scaled_source_row_scratch[..self.scaled_destination_width];
            write_integer_scaled_source_row(scratch_row, packed_source_row, integer_scale_factor);

            let visible_destination_row_start = source_row_destination_top.max(clipped_destination_rect.top);
            let visible_destination_row_end = source_row_destination_bottom.min(clipped_destination_rect.bottom);
            let visible_scratch_row = &scratch_row[clipped_left_offset..clipped_left_offset + clipped_width];
            let mut destination_row_index = visible_destination_row_start;
            while destination_row_index < visible_destination_row_end {
                let target_row_start = destination_row_index as usize * target.stride + clipped_destination_rect.left as usize;
                let target_row_end = target_row_start + clipped_width;
                target.pixels[target_row_start..target_row_end].copy_from_slice(visible_scratch_row);
                destination_row_index += 1;
            }

            source_row_index += 1;
        }
    }
}

fn exact_integer_scale_factor(
    destination_width: usize,
    destination_height: usize,
) -> Option<usize> {
    if destination_width % GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT != 0 || destination_height % GBA_VISIBLE_SCANLINE_COUNT != 0 {
        return None;
    }

    let horizontal_integer_scale_factor = destination_width / GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
    let vertical_integer_scale_factor = destination_height / GBA_VISIBLE_SCANLINE_COUNT;
    (horizontal_integer_scale_factor >= 2 && horizontal_integer_scale_factor == vertical_integer_scale_factor).then_some(horizontal_integer_scale_factor)
}

fn write_repeated_color_span(
    destination: &mut [u32],
    color: u32,
) {
    destination.fill(color);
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
    use super::{
        GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT, NativeGbaViewportCompositorCache, exact_integer_scale_factor,
        write_integer_scaled_source_row, write_repeated_color_span,
    };
    use crate::desktop_shell::native_software_compositor::{NativeSoftwareCompositorRect, NativeSoftwareCompositorTarget};
    use crate::models::desktop::desktop_gba_frame_buffer::packed_gba_color_from_raw;
    use crate::models::desktop::desktop_gba_session::DesktopGbaSessionPublishedPackedFrame;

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
    fn exact_integer_scale_factor_detects_two_x_or_greater_exact_scales() {
        assert_eq!(exact_integer_scale_factor(480, 320), Some(2));
        assert_eq!(exact_integer_scale_factor(960, 640), Some(4));
        assert_eq!(exact_integer_scale_factor(240, 160), None);
        assert_eq!(exact_integer_scale_factor(999, 666), None);
    }

    #[test]
    fn render_visible_frame_nearest_uses_exact_integer_scale_fast_path() {
        let mut cache = NativeGbaViewportCompositorCache::default();
        let mut published_frame = DesktopGbaSessionPublishedPackedFrame::new();
        published_frame.band_pixels_mut(0)[0] = 0xAABBCCDD;
        published_frame.band_pixels_mut(0)[1] = 0x11223344;

        let mut target_pixels = vec![0u32; 480 * 320];
        let mut target = NativeSoftwareCompositorTarget {
            pixels: &mut target_pixels,
            width: 480,
            height: 320,
            stride: 480,
        };

        cache.render_visible_frame_nearest(
            &mut target,
            &published_frame,
            1,
            NativeSoftwareCompositorRect {
                left: 0,
                top: 0,
                right: 480,
                bottom: 320,
            },
            NativeSoftwareCompositorRect {
                left: 0,
                top: 0,
                right: 480,
                bottom: 320,
            },
        );

        assert_eq!(target.pixels[0], 0xAABBCCDD);
        assert_eq!(target.pixels[1], 0xAABBCCDD);
        assert_eq!(target.pixels[2], 0x11223344);
        assert_eq!(target.pixels[480], 0xAABBCCDD);
        assert_eq!(target.pixels[481], 0xAABBCCDD);
        assert_eq!(target.pixels[482], 0x11223344);
        assert_eq!(target.pixels[(GBA_VISIBLE_SCANLINE_COUNT * 2 - 1) * 480], 0);
    }
}
