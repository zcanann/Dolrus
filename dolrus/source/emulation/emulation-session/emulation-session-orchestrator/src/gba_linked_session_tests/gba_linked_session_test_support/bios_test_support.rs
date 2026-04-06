use super::arm_opcode_test_support::{arm_opcode_ldr_pc_relative, arm_opcode_str_r1_to_r0_plus_offset, arm_opcode_strh_r1_to_r0_plus_offset};
use super::{TEST_GBA_BIOS_BYTE_COUNT, TEST_OFFICIAL_GBA_BIOS_CHECKSUM};

pub(crate) fn build_serial_irq_timing_test_bios() -> Vec<u8> {
    let serial_interrupt_enable_mask = 0x0080u32;
    let enable_serial_interrupt_opcode = 0xE3A0_1000 | serial_interrupt_enable_mask;
    let mut bios_bytes = vec![0u8; TEST_GBA_BIOS_BYTE_COUNT];
    let instruction_words = [
        0xEA00_0007u32,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE3A0_7077,
        0xEAFF_FFFE,
        0xE1A0_0000,
        0xE59F_0014,
        enable_serial_interrupt_opcode,
        0xE580_1000,
        0xE59F_0010,
        0xE3A0_1001,
        0xE580_1000,
        0xEAFF_FFFE,
        0x0400_0200,
        0x0000_0000,
        0x0400_0208,
    ];

    for (instruction_index, instruction_word) in instruction_words.into_iter().enumerate() {
        let instruction_address = instruction_index * std::mem::size_of::<u32>();
        bios_bytes[instruction_address..instruction_address + std::mem::size_of::<u32>()].copy_from_slice(&instruction_word.to_le_bytes());
    }

    bios_bytes
}

pub(crate) fn build_guest_started_serial_irq_timing_test_bios(serial_control_value: u16) -> Vec<u8> {
    const GBA_IO_REGISTER_IE_ADDRESS: u32 = 0x0400_0200;
    const GBA_IO_REGISTER_IME_ADDRESS: u32 = 0x0400_0208;
    const GBA_SERIAL_CONTROL_ADDRESS: u32 = 0x0400_0128;
    const ARM_OPCODE_BRANCH_TO_SETUP: u32 = 0xEA00_0007;
    const ARM_OPCODE_BRANCH_TO_SELF: u32 = 0xEAFF_FFFE;

    let serial_interrupt_enable_mask = 0x0080u32;
    let enable_serial_interrupt_opcode = 0xE3A0_1000 | serial_interrupt_enable_mask;
    let bios_words = [
        ARM_OPCODE_BRANCH_TO_SETUP,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE3A0_7077,
        ARM_OPCODE_BRANCH_TO_SELF,
        0xE1A0_0000,
        arm_opcode_ldr_pc_relative(0, 32),
        enable_serial_interrupt_opcode,
        arm_opcode_str_r1_to_r0_plus_offset(0),
        arm_opcode_ldr_pc_relative(0, 28),
        0xE3A0_1001,
        arm_opcode_str_r1_to_r0_plus_offset(0),
        arm_opcode_ldr_pc_relative(0, 20),
        arm_opcode_ldr_pc_relative(1, 20),
        arm_opcode_strh_r1_to_r0_plus_offset(0),
        ARM_OPCODE_BRANCH_TO_SELF,
        GBA_IO_REGISTER_IE_ADDRESS,
        0x0000_0000,
        GBA_IO_REGISTER_IME_ADDRESS,
        GBA_SERIAL_CONTROL_ADDRESS,
        u32::from(serial_control_value),
    ];

    let mut bios_bytes = vec![0u8; TEST_GBA_BIOS_BYTE_COUNT];
    for (instruction_index, instruction_word) in bios_words.into_iter().enumerate() {
        let instruction_address = instruction_index * std::mem::size_of::<u32>();
        bios_bytes[instruction_address..instruction_address + std::mem::size_of::<u32>()].copy_from_slice(&instruction_word.to_le_bytes());
    }

    bios_bytes
}

pub(crate) fn build_serial_control_write_test_bios(serial_control_value: u16) -> Vec<u8> {
    build_serial_halfword_write_test_bios(0x28, serial_control_value)
}

pub(crate) fn build_serial_mode_control_write_test_bios(mode_control_value: u16) -> Vec<u8> {
    build_serial_halfword_write_test_bios(0x34, mode_control_value)
}

pub(crate) fn build_serial_multiplayer_send_data_write_test_bios(send_data: u16) -> Vec<u8> {
    build_serial_halfword_write_test_bios(0x2A, send_data)
}

pub(crate) fn build_serial_register_write_sequence_test_bios(serial_writes: &[(u16, u16)]) -> Vec<u8> {
    build_serial_halfword_write_sequence_test_bios(serial_writes)
}

pub(crate) fn build_serial_normal_8_data_write_test_bios(send_data: u8) -> Vec<u8> {
    build_serial_halfword_write_test_bios(0x2A, u16::from(send_data))
}

pub(crate) fn build_serial_normal_32_data_write_test_bios(send_data: u32) -> Vec<u8> {
    build_serial_word_write_test_bios(0x0020, send_data)
}

pub(crate) fn build_branch_to_self_test_bios() -> Vec<u8> {
    const ARM_OPCODE_BRANCH_TO_SELF: u32 = 0xEAFF_FFFE;

    let mut bios_bytes = vec![0u8; TEST_GBA_BIOS_BYTE_COUNT];
    bios_bytes[..std::mem::size_of::<u32>()].copy_from_slice(&ARM_OPCODE_BRANCH_TO_SELF.to_le_bytes());
    bios_bytes
}

pub(crate) fn build_test_bios_with_official_checksum() -> Vec<u8> {
    let mut bios_bytes = vec![0u8; TEST_GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&TEST_OFFICIAL_GBA_BIOS_CHECKSUM.to_le_bytes());
    bios_bytes
}

fn build_serial_halfword_write_test_bios(
    serial_register_offset: u16,
    register_value: u16,
) -> Vec<u8> {
    build_serial_halfword_write_sequence_test_bios(&[(serial_register_offset, register_value)])
}

fn build_serial_word_write_test_bios(
    serial_register_offset: u16,
    register_value: u32,
) -> Vec<u8> {
    const GBA_SERIAL_CONTROL_WRITE_BASE_ADDRESS: u32 = 0x0400_0100;
    const ARM_OPCODE_BRANCH_TO_SELF: u32 = 0xEAFF_FFFE;
    let instruction_words = [
        arm_opcode_ldr_pc_relative(0, 8),
        arm_opcode_ldr_pc_relative(1, 8),
        arm_opcode_str_r1_to_r0_plus_offset(serial_register_offset),
        ARM_OPCODE_BRANCH_TO_SELF,
        GBA_SERIAL_CONTROL_WRITE_BASE_ADDRESS,
        register_value,
    ];

    let mut bios_bytes = vec![0u8; TEST_GBA_BIOS_BYTE_COUNT];
    for (instruction_index, instruction_word) in instruction_words.into_iter().enumerate() {
        let instruction_address = instruction_index * std::mem::size_of::<u32>();
        bios_bytes[instruction_address..instruction_address + std::mem::size_of::<u32>()].copy_from_slice(&instruction_word.to_le_bytes());
    }

    bios_bytes
}

fn build_serial_halfword_write_sequence_test_bios(serial_writes: &[(u16, u16)]) -> Vec<u8> {
    const GBA_SERIAL_CONTROL_WRITE_BASE_ADDRESS: u32 = 0x0400_0100;
    const ARM_OPCODE_BRANCH_TO_SELF: u32 = 0xEAFF_FFFE;
    let instruction_word_count = 1 + serial_writes.len() * 2 + 1;
    let literal_word_count = 1 + serial_writes.len();
    let mut bios_words = Vec::with_capacity(instruction_word_count + literal_word_count);

    bios_words.push(arm_opcode_ldr_pc_relative(0, instruction_word_count as u32 * 4 - 8));
    for (write_index, (serial_register_offset, _)) in serial_writes.iter().enumerate() {
        let literal_word_index = instruction_word_count + 1 + write_index;
        let ldr_instruction_index = 1 + write_index * 2;
        let literal_address = literal_word_index as u32 * 4;
        let pc_address = ldr_instruction_index as u32 * 4 + 8;

        bios_words.push(arm_opcode_ldr_pc_relative(1, literal_address - pc_address));
        bios_words.push(arm_opcode_strh_r1_to_r0_plus_offset(*serial_register_offset));
    }
    bios_words.push(ARM_OPCODE_BRANCH_TO_SELF);
    bios_words.push(GBA_SERIAL_CONTROL_WRITE_BASE_ADDRESS);
    for (_, register_value) in serial_writes {
        bios_words.push(u32::from(*register_value));
    }

    let mut bios_bytes = vec![0u8; TEST_GBA_BIOS_BYTE_COUNT];
    for (instruction_index, instruction_word) in bios_words.into_iter().enumerate() {
        let instruction_address = instruction_index * std::mem::size_of::<u32>();
        bios_bytes[instruction_address..instruction_address + std::mem::size_of::<u32>()].copy_from_slice(&instruction_word.to_le_bytes());
    }

    bios_bytes
}
