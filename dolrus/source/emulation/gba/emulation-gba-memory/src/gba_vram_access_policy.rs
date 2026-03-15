use common_errors::DolrusError;
use emulation_gba_io::GbaDisplayControl;

const GBA_VRAM_START_ADDRESS: u32 = 0x0600_0000;
const GBA_VRAM_LOCAL_WINDOW_MASK: u32 = 0x0001_FFFF;
const GBA_VRAM_BYTE_COUNT: u32 = 0x0001_8000;
const GBA_VRAM_VISIBLE_BYTE_WRITE_LIMIT_TEXT_AND_AFFINE_MODES: u32 = 0x0001_0000;
const GBA_VRAM_VISIBLE_BYTE_WRITE_LIMIT_BITMAP_MODES: u32 = 0x0001_4000;
const GBA_VRAM_BITMAP_MODE_INVALID_UPPER_MIRROR_END: u32 = 0x0001_C000;

pub(crate) fn vram_aligned_store_is_writable(
    address: u32,
    display_control: GbaDisplayControl,
) -> Result<bool, DolrusError> {
    Ok(!vram_reads_as_zero(address, display_control)?)
}

pub(crate) fn vram_byte_store_is_writable(
    address: u32,
    display_control: GbaDisplayControl,
) -> Result<bool, DolrusError> {
    let local_window_address = vram_local_window_address(address)?;
    let visible_byte_write_limit = if display_control.is_bitmap_mode() {
        GBA_VRAM_VISIBLE_BYTE_WRITE_LIMIT_BITMAP_MODES
    } else {
        GBA_VRAM_VISIBLE_BYTE_WRITE_LIMIT_TEXT_AND_AFFINE_MODES
    };

    Ok(local_window_address < visible_byte_write_limit)
}

pub(crate) fn vram_reads_as_zero(
    address: u32,
    display_control: GbaDisplayControl,
) -> Result<bool, DolrusError> {
    let local_window_address = vram_local_window_address(address)?;

    Ok(display_control.is_bitmap_mode() && (GBA_VRAM_BYTE_COUNT..GBA_VRAM_BITMAP_MODE_INVALID_UPPER_MIRROR_END).contains(&local_window_address))
}

fn vram_local_window_address(address: u32) -> Result<u32, DolrusError> {
    address
        .checked_sub(GBA_VRAM_START_ADDRESS)
        .map(|local_address| local_address & GBA_VRAM_LOCAL_WINDOW_MASK)
        .ok_or_else(|| DolrusError::new(format!("GBA VRAM address 0x{address:08X} is below the VRAM window start")))
}
