use emulation_gba_machine::GbaMachineVisibleFrame;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct BootSmokeFrameFingerprint {
    pub captured_scanline_count: u16,
    pub hash: u64,
    pub non_black_pixel_count: u32,
}

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn fingerprint_visible_frame(frame: &GbaMachineVisibleFrame) -> BootSmokeFrameFingerprint {
    let mut hash = FNV_OFFSET_BASIS;
    let mut non_black_pixel_count = 0u32;

    for scanline_index in 0..GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT {
        let scanline_captured = frame.scanline_captured(scanline_index as u16);
        hash = hash_fnv_u8(hash, u8::from(scanline_captured));
        if !scanline_captured {
            continue;
        }

        for color in frame.captured_scanline_colors(scanline_index) {
            let raw_color = color.raw_value();
            hash = hash_fnv_u16(hash, raw_color);
            if raw_color != 0 {
                non_black_pixel_count = non_black_pixel_count.saturating_add(1);
            }
        }
    }

    BootSmokeFrameFingerprint {
        captured_scanline_count: frame.captured_scanline_count(),
        hash,
        non_black_pixel_count,
    }
}

fn hash_fnv_u8(
    current_hash: u64,
    value: u8,
) -> u64 {
    (current_hash ^ u64::from(value)).wrapping_mul(FNV_PRIME)
}

fn hash_fnv_u16(
    current_hash: u64,
    value: u16,
) -> u64 {
    let lower_byte_hash = hash_fnv_u8(current_hash, value as u8);
    hash_fnv_u8(lower_byte_hash, (value >> 8) as u8)
}
