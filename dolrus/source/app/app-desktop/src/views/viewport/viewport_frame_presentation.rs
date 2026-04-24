use crate::models::desktop::desktop_gba_frame_buffer::{
    GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT, sync_packed_gba_frame_buffer_from_visible_frame,
};
use crate::models::desktop::desktop_gba_session::DesktopGbaSessionPublishedPackedFrame;
use emulation_gba_machine::GbaMachineVisibleFrame;
use epaint::{Color32, ColorImage};

pub fn new_client_display_buffer() -> ColorImage {
    ColorImage::filled([GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT], Color32::BLACK)
}

#[cfg(test)]
pub fn new_packed_client_display_buffer() -> Vec<u32> {
    vec![0; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * GBA_VISIBLE_SCANLINE_COUNT]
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

pub fn sync_client_display_buffer_from_packed_frame(
    display_buffer: &mut ColorImage,
    packed_frame: &DesktopGbaSessionPublishedPackedFrame,
) {
    let packed_display_buffer = color32_pixels_as_packed_u32s(&mut display_buffer.pixels);
    packed_frame.copy_pixels_into(packed_display_buffer);
}

fn color32_pixels_as_packed_u32s(pixels: &mut [Color32]) -> &mut [u32] {
    // `Color32` is a 4-byte `[r, g, b, a]` with 4-byte alignment, so a row can be written as
    // packed `u32` values without changing its in-memory representation.
    unsafe { std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u32>(), pixels.len()) }
}

#[cfg(test)]
mod tests {
    use super::{new_client_display_buffer, sync_client_display_buffer_from_packed_frame};
    use crate::models::desktop::desktop_gba_session::DesktopGbaSessionPublishedPackedFrame;
    use epaint::Color32;

    #[test]
    fn packed_frame_sync_copies_all_pixels() {
        let mut client_display_buffer = new_client_display_buffer();
        let mut packed_frame = DesktopGbaSessionPublishedPackedFrame::new();
        packed_frame.band_pixels_mut(0)[0] = u32::from_le_bytes([0x11, 0x22, 0x33, 0xFF]);
        packed_frame.band_pixels_mut(0)[239] = u32::from_le_bytes([0x44, 0x55, 0x66, 0xFF]);

        sync_client_display_buffer_from_packed_frame(&mut client_display_buffer, &packed_frame);

        assert_eq!(client_display_buffer.pixels[0], Color32::from_rgba_premultiplied(0x11, 0x22, 0x33, 0xFF));
        assert_eq!(client_display_buffer.pixels[239], Color32::from_rgba_premultiplied(0x44, 0x55, 0x66, 0xFF));
    }
}
