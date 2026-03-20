use super::control_transfer_test_assertions::{
    assert_arm_condition_failed_program_counter_load_fallthrough, assert_arm_condition_failed_program_counter_write_fallthrough,
    assert_arm_condition_failed_status_restoring_program_counter_load_fallthrough,
    assert_arm_condition_failed_status_restoring_program_counter_write_fallthrough, assert_arm_program_counter_load_control_transfer_refill,
    assert_arm_single_control_transfer_refill, assert_arm_status_restoring_program_counter_control_transfer_refill,
    assert_block_transfer_program_counter_control_transfer_refill,
};
use super::execution_test_support::{
    ArmGamePakPrefetchControlTransferScenario, GamePakPrefetchTargetOpcode, build_arm_game_pak_condition_failed_branch_direct_test_machine,
    build_arm_game_pak_condition_failed_branch_exchange_direct_test_machine, build_arm_game_pak_condition_failed_branch_with_link_direct_test_machine,
    build_arm_game_pak_condition_failed_empty_load_multiple_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_empty_special_load_multiple_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_halfword_load_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_direct_test_machine,
    build_arm_game_pak_condition_failed_immediate_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_load_multiple_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_load_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_load_program_counter_writeback_direct_test_machine,
    build_arm_game_pak_condition_failed_register_move_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_signed_byte_load_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_direct_test_machine,
    build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_direct_test_machine,
    build_arm_game_pak_condition_failed_special_load_multiple_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_direct_test_machine, build_arm_game_pak_control_transfer_test_machine,
    build_arm_game_pak_empty_load_multiple_program_counter_control_transfer_test_machine,
    build_arm_game_pak_empty_special_load_multiple_program_counter_control_transfer_test_machine,
    build_arm_game_pak_load_multiple_program_counter_control_transfer_test_machine, build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine,
    build_arm_game_pak_program_counter_load_prefetch_test_machine, build_arm_game_pak_special_load_multiple_program_counter_control_transfer_test_machine,
    build_arm_game_pak_status_restoring_immediate_program_counter_control_transfer_test_machine,
    build_arm_game_pak_status_restoring_register_move_program_counter_control_transfer_test_machine,
};
use super::game_pak_prefetch_test_support::{ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO, ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO};
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ArmExecutionMode};

const EMPTY_REGISTER_WRITES: &[(usize, u32)] = &[];
const EMPTY_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[];
const BASE_REGISTER_UNCHANGED_EXPECTATIONS: &[(usize, u32)] = &[(2, 0x0300_0100)];
const LOAD_MULTIPLE_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(2, 0x0300_0100), (3, 0)];

const ARM_BRANCH_DIRECT_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> = ArmGamePakPrefetchControlTransferScenario {
    control_transfer_opcode: 0xEA00_0006,
    target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_0007),
    register_writes: EMPTY_REGISTER_WRITES,
};
const ARM_BRANCH_WITH_LINK_DIRECT_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> = ArmGamePakPrefetchControlTransferScenario {
    control_transfer_opcode: 0xEB00_0006,
    target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_5005),
    register_writes: EMPTY_REGISTER_WRITES,
};

#[test]
fn arm_control_transfer_refills_game_pak_pipeline_using_waitcnt_cycles() {
    assert_arm_single_control_transfer_refill(
        build_arm_game_pak_control_transfer_test_machine(0x0414, ARM_BRANCH_DIRECT_SCENARIO),
        0xEA00_0006,
        16,
        ArmExecutionMode::Arm,
        0x0800_0028,
        None,
        ArmExecutionMode::Arm,
        0x0800_0020,
        0xE3A0_0007,
        4,
        0,
        7,
    );
}

#[test]
fn arm_game_pak_branch_with_link_control_transfer_refills_the_arm_pipeline_using_waitcnt_cycles() {
    assert_arm_single_control_transfer_refill(
        build_arm_game_pak_control_transfer_test_machine(0x0414, ARM_BRANCH_WITH_LINK_DIRECT_SCENARIO),
        0xEB00_0006,
        16,
        ArmExecutionMode::Arm,
        0x0800_0028,
        Some(0x0800_0004),
        ArmExecutionMode::Arm,
        0x0800_0020,
        0xE3A0_5005,
        4,
        5,
        5,
    );
}

#[test]
fn arm_game_pak_register_move_program_counter_control_transfer_refills_the_arm_pipeline_using_the_register_target_address() {
    assert_arm_single_control_transfer_refill(
        build_arm_game_pak_control_transfer_test_machine(0x0414, ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        0xE1A0_F002,
        16,
        ArmExecutionMode::Arm,
        0x0800_0028,
        None,
        ArmExecutionMode::Arm,
        0x0800_0020,
        0xE3A0_6006,
        4,
        6,
        6,
    );
}

#[test]
fn arm_game_pak_branch_exchange_control_transfer_refills_the_thumb_pipeline_using_the_target_execution_mode() {
    assert_arm_single_control_transfer_refill(
        build_arm_game_pak_control_transfer_test_machine(0x0414, ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO),
        0xE12F_FF13,
        12,
        ArmExecutionMode::Thumb,
        0x0800_0024,
        None,
        ArmExecutionMode::Thumb,
        0x0800_0020,
        0x0000_2505,
        2,
        5,
        5,
    );
}

#[test]
fn arm_game_pak_condition_failed_branch_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_branch_direct_test_machine(0x0414),
        0x1A00_0005,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_branch_with_link_falls_through_without_updating_the_link_register() {
    assert_arm_condition_failed_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_branch_with_link_direct_test_machine(0x0414),
        0x1B00_0005,
        6,
        &[(ARM_LINK_REGISTER_INDEX, 0x1234_5678)],
    );
}

#[test]
fn arm_game_pak_condition_failed_branch_exchange_falls_through_without_switching_execution_mode() {
    assert_arm_condition_failed_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_branch_exchange_direct_test_machine(0x0414),
        0x112F_FF13,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_register_move_program_counter_write_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_register_move_program_counter_direct_test_machine(0x0414),
        0x11A0_F002,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_immediate_program_counter_write_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_immediate_program_counter_direct_test_machine(0x0414),
        0x128F_F014,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_status_restoring_register_move_program_counter_write_falls_through_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_direct_test_machine(0x0414),
        0x11B0_F002,
        6,
    );
}

#[test]
fn arm_game_pak_condition_failed_status_restoring_immediate_program_counter_write_falls_through_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_direct_test_machine(0x0414),
        0x13B0_F021,
        6,
    );
}

#[test]
fn arm_game_pak_condition_failed_single_data_transfer_program_counter_load_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_load_program_counter_direct_test_machine(0x0414),
        0x1592_F000,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_single_data_transfer_program_counter_load_with_writeback_falls_through_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_load_program_counter_writeback_direct_test_machine(0x0414),
        0x15B2_F004,
        6,
        BASE_REGISTER_UNCHANGED_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_halfword_program_counter_load_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_halfword_load_program_counter_direct_test_machine(0x0414),
        0x11D2_F0B0,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_halfword_program_counter_load_with_writeback_falls_through_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_direct_test_machine(0x0414),
        0x11F2_F0B4,
        6,
        BASE_REGISTER_UNCHANGED_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_signed_byte_program_counter_load_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_signed_byte_load_program_counter_direct_test_machine(0x0414),
        0x11D2_F0D0,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_signed_byte_program_counter_load_with_writeback_falls_through_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_direct_test_machine(0x0414),
        0x11F2_F0D4,
        6,
        BASE_REGISTER_UNCHANGED_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_signed_halfword_program_counter_load_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_direct_test_machine(0x0414),
        0x11D2_F0F0,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_signed_halfword_program_counter_load_with_writeback_falls_through_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_direct_test_machine(0x0414),
        0x11F2_F0F4,
        6,
        BASE_REGISTER_UNCHANGED_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_load_multiple_program_counter_write_falls_through_without_loading_registers() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_load_multiple_program_counter_direct_test_machine(0x0414),
        0x18B2_8008,
        6,
        LOAD_MULTIPLE_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_empty_load_multiple_program_counter_write_falls_through_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_empty_load_multiple_program_counter_direct_test_machine(0x0414),
        0x18B2_0000,
        6,
        BASE_REGISTER_UNCHANGED_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_status_restoring_load_multiple_program_counter_write_falls_through_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_special_load_multiple_program_counter_direct_test_machine(0x0414),
        0x18D2_8008,
        6,
        LOAD_MULTIPLE_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_empty_status_restoring_load_multiple_program_counter_write_falls_through_without_restoring_spsr_or_updating_the_base_register()
{
    assert_arm_condition_failed_status_restoring_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_empty_special_load_multiple_program_counter_direct_test_machine(0x0414),
        0x18D2_0000,
        6,
        BASE_REGISTER_UNCHANGED_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_single_data_transfer_program_counter_load_refills_the_arm_pipeline_using_waitcnt_cycles() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_program_counter_load_prefetch_test_machine(0xE590_F000, 0x0800_0020, false, 0x0414),
        0xE590_F000,
        18,
        0x0300_0100,
        0x0800_0020,
        4,
    );
}

#[test]
fn arm_game_pak_halfword_program_counter_load_refills_the_bios_pipeline_using_the_loaded_target_address() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0B0, 0x0000_0020, false, 0x0414),
        0xE1D0_F0B0,
        10,
        0x0300_0100,
        0x0000_0020,
        1,
    );
}

#[test]
fn arm_game_pak_signed_byte_program_counter_load_refills_the_bios_pipeline_using_the_loaded_target_address() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0D0, 0x0000_0020, false, 0x0414),
        0xE1D0_F0D0,
        10,
        0x0300_0100,
        0x0000_0020,
        1,
    );
}

#[test]
fn arm_game_pak_signed_halfword_program_counter_load_refills_the_bios_pipeline_using_the_loaded_target_address() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0F0, 0x0000_0020, false, 0x0414),
        0xE1D0_F0F0,
        10,
        0x0300_0100,
        0x0000_0020,
        1,
    );
}

#[test]
fn arm_game_pak_single_data_transfer_program_counter_load_with_writeback_refills_the_arm_pipeline_using_waitcnt_cycles() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_program_counter_load_prefetch_test_machine(0xE5B0_F004, 0x0800_0020, true, 0x0414),
        0xE5B0_F004,
        18,
        0x0300_0104,
        0x0800_0020,
        4,
    );
}

#[test]
fn arm_game_pak_halfword_program_counter_load_with_writeback_refills_the_bios_pipeline_using_the_loaded_target_address() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0B4, 0x0000_0020, true, 0x0414),
        0xE1F0_F0B4,
        10,
        0x0300_0104,
        0x0000_0020,
        1,
    );
}

#[test]
fn arm_game_pak_signed_byte_program_counter_load_with_writeback_refills_the_bios_pipeline_using_the_loaded_target_address() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0D4, 0x0000_0020, true, 0x0414),
        0xE1F0_F0D4,
        10,
        0x0300_0104,
        0x0000_0020,
        1,
    );
}

#[test]
fn arm_game_pak_signed_halfword_program_counter_load_with_writeback_refills_the_bios_pipeline_using_the_loaded_target_address() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0F4, 0x0000_0020, true, 0x0414),
        0xE1F0_F0F4,
        10,
        0x0300_0104,
        0x0000_0020,
        1,
    );
}

#[test]
fn arm_game_pak_load_multiple_program_counter_load_refills_the_arm_pipeline_using_waitcnt_cycles() {
    let target_instruction_address: u32 = 0x0800_0020;
    assert_block_transfer_program_counter_control_transfer_refill(
        build_arm_game_pak_load_multiple_program_counter_control_transfer_test_machine(0x0414),
        ArmExecutionMode::Arm,
        0x0200_0840,
        0xE8B0_8002,
        25,
        ArmExecutionMode::Arm,
        &[(0, 0x0800_0108), (1, 0xAAAA_0001)],
        target_instruction_address,
        0xE3A0_3003,
        4,
        3,
        3,
    );
}

#[test]
fn arm_game_pak_empty_load_multiple_program_counter_load_refills_the_arm_pipeline_using_waitcnt_cycles() {
    let target_instruction_address: u32 = 0x0800_0020;
    assert_block_transfer_program_counter_control_transfer_refill(
        build_arm_game_pak_empty_load_multiple_program_counter_control_transfer_test_machine(0x0414),
        ArmExecutionMode::Arm,
        0x0200_0840,
        0xE8B0_0000,
        81,
        ArmExecutionMode::Arm,
        &[(0, 0x0800_0140)],
        target_instruction_address,
        0xE3A0_3003,
        4,
        3,
        3,
    );
}

#[test]
fn arm_game_pak_status_restoring_register_move_program_counter_control_transfer_refills_the_thumb_pipeline_using_the_restored_execution_mode() {
    assert_arm_status_restoring_program_counter_control_transfer_refill(
        build_arm_game_pak_status_restoring_register_move_program_counter_control_transfer_test_machine(0x0414),
        0xE1B0_F002,
        12,
        0x0800_0020,
        2,
    );
}

#[test]
fn arm_game_pak_status_restoring_immediate_program_counter_control_transfer_refills_the_thumb_pipeline_using_the_restored_execution_mode() {
    assert_arm_status_restoring_program_counter_control_transfer_refill(
        build_arm_game_pak_status_restoring_immediate_program_counter_control_transfer_test_machine(0x0414),
        0xE3B0_F001,
        8,
        0x0000_0000,
        1,
    );
}

#[test]
fn arm_special_game_pak_load_multiple_program_counter_load_refills_the_thumb_pipeline_using_the_restored_execution_mode() {
    let target_instruction_address: u32 = 0x0800_0020;
    assert_block_transfer_program_counter_control_transfer_refill(
        build_arm_game_pak_special_load_multiple_program_counter_control_transfer_test_machine(0x0414),
        ArmExecutionMode::Arm,
        0x0200_0860,
        0xE8D0_8002,
        21,
        ArmExecutionMode::Thumb,
        &[(1, 0xBBBB_0002)],
        target_instruction_address,
        0x0000_2207,
        2,
        2,
        7,
    );
}

#[test]
fn arm_empty_special_game_pak_load_multiple_program_counter_load_refills_the_thumb_pipeline_using_the_restored_execution_mode() {
    let target_instruction_address: u32 = 0x0800_0020;
    assert_block_transfer_program_counter_control_transfer_refill(
        build_arm_game_pak_empty_special_load_multiple_program_counter_control_transfer_test_machine(0x0414),
        ArmExecutionMode::Arm,
        0x0200_0860,
        0xE8D0_0000,
        77,
        ArmExecutionMode::Thumb,
        &[(0, 0x0800_0100)],
        target_instruction_address,
        0x0000_2207,
        2,
        2,
        7,
    );
}
