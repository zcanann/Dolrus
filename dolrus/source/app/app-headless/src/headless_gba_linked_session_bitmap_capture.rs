use std::fs;
use std::path::Path;

use common_errors::DolrusError;

use crate::headless_gba_linked_session_frame_grid::{
    GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT, HeadlessGbaLinkedSessionFrameGridConsoleView, build_frame_grid_console_views,
};
use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunOutcome;

const BMP_FILE_HEADER_SIZE: u32 = 14;
const BMP_INFO_HEADER_SIZE: u32 = 40;
const BMP_PIXEL_DATA_OFFSET: u32 = BMP_FILE_HEADER_SIZE + BMP_INFO_HEADER_SIZE;
const BMP_BITS_PER_PIXEL: u16 = 32;
pub(crate) const GBA_BITMAP_CAPTURE_BANNER_HEIGHT: usize = 12;
pub(crate) const GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT: usize = GBA_BITMAP_CAPTURE_BANNER_HEIGHT + GBA_VISIBLE_SCANLINE_COUNT;
const PUBLISHED_BANNER_BACKGROUND_BGRA: [u8; 4] = [0x4B, 0x32, 0x1D, 0xFF];
const UNPUBLISHED_BANNER_BACKGROUND_BGRA: [u8; 4] = [0x24, 0x24, 0x24, 0xFF];
const BANNER_SEPARATOR_BGRA: [u8; 4] = [0x96, 0x86, 0x72, 0xFF];
const BANNER_TEXT_BGRA: [u8; 4] = [0xF1, 0xF4, 0xF7, 0xFF];

pub(crate) fn write_gba_linked_session_frame_grid_bitmap(
    output_file_path: &Path,
    run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
) -> Result<(), DolrusError> {
    if let Some(parent_directory) = output_file_path.parent() {
        if !parent_directory.as_os_str().is_empty() {
            fs::create_dir_all(parent_directory).map_err(|error| {
                DolrusError::new(format!(
                    "app-headless could not create the bitmap capture output directory '{}': {error}",
                    parent_directory.display()
                ))
            })?;
        }
    }

    let console_views = build_frame_grid_console_views(run_outcome, &[]);
    let bitmap_bytes = build_gba_linked_session_frame_grid_bitmap_bytes(&console_views)?;
    fs::write(output_file_path, bitmap_bytes).map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not write the bitmap capture output file '{}': {error}",
            output_file_path.display()
        ))
    })
}

fn build_gba_linked_session_frame_grid_bitmap_bytes(console_views: &[HeadlessGbaLinkedSessionFrameGridConsoleView]) -> Result<Vec<u8>, DolrusError> {
    let (grid_columns, grid_rows) = determine_frame_grid_dimensions(console_views.len());
    let bitmap_width = grid_columns * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
    let bitmap_height = grid_rows * GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT;
    let pixel_data = compose_bitmap_pixel_data(console_views, grid_columns, grid_rows);
    let pixel_data_size =
        u32::try_from(pixel_data.len()).map_err(|_| DolrusError::new("app-headless bitmap capture pixel payload overflowed the BMP header size limit"))?;
    let bitmap_file_size = BMP_PIXEL_DATA_OFFSET
        .checked_add(pixel_data_size)
        .ok_or_else(|| DolrusError::new("app-headless bitmap capture file size overflowed the BMP header size limit"))?;
    let bitmap_width_i32 = i32::try_from(bitmap_width).map_err(|_| DolrusError::new("app-headless bitmap capture width exceeds the BMP size limit"))?;
    let bitmap_height_i32 = i32::try_from(bitmap_height).map_err(|_| DolrusError::new("app-headless bitmap capture height exceeds the BMP size limit"))?;

    let mut bitmap_bytes = Vec::with_capacity(bitmap_file_size as usize);
    bitmap_bytes.extend_from_slice(b"BM");
    bitmap_bytes.extend_from_slice(&bitmap_file_size.to_le_bytes());
    bitmap_bytes.extend_from_slice(&0u16.to_le_bytes());
    bitmap_bytes.extend_from_slice(&0u16.to_le_bytes());
    bitmap_bytes.extend_from_slice(&BMP_PIXEL_DATA_OFFSET.to_le_bytes());
    bitmap_bytes.extend_from_slice(&BMP_INFO_HEADER_SIZE.to_le_bytes());
    bitmap_bytes.extend_from_slice(&bitmap_width_i32.to_le_bytes());
    bitmap_bytes.extend_from_slice(&bitmap_height_i32.to_le_bytes());
    bitmap_bytes.extend_from_slice(&1u16.to_le_bytes());
    bitmap_bytes.extend_from_slice(&BMP_BITS_PER_PIXEL.to_le_bytes());
    bitmap_bytes.extend_from_slice(&0u32.to_le_bytes());
    bitmap_bytes.extend_from_slice(&pixel_data_size.to_le_bytes());
    bitmap_bytes.extend_from_slice(&0i32.to_le_bytes());
    bitmap_bytes.extend_from_slice(&0i32.to_le_bytes());
    bitmap_bytes.extend_from_slice(&0u32.to_le_bytes());
    bitmap_bytes.extend_from_slice(&0u32.to_le_bytes());
    bitmap_bytes.extend_from_slice(&pixel_data);

    Ok(bitmap_bytes)
}

fn compose_bitmap_pixel_data(
    console_views: &[HeadlessGbaLinkedSessionFrameGridConsoleView],
    grid_columns: usize,
    grid_rows: usize,
) -> Vec<u8> {
    let bitmap_width = grid_columns * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
    let bitmap_height = grid_rows * GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT;
    let mut bgra_bytes = vec![0u8; bitmap_width * bitmap_height * 4];

    for alpha_index in (3..bgra_bytes.len()).step_by(4) {
        bgra_bytes[alpha_index] = 0xFF;
    }

    for (console_slot_index, console_view) in console_views.iter().enumerate() {
        let grid_column = console_slot_index % grid_columns;
        let grid_row = console_slot_index / grid_columns;
        let x_offset = grid_column * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let tile_y_offset = grid_row * GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT;
        let frame_y_offset = tile_y_offset + GBA_BITMAP_CAPTURE_BANNER_HEIGHT;

        draw_console_banner(&mut bgra_bytes, bitmap_width, bitmap_height, x_offset, tile_y_offset, console_view);
        blit_console_rgba_frame_into_bgra_bitmap(&mut bgra_bytes, bitmap_width, bitmap_height, x_offset, frame_y_offset, &console_view.rgba_bytes);
    }

    bgra_bytes
}

fn draw_console_banner(
    target_bgra_bytes: &mut [u8],
    target_width: usize,
    target_height: usize,
    x_offset: usize,
    y_offset: usize,
    console_view: &HeadlessGbaLinkedSessionFrameGridConsoleView,
) {
    let banner_background_color = if console_view.frame_index.is_some() {
        PUBLISHED_BANNER_BACKGROUND_BGRA
    } else {
        UNPUBLISHED_BANNER_BACKGROUND_BGRA
    };
    let banner_label = build_console_banner_label(console_view);

    fill_top_down_bgra_rect(
        target_bgra_bytes,
        target_width,
        target_height,
        x_offset,
        y_offset,
        GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT,
        GBA_BITMAP_CAPTURE_BANNER_HEIGHT,
        banner_background_color,
    );
    fill_top_down_bgra_rect(
        target_bgra_bytes,
        target_width,
        target_height,
        x_offset,
        y_offset + GBA_BITMAP_CAPTURE_BANNER_HEIGHT - 1,
        GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT,
        1,
        BANNER_SEPARATOR_BGRA,
    );
    draw_pixel_font_text(
        target_bgra_bytes,
        target_width,
        target_height,
        x_offset + 4,
        y_offset + 3,
        &banner_label,
        BANNER_TEXT_BGRA,
    );
}

fn build_console_banner_label(console_view: &HeadlessGbaLinkedSessionFrameGridConsoleView) -> String {
    match console_view.frame_index {
        Some(frame_index) => format!("C{} F{}", console_view.console_index, frame_index),
        None => format!("C{} NO FRAME", console_view.console_index),
    }
}

fn blit_console_rgba_frame_into_bgra_bitmap(
    target_bgra_bytes: &mut [u8],
    target_width: usize,
    target_height: usize,
    x_offset: usize,
    y_offset: usize,
    source_rgba_bytes: &[u8],
) {
    for scanline in 0..GBA_VISIBLE_SCANLINE_COUNT {
        let target_scanline = y_offset + scanline;
        let flipped_scanline = target_height - (target_scanline + 1);
        let scanline_start_index = flipped_scanline * target_width * 4;

        for pixel_index in 0..GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            let source_index = ((scanline * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT) + pixel_index) * 4;
            let target_index = scanline_start_index + ((x_offset + pixel_index) * 4);

            target_bgra_bytes[target_index] = source_rgba_bytes[source_index + 2];
            target_bgra_bytes[target_index + 1] = source_rgba_bytes[source_index + 1];
            target_bgra_bytes[target_index + 2] = source_rgba_bytes[source_index];
            target_bgra_bytes[target_index + 3] = source_rgba_bytes[source_index + 3];
        }
    }
}

fn fill_top_down_bgra_rect(
    target_bgra_bytes: &mut [u8],
    target_width: usize,
    target_height: usize,
    x_offset: usize,
    y_offset: usize,
    width: usize,
    height: usize,
    bgra_color: [u8; 4],
) {
    for y_position in y_offset..y_offset.saturating_add(height) {
        for x_position in x_offset..x_offset.saturating_add(width) {
            set_top_down_bgra_pixel(target_bgra_bytes, target_width, target_height, x_position, y_position, bgra_color);
        }
    }
}

fn draw_pixel_font_text(
    target_bgra_bytes: &mut [u8],
    target_width: usize,
    target_height: usize,
    x_offset: usize,
    y_offset: usize,
    text: &str,
    bgra_color: [u8; 4],
) {
    for (character_index, character) in text.chars().enumerate() {
        let character_x_offset = x_offset + (character_index * 4);
        draw_pixel_font_character(
            target_bgra_bytes,
            target_width,
            target_height,
            character_x_offset,
            y_offset,
            character,
            bgra_color,
        );
    }
}

fn draw_pixel_font_character(
    target_bgra_bytes: &mut [u8],
    target_width: usize,
    target_height: usize,
    x_offset: usize,
    y_offset: usize,
    character: char,
    bgra_color: [u8; 4],
) {
    for (row_index, row_bits) in pixel_font_rows(character).iter().enumerate() {
        for column_index in 0..3 {
            let pixel_mask = 0b100 >> column_index;
            if row_bits & pixel_mask == 0 {
                continue;
            }

            set_top_down_bgra_pixel(
                target_bgra_bytes,
                target_width,
                target_height,
                x_offset + column_index,
                y_offset + row_index,
                bgra_color,
            );
        }
    }
}

const fn pixel_font_rows(character: char) -> [u8; 5] {
    match character {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b001, 0b001],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        'A' => [0b111, 0b101, 0b111, 0b101, 0b101],
        'C' => [0b111, 0b100, 0b100, 0b100, 0b111],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b101, 0b111, 0b111, 0b111, 0b101],
        'O' => [0b111, 0b101, 0b101, 0b101, 0b111],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        ' ' => [0b000, 0b000, 0b000, 0b000, 0b000],
        _ => [0b000, 0b000, 0b000, 0b000, 0b000],
    }
}

fn set_top_down_bgra_pixel(
    target_bgra_bytes: &mut [u8],
    target_width: usize,
    target_height: usize,
    x_position: usize,
    y_position: usize,
    bgra_color: [u8; 4],
) {
    let Some(pixel_start_index) = top_down_bgra_pixel_start_index(target_width, target_height, x_position, y_position) else {
        return;
    };

    target_bgra_bytes[pixel_start_index..pixel_start_index + 4].copy_from_slice(&bgra_color);
}

fn top_down_bgra_pixel_start_index(
    target_width: usize,
    target_height: usize,
    x_position: usize,
    y_position: usize,
) -> Option<usize> {
    if x_position >= target_width || y_position >= target_height {
        return None;
    }

    let bmp_row = target_height - (y_position + 1);
    Some((bmp_row * target_width + x_position) * 4)
}

fn determine_frame_grid_dimensions(console_count: usize) -> (usize, usize) {
    if console_count == 0 {
        return (1, 1);
    }

    let mut grid_columns = 1usize;
    while grid_columns.saturating_mul(grid_columns) < console_count {
        grid_columns += 1;
    }
    let grid_rows = console_count.div_ceil(grid_columns);

    (grid_columns, grid_rows)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{build_gba_linked_session_frame_grid_bitmap_bytes, write_gba_linked_session_frame_grid_bitmap};
    use crate::headless_gba_linked_session_frame_grid::{
        GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT, HeadlessGbaLinkedSessionFrameGridConsoleView,
    };
    use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_on_emulation_thread};

    #[test]
    fn bitmap_capture_writer_renders_a_multi_console_frame_grid() {
        let run_outcome = run_gba_linked_session_on_emulation_thread(HeadlessGbaLinkedSessionRunConfiguration::default().with_machine_count(2)).unwrap();
        let output_file_path = create_temporary_output_file_path("multi-console-bitmap");

        write_gba_linked_session_frame_grid_bitmap(&output_file_path, &run_outcome).unwrap();

        let bitmap_bytes = fs::read(&output_file_path).unwrap();
        assert_eq!(&bitmap_bytes[..2], b"BM");
        assert_eq!(read_bmp_dimension(&bitmap_bytes, 18), (GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * 2) as i32);
        assert_eq!(read_bmp_dimension(&bitmap_bytes, 22), super::GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT as i32);

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn bitmap_capture_writer_keeps_blank_slots_in_the_square_grid_for_unpublished_consoles() {
        let run_outcome = run_gba_linked_session_on_emulation_thread(
            HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_machine_count(3)
                .with_target_completed_frame_publication_count(0),
        )
        .unwrap();
        let output_file_path = create_temporary_output_file_path("blank-square-grid-bitmap");

        write_gba_linked_session_frame_grid_bitmap(&output_file_path, &run_outcome).unwrap();

        let bitmap_bytes = fs::read(&output_file_path).unwrap();
        assert_eq!(&bitmap_bytes[..2], b"BM");
        assert_eq!(read_bmp_dimension(&bitmap_bytes, 18), (GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * 2) as i32);
        assert_eq!(
            read_bmp_dimension(&bitmap_bytes, 22),
            (super::GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT * 2) as i32
        );

        fs::remove_file(output_file_path).unwrap();
    }

    #[test]
    fn bitmap_capture_byte_builder_places_console_frames_in_row_major_order() {
        let first_console = build_test_console_view(0x10, 0x20, 0x30);
        let second_console = build_test_console_view(0x40, 0x50, 0x60);
        let third_console = build_test_console_view(0x70, 0x80, 0x90);
        let bitmap_bytes = build_gba_linked_session_frame_grid_bitmap_bytes(&[first_console, second_console, third_console]).unwrap();

        let pixel_data_offset = u32::from_le_bytes(bitmap_bytes[10..14].try_into().unwrap()) as usize;
        let pixel_data = &bitmap_bytes[pixel_data_offset..];
        let bitmap_width = GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * 2;
        let bitmap_height = read_bmp_dimension(&bitmap_bytes, 22) as usize;
        let top_left_pixel = read_bgra_pixel(pixel_data, bitmap_width, bitmap_height, 0, super::GBA_BITMAP_CAPTURE_BANNER_HEIGHT);
        let top_right_pixel = read_bgra_pixel(
            pixel_data,
            bitmap_width,
            bitmap_height,
            GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT,
            super::GBA_BITMAP_CAPTURE_BANNER_HEIGHT,
        );
        let bottom_left_pixel = read_bgra_pixel(
            pixel_data,
            bitmap_width,
            bitmap_height,
            0,
            super::GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT + super::GBA_BITMAP_CAPTURE_BANNER_HEIGHT,
        );
        let bottom_right_pixel = read_bgra_pixel(
            pixel_data,
            bitmap_width,
            bitmap_height,
            GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT,
            super::GBA_BITMAP_CAPTURE_CONSOLE_TILE_HEIGHT + super::GBA_BITMAP_CAPTURE_BANNER_HEIGHT,
        );

        assert_eq!(top_left_pixel, [0x30, 0x20, 0x10, 0xFF]);
        assert_eq!(top_right_pixel, [0x60, 0x50, 0x40, 0xFF]);
        assert_eq!(bottom_left_pixel, [0x90, 0x80, 0x70, 0xFF]);
        assert_eq!(bottom_right_pixel, [0x00, 0x00, 0x00, 0xFF]);
    }

    #[test]
    fn bitmap_capture_byte_builder_draws_banner_text_for_console_labels() {
        let bitmap_bytes = build_gba_linked_session_frame_grid_bitmap_bytes(&[build_test_console_view(0x10, 0x20, 0x30)]).unwrap();

        let pixel_data_offset = u32::from_le_bytes(bitmap_bytes[10..14].try_into().unwrap()) as usize;
        let pixel_data = &bitmap_bytes[pixel_data_offset..];
        let bitmap_width = read_bmp_dimension(&bitmap_bytes, 18) as usize;
        let bitmap_height = read_bmp_dimension(&bitmap_bytes, 22) as usize;

        assert_eq!(read_bgra_pixel(pixel_data, bitmap_width, bitmap_height, 4, 3), super::BANNER_TEXT_BGRA);
        assert_eq!(
            read_bgra_pixel(pixel_data, bitmap_width, bitmap_height, bitmap_width - 1, 0),
            super::PUBLISHED_BANNER_BACKGROUND_BGRA
        );
    }

    fn build_test_console_view(
        red: u8,
        green: u8,
        blue: u8,
    ) -> HeadlessGbaLinkedSessionFrameGridConsoleView {
        let mut rgba_bytes = vec![0u8; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * GBA_VISIBLE_SCANLINE_COUNT * 4];
        for pixel_chunk in rgba_bytes.chunks_exact_mut(4) {
            pixel_chunk[0] = red;
            pixel_chunk[1] = green;
            pixel_chunk[2] = blue;
            pixel_chunk[3] = 0xFF;
        }

        HeadlessGbaLinkedSessionFrameGridConsoleView {
            console_index: 0,
            frame_index: Some(0),
            captured_scanline_count: GBA_VISIBLE_SCANLINE_COUNT as u16,
            rgba_bytes,
            boot_label: "Skip BIOS".to_owned(),
            media_label: "Test".to_owned(),
            provenance_label: "Synthetic".to_owned(),
            rom_path_label: "none".to_owned(),
            display_label: "none".to_owned(),
            display_status_label: "none".to_owned(),
            runtime_label: "none".to_owned(),
            recent_hle_label: "none".to_owned(),
            pressed_keys_label: "NONE".to_owned(),
            last_input_step_label: "none".to_owned(),
            joybus_label: "none".to_owned(),
            last_joybus_step_label: "none".to_owned(),
            cartridge_hardware_label: "none".to_owned(),
            save_writeback_label: "none".to_owned(),
            last_save_writeback_step_label: "none".to_owned(),
        }
    }

    fn read_bmp_dimension(
        bitmap_bytes: &[u8],
        start_index: usize,
    ) -> i32 {
        i32::from_le_bytes(bitmap_bytes[start_index..start_index + 4].try_into().unwrap())
    }

    fn read_bgra_pixel(
        pixel_data: &[u8],
        bitmap_width: usize,
        bitmap_height: usize,
        x: usize,
        y: usize,
    ) -> [u8; 4] {
        let bmp_row = bitmap_height.saturating_sub(y + 1);
        let pixel_index = (bmp_row * bitmap_width + x) * 4;
        pixel_data[pixel_index..pixel_index + 4].try_into().unwrap()
    }

    fn create_temporary_output_file_path(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        std::env::temp_dir().join(format!("dolrus-app-headless-{test_name}-{}-{unique_suffix}.bmp", std::process::id()))
    }
}
