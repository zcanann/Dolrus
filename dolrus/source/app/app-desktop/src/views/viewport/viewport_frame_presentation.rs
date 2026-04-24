use crate::models::desktop::desktop_gba_frame_buffer::{
    GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT, sync_packed_gba_frame_buffer_from_visible_frame,
};
use emulation_gba_machine::GbaMachineVisibleFrame;
use epaint::{Color32, ColorImage};

pub fn new_client_display_buffer() -> ColorImage {
    ColorImage::filled([GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT], Color32::BLACK)
}

pub fn sync_client_display_buffer_from_visible_frame(
    display_buffer: &mut ColorImage,
    visible_frame: &GbaMachineVisibleFrame,
) {
    sync_packed_client_display_buffer_from_visible_frame(color32_pixels_as_packed_u32s(&mut display_buffer.pixels), visible_frame);
}

pub fn sync_packed_client_display_buffer_from_visible_frame(
    display_buffer: &mut [u32],
    visible_frame: &GbaMachineVisibleFrame,
) {
    sync_packed_gba_frame_buffer_from_visible_frame(display_buffer, visible_frame);
}

fn color32_pixels_as_packed_u32s(pixels: &mut [Color32]) -> &mut [u32] {
    // `Color32` is a 4-byte `[r, g, b, a]` with 4-byte alignment, so a row can be written as
    // packed `u32` values without changing its in-memory representation.
    unsafe { std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u32>(), pixels.len()) }
}
