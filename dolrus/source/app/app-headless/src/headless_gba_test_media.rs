const ARM_OPCODE_BRANCH_TO_SELF: u32 = 0xEAFF_FFFE;
const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;

pub(crate) fn build_branch_to_self_test_bios() -> Vec<u8> {
    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[..std::mem::size_of::<u32>()].copy_from_slice(&ARM_OPCODE_BRANCH_TO_SELF.to_le_bytes());
    bios_bytes
}

pub(crate) fn build_branch_to_self_multiboot_payload() -> Vec<u8> {
    ARM_OPCODE_BRANCH_TO_SELF.to_le_bytes().to_vec()
}

pub(crate) fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_BRANCH_TO_SELF.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = compute_test_cartridge_complement_check(&rom_bytes);

    rom_bytes
}

fn compute_test_cartridge_complement_check(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}
