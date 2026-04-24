use crate::desktop_shell::native_software_compositor::{NativeSoftwareCompositorRect, NativeSoftwareCompositorTarget};
use crate::views::viewport::viewport_frame_presentation::copy_raw_gba_scanline_row_to_packed_buffer;
use emulation_gba_machine::GbaMachineVisibleFrame;

const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_HORIZONTAL_PIXEL_COUNT;
const GBA_VISIBLE_SCANLINE_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT;
const OPAQUE_BLACK_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);

pub(crate) struct NativeGbaViewportCompositorCache {
    scaled_destination_width: usize,
    scaled_destination_height: usize,
    source_column_indices: Vec<usize>,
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
            source_column_indices: Vec::new(),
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
        for destination_row_index in clipped_destination_rect.top..clipped_destination_rect.bottom {
            let relative_destination_row_index = (destination_row_index - destination_rect.top) as usize;
            let source_row_index = self.source_row_indices[relative_destination_row_index];
            if self.cached_source_row_index != Some(source_row_index) {
                self.refresh_scaled_row(visible_frame, source_row_index);
            }

            let target_row_start = destination_row_index as usize * target.stride + clipped_destination_rect.left as usize;
            let target_row_end = target_row_start + clipped_destination_rect.width() as usize;
            target.pixels[target_row_start..target_row_end].copy_from_slice(&self.scaled_row[clipped_left_offset..clipped_right_offset]);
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
        self.source_column_indices.resize(destination_width, 0);
        self.source_row_indices.resize(destination_height, 0);
        self.scaled_row
            .resize(destination_width, OPAQUE_BLACK_COLOR32_PACKED);

        for destination_column_index in 0..destination_width {
            self.source_column_indices[destination_column_index] = destination_column_index * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT / destination_width;
        }
        for destination_row_index in 0..destination_height {
            self.source_row_indices[destination_row_index] = destination_row_index * GBA_VISIBLE_SCANLINE_COUNT / destination_height;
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

        for destination_column_index in 0..self.scaled_destination_width {
            self.scaled_row[destination_column_index] = self.converted_source_row[self.source_column_indices[destination_column_index]];
        }
        self.cached_source_row_index = Some(source_row_index);
    }
}
