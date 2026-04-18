use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;
use emulation_gba_cartridge::GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT;

use super::super::machine_test_support::{build_test_cartridge_rom_with_fill_and_entry_branch, initialize_arm7tdmi_instruction_execution};
use crate::GbaMachine;

pub(super) fn build_arm_execution_test_cartridge_rom(
    first_opcode_bits: u32,
    second_opcode_bits: u32,
) -> Vec<u8> {
    let mut rom_bytes = build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0xFF, first_opcode_bits);

    rom_bytes[0x0004..0x0008].copy_from_slice(&second_opcode_bits.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    rom_bytes
}

pub(super) fn assert_gpio_backed_peripheral_provisioning_flushes_stale_sequential_fetch_queue_entries(provision_peripheral: impl FnOnce(&mut GbaMachine)) {
    let mut rom_bytes = build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0xFF, 0xEA00_0000);
    rom_bytes[0x00C0..0x00C4].copy_from_slice(&0xE3A0_0001u32.to_le_bytes());
    rom_bytes[0x00C4..0x00C8].copy_from_slice(&0xE3A0_1002u32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, 0x0800_00C0);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x0800_00C0);
    assert_eq!(first_instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_00CC
    );

    provision_peripheral(&mut machine);

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), 0x0800_00C4);
    assert_eq!(second_instruction_step.opcode_bits(), 0x0000_0000);
}

pub(super) fn build_e_reader_scan_card_bytes_from_arm_blocks(
    first_block_opcodes: [u32; 2],
    second_block_opcodes: [u32; 2],
) -> Vec<u8> {
    let mut scan_card_bytes = vec![0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT * 2];

    scan_card_bytes[0x0000..0x0004].copy_from_slice(&first_block_opcodes[0].to_le_bytes());
    scan_card_bytes[0x0004..0x0008].copy_from_slice(&first_block_opcodes[1].to_le_bytes());
    scan_card_bytes[GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT..GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 4]
        .copy_from_slice(&second_block_opcodes[0].to_le_bytes());
    scan_card_bytes[GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 4..GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 8]
        .copy_from_slice(&second_block_opcodes[1].to_le_bytes());

    scan_card_bytes
}

pub(super) fn seed_machine_owned_game_pak_fetch_state(machine: &mut GbaMachine) {
    initialize_arm7tdmi_instruction_execution(machine, 0x0800_0000);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(first_instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_ne!(machine.arm7tdmi_sequential_fetch_queue, Default::default());
    assert_eq!(machine.arm7tdmi_game_pak_prefetch_state, None);
    assert!(machine.arm7tdmi_next_instruction_fetch_is_sequential);
}

pub(super) fn assert_machine_owned_game_pak_fetch_state_cleared(machine: &GbaMachine) {
    assert_eq!(machine.arm7tdmi_sequential_fetch_queue, Default::default());
    assert_eq!(machine.arm7tdmi_game_pak_prefetch_state, None);
    assert!(!machine.arm7tdmi_next_instruction_fetch_is_sequential);
}
