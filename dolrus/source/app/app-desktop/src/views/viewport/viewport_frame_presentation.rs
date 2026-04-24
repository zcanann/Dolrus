use crate::models::desktop::desktop_gba_frame_buffer::{
    GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT, new_packed_gba_frame_buffer, sync_packed_gba_frame_buffer_from_visible_frame,
};
use emulation_gba_machine::GbaMachineVisibleFrame;
use epaint::{Color32, ColorImage};

pub fn new_client_display_buffer() -> ColorImage {
    ColorImage::filled([GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT], Color32::BLACK)
}

pub fn new_packed_client_display_buffer() -> Vec<u32> {
    new_packed_gba_frame_buffer()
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

pub fn sync_client_display_buffer_from_packed_buffer(
    display_buffer: &mut ColorImage,
    packed_pixels: &[u32],
) {
    let packed_display_buffer = color32_pixels_as_packed_u32s(&mut display_buffer.pixels);
    debug_assert_eq!(packed_display_buffer.len(), packed_pixels.len());
    packed_display_buffer.copy_from_slice(packed_pixels);
}

fn color32_pixels_as_packed_u32s(pixels: &mut [Color32]) -> &mut [u32] {
    // `Color32` is a 4-byte `[r, g, b, a]` with 4-byte alignment, so a row can be written as
    // packed `u32` values without changing its in-memory representation.
    unsafe { std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u32>(), pixels.len()) }
}

#[cfg(test)]
mod tests {
    use super::{new_client_display_buffer, new_packed_client_display_buffer, sync_client_display_buffer_from_packed_buffer};
    use epaint::Color32;

    #[test]
    fn packed_buffer_sync_copies_all_pixels() {
        let mut client_display_buffer = new_client_display_buffer();
        let mut packed_pixels = new_packed_client_display_buffer();
        packed_pixels[0] = u32::from_le_bytes([0x11, 0x22, 0x33, 0xFF]);
        packed_pixels[239] = u32::from_le_bytes([0x44, 0x55, 0x66, 0xFF]);

        sync_client_display_buffer_from_packed_buffer(&mut client_display_buffer, &packed_pixels);

        assert_eq!(client_display_buffer.pixels[0], Color32::from_rgba_premultiplied(0x11, 0x22, 0x33, 0xFF));
        assert_eq!(client_display_buffer.pixels[239], Color32::from_rgba_premultiplied(0x44, 0x55, 0x66, 0xFF));
    }
}
