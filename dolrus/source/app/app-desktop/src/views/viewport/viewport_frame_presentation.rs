use crate::models::desktop::desktop_gba_frame_buffer::{
    GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT, copy_raw_gba_scanline_row_to_packed_buffer, packed_gba_color_from_raw,
};
use epaint::{Color32, ColorImage};
use runtime_gba_session::RuntimeGbaLinkedSessionPublishedFrame;
use std::sync::Arc;

pub const GBA_VIEWPORT_GRID_COLUMNS: usize = 2;
pub const GBA_VIEWPORT_GRID_ROWS: usize = 2;
pub const GBA_VIEWPORT_TEXTURE_WIDTH: usize = GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * GBA_VIEWPORT_GRID_COLUMNS;
pub const GBA_VIEWPORT_TEXTURE_HEIGHT: usize = GBA_VISIBLE_SCANLINE_COUNT * GBA_VIEWPORT_GRID_ROWS;
const OPAQUE_BLACK_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);

pub fn new_client_display_buffer() -> ColorImage {
    ColorImage::filled([GBA_VIEWPORT_TEXTURE_WIDTH, GBA_VIEWPORT_TEXTURE_HEIGHT], Color32::BLACK)
}

pub fn sync_client_display_buffer_from_visible_frames(
    display_buffer: &mut ColorImage,
    published_frames: &[Arc<RuntimeGbaLinkedSessionPublishedFrame>],
) {
    sync_packed_client_display_buffer_from_visible_frames(color32_pixels_as_packed_u32s(&mut display_buffer.pixels), published_frames);
}

pub fn sync_packed_client_display_buffer_from_visible_frames(
    display_buffer: &mut [u32],
    published_frames: &[Arc<RuntimeGbaLinkedSessionPublishedFrame>],
) {
    debug_assert_eq!(display_buffer.len(), GBA_VIEWPORT_TEXTURE_WIDTH * GBA_VIEWPORT_TEXTURE_HEIGHT);

    display_buffer.fill(OPAQUE_BLACK_COLOR32_PACKED);

    for (published_frame_index, published_frame) in published_frames
        .iter()
        .take(GBA_VIEWPORT_GRID_COLUMNS * GBA_VIEWPORT_GRID_ROWS)
        .enumerate()
    {
        let quadrant_column_index = published_frame_index % GBA_VIEWPORT_GRID_COLUMNS;
        let quadrant_row_index = published_frame_index / GBA_VIEWPORT_GRID_COLUMNS;
        let destination_left = quadrant_column_index * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let destination_top = quadrant_row_index * GBA_VISIBLE_SCANLINE_COUNT;
        let visible_frame = published_frame.visible_frame();

        for source_scanline_index in 0..GBA_VISIBLE_SCANLINE_COUNT {
            let destination_row_start = (destination_top + source_scanline_index) * GBA_VIEWPORT_TEXTURE_WIDTH + destination_left;
            let destination_row_end = destination_row_start + GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
            sync_packed_client_display_buffer_row_from_visible_frame(
                &mut display_buffer[destination_row_start..destination_row_end],
                visible_frame,
                source_scanline_index,
            );
        }
    }
}

fn color32_pixels_as_packed_u32s(pixels: &mut [Color32]) -> &mut [u32] {
    // `Color32` is a 4-byte `[r, g, b, a]` with 4-byte alignment, so a row can be written as
    // packed `u32` values without changing its in-memory representation.
    unsafe { std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u32>(), pixels.len()) }
}

fn sync_packed_client_display_buffer_row_from_visible_frame(
    destination_row: &mut [u32],
    visible_frame: &emulation_gba_machine::GbaMachineVisibleFrame,
    scanline_index: usize,
) {
    debug_assert_eq!(destination_row.len(), GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT);

    let known_solid_color = if visible_frame.captured_scanline_count() == GBA_VISIBLE_SCANLINE_COUNT as u16 {
        visible_frame.captured_scanline_known_solid_color(scanline_index)
    } else {
        visible_frame.scanline_known_solid_color(scanline_index as u16)
    };
    if let Some(known_solid_color) = known_solid_color {
        destination_row.fill(packed_gba_color_from_raw(known_solid_color.raw_value()));
        return;
    }

    let scanline_colors = if visible_frame.captured_scanline_count() == GBA_VISIBLE_SCANLINE_COUNT as u16 {
        Some(visible_frame.captured_scanline_colors(scanline_index))
    } else {
        visible_frame.scanline_colors(scanline_index as u16)
    };
    let Some(scanline_colors) = scanline_colors else {
        destination_row.fill(OPAQUE_BLACK_COLOR32_PACKED);
        return;
    };

    let raw_scanline_colors = unsafe { &*(scanline_colors as *const _ as *const [u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]) };
    copy_raw_gba_scanline_row_to_packed_buffer(destination_row, raw_scanline_colors);
}
