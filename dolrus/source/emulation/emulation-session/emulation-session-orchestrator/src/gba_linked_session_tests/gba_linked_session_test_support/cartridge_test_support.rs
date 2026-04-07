pub(crate) fn build_test_cartridge_rom(
    rom_byte_count: usize,
    game_title: &[u8; 12],
    game_code: &[u8; 4],
    save_signature: Option<(usize, &[u8])>,
) -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(game_title);
    rom_bytes[0x00AC..0x00B0].copy_from_slice(game_code);
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = compute_test_cartridge_header_checksum(&rom_bytes);
    if let Some((signature_offset, signature_bytes)) = save_signature {
        rom_bytes[signature_offset..signature_offset + signature_bytes.len()].copy_from_slice(signature_bytes);
    }

    rom_bytes
}

pub(crate) fn build_test_persistent_rtc_save_bytes(
    save_byte_count: usize,
    control: u8,
    time_bytes: [u8; 7],
    subsecond_cycle_remainder: u64,
) -> Vec<u8> {
    let mut persistent_save_bytes = vec![0xFF; save_byte_count];
    persistent_save_bytes.extend_from_slice(&time_bytes);
    persistent_save_bytes.push(control);
    persistent_save_bytes.extend_from_slice(&subsecond_cycle_remainder.to_le_bytes());
    persistent_save_bytes
}

fn compute_test_cartridge_header_checksum(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}
