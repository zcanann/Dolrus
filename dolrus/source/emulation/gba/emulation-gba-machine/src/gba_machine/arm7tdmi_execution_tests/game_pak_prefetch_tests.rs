use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX};

use super::execution_test_support::{
    build_arm_game_pak_condition_failed_branch_exchange_prefetch_test_machine, build_arm_game_pak_condition_failed_branch_prefetch_test_machine,
    build_arm_game_pak_condition_failed_branch_with_link_prefetch_test_machine,
    build_arm_game_pak_condition_failed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_iwram_load_multiple_prefetch_test_machine, build_arm_game_pak_literal_load_test_machine,
    build_arm_game_pak_multiply_prefetch_test_machine, build_arm_game_pak_prefetch_test_machine, build_arm_game_pak_register_shift_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_branch_with_link_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_literal_load_test_machine,
    build_arm_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_multiply_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_register_shift_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine, build_thumb_game_pak_condition_failed_branch_prefetch_test_machine,
    build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine, build_thumb_game_pak_literal_load_test_machine, build_thumb_game_pak_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_literal_load_test_machine,
    build_thumb_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine, execute_instruction_cycle_counts, execute_machine_instructions,
};
use super::game_pak_prefetch_test_support::{
    RegisterExpectation, assert_arm_condition_failed_program_counter_load_prefetch_behavior,
    assert_arm_condition_failed_program_counter_write_prefetch_behavior,
    assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior,
    assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_program_counter_write_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_load_prefetch_behavior, assert_prefetch_cycle_counts,
    assert_prefetched_first_instruction_cycle_count, assert_thumb_condition_failed_branch_prefetch_behavior,
};

const EMPTY_REGISTER_EXPECTATIONS: &[RegisterExpectation] = &[];
const BRANCH_WITH_LINK_REGISTER_EXPECTATIONS: &[RegisterExpectation] = &[RegisterExpectation {
    register_index: ARM_LINK_REGISTER_INDEX,
    value: 0x1234_5678,
}];

#[test]
fn game_pak_prefetch_can_cover_multiple_future_arm_fetches_after_a_non_rom_load() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<3>(build_arm_game_pak_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<3>(build_arm_game_pak_prefetch_test_machine(0x4414));

    assert_eq!(baseline_cycle_counts, [13, 4, 4]);
    assert_eq!(prefetched_cycle_counts, [11, 1, 1]);
}

#[test]
fn game_pak_prefetch_can_cover_multiple_future_thumb_fetches_after_a_non_rom_load() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_game_pak_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_game_pak_prefetch_test_machine(0x4414));

    assert_eq!(baseline_cycle_counts, [11, 2, 2, 2]);
    assert_eq!(prefetched_cycle_counts, [9, 1, 1, 1]);
}

#[test]
fn thumb_game_pak_prefetch_carries_cross_region_fetch_credit_from_rom0_into_rom1() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<5>(build_thumb_game_pak_rom0_to_rom1_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<5>(build_thumb_game_pak_rom0_to_rom1_prefetch_test_machine(0x4414));
    let machine = execute_machine_instructions(build_thumb_game_pak_rom0_to_rom1_prefetch_test_machine(0x4414), 5);

    assert_eq!(baseline_cycle_counts, [11, 2, 5, 5, 5]);
    assert_eq!(prefetched_cycle_counts, [12, 1, 1, 1, 5]);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xCAFE_BABE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
}

#[test]
fn arm_game_pak_prefetch_carries_cross_region_fetch_credit_from_rom0_into_rom1() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<5>(build_arm_game_pak_rom0_to_rom1_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<5>(build_arm_game_pak_rom0_to_rom1_prefetch_test_machine(0x4414));
    let machine = execute_machine_instructions(build_arm_game_pak_rom0_to_rom1_prefetch_test_machine(0x4414), 5);

    assert_eq!(baseline_cycle_counts, [13, 4, 10, 10, 10]);
    assert_eq!(prefetched_cycle_counts, [11, 1, 5, 10, 10]);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xCAFE_BABE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
}

#[test]
fn thumb_game_pak_prefetch_carries_buffered_block_transfer_credit_from_rom0_into_rom1() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<6>(build_thumb_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<6>(build_thumb_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(0x4414));
    let machine = execute_machine_instructions(build_thumb_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(0x4414), 6);

    assert_eq!(baseline_cycle_counts, [20, 2, 5, 5, 5, 5]);
    assert_eq!(prefetched_cycle_counts, [22, 1, 1, 1, 1, 1]);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0300_0140);
    assert_eq!(
        u32::from_le_bytes([
            machine.memory_map.read_u8(0x0300_0100).unwrap(),
            machine.memory_map.read_u8(0x0300_0101).unwrap(),
            machine.memory_map.read_u8(0x0300_0102).unwrap(),
            machine.memory_map.read_u8(0x0300_0103).unwrap(),
        ]),
        0x0A00_0002
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
}

#[test]
fn thumb_game_pak_prefetch_carries_non_empty_block_transfer_credit_from_rom0_into_rom1() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<6>(build_thumb_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<6>(build_thumb_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(0x4414));
    let machine = execute_machine_instructions(build_thumb_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(0x4414), 6);

    assert_eq!(baseline_cycle_counts, [11, 2, 5, 5, 5, 5]);
    assert_eq!(prefetched_cycle_counts, [15, 1, 1, 1, 5, 5]);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0300_011C);
    assert_eq!(
        u32::from_le_bytes([
            machine.memory_map.read_u8(0x0300_0100).unwrap(),
            machine.memory_map.read_u8(0x0300_0101).unwrap(),
            machine.memory_map.read_u8(0x0300_0102).unwrap(),
            machine.memory_map.read_u8(0x0300_0103).unwrap(),
        ]),
        0x1111_1111
    );
    assert_eq!(
        u32::from_le_bytes([
            machine.memory_map.read_u8(0x0300_0104).unwrap(),
            machine.memory_map.read_u8(0x0300_0105).unwrap(),
            machine.memory_map.read_u8(0x0300_0106).unwrap(),
            machine.memory_map.read_u8(0x0300_0107).unwrap(),
        ]),
        0x2222_2222
    );
    assert_eq!(
        u32::from_le_bytes([
            machine.memory_map.read_u8(0x0300_0118).unwrap(),
            machine.memory_map.read_u8(0x0300_0119).unwrap(),
            machine.memory_map.read_u8(0x0300_011A).unwrap(),
            machine.memory_map.read_u8(0x0300_011B).unwrap(),
        ]),
        0x7777_7777
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0x6666_6666);
    assert_eq!(machine.arm7tdmi_register_file().read_register(7).unwrap(), 0x7777_7777);
}

#[test]
fn arm_game_pak_prefetch_carries_buffered_block_transfer_credit_from_rom0_into_rom1() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<5>(build_arm_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<5>(build_arm_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(0x4414));
    let machine = execute_machine_instructions(build_arm_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(0x4414), 5);

    assert_eq!(baseline_cycle_counts, [22, 4, 10, 10, 10]);
    assert_eq!(prefetched_cycle_counts, [26, 1, 1, 1, 10]);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0300_0140);
    assert_eq!(
        u32::from_le_bytes([
            machine.memory_map.read_u8(0x0300_0100).unwrap(),
            machine.memory_map.read_u8(0x0300_0101).unwrap(),
            machine.memory_map.read_u8(0x0300_0102).unwrap(),
            machine.memory_map.read_u8(0x0300_0103).unwrap(),
        ]),
        0x0A00_0004
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
}

#[test]
fn arm_game_pak_prefetch_carries_non_empty_block_transfer_credit_from_rom0_into_rom1() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<6>(build_arm_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<6>(build_arm_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(0x4414));
    let machine = execute_machine_instructions(build_arm_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(0x4414), 6);

    assert_eq!(baseline_cycle_counts, [13, 4, 10, 10, 10, 10]);
    assert_eq!(prefetched_cycle_counts, [11, 1, 5, 10, 10, 10]);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0300_011C);
    assert_eq!(
        u32::from_le_bytes([
            machine.memory_map.read_u8(0x0300_0100).unwrap(),
            machine.memory_map.read_u8(0x0300_0101).unwrap(),
            machine.memory_map.read_u8(0x0300_0102).unwrap(),
            machine.memory_map.read_u8(0x0300_0103).unwrap(),
        ]),
        0x1111_1111
    );
    assert_eq!(
        u32::from_le_bytes([
            machine.memory_map.read_u8(0x0300_0104).unwrap(),
            machine.memory_map.read_u8(0x0300_0105).unwrap(),
            machine.memory_map.read_u8(0x0300_0106).unwrap(),
            machine.memory_map.read_u8(0x0300_0107).unwrap(),
        ]),
        0x2222_2222
    );
    assert_eq!(
        u32::from_le_bytes([
            machine.memory_map.read_u8(0x0300_0118).unwrap(),
            machine.memory_map.read_u8(0x0300_0119).unwrap(),
            machine.memory_map.read_u8(0x0300_011A).unwrap(),
            machine.memory_map.read_u8(0x0300_011B).unwrap(),
        ]),
        0x7777_7777
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0x6666_6666);
    assert_eq!(machine.arm7tdmi_register_file().read_register(7).unwrap(), 0x7777_7777);
}

#[test]
fn arm_game_pak_prefetch_carries_load_multiple_credit_from_rom0_into_rom1() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<6>(build_arm_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<6>(build_arm_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(0x4414));
    let machine = execute_machine_instructions(build_arm_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(0x4414), 6);

    assert_eq!(baseline_cycle_counts, [14, 4, 10, 10, 10, 10]);
    assert_eq!(prefetched_cycle_counts, [18, 1, 1, 10, 10, 10]);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0300_011C);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1111_1111);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x2222_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x3333_3333);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x4444_4444);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 0x5555_5555);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0x6666_6666);
    assert_eq!(machine.arm7tdmi_register_file().read_register(7).unwrap(), 0x7777_7777);
    assert_eq!(machine.arm7tdmi_register_file().read_register(8).unwrap(), 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(9).unwrap(), 9);
    assert_eq!(machine.arm7tdmi_register_file().read_register(10).unwrap(), 10);
    assert_eq!(machine.arm7tdmi_register_file().read_register(11).unwrap(), 11);
    assert_eq!(machine.arm7tdmi_register_file().read_register(12).unwrap(), 12);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0A00_0018
    );
}

#[test]
fn thumb_game_pak_prefetch_carries_load_multiple_credit_from_rom0_into_rom1() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<6>(build_thumb_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<6>(build_thumb_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(0x4414));
    let machine = execute_machine_instructions(build_thumb_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(0x4414), 6);

    assert_eq!(baseline_cycle_counts, [12, 2, 5, 5, 5, 5]);
    assert_eq!(prefetched_cycle_counts, [14, 1, 1, 1, 5, 5]);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0300_011C);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1111_1111);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x2222_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x3333_3333);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x4444_4444);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 0x5555_5555);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0x6666_6666);
    assert_eq!(machine.arm7tdmi_register_file().read_register(7).unwrap(), 0x7777_7777);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0A00_000C
    );
}

#[test]
fn arm_game_pak_literal_loads_pay_the_rom_fetch_penalty_after_the_data_access() {
    let non_rom_cycle_counts = execute_instruction_cycle_counts::<2>(build_arm_game_pak_prefetch_test_machine(0x0414));
    let rom_literal_cycle_counts = execute_instruction_cycle_counts::<2>(build_arm_game_pak_literal_load_test_machine(0x0414));

    assert_eq!(non_rom_cycle_counts, [13, 4]);
    assert_eq!(rom_literal_cycle_counts, [15, 4]);
}

#[test]
fn thumb_game_pak_literal_loads_pay_the_rom_fetch_penalty_after_the_data_access() {
    let non_rom_cycle_counts = execute_instruction_cycle_counts::<2>(build_thumb_game_pak_prefetch_test_machine(0x0414));
    let rom_literal_cycle_counts = execute_instruction_cycle_counts::<2>(build_thumb_game_pak_literal_load_test_machine(0x0414));

    assert_eq!(non_rom_cycle_counts, [11, 2]);
    assert_eq!(rom_literal_cycle_counts, [13, 2]);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_a_rom0_to_rom1_literal_load_data_access() {
    assert_prefetch_cycle_counts(
        build_arm_game_pak_rom0_to_rom1_literal_load_test_machine,
        0x0414,
        0x4414,
        [17, 10, 10],
        [17, 10, 10],
    );

    let machine = execute_machine_instructions(build_arm_game_pak_rom0_to_rom1_literal_load_test_machine(0x4414), 3);

    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1234_5678);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_a_rom0_to_rom1_literal_load_data_access() {
    assert_prefetch_cycle_counts(
        build_thumb_game_pak_rom0_to_rom1_literal_load_test_machine,
        0x0414,
        0x4414,
        [15, 2, 5, 5, 5],
        [15, 2, 5, 5, 5],
    );

    let machine = execute_machine_instructions(build_thumb_game_pak_rom0_to_rom1_literal_load_test_machine(0x4414), 5);

    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xCAFE_BABE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0A00_000A
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_branch_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_condition_failed_branch_prefetch_test_machine,
        0x1A00_0005,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_branch_with_link_without_updating_the_link_register() {
    assert_arm_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_condition_failed_branch_with_link_prefetch_test_machine,
        0x1B00_0005,
        BRANCH_WITH_LINK_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_branch_exchange_without_switching_execution_mode() {
    assert_arm_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_condition_failed_branch_exchange_prefetch_test_machine,
        0x112F_FF13,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_branch() {
    assert_prefetch_cycle_counts(
        build_arm_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine,
        0x0414,
        0x4414,
        [13, 4, 4, 10],
        [13, 1, 1, 5],
    );

    let machine = execute_machine_instructions(build_arm_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine(0x4414), 4);

    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xCAFE_BABE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_branch_with_link_without_updating_the_link_register() {
    assert_prefetch_cycle_counts(
        build_arm_game_pak_rom0_to_rom1_condition_failed_branch_with_link_prefetch_test_machine,
        0x0414,
        0x4414,
        [13, 4, 4, 10],
        [13, 1, 1, 5],
    );

    let machine = execute_machine_instructions(
        build_arm_game_pak_rom0_to_rom1_condition_failed_branch_with_link_prefetch_test_machine(0x4414),
        4,
    );

    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xCAFE_BABE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x1234_5678
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_branch_exchange_without_switching_execution_mode() {
    assert_prefetch_cycle_counts(
        build_arm_game_pak_rom0_to_rom1_condition_failed_branch_exchange_prefetch_test_machine,
        0x0414,
        0x4414,
        [13, 4, 4, 10],
        [13, 1, 1, 5],
    );

    let machine = execute_machine_instructions(
        build_arm_game_pak_rom0_to_rom1_condition_failed_branch_exchange_prefetch_test_machine(0x4414),
        4,
    );

    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xCAFE_BABE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0A00_0021);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_register_move_program_counter_write() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_register_move_program_counter_prefetch_test_machine,
        0x11A0_F002,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_immediate_program_counter_write() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_immediate_program_counter_prefetch_test_machine,
        0x128F_F014,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_single_data_transfer_program_counter_load() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_load_program_counter_prefetch_test_machine,
        0x1592_F000,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_single_data_transfer_program_counter_load_with_writeback_without_updating_the_base_register()
 {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_load_program_counter_writeback_prefetch_test_machine,
        0x15B2_F004,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_halfword_program_counter_load() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_halfword_load_program_counter_prefetch_test_machine,
        0x11D2_F0B0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_halfword_program_counter_load_with_writeback_without_updating_the_base_register()
 {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0B4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_signed_byte_program_counter_load() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
        0x11D2_F0D0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_signed_byte_program_counter_load_with_writeback_without_updating_the_base_register()
 {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0D4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_signed_halfword_program_counter_load() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
        0x11D2_F0F0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_signed_halfword_program_counter_load_with_writeback_without_updating_the_base_register()
 {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0F4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_load_multiple_program_counter_write_without_loading_registers() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_load_multiple_program_counter_prefetch_test_machine,
        0x18B2_8008,
        Some(RegisterExpectation { register_index: 3, value: 0 }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_status_restoring_register_move_program_counter_write_without_restoring_spsr()
 {
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
        0x11B0_F002,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_status_restoring_immediate_program_counter_write_without_restoring_spsr()
 {
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
        0x13B0_F021,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_status_restoring_load_multiple_program_counter_write_without_restoring_spsr()
 {
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
        0x18D2_8008,
        Some(RegisterExpectation { register_index: 3, value: 0 }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_register_move_program_counter_write_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_condition_failed_register_move_program_counter_prefetch_test_machine,
        0x11A0_F002,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_immediate_program_counter_write_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_condition_failed_immediate_program_counter_prefetch_test_machine,
        0x128F_F014,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_status_restoring_register_move_program_counter_write_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
        0x11B0_F002,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_status_restoring_immediate_program_counter_write_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
        0x13B0_F021,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_single_data_transfer_program_counter_load_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_load_program_counter_prefetch_test_machine,
        0x1592_F000,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_single_data_transfer_program_counter_load_with_writeback_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_load_program_counter_writeback_prefetch_test_machine,
        0x15B2_F004,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_halfword_program_counter_load_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_halfword_load_program_counter_prefetch_test_machine,
        0x11D2_F0B0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_halfword_program_counter_load_with_writeback_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0B4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_signed_byte_program_counter_load_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
        0x11D2_F0D0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_signed_byte_program_counter_load_with_writeback_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0D4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_signed_halfword_program_counter_load_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
        0x11D2_F0F0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_signed_halfword_program_counter_load_with_writeback_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0F4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_load_multiple_program_counter_write_without_loading_registers() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_load_multiple_program_counter_prefetch_test_machine,
        0x18B2_8008,
        Some(RegisterExpectation { register_index: 3, value: 0 }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_status_restoring_load_multiple_program_counter_write_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
        0x18D2_8008,
        Some(RegisterExpectation { register_index: 3, value: 0 }),
    );
}

#[test]
fn thumb_game_pak_prefetch_survives_a_condition_failed_branch_and_accelerates_the_fallthrough_fetches() {
    assert_thumb_condition_failed_branch_prefetch_behavior(build_thumb_game_pak_condition_failed_branch_prefetch_test_machine, 0x0000_D10D);
}

#[test]
fn thumb_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_branch() {
    assert_prefetch_cycle_counts(
        build_thumb_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine,
        0x0414,
        0x4414,
        [11, 2, 2, 5],
        [9, 1, 1, 1],
    );

    let machine = execute_machine_instructions(build_thumb_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine(0x4414), 4);

    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xCAFE_BABE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
}

#[test]
fn arm_game_pak_prefetch_banks_future_fetches_from_the_corrected_iwram_load_multiple_body() {
    assert_prefetch_cycle_counts(
        build_arm_game_pak_iwram_load_multiple_prefetch_test_machine,
        0x0404,
        0x4404,
        [10, 6, 6],
        [9, 3, 6],
    );
}

#[test]
fn thumb_game_pak_prefetch_banks_future_fetches_from_the_corrected_iwram_load_multiple_body() {
    assert_prefetch_cycle_counts(
        build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine,
        0x0404,
        0x4404,
        [7, 3, 3],
        [6, 1, 3],
    );
}

#[test]
fn game_pak_prefetch_converts_the_current_arm_fetch_after_a_short_register_shift_wait() {
    assert_prefetched_first_instruction_cycle_count(build_arm_game_pak_register_shift_prefetch_test_machine, 0x0414, 0x4414, 7, 6);
}

#[test]
fn game_pak_prefetch_partially_hides_the_following_arm_fetch_after_a_short_register_shift_wait() {
    assert_prefetch_cycle_counts(build_arm_game_pak_register_shift_prefetch_test_machine, 0x0414, 0x4414, [7, 4], [6, 2]);
}

#[test]
fn game_pak_prefetch_banks_a_short_register_shift_wait_into_the_first_rom1_fetch_at_the_rom0_boundary() {
    assert_prefetch_cycle_counts(
        build_arm_game_pak_rom0_to_rom1_register_shift_prefetch_test_machine,
        0x0414,
        0x4414,
        [7, 10],
        [9, 5],
    );

    let machine = execute_machine_instructions(build_arm_game_pak_rom0_to_rom1_register_shift_prefetch_test_machine(0x4414), 2);

    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
}

#[test]
fn game_pak_prefetch_can_partially_hide_the_second_future_arm_fetch_after_a_rom_multiply_wait() {
    assert_prefetch_cycle_counts(build_arm_game_pak_multiply_prefetch_test_machine, 0x0414, 0x4414, [10, 4, 4], [8, 1, 2]);
}

#[test]
fn game_pak_prefetch_banks_a_rom_boundary_multiply_wait_into_the_first_rom1_fetch() {
    assert_prefetch_cycle_counts(
        build_arm_game_pak_rom0_to_rom1_multiply_prefetch_test_machine,
        0x0414,
        0x4414,
        [10, 10, 10],
        [9, 5, 10],
    );

    let machine = execute_machine_instructions(build_arm_game_pak_rom0_to_rom1_multiply_prefetch_test_machine(0x4414), 3);

    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
}
