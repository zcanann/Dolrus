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

pub(crate) fn build_pending_joybus_host_transfer_multiboot_payload(joybus_transmit_data: u32) -> Vec<u8> {
    build_pending_joybus_host_transfer_sequence_multiboot_payload(&[joybus_transmit_data])
}

pub(crate) fn build_active_normal_8_transfer_multiboot_payload(
    send_data: u8,
    serial_control_value: u16,
) -> Vec<u8> {
    build_multiboot_serial_write_payload(&[
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0034,
            value: 0x0000,
        },
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x002A,
            value: u16::from(send_data),
        },
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0028,
            value: serial_control_value,
        },
    ])
}

pub(crate) fn build_pending_joybus_host_transfer_sequence_multiboot_payload(joybus_transmit_data_sequence: &[u32]) -> Vec<u8> {
    let mut serial_writes = Vec::with_capacity(joybus_transmit_data_sequence.len() * 4);

    for joybus_transmit_data in joybus_transmit_data_sequence {
        serial_writes.push(TestMultibootSerialWrite::Halfword {
            register_offset: 0x0034,
            value: 0xC000,
        });
        serial_writes.push(TestMultibootSerialWrite::Halfword {
            register_offset: 0x0040,
            value: 0x0040,
        });
        serial_writes.push(TestMultibootSerialWrite::Halfword {
            register_offset: 0x0058,
            value: 0x0030,
        });
        serial_writes.push(TestMultibootSerialWrite::Word {
            register_offset: 0x0054,
            value: *joybus_transmit_data,
        });
    }

    build_multiboot_serial_write_payload(&serial_writes)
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

pub(crate) fn build_test_cartridge_rom_with_game_code(
    rom_byte_count: usize,
    game_code: [u8; 4],
) -> Vec<u8> {
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    rom_bytes[0x00AC..0x00B0].copy_from_slice(&game_code);
    rom_bytes[0x00BD] = compute_test_cartridge_complement_check(&rom_bytes);
    rom_bytes
}

pub(crate) fn build_e_reader_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"EREADER DEMO");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"PSAE");
    rom_bytes[0x00BD] = compute_test_cartridge_complement_check(&rom_bytes);
    rom_bytes
}

pub(crate) fn build_boktai_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"BOKTAI TEST\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"U3IE");
    rom_bytes[0x00BD] = compute_test_cartridge_complement_check(&rom_bytes);
    rom_bytes
}

pub(crate) fn build_gyro_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"GYRO TEST\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"RZWE");
    rom_bytes[0x00BD] = compute_test_cartridge_complement_check(&rom_bytes);
    rom_bytes
}

pub(crate) fn build_tilt_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TILT TEST\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"KYGE");
    rom_bytes[0x00BD] = compute_test_cartridge_complement_check(&rom_bytes);
    rom_bytes
}

fn compute_test_cartridge_complement_check(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}

enum TestMultibootSerialWrite {
    Halfword { register_offset: u16, value: u16 },
    Word { register_offset: u16, value: u32 },
}

fn build_multiboot_serial_write_payload(serial_writes: &[TestMultibootSerialWrite]) -> Vec<u8> {
    let instruction_word_count = 1 + serial_writes.len() * 2 + 1;
    let literal_word_count = 1 + serial_writes.len();
    let mut payload_words = Vec::with_capacity(instruction_word_count + literal_word_count);

    payload_words.push(arm_opcode_ldr_pc_relative(0, instruction_word_count as u32 * 4 - 8));
    for (write_index, serial_write) in serial_writes.iter().enumerate() {
        let literal_word_index = instruction_word_count + 1 + write_index;
        let ldr_instruction_index = 1 + write_index * 2;
        let literal_address = literal_word_index as u32 * 4;
        let pc_address = ldr_instruction_index as u32 * 4 + 8;

        payload_words.push(arm_opcode_ldr_pc_relative(1, literal_address - pc_address));
        payload_words.push(match serial_write {
            TestMultibootSerialWrite::Halfword { register_offset, .. } => arm_opcode_strh_r1_to_r0_plus_offset(*register_offset),
            TestMultibootSerialWrite::Word { register_offset, .. } => arm_opcode_str_r1_to_r0_plus_offset(*register_offset),
        });
    }
    payload_words.push(ARM_OPCODE_BRANCH_TO_SELF);
    payload_words.push(0x0400_0100);
    for serial_write in serial_writes {
        payload_words.push(match serial_write {
            TestMultibootSerialWrite::Halfword { value, .. } => u32::from(*value),
            TestMultibootSerialWrite::Word { value, .. } => *value,
        });
    }

    payload_words.into_iter().flat_map(u32::to_le_bytes).collect()
}

fn arm_opcode_ldr_pc_relative(
    destination_register: u8,
    byte_offset: u32,
) -> u32 {
    0xE59F_0000 | (u32::from(destination_register) << 12) | byte_offset
}

fn arm_opcode_strh_r1_to_r0_plus_offset(register_offset: u16) -> u32 {
    0xE1C0_10B0 | ((u32::from(register_offset) & 0x00F0) << 4) | (u32::from(register_offset) & 0x000F)
}

fn arm_opcode_str_r1_to_r0_plus_offset(register_offset: u16) -> u32 {
    0xE580_1000 | u32::from(register_offset)
}
