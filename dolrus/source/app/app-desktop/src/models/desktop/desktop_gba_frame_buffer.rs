use emulation_gba_machine::GbaMachineVisibleFrame;

pub(crate) const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_HORIZONTAL_PIXEL_COUNT;
pub(crate) const GBA_VISIBLE_SCANLINE_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT;
pub(crate) const PACKED_GBA_FRAME_PIXEL_COUNT: usize = GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * GBA_VISIBLE_SCANLINE_COUNT;
const GBA_SCANLINE_CONVERSION_UNROLL_COUNT: usize = 16;
const OPAQUE_BLACK_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);
const GBA_COLOR_LOOKUP_TABLE_PACKED: [u32; 0x8000] = build_gba_color_lookup_table_packed();

#[cfg(test)]
pub(crate) fn new_packed_gba_frame_buffer() -> Vec<u32> {
    vec![OPAQUE_BLACK_COLOR32_PACKED; PACKED_GBA_FRAME_PIXEL_COUNT]
}

pub(crate) fn sync_packed_gba_frame_buffer_from_visible_frame(
    display_buffer: &mut [u32],
    visible_frame: &GbaMachineVisibleFrame,
) {
    debug_assert_eq!(display_buffer.len(), PACKED_GBA_FRAME_PIXEL_COUNT);

    sync_packed_gba_frame_buffer_row_range_from_visible_frame(display_buffer, visible_frame, 0, GBA_VISIBLE_SCANLINE_COUNT);
}

pub(crate) fn sync_packed_gba_frame_buffer_row_range_from_visible_frame(
    display_buffer: &mut [u32],
    visible_frame: &GbaMachineVisibleFrame,
    start_scanline_index: usize,
    end_scanline_index: usize,
) {
    debug_assert_eq!(display_buffer.len(), PACKED_GBA_FRAME_PIXEL_COUNT);
    debug_assert!(start_scanline_index <= end_scanline_index);
    debug_assert!(end_scanline_index <= GBA_VISIBLE_SCANLINE_COUNT);

    let band_start_pixel_index = start_scanline_index * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
    let band_end_pixel_index = end_scanline_index * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
    sync_packed_gba_frame_buffer_band_from_visible_frame(
        &mut display_buffer[band_start_pixel_index..band_end_pixel_index],
        visible_frame,
        start_scanline_index,
        end_scanline_index,
    );
}

pub(crate) fn sync_packed_gba_frame_buffer_band_from_visible_frame(
    packed_scanline_band_pixels: &mut [u32],
    visible_frame: &GbaMachineVisibleFrame,
    start_scanline_index: usize,
    end_scanline_index: usize,
) {
    debug_assert!(start_scanline_index <= end_scanline_index);
    debug_assert!(end_scanline_index <= GBA_VISIBLE_SCANLINE_COUNT);
    debug_assert_eq!(
        packed_scanline_band_pixels.len(),
        (end_scanline_index - start_scanline_index) * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT
    );

    if visible_frame.captured_scanline_count() == GBA_VISIBLE_SCANLINE_COUNT as u16 {
        sync_captured_packed_gba_frame_buffer_band_from_visible_frame(packed_scanline_band_pixels, visible_frame, start_scanline_index, end_scanline_index);
        return;
    }

    let mut scanline_index = start_scanline_index;
    while scanline_index < end_scanline_index {
        let band_scanline_index = scanline_index - start_scanline_index;
        let band_scanline_start = band_scanline_index * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let band_scanline_end = band_scanline_start + GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let packed_scanline_pixels = &mut packed_scanline_band_pixels[band_scanline_start..band_scanline_end];
        let Some(scanline_colors) = visible_frame.scanline_colors(scanline_index as u16) else {
            packed_scanline_pixels.fill(OPAQUE_BLACK_COLOR32_PACKED);
            scanline_index += 1;
            continue;
        };

        // GBA scanline storage is a contiguous `[repr(transparent)]` wrapper over `u16`, so we can
        // reinterpret a whole row and run a packed conversion over it without per-pixel method calls.
        let raw_scanline_colors = unsafe { &*(scanline_colors as *const _ as *const [u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]) };
        copy_raw_gba_scanline_row_to_packed_buffer(packed_scanline_pixels, raw_scanline_colors);
        scanline_index += 1;
    }
}

fn sync_captured_packed_gba_frame_buffer_band_from_visible_frame(
    packed_scanline_band_pixels: &mut [u32],
    visible_frame: &GbaMachineVisibleFrame,
    start_scanline_index: usize,
    end_scanline_index: usize,
) {
    let mut scanline_index = start_scanline_index;
    while scanline_index < end_scanline_index {
        let band_scanline_index = scanline_index - start_scanline_index;
        let band_scanline_start = band_scanline_index * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let band_scanline_end = band_scanline_start + GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let packed_scanline_pixels = &mut packed_scanline_band_pixels[band_scanline_start..band_scanline_end];
        let scanline_colors = visible_frame.captured_scanline_colors(scanline_index);

        // GBA scanline storage is a contiguous `[repr(transparent)]` wrapper over `u16`, so we can
        // reinterpret a whole row and run a packed conversion over it without per-pixel method calls.
        let raw_scanline_colors = unsafe { &*(scanline_colors as *const _ as *const [u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]) };
        copy_raw_gba_scanline_row_to_packed_buffer(packed_scanline_pixels, raw_scanline_colors);
        scanline_index += 1;
    }
}

#[cfg_attr(not(test), allow(dead_code))]
#[inline(always)]
pub(crate) fn packed_gba_color_from_raw(raw_color: u16) -> u32 {
    unsafe { *GBA_COLOR_LOOKUP_TABLE_PACKED.get_unchecked((raw_color & 0x7FFF) as usize) }
}

#[inline(always)]
pub(crate) fn copy_raw_gba_scanline_row_to_packed_buffer(
    packed_scanline_pixels: &mut [u32],
    raw_scanline_colors: &[u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
) {
    debug_assert_eq!(packed_scanline_pixels.len(), GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT);
    debug_assert_eq!(GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT % GBA_SCANLINE_CONVERSION_UNROLL_COUNT, 0);

    unsafe {
        let packed_scanline_pixels_ptr = packed_scanline_pixels.as_mut_ptr();
        let raw_scanline_colors_ptr = raw_scanline_colors.as_ptr();
        let lookup_table_ptr = GBA_COLOR_LOOKUP_TABLE_PACKED.as_ptr();

        let mut pixel_index = 0;
        while pixel_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            *packed_scanline_pixels_ptr.add(pixel_index) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 1) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 1) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 2) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 2) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 3) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 3) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 4) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 4) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 5) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 5) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 6) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 6) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 7) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 7) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 8) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 8) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 9) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 9) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 10) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 10) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 11) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 11) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 12) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 12) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 13) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 13) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 14) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 14) & 0x7FFF) as usize);
            *packed_scanline_pixels_ptr.add(pixel_index + 15) = *lookup_table_ptr.add((*raw_scanline_colors_ptr.add(pixel_index + 15) & 0x7FFF) as usize);
            pixel_index += GBA_SCANLINE_CONVERSION_UNROLL_COUNT;
        }
    }
}

const fn expand_gba_color_component(component: u8) -> u8 {
    (component << 3) | (component >> 2)
}

const fn build_gba_color_lookup_table_packed() -> [u32; 0x8000] {
    let mut lookup_table = [OPAQUE_BLACK_COLOR32_PACKED; 0x8000];
    let mut raw_color_index = 0;
    while raw_color_index < lookup_table.len() {
        let raw_color = raw_color_index as u16;
        lookup_table[raw_color_index] = u32::from_le_bytes([
            expand_gba_color_component((raw_color & 0x001F) as u8),
            expand_gba_color_component(((raw_color >> 5) & 0x001F) as u8),
            expand_gba_color_component(((raw_color >> 10) & 0x001F) as u8),
            0xFF,
        ]);
        raw_color_index += 1;
    }

    lookup_table
}

#[cfg(test)]
mod tests {
    use super::{
        GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, copy_raw_gba_scanline_row_to_packed_buffer, new_packed_gba_frame_buffer, packed_gba_color_from_raw,
        sync_packed_gba_frame_buffer_band_from_visible_frame,
    };
    use emulation_gba_machine::GbaMachineVisibleFrame;

    #[test]
    fn packed_frame_buffer_is_sized_for_a_gba_visible_frame() {
        assert_eq!(new_packed_gba_frame_buffer().len(), 240 * 160);
    }

    #[test]
    fn packed_lookup_matches_expected_rgb_channels() {
        assert_eq!(packed_gba_color_from_raw(0x0000), u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]));
        assert_eq!(packed_gba_color_from_raw(0x001F), u32::from_le_bytes([0xFF, 0x00, 0x00, 0xFF]));
        assert_eq!(packed_gba_color_from_raw(0x03E0), u32::from_le_bytes([0x00, 0xFF, 0x00, 0xFF]));
        assert_eq!(packed_gba_color_from_raw(0x7C00), u32::from_le_bytes([0x00, 0x00, 0xFF, 0xFF]));
    }

    #[test]
    fn raw_scanline_copy_converts_whole_rows() {
        let mut packed_scanline_pixels = [0u32; 240];
        let mut raw_scanline_colors = [0u16; 240];
        raw_scanline_colors[0] = 0x001F;
        raw_scanline_colors[1] = 0x03E0;
        raw_scanline_colors[239] = 0x7C00;

        copy_raw_gba_scanline_row_to_packed_buffer(&mut packed_scanline_pixels, &raw_scanline_colors);

        assert_eq!(packed_scanline_pixels[0], packed_gba_color_from_raw(0x001F));
        assert_eq!(packed_scanline_pixels[1], packed_gba_color_from_raw(0x03E0));
        assert_eq!(packed_scanline_pixels[239], packed_gba_color_from_raw(0x7C00));
    }

    #[test]
    fn packed_frame_band_sync_defaults_uncaptured_scanlines_to_opaque_black() {
        let visible_frame = GbaMachineVisibleFrame::new();
        let mut packed_band_pixels = vec![0u32; 2 * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT];
        sync_packed_gba_frame_buffer_band_from_visible_frame(&mut packed_band_pixels, &visible_frame, 10, 12);

        assert!(
            packed_band_pixels
                .iter()
                .all(|&packed_pixel| packed_pixel == u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]))
        );
    }
}
