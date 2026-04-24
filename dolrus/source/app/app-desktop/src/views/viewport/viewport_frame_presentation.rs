use emulation_gba_machine::GbaMachineVisibleFrame;
use epaint::{Color32, ColorImage};
use std::simd::{Simd, num::SimdUint};

const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_HORIZONTAL_PIXEL_COUNT;
const GBA_VISIBLE_SCANLINE_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT;
#[cfg(test)]
const GBA_COLOR_SIMD_LANE_COUNT_NARROW: usize = 16;
const OPAQUE_BLACK_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);
const GBA_COLOR_LOOKUP_TABLE_PACKED: [u32; 0x8000] = build_gba_color_lookup_table_packed();
#[cfg(test)]
static GBA_COLOR_LOOKUP_TABLE: [Color32; 0x8000] = build_gba_color_lookup_table();
const OPAQUE_ALPHA_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);

pub fn new_client_display_buffer() -> ColorImage {
    ColorImage::filled([GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT], Color32::BLACK)
}

pub fn new_packed_client_display_buffer() -> Vec<u32> {
    vec![OPAQUE_BLACK_COLOR32_PACKED; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * GBA_VISIBLE_SCANLINE_COUNT]
}

pub fn sync_client_display_buffer_from_visible_frame(
    display_buffer: &mut ColorImage,
    visible_frame: &GbaMachineVisibleFrame,
) {
    sync_packed_client_display_buffer_from_visible_frame(color32_pixels_as_packed_u32s(&mut display_buffer.pixels), visible_frame);
}

pub fn sync_client_display_buffer_from_packed_frame(
    display_buffer: &mut ColorImage,
    packed_display_buffer: &[u32],
) {
    let packed_pixels = color32_pixels_as_packed_u32s(&mut display_buffer.pixels);
    debug_assert_eq!(packed_pixels.len(), packed_display_buffer.len());
    packed_pixels.copy_from_slice(packed_display_buffer);
}

pub fn sync_packed_client_display_buffer_from_visible_frame(
    display_buffer: &mut [u32],
    visible_frame: &GbaMachineVisibleFrame,
) {
    debug_assert_eq!(display_buffer.len(), GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * GBA_VISIBLE_SCANLINE_COUNT);

    for (scanline_index, packed_scanline_pixels) in display_buffer
        .chunks_mut(GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT)
        .enumerate()
    {
        let Some(scanline_colors) = visible_frame.scanline_colors(scanline_index as u16) else {
            packed_scanline_pixels.fill(OPAQUE_BLACK_COLOR32_PACKED);
            continue;
        };

        // GBA scanline storage is a contiguous `[repr(transparent)]` wrapper over `u16`, so we can
        // reinterpret a whole row and run a packed conversion over it without per-pixel method calls.
        let raw_scanline_colors = unsafe { &*(scanline_colors as *const _ as *const [u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]) };
        copy_raw_gba_scanline_row_to_packed_buffer(packed_scanline_pixels, raw_scanline_colors);
    }
}

pub(crate) fn packed_gba_color_from_raw(raw_color: u16) -> u32 {
    GBA_COLOR_LOOKUP_TABLE_PACKED[(raw_color & 0x7FFF) as usize]
}

fn copy_raw_gba_scanline_to_color_image_row(
    scanline_pixels: &mut [Color32],
    raw_scanline_colors: &[u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
) {
    copy_raw_gba_scanline_row_to_packed_buffer(color32_pixels_as_packed_u32s(scanline_pixels), raw_scanline_colors);
}

pub(crate) fn copy_raw_gba_scanline_row_to_packed_buffer(
    packed_scanline_pixels: &mut [u32],
    raw_scanline_colors: &[u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
) {
    let mut pixel_index = 0;
    while pixel_index + 8 <= GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
        packed_scanline_pixels[pixel_index] = packed_gba_color_from_raw(raw_scanline_colors[pixel_index]);
        packed_scanline_pixels[pixel_index + 1] = packed_gba_color_from_raw(raw_scanline_colors[pixel_index + 1]);
        packed_scanline_pixels[pixel_index + 2] = packed_gba_color_from_raw(raw_scanline_colors[pixel_index + 2]);
        packed_scanline_pixels[pixel_index + 3] = packed_gba_color_from_raw(raw_scanline_colors[pixel_index + 3]);
        packed_scanline_pixels[pixel_index + 4] = packed_gba_color_from_raw(raw_scanline_colors[pixel_index + 4]);
        packed_scanline_pixels[pixel_index + 5] = packed_gba_color_from_raw(raw_scanline_colors[pixel_index + 5]);
        packed_scanline_pixels[pixel_index + 6] = packed_gba_color_from_raw(raw_scanline_colors[pixel_index + 6]);
        packed_scanline_pixels[pixel_index + 7] = packed_gba_color_from_raw(raw_scanline_colors[pixel_index + 7]);
        pixel_index += 8;
    }

    while pixel_index < GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
        packed_scanline_pixels[pixel_index] = packed_gba_color_from_raw(raw_scanline_colors[pixel_index]);
        pixel_index += 1;
    }
}

fn copy_raw_gba_scanline_to_color_image_row_simd<const LANE_COUNT: usize>(
    scanline_pixels: &mut [Color32],
    raw_scanline_colors: &[u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
) {
    let packed_scanline_pixels = color32_pixels_as_packed_u32s(scanline_pixels);
    let (raw_color_chunks, raw_color_tail) = raw_scanline_colors.as_slice().as_chunks::<LANE_COUNT>();
    let (packed_pixel_chunks, packed_pixel_tail) = packed_scanline_pixels.as_chunks_mut::<LANE_COUNT>();

    debug_assert_eq!(raw_color_tail.len(), packed_pixel_tail.len());

    for (raw_color_chunk, packed_pixel_chunk) in raw_color_chunks.iter().zip(packed_pixel_chunks.iter_mut()) {
        let raw_color_vector = Simd::<u16, LANE_COUNT>::from_array(*raw_color_chunk);
        let packed_pixel_vector = pack_gba_colors_to_color32(raw_color_vector);
        *packed_pixel_chunk = packed_pixel_vector.to_array();
    }

    for pixel_index in 0..packed_pixel_tail.len() {
        packed_pixel_tail[pixel_index] = pack_gba_color_to_color32(raw_color_tail[pixel_index]);
    }
}

fn pack_gba_colors_to_color32<const LANE_COUNT: usize>(raw_colors: Simd<u16, LANE_COUNT>) -> Simd<u32, LANE_COUNT> {
    let red = expand_gba_color_component_simd(raw_colors & Simd::splat(0x001F)).cast::<u32>();
    let green = expand_gba_color_component_simd((raw_colors >> 5) & Simd::splat(0x001F)).cast::<u32>();
    let blue = expand_gba_color_component_simd((raw_colors >> 10) & Simd::splat(0x001F)).cast::<u32>();

    red | (green << 8) | (blue << 16) | Simd::splat(OPAQUE_ALPHA_COLOR32_PACKED)
}

fn expand_gba_color_component_simd<const LANE_COUNT: usize>(component: Simd<u16, LANE_COUNT>) -> Simd<u16, LANE_COUNT> {
    (component << 3) | (component >> 2)
}

fn pack_gba_color_to_color32(raw_color: u16) -> u32 {
    u32::from_le_bytes([
        expand_gba_color_component((raw_color & 0x001F) as u8),
        expand_gba_color_component(((raw_color >> 5) & 0x001F) as u8),
        expand_gba_color_component(((raw_color >> 10) & 0x001F) as u8),
        0xFF,
    ])
}

fn color32_pixels_as_packed_u32s(pixels: &mut [Color32]) -> &mut [u32] {
    // `Color32` is a 4-byte `[r, g, b, a]` with 4-byte alignment, so a row can be written as
    // packed `u32` values without changing its in-memory representation.
    unsafe { std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u32>(), pixels.len()) }
}

#[cfg(test)]
fn gba_color_to_color32(raw_color: u16) -> Color32 {
    GBA_COLOR_LOOKUP_TABLE[(raw_color & 0x7FFF) as usize]
}

const fn expand_gba_color_component(component: u8) -> u8 {
    (component << 3) | (component >> 2)
}

#[cfg(test)]
fn gba_color_to_color32_packed(raw_color: u16) -> u32 {
    GBA_COLOR_LOOKUP_TABLE_PACKED[(raw_color & 0x7FFF) as usize]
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
const fn build_gba_color_lookup_table() -> [Color32; 0x8000] {
    let mut lookup_table = [Color32::BLACK; 0x8000];
    let mut raw_color_index = 0;
    while raw_color_index < lookup_table.len() {
        let raw_color = raw_color_index as u16;
        lookup_table[raw_color_index] = Color32::from_rgba_premultiplied(
            expand_gba_color_component((raw_color & 0x001F) as u8),
            expand_gba_color_component(((raw_color >> 5) & 0x001F) as u8),
            expand_gba_color_component(((raw_color >> 10) & 0x001F) as u8),
            0xFF,
        );
        raw_color_index += 1;
    }

    lookup_table
}

#[cfg(test)]
fn copy_raw_gba_scanline_to_color_image_row_scalar(
    scanline_pixels: &mut [Color32],
    raw_scanline_colors: &[u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
) {
    for pixel_index in 0..GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
        scanline_pixels[pixel_index] = gba_color_to_color32(raw_scanline_colors[pixel_index]);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GBA_COLOR_SIMD_LANE_COUNT_NARROW, copy_raw_gba_scanline_to_color_image_row, copy_raw_gba_scanline_to_color_image_row_scalar,
        copy_raw_gba_scanline_to_color_image_row_simd, expand_gba_color_component, gba_color_to_color32, gba_color_to_color32_packed,
    };
    use epaint::Color32;

    #[test]
    fn expands_five_bit_color_components_to_eight_bit_space() {
        assert_eq!(expand_gba_color_component(0x00), 0x00);
        assert_eq!(expand_gba_color_component(0x1F), 0xFF);
        assert_eq!(expand_gba_color_component(0x10), 0x84);
    }

    #[test]
    fn converts_raw_gba_colors_to_color32() {
        assert_eq!(gba_color_to_color32(0x0000), Color32::from_rgb(0x00, 0x00, 0x00));
        assert_eq!(gba_color_to_color32(0x001F), Color32::from_rgb(0xFF, 0x00, 0x00));
        assert_eq!(gba_color_to_color32(0x03E0), Color32::from_rgb(0x00, 0xFF, 0x00));
        assert_eq!(gba_color_to_color32(0x7C00), Color32::from_rgb(0x00, 0x00, 0xFF));
    }

    #[test]
    fn copies_raw_gba_scanline_colors_into_color_image_pixels() {
        let mut scanline_pixels = [Color32::BLACK; 240];
        let mut raw_scanline_colors = [0u16; 240];

        raw_scanline_colors[0] = 0x001F;
        raw_scanline_colors[1] = 0x03E0;
        raw_scanline_colors[2] = 0x7C00;
        raw_scanline_colors[3] = 0x7FFF;
        raw_scanline_colors[239] = 0x4210;

        copy_raw_gba_scanline_to_color_image_row(&mut scanline_pixels, &raw_scanline_colors);

        assert_eq!(scanline_pixels[0], gba_color_to_color32(0x001F));
        assert_eq!(scanline_pixels[1], gba_color_to_color32(0x03E0));
        assert_eq!(scanline_pixels[2], gba_color_to_color32(0x7C00));
        assert_eq!(scanline_pixels[3], gba_color_to_color32(0x7FFF));
        assert_eq!(scanline_pixels[239], gba_color_to_color32(0x4210));
    }

    #[test]
    fn simd_scanline_conversion_matches_scalar_reference() {
        let mut simd_pixels = [Color32::BLACK; 240];
        let mut scalar_pixels = [Color32::BLACK; 240];
        let mut raw_scanline_colors = [0u16; 240];

        for (index, raw_color) in raw_scanline_colors.iter_mut().enumerate() {
            *raw_color = (((index as u16).wrapping_mul(1973)) ^ ((index as u16) << 7) ^ 0x5A5A) & 0x7FFF;
        }

        copy_raw_gba_scanline_to_color_image_row_simd::<GBA_COLOR_SIMD_LANE_COUNT_NARROW>(&mut simd_pixels, &raw_scanline_colors);
        copy_raw_gba_scanline_to_color_image_row_scalar(&mut scalar_pixels, &raw_scanline_colors);

        assert_eq!(simd_pixels, scalar_pixels);
    }

    #[test]
    fn live_scanline_conversion_matches_scalar_reference() {
        let mut live_pixels = [Color32::BLACK; 240];
        let mut scalar_pixels = [Color32::BLACK; 240];
        let mut raw_scanline_colors = [0u16; 240];

        for (index, raw_color) in raw_scanline_colors.iter_mut().enumerate() {
            *raw_color = (((index as u16).wrapping_mul(1973)) ^ ((index as u16) << 7) ^ 0x5A5A) & 0x7FFF;
        }

        copy_raw_gba_scanline_to_color_image_row(&mut live_pixels, &raw_scanline_colors);
        copy_raw_gba_scanline_to_color_image_row_scalar(&mut scalar_pixels, &raw_scanline_colors);

        assert_eq!(live_pixels, scalar_pixels);
    }

    #[test]
    fn packed_lookup_matches_color32_lookup_reference() {
        for raw_color in [0x0000u16, 0x001F, 0x03E0, 0x7C00, 0x4210, 0x7FFF] {
            assert_eq!(
                Color32::from_rgba_premultiplied(
                    gba_color_to_color32_packed(raw_color) as u8,
                    (gba_color_to_color32_packed(raw_color) >> 8) as u8,
                    (gba_color_to_color32_packed(raw_color) >> 16) as u8,
                    (gba_color_to_color32_packed(raw_color) >> 24) as u8,
                ),
                gba_color_to_color32(raw_color)
            );
        }
    }
}
