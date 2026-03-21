use emulation_arm_core::ArmExecutionMode;

use super::control_transfer_test_assertions::{
    assert_block_transfer_program_counter_control_transfer_refill, assert_thumb_branch_with_link_control_transfer_refill,
    assert_thumb_condition_failed_branch_exchange_fallthrough, assert_thumb_condition_failed_branch_fallthrough,
    assert_thumb_condition_failed_branch_with_link_fallthrough, assert_thumb_condition_failed_program_counter_load_fallthrough,
    assert_thumb_condition_failed_program_counter_write_fallthrough, assert_thumb_single_control_transfer_refill,
};
use super::execution_test_support::{
    GamePakPrefetchTargetOpcode, ThumbGamePakPrefetchControlTransferScenario, build_thumb_game_pak_condition_failed_branch_direct_test_machine,
    build_thumb_game_pak_condition_failed_branch_exchange_direct_test_machine, build_thumb_game_pak_condition_failed_branch_with_link_direct_test_machine,
    build_thumb_game_pak_condition_failed_empty_load_multiple_program_counter_direct_test_machine,
    build_thumb_game_pak_condition_failed_high_register_move_program_counter_direct_test_machine,
    build_thumb_game_pak_condition_failed_pop_program_counter_direct_test_machine, build_thumb_game_pak_control_transfer_test_machine,
    build_thumb_game_pak_empty_load_multiple_program_counter_control_transfer_test_machine,
    build_thumb_game_pak_pop_program_counter_control_transfer_test_machine,
};
use super::game_pak_prefetch_test_support::{THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO, THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO};

const EMPTY_REGISTER_WRITES: &[(usize, u32)] = &[];
const THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_PRESERVED_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(2, 0x0300_0100)];
const THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(2, 0x0300_0140)];
const THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PRESERVED_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(8, 0x0800_0021)];
const THUMB_POP_PROGRAM_COUNTER_PRESERVED_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(13, 0x0300_0100)];
const THUMB_POP_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(0, 0xCAFE_BABE), (13, 0x0300_0108)];
const THUMB_BRANCH_DIRECT_CONTROL_TRANSFER_OPCODES: &[u16] = &[0xE00E];
const THUMB_BRANCH_WITH_LINK_DIRECT_CONTROL_TRANSFER_OPCODES: &[u16] = &[0xF000, 0xF80E];

const THUMB_BRANCH_DIRECT_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_BRANCH_DIRECT_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
    register_writes: EMPTY_REGISTER_WRITES,
};
const THUMB_BRANCH_WITH_LINK_DIRECT_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_BRANCH_WITH_LINK_DIRECT_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
    register_writes: EMPTY_REGISTER_WRITES,
};

#[test]
fn thumb_game_pak_branch_control_transfer_refills_the_thumb_pipeline_using_waitcnt_cycles() {
    assert_thumb_single_control_transfer_refill(
        build_thumb_game_pak_control_transfer_test_machine(0x0414, THUMB_BRANCH_DIRECT_SCENARIO),
        0x0000_E00E,
        10,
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
fn thumb_game_pak_branch_with_link_control_transfer_refills_the_thumb_pipeline_using_waitcnt_cycles() {
    assert_thumb_branch_with_link_control_transfer_refill(
        build_thumb_game_pak_control_transfer_test_machine(0x0414, THUMB_BRANCH_WITH_LINK_DIRECT_SCENARIO),
        0x0000_F000,
        4,
        0x0800_0004,
        0x0000_F80E,
        8,
        0x0800_0005,
        ArmExecutionMode::Thumb,
        0x0800_0024,
        ArmExecutionMode::Thumb,
        0x0800_0020,
        0x0000_2606,
        2,
        6,
        6,
    );
}

#[test]
fn thumb_game_pak_high_register_move_program_counter_control_transfer_refills_the_thumb_pipeline_using_the_register_target_address() {
    assert_thumb_single_control_transfer_refill(
        build_thumb_game_pak_control_transfer_test_machine(0x0414, THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        0x0000_46C7,
        10,
        ArmExecutionMode::Thumb,
        0x0800_0024,
        None,
        ArmExecutionMode::Thumb,
        0x0800_0020,
        0x0000_2606,
        2,
        6,
        6,
    );
}

#[test]
fn thumb_game_pak_branch_exchange_control_transfer_refills_the_arm_pipeline_using_the_target_execution_mode() {
    assert_thumb_single_control_transfer_refill(
        build_thumb_game_pak_control_transfer_test_machine(0x0414, THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO),
        0x0000_4718,
        14,
        ArmExecutionMode::Arm,
        0x0800_0028,
        None,
        ArmExecutionMode::Arm,
        0x0800_0020,
        0xE3A0_4004,
        4,
        4,
        4,
    );
}

#[test]
fn thumb_game_pak_condition_failed_branch_falls_through_without_a_pipeline_refill() {
    assert_thumb_condition_failed_branch_fallthrough(build_thumb_game_pak_condition_failed_branch_direct_test_machine(0x0414), 0x0000_D10D, 4);
}

#[test]
fn thumb_game_pak_condition_failed_branch_with_link_falls_through_before_executing_the_following_branch_with_link() {
    assert_thumb_condition_failed_branch_with_link_fallthrough(
        build_thumb_game_pak_condition_failed_branch_with_link_direct_test_machine(0x0414),
        0x0000_D10D,
        4,
        0x1234_5678,
    );
}

#[test]
fn thumb_game_pak_condition_failed_branch_exchange_falls_through_without_switching_execution_mode() {
    assert_thumb_condition_failed_branch_exchange_fallthrough(
        build_thumb_game_pak_condition_failed_branch_exchange_direct_test_machine(0x0414),
        0x0000_D10D,
        4,
    );
}

#[test]
fn thumb_game_pak_condition_failed_high_register_move_program_counter_write_falls_through_before_refilling_the_thumb_pipeline() {
    assert_thumb_condition_failed_program_counter_write_fallthrough(
        build_thumb_game_pak_condition_failed_high_register_move_program_counter_direct_test_machine(0x0414),
        0x0000_D10D,
        4,
        8,
        THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PRESERVED_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn thumb_game_pak_condition_failed_pop_program_counter_load_falls_through_before_loading_registers() {
    assert_thumb_condition_failed_program_counter_load_fallthrough(
        build_thumb_game_pak_condition_failed_pop_program_counter_direct_test_machine(0x0414),
        0x0000_D10D,
        4,
        0x0000_BD01,
        11,
        THUMB_POP_PROGRAM_COUNTER_PRESERVED_REGISTER_EXPECTATIONS,
        THUMB_POP_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn thumb_game_pak_condition_failed_empty_load_multiple_program_counter_load_falls_through_without_updating_the_base_register() {
    assert_thumb_condition_failed_program_counter_load_fallthrough(
        build_thumb_game_pak_condition_failed_empty_load_multiple_program_counter_direct_test_machine(0x0414),
        0x0000_D10D,
        4,
        0x0000_CA00,
        25,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_PRESERVED_REGISTER_EXPECTATIONS,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn thumb_game_pak_pop_program_counter_load_refills_the_thumb_pipeline_using_waitcnt_cycles() {
    assert_block_transfer_program_counter_control_transfer_refill(
        build_thumb_game_pak_pop_program_counter_control_transfer_test_machine(0x0414),
        ArmExecutionMode::Thumb,
        0x0200_0880,
        0x0000_BD01,
        18,
        ArmExecutionMode::Thumb,
        &[(0, 0xCAFE_BABE), (13, 0x0800_0108)],
        0x0800_0020,
        0x0000_2105,
        2,
        1,
        5,
    );
}

#[test]
fn thumb_game_pak_empty_load_multiple_program_counter_load_refills_the_thumb_pipeline_using_waitcnt_cycles() {
    assert_block_transfer_program_counter_control_transfer_refill(
        build_thumb_game_pak_empty_load_multiple_program_counter_control_transfer_test_machine(0x0414),
        ArmExecutionMode::Thumb,
        0x0200_0880,
        0x0000_C800,
        74,
        ArmExecutionMode::Thumb,
        &[(0, 0x0800_0140)],
        0x0800_0020,
        0x0000_2105,
        2,
        1,
        5,
    );
}
