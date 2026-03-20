use emulation_gba_io::GBA_IO_REGISTER_WAITCNT_OFFSET;

use super::super::GbaMachine;

mod arm_condition_failed_block_transfer_control_transfer_test_machines;
mod arm_condition_failed_branch_test_machines;
mod arm_condition_failed_program_counter_load_control_transfer_test_machines;
mod arm_condition_failed_program_counter_load_test_machines;
mod arm_condition_failed_program_counter_write_control_transfer_test_machines;
mod arm_condition_failed_program_counter_write_test_machines;
mod arm_condition_failed_rom_boundary_test_machine_support;
mod arm_condition_failed_status_restoring_program_counter_load_control_transfer_test_machines;
mod arm_condition_failed_status_restoring_program_counter_write_control_transfer_test_machines;
mod arm_condition_failed_status_restoring_test_machines;
mod exception_test_machines;
mod game_pak_control_transfer_test_machines;
mod game_pak_prefetch_timing_test_machines;
mod game_pak_test_machine_builder;
mod thumb_condition_failed_branch_exchange_test_machines;
mod thumb_condition_failed_branch_test_machines;
mod thumb_condition_failed_branch_with_link_test_machines;
mod thumb_condition_failed_program_counter_load_test_machines;
mod thumb_condition_failed_program_counter_write_test_machines;
mod waitcnt_test_machines;

pub(super) use arm_condition_failed_block_transfer_control_transfer_test_machines::*;
pub(super) use arm_condition_failed_branch_test_machines::*;
pub(super) use arm_condition_failed_program_counter_load_control_transfer_test_machines::*;
pub(super) use arm_condition_failed_program_counter_load_test_machines::*;
pub(super) use arm_condition_failed_program_counter_write_control_transfer_test_machines::*;
pub(super) use arm_condition_failed_program_counter_write_test_machines::*;
pub(super) use arm_condition_failed_status_restoring_program_counter_load_control_transfer_test_machines::*;
pub(super) use arm_condition_failed_status_restoring_program_counter_write_control_transfer_test_machines::*;
pub(super) use arm_condition_failed_status_restoring_test_machines::*;
pub(super) use exception_test_machines::{
    build_arm_game_pak_condition_failed_exception_branch_exchange_prefetch_test_machine, build_arm_game_pak_condition_failed_exception_direct_test_machine,
    build_arm_game_pak_condition_failed_exception_prefetch_test_machine, build_arm_game_pak_exception_direct_test_machine,
    build_arm_game_pak_exception_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_condition_failed_exception_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_exception_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_exception_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_exception_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_exception_prefetch_test_machine, build_arm_game_pak_rom1_to_rom2_exception_prefetch_test_machine,
    build_thumb_game_pak_exception_direct_test_machine, build_thumb_game_pak_exception_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_exception_prefetch_test_machine, build_thumb_game_pak_rom1_to_rom2_exception_prefetch_test_machine,
};
pub(super) use game_pak_control_transfer_test_machines::{
    build_arm_game_pak_control_transfer_prefetch_test_machine, build_arm_game_pak_control_transfer_test_machine,
    build_arm_game_pak_empty_load_multiple_program_counter_control_transfer_test_machine,
    build_arm_game_pak_empty_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_empty_special_load_multiple_program_counter_control_transfer_test_machine,
    build_arm_game_pak_empty_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_load_multiple_branch_exchange_prefetch_test_machine, build_arm_game_pak_load_multiple_program_counter_control_transfer_test_machine,
    build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine, build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine,
    build_arm_game_pak_program_counter_load_prefetch_test_machine, build_arm_game_pak_special_load_multiple_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_special_load_multiple_program_counter_control_transfer_test_machine,
    build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_status_restoring_immediate_program_counter_control_transfer_test_machine,
    build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_status_restoring_register_move_program_counter_control_transfer_test_machine,
    build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine, build_thumb_game_pak_control_transfer_prefetch_test_machine,
    build_thumb_game_pak_control_transfer_test_machine, build_thumb_game_pak_empty_load_multiple_program_counter_control_transfer_test_machine,
    build_thumb_game_pak_empty_load_multiple_program_counter_prefetch_test_machine, build_thumb_game_pak_load_multiple_branch_exchange_prefetch_test_machine,
    build_thumb_game_pak_pop_program_counter_control_transfer_test_machine, build_thumb_game_pak_pop_program_counter_prefetch_test_machine,
};
pub(super) use game_pak_prefetch_timing_test_machines::{
    build_arm_game_pak_empty_store_multiple_prefetch_test_machine, build_arm_game_pak_iwram_load_multiple_prefetch_test_machine,
    build_arm_game_pak_literal_load_test_machine, build_arm_game_pak_load_multiple_prefetch_test_machine, build_arm_game_pak_multiply_prefetch_test_machine,
    build_arm_game_pak_prefetch_queue_extension_test_machine, build_arm_game_pak_prefetch_test_machine,
    build_arm_game_pak_register_shift_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_empty_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_literal_load_test_machine,
    build_arm_game_pak_rom0_to_rom1_load_multiple_branch_exchange_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_multiply_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_program_counter_load_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_register_shift_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_seeded_prefetch_queue_extension_test_machine,
    build_arm_game_pak_rom0_to_rom1_special_load_multiple_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_special_load_multiple_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_special_store_multiple_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine, build_arm_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_empty_load_multiple_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_empty_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_empty_store_multiple_prefetch_test_machine, build_arm_game_pak_rom1_to_rom2_literal_load_test_machine,
    build_arm_game_pak_rom1_to_rom2_load_multiple_branch_exchange_prefetch_test_machine, build_arm_game_pak_rom1_to_rom2_load_multiple_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_mode_three_program_counter_load_prefetch_test_machine, build_arm_game_pak_rom1_to_rom2_multiply_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_prefetch_test_machine, build_arm_game_pak_rom1_to_rom2_program_counter_load_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_register_shift_prefetch_test_machine, build_arm_game_pak_rom1_to_rom2_seeded_prefetch_queue_extension_test_machine,
    build_arm_game_pak_rom1_to_rom2_special_load_multiple_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_special_load_multiple_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_special_store_multiple_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_store_multiple_prefetch_test_machine, build_arm_game_pak_special_load_multiple_prefetch_test_machine,
    build_arm_game_pak_special_store_multiple_prefetch_test_machine, build_arm_game_pak_store_multiple_prefetch_test_machine,
    build_arm_game_pak_store_prefetch_test_machine, build_thumb_game_pak_empty_store_multiple_prefetch_test_machine,
    build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine, build_thumb_game_pak_literal_load_test_machine,
    build_thumb_game_pak_load_multiple_prefetch_test_machine, build_thumb_game_pak_multiply_prefetch_test_machine,
    build_thumb_game_pak_prefetch_capacity_saturation_test_machine, build_thumb_game_pak_prefetch_queue_extension_test_machine,
    build_thumb_game_pak_prefetch_test_machine, build_thumb_game_pak_register_shift_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_literal_load_test_machine,
    build_thumb_game_pak_rom0_to_rom1_load_multiple_branch_exchange_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_multiply_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_pop_program_counter_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_register_shift_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_seeded_prefetch_queue_extension_test_machine,
    build_thumb_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine, build_thumb_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_empty_load_multiple_prefetch_test_machine, build_thumb_game_pak_rom1_to_rom2_empty_store_multiple_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_literal_load_test_machine, build_thumb_game_pak_rom1_to_rom2_load_multiple_branch_exchange_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_load_multiple_prefetch_test_machine, build_thumb_game_pak_rom1_to_rom2_multiply_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_pop_program_counter_prefetch_test_machine, build_thumb_game_pak_rom1_to_rom2_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_register_shift_prefetch_test_machine, build_thumb_game_pak_rom1_to_rom2_seeded_prefetch_queue_extension_test_machine,
    build_thumb_game_pak_rom1_to_rom2_store_multiple_prefetch_test_machine, build_thumb_game_pak_stale_prefetch_state_test_machine,
    build_thumb_game_pak_store_multiple_prefetch_test_machine, build_thumb_game_pak_store_prefetch_test_machine,
};
pub(super) use thumb_condition_failed_branch_exchange_test_machines::*;
pub(super) use thumb_condition_failed_branch_test_machines::*;
pub(super) use thumb_condition_failed_branch_with_link_test_machines::*;
pub(super) use thumb_condition_failed_program_counter_load_test_machines::*;
pub(super) use thumb_condition_failed_program_counter_write_test_machines::*;
pub(super) use waitcnt_test_machines::{
    WaitcntTestGamePakRegion, build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region,
    build_arm_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region, build_arm_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    build_arm_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region, build_arm_waitcnt_prefetch_low_byte_write_test_machine_for_region,
    build_arm_waitcnt_prefetch_write_test_machine_for_region, build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region,
    build_thumb_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region, build_thumb_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    build_thumb_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region, build_thumb_waitcnt_prefetch_low_byte_write_test_machine_for_region,
    build_thumb_waitcnt_prefetch_write_test_machine_for_region, execute_machine_instructions, read_waitcnt,
};

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT: usize = 0x0002_0000;
const GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT: usize = 0x0200_0000;
const GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
const GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_FINAL_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFF8;
const GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
pub(super) const GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS: u32 = 0x0800_0020;
const GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS: u32 = 0x0300_0100;
const GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS: u32 = 0x0200_0300;
const GAME_PAK_PREFETCH_SOURCE_DATA_VALUE: u32 = 0xCAFE_BABE;
const ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE: u32 = 0xE590_1000;
const THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE: u16 = 0x6801;

#[derive(Clone, Copy)]
pub(super) enum GamePakPrefetchTargetOpcode {
    Arm(u32),
    Thumb(u16),
}

#[derive(Clone, Copy)]
pub(super) struct ArmGamePakPrefetchControlTransferScenario<'scenario> {
    pub control_transfer_opcode: u32,
    pub target_opcode: GamePakPrefetchTargetOpcode,
    pub register_writes: &'scenario [(usize, u32)],
}

#[derive(Clone, Copy)]
pub(super) struct ThumbGamePakPrefetchControlTransferScenario<'scenario> {
    pub control_transfer_opcodes: &'scenario [u16],
    pub target_opcode: GamePakPrefetchTargetOpcode,
    pub register_writes: &'scenario [(usize, u32)],
}

pub(super) fn write_halfword(
    machine: &mut GbaMachine,
    address: u32,
    value: u16,
) {
    let [lower_byte, upper_byte] = value.to_le_bytes();
    machine.memory_map.write_u8(address, lower_byte).unwrap();
    machine.memory_map.write_u8(address + 1, upper_byte).unwrap();
}

pub(super) fn write_word(
    machine: &mut GbaMachine,
    address: u32,
    value: u32,
) {
    let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
    machine.memory_map.write_u8(address, byte_0).unwrap();
    machine.memory_map.write_u8(address + 1, byte_1).unwrap();
    machine.memory_map.write_u8(address + 2, byte_2).unwrap();
    machine.memory_map.write_u8(address + 3, byte_3).unwrap();
}

pub(super) fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = vec![0u8; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_002Eu32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = compute_header_complement_check(&rom_bytes);

    rom_bytes
}

pub(super) fn execute_instruction_cycle_counts<const STEP_COUNT: usize>(mut machine: GbaMachine) -> [u32; STEP_COUNT] {
    let mut cycle_counts = [0; STEP_COUNT];

    for cycle_count_index in 0..STEP_COUNT {
        cycle_counts[cycle_count_index] = machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count();
    }

    cycle_counts
}

fn compute_header_complement_check(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, header_byte| running_sum.wrapping_add(*header_byte));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}

fn write_waitcnt(
    machine: &mut GbaMachine,
    waitcnt: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
}

fn write_halfwords(
    rom_bytes: &mut [u8],
    start_offset: usize,
    halfwords: &[u16],
) {
    for (halfword_index, halfword) in halfwords.iter().enumerate() {
        let byte_offset = start_offset + (halfword_index * 2);
        rom_bytes[byte_offset..byte_offset + 2].copy_from_slice(&halfword.to_le_bytes());
    }
}

pub(super) fn write_game_pak_prefetch_target_opcode(
    rom_bytes: &mut [u8],
    target_opcode: GamePakPrefetchTargetOpcode,
) {
    match target_opcode {
        GamePakPrefetchTargetOpcode::Arm(opcode) => {
            rom_bytes[0x0020..0x0024].copy_from_slice(&opcode.to_le_bytes());
        }
        GamePakPrefetchTargetOpcode::Thumb(opcode) => {
            rom_bytes[0x0020..0x0022].copy_from_slice(&opcode.to_le_bytes());
        }
    }
}
