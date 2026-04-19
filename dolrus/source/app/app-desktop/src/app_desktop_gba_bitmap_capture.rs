use std::fs;
use std::path::{Path, PathBuf};

use common_errors::DolrusError;

const BMP_FILE_HEADER_SIZE: usize = 14;
const BMP_INFO_HEADER_SIZE: u32 = 40;
const BMP_BITS_PER_PIXEL: u16 = 32;
const BMP_COMPRESSION_RGB: u32 = 0;
const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = 240;
const SINGLE_CONSOLE_BITMAP_CAPTURE_HEIGHT: usize = 172;
const SINGLE_CONSOLE_BITMAP_CAPTURE_BANNER_HEIGHT: usize = 12;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDesktopGbaBitmapCapture {
    file_path: PathBuf,
    width: usize,
    height: usize,
    rgba_bytes: Vec<u8>,
}

impl AppDesktopGbaBitmapCapture {
    pub fn file_path(&self) -> &Path {
        &self.file_path
    }

    pub const fn width(&self) -> usize {
        self.width
    }

    pub const fn height(&self) -> usize {
        self.height
    }

    pub fn rgba_bytes(&self) -> &[u8] {
        &self.rgba_bytes
    }

    #[cfg(test)]
    pub(crate) fn new_for_tests(
        file_path: PathBuf,
        width: usize,
        height: usize,
        rgba_bytes: Vec<u8>,
    ) -> Self {
        Self {
            file_path,
            width,
            height,
            rgba_bytes,
        }
    }
}

pub fn load_gba_bitmap_capture_from_file(bitmap_file_path: &Path) -> Result<AppDesktopGbaBitmapCapture, DolrusError> {
    let bitmap_bytes = fs::read(bitmap_file_path).map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not read the GBA bitmap capture '{}' for the native viewer: {error}",
            bitmap_file_path.display()
        ))
    })?;
    let (width, height, rgba_bytes) = normalize_single_console_bitmap_capture(decode_gba_bitmap_capture_bytes(&bitmap_bytes, bitmap_file_path)?);

    Ok(AppDesktopGbaBitmapCapture {
        file_path: bitmap_file_path.to_path_buf(),
        width,
        height,
        rgba_bytes,
    })
}

fn normalize_single_console_bitmap_capture(bitmap_capture: (usize, usize, Vec<u8>)) -> (usize, usize, Vec<u8>) {
    let (width, height, rgba_bytes) = bitmap_capture;
    if width != GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT || height != SINGLE_CONSOLE_BITMAP_CAPTURE_HEIGHT {
        return (width, height, rgba_bytes);
    }

    let cropped_height = height - SINGLE_CONSOLE_BITMAP_CAPTURE_BANNER_HEIGHT;
    let source_row_stride = width * 4;
    let source_start = SINGLE_CONSOLE_BITMAP_CAPTURE_BANNER_HEIGHT * source_row_stride;
    let source_end = source_start + (cropped_height * source_row_stride);

    (width, cropped_height, rgba_bytes[source_start..source_end].to_vec())
}

fn decode_gba_bitmap_capture_bytes(
    bitmap_bytes: &[u8],
    bitmap_file_path: &Path,
) -> Result<(usize, usize, Vec<u8>), DolrusError> {
    if bitmap_bytes.len() < BMP_FILE_HEADER_SIZE {
        return Err(DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because it is smaller than a BMP file header",
            bitmap_file_path.display()
        )));
    }

    if &bitmap_bytes[0..2] != b"BM" {
        return Err(DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because it is not a BMP file",
            bitmap_file_path.display()
        )));
    }

    let pixel_data_offset = read_bitmap_u32(bitmap_bytes, 10, bitmap_file_path, "pixel data offset")? as usize;
    let info_header_size = read_bitmap_u32(bitmap_bytes, 14, bitmap_file_path, "info header size")?;
    if info_header_size < BMP_INFO_HEADER_SIZE {
        return Err(DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because it uses an unsupported BMP info header size of {} bytes",
            bitmap_file_path.display(),
            info_header_size,
        )));
    }

    if bitmap_bytes.len() < BMP_FILE_HEADER_SIZE + info_header_size as usize {
        return Err(DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because the BMP info header is truncated",
            bitmap_file_path.display()
        )));
    }

    let bitmap_width = read_bitmap_i32(bitmap_bytes, 18, bitmap_file_path, "width")?;
    let bitmap_height = read_bitmap_i32(bitmap_bytes, 22, bitmap_file_path, "height")?;
    let plane_count = read_bitmap_u16(bitmap_bytes, 26, bitmap_file_path, "plane count")?;
    let bits_per_pixel = read_bitmap_u16(bitmap_bytes, 28, bitmap_file_path, "bits per pixel")?;
    let compression = read_bitmap_u32(bitmap_bytes, 30, bitmap_file_path, "compression")?;

    if bitmap_width <= 0 {
        return Err(DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because the BMP width {} is invalid",
            bitmap_file_path.display(),
            bitmap_width,
        )));
    }

    if bitmap_height == 0 {
        return Err(DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because the BMP height is zero",
            bitmap_file_path.display()
        )));
    }

    if plane_count != 1 {
        return Err(DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because BMP planes={} is unsupported",
            bitmap_file_path.display(),
            plane_count,
        )));
    }

    if bits_per_pixel != BMP_BITS_PER_PIXEL {
        return Err(DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because only 32-bit BMP captures are supported, but this file uses {} bits per pixel",
            bitmap_file_path.display(),
            bits_per_pixel,
        )));
    }

    if compression != BMP_COMPRESSION_RGB {
        return Err(DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because compressed BMP captures are unsupported",
            bitmap_file_path.display()
        )));
    }

    let bitmap_width = usize::try_from(bitmap_width).map_err(|_| {
        DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because the BMP width does not fit in memory",
            bitmap_file_path.display()
        ))
    })?;
    let bitmap_height_absolute = usize::try_from(bitmap_height.unsigned_abs()).map_err(|_| {
        DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because the BMP height does not fit in memory",
            bitmap_file_path.display()
        ))
    })?;
    let source_row_stride = bitmap_width.checked_mul(4).ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop could not decode '{}' because the BMP row stride overflowed",
            bitmap_file_path.display()
        ))
    })?;
    let source_pixel_data_size = source_row_stride
        .checked_mul(bitmap_height_absolute)
        .ok_or_else(|| {
            DolrusError::new(format!(
                "app-desktop could not decode '{}' because the BMP pixel payload overflowed",
                bitmap_file_path.display()
            ))
        })?;
    let source_pixel_data_end = pixel_data_offset
        .checked_add(source_pixel_data_size)
        .ok_or_else(|| {
            DolrusError::new(format!(
                "app-desktop could not decode '{}' because the BMP pixel offset overflowed",
                bitmap_file_path.display()
            ))
        })?;
    let minimum_pixel_data_offset = BMP_FILE_HEADER_SIZE + info_header_size as usize;

    if pixel_data_offset < minimum_pixel_data_offset {
        return Err(DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because the BMP pixel payload starts inside the header",
            bitmap_file_path.display()
        )));
    }

    if source_pixel_data_end > bitmap_bytes.len() {
        return Err(DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because the BMP pixel payload is truncated",
            bitmap_file_path.display()
        )));
    }

    let mut rgba_bytes = vec![0u8; source_pixel_data_size];
    for target_row in 0..bitmap_height_absolute {
        let source_row = if bitmap_height > 0 {
            bitmap_height_absolute - target_row - 1
        } else {
            target_row
        };
        let source_row_start = pixel_data_offset + (source_row * source_row_stride);
        let target_row_start = target_row * source_row_stride;

        for pixel_index in 0..bitmap_width {
            let source_pixel_start = source_row_start + (pixel_index * 4);
            let target_pixel_start = target_row_start + (pixel_index * 4);

            rgba_bytes[target_pixel_start] = bitmap_bytes[source_pixel_start + 2];
            rgba_bytes[target_pixel_start + 1] = bitmap_bytes[source_pixel_start + 1];
            rgba_bytes[target_pixel_start + 2] = bitmap_bytes[source_pixel_start];
            rgba_bytes[target_pixel_start + 3] = bitmap_bytes[source_pixel_start + 3];
        }
    }

    Ok((bitmap_width, bitmap_height_absolute, rgba_bytes))
}

fn read_bitmap_u16(
    bitmap_bytes: &[u8],
    offset: usize,
    bitmap_file_path: &Path,
    field_name: &str,
) -> Result<u16, DolrusError> {
    let field_bytes = bitmap_bytes.get(offset..offset + 2).ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because the BMP {} field is truncated",
            bitmap_file_path.display(),
            field_name,
        ))
    })?;

    Ok(u16::from_le_bytes([field_bytes[0], field_bytes[1]]))
}

fn read_bitmap_u32(
    bitmap_bytes: &[u8],
    offset: usize,
    bitmap_file_path: &Path,
    field_name: &str,
) -> Result<u32, DolrusError> {
    let field_bytes = bitmap_bytes.get(offset..offset + 4).ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because the BMP {} field is truncated",
            bitmap_file_path.display(),
            field_name,
        ))
    })?;

    Ok(u32::from_le_bytes([field_bytes[0], field_bytes[1], field_bytes[2], field_bytes[3]]))
}

fn read_bitmap_i32(
    bitmap_bytes: &[u8],
    offset: usize,
    bitmap_file_path: &Path,
    field_name: &str,
) -> Result<i32, DolrusError> {
    let field_bytes = bitmap_bytes.get(offset..offset + 4).ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop could not decode the GBA bitmap capture '{}' because the BMP {} field is truncated",
            bitmap_file_path.display(),
            field_name,
        ))
    })?;

    Ok(i32::from_le_bytes([field_bytes[0], field_bytes[1], field_bytes[2], field_bytes[3]]))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{load_gba_bitmap_capture_from_file, normalize_single_console_bitmap_capture};

    #[test]
    fn load_gba_bitmap_capture_from_file_decodes_bottom_up_32_bit_bmps_into_top_down_rgba() {
        let bitmap_file_path = create_temporary_bitmap_file_path("decode-bottom-up");
        let bitmap_bytes = build_test_bitmap_bytes(
            2,
            2,
            true,
            &[
                [0x01, 0x02, 0x03, 0xFF],
                [0x04, 0x05, 0x06, 0xFF],
                [0x07, 0x08, 0x09, 0xFF],
                [0x0A, 0x0B, 0x0C, 0xFF],
            ],
        );
        fs::write(&bitmap_file_path, bitmap_bytes).unwrap();

        let bitmap_capture = load_gba_bitmap_capture_from_file(&bitmap_file_path).unwrap();

        assert_eq!(bitmap_capture.width(), 2);
        assert_eq!(bitmap_capture.height(), 2);
        assert_eq!(
            bitmap_capture.rgba_bytes(),
            [
                0x01, 0x02, 0x03, 0xFF, 0x04, 0x05, 0x06, 0xFF, 0x07, 0x08, 0x09, 0xFF, 0x0A, 0x0B, 0x0C, 0xFF,
            ]
        );

        fs::remove_file(bitmap_file_path).unwrap();
    }

    #[test]
    fn load_gba_bitmap_capture_from_file_rejects_non_bmp_files() {
        let bitmap_file_path = create_temporary_bitmap_file_path("decode-invalid-signature");
        fs::write(&bitmap_file_path, [0u8; 64]).unwrap();

        let error = load_gba_bitmap_capture_from_file(&bitmap_file_path).unwrap_err();

        assert!(error.message().contains("it is not a BMP file"));

        fs::remove_file(bitmap_file_path).unwrap();
    }

    #[test]
    fn load_gba_bitmap_capture_from_file_rejects_non_32_bit_bmps() {
        let bitmap_file_path = create_temporary_bitmap_file_path("decode-invalid-bpp");
        let mut bitmap_bytes = build_test_bitmap_bytes(1, 1, true, &[[0x11, 0x22, 0x33, 0xFF]]);
        bitmap_bytes[28..30].copy_from_slice(&24u16.to_le_bytes());
        fs::write(&bitmap_file_path, bitmap_bytes).unwrap();

        let error = load_gba_bitmap_capture_from_file(&bitmap_file_path).unwrap_err();

        assert!(
            error
                .message()
                .contains("only 32-bit BMP captures are supported")
        );

        fs::remove_file(bitmap_file_path).unwrap();
    }

    #[test]
    fn load_gba_bitmap_capture_from_file_rejects_truncated_info_header_size_fields() {
        let bitmap_file_path = create_temporary_bitmap_file_path("decode-truncated-info-header-size");
        fs::write(&bitmap_file_path, [b'B', b'M', 0, 0, 0, 0, 0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0]).unwrap();

        let error = load_gba_bitmap_capture_from_file(&bitmap_file_path).unwrap_err();

        assert!(
            error
                .message()
                .contains("BMP info header size field is truncated")
        );

        fs::remove_file(bitmap_file_path).unwrap();
    }

    #[test]
    fn load_gba_bitmap_capture_from_file_rejects_pixel_payload_offsets_inside_the_header() {
        let bitmap_file_path = create_temporary_bitmap_file_path("decode-invalid-pixel-offset");
        let mut bitmap_bytes = build_test_bitmap_bytes(1, 1, true, &[[0x11, 0x22, 0x33, 0xFF]]);
        bitmap_bytes[10..14].copy_from_slice(&16u32.to_le_bytes());
        fs::write(&bitmap_file_path, bitmap_bytes).unwrap();

        let error = load_gba_bitmap_capture_from_file(&bitmap_file_path).unwrap_err();

        assert!(
            error
                .message()
                .contains("BMP pixel payload starts inside the header")
        );

        fs::remove_file(bitmap_file_path).unwrap();
    }

    #[test]
    fn normalize_single_console_bitmap_capture_crops_the_headless_banner_for_single_console_frames() {
        let source_height = super::SINGLE_CONSOLE_BITMAP_CAPTURE_HEIGHT;
        let source_width = super::GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let mut rgba_bytes = vec![0u8; source_width * source_height * 4];
        let source_row_stride = source_width * 4;

        for row in 0..source_height {
            let row_start = row * source_row_stride;
            rgba_bytes[row_start] = u8::try_from(row).unwrap();
            rgba_bytes[row_start + 3] = 0xFF;
        }

        let (cropped_width, cropped_height, cropped_rgba_bytes) = normalize_single_console_bitmap_capture((source_width, source_height, rgba_bytes));

        assert_eq!(cropped_width, source_width);
        assert_eq!(cropped_height, source_height - super::SINGLE_CONSOLE_BITMAP_CAPTURE_BANNER_HEIGHT);
        assert_eq!(cropped_rgba_bytes[0], u8::try_from(super::SINGLE_CONSOLE_BITMAP_CAPTURE_BANNER_HEIGHT).unwrap());
        assert_eq!(cropped_rgba_bytes[3], 0xFF);
    }

    fn build_test_bitmap_bytes(
        width: usize,
        height: usize,
        bottom_up: bool,
        rgba_pixels: &[[u8; 4]],
    ) -> Vec<u8> {
        let row_stride = width * 4;
        let pixel_data_size = row_stride * height;
        let pixel_data_offset = super::BMP_FILE_HEADER_SIZE as u32 + super::BMP_INFO_HEADER_SIZE;
        let file_size = pixel_data_offset as usize + pixel_data_size;
        let mut bitmap_bytes = Vec::with_capacity(file_size);

        bitmap_bytes.extend_from_slice(b"BM");
        bitmap_bytes.extend_from_slice(&(file_size as u32).to_le_bytes());
        bitmap_bytes.extend_from_slice(&0u16.to_le_bytes());
        bitmap_bytes.extend_from_slice(&0u16.to_le_bytes());
        bitmap_bytes.extend_from_slice(&pixel_data_offset.to_le_bytes());
        bitmap_bytes.extend_from_slice(&super::BMP_INFO_HEADER_SIZE.to_le_bytes());
        bitmap_bytes.extend_from_slice(&(width as i32).to_le_bytes());
        let signed_height = if bottom_up { height as i32 } else { -(height as i32) };
        bitmap_bytes.extend_from_slice(&signed_height.to_le_bytes());
        bitmap_bytes.extend_from_slice(&1u16.to_le_bytes());
        bitmap_bytes.extend_from_slice(&super::BMP_BITS_PER_PIXEL.to_le_bytes());
        bitmap_bytes.extend_from_slice(&super::BMP_COMPRESSION_RGB.to_le_bytes());
        bitmap_bytes.extend_from_slice(&(pixel_data_size as u32).to_le_bytes());
        bitmap_bytes.extend_from_slice(&0i32.to_le_bytes());
        bitmap_bytes.extend_from_slice(&0i32.to_le_bytes());
        bitmap_bytes.extend_from_slice(&0u32.to_le_bytes());
        bitmap_bytes.extend_from_slice(&0u32.to_le_bytes());

        for row_index in 0..height {
            let source_row_index = if bottom_up { height - row_index - 1 } else { row_index };
            for column_index in 0..width {
                let rgba_pixel = rgba_pixels[(source_row_index * width) + column_index];
                bitmap_bytes.push(rgba_pixel[2]);
                bitmap_bytes.push(rgba_pixel[1]);
                bitmap_bytes.push(rgba_pixel[0]);
                bitmap_bytes.push(rgba_pixel[3]);
            }
        }

        bitmap_bytes
    }

    fn create_temporary_bitmap_file_path(test_name: &str) -> std::path::PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        std::env::temp_dir().join(format!(
            "dolrus-app-desktop-bitmap-capture-{test_name}-{}-{unique_suffix}.bmp",
            std::process::id()
        ))
    }
}
