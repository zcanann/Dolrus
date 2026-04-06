pub(super) fn arm_opcode_ldr_pc_relative(
    destination_register: u8,
    byte_offset: u32,
) -> u32 {
    0xE59F_0000 | (u32::from(destination_register) << 12) | byte_offset
}

pub(super) fn arm_opcode_strh_r1_to_r0_plus_offset(register_offset: u16) -> u32 {
    0xE1C0_10B0 | ((u32::from(register_offset) & 0x00F0) << 4) | (u32::from(register_offset) & 0x000F)
}

pub(super) fn arm_opcode_str_r1_to_r0_plus_offset(register_offset: u16) -> u32 {
    0xE580_1000 | u32::from(register_offset)
}
