use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::execution_test_support::{
    build_arm_game_pak_control_transfer_prefetch_test_machine, build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine, build_arm_game_pak_program_counter_load_prefetch_test_machine,
    build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine, build_thumb_game_pak_control_transfer_prefetch_test_machine,
    build_thumb_game_pak_pop_program_counter_prefetch_test_machine,
};
use super::game_pak_prefetch_test_support::{
    ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO, ARM_BRANCH_PREFETCH_SCENARIO, ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
    ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS, RegisterExpectation,
    SingleControlTransferPrefetchExpectation, THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO, THUMB_BRANCH_PREFETCH_SCENARIO,
    THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO, THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
    assert_arm_mode_three_program_counter_load_prefetch_behavior, assert_arm_mode_three_program_counter_load_writeback_prefetch_behavior,
    assert_single_control_transfer_prefetch_behavior,
};

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_single_data_transfer_program_counter_control_transfer() {
    let mut baseline_machine = build_arm_game_pak_program_counter_load_prefetch_test_machine(0xE590_F000, 0x0800_0020, false, 0x0404);
    let baseline_load_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_load_step.opcode_bits(), 0xE590_F000);
    assert_eq!(baseline_load_step.cycle_count(), 22);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        0x0800_0028
    );
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(baseline_target_step.cycle_count(), 6);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        3
    );

    let mut prefetched_machine = build_arm_game_pak_program_counter_load_prefetch_test_machine(0xE590_F000, 0x0800_0020, false, 0x4404);
    let prefetched_load_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_load_step.opcode_bits(), 0xE590_F000);
    assert_eq!(prefetched_load_step.cycle_count(), 21);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        0x0800_0028
    );
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(prefetched_target_step.cycle_count(), 6);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        3
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_single_data_transfer_program_counter_control_transfer_with_writeback() {
    let mut baseline_machine = build_arm_game_pak_program_counter_load_prefetch_test_machine(0xE5B0_F004, 0x0800_0020, true, 0x0404);
    let baseline_load_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_load_step.opcode_bits(), 0xE5B0_F004);
    assert_eq!(baseline_load_step.cycle_count(), 22);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0300_0104
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        0x0800_0028
    );
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(baseline_target_step.cycle_count(), 6);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        3
    );

    let mut prefetched_machine = build_arm_game_pak_program_counter_load_prefetch_test_machine(0xE5B0_F004, 0x0800_0020, true, 0x4404);
    let prefetched_load_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_load_step.opcode_bits(), 0xE5B0_F004);
    assert_eq!(prefetched_load_step.cycle_count(), 21);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0300_0104
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        0x0800_0028
    );
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(prefetched_target_step.cycle_count(), 6);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        3
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_halfword_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0B0, 0x0000_0020, false, 0x0404),
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0B0, 0x0000_0020, false, 0x4404),
        0xE1D0_F0B0,
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_halfword_program_counter_load_fetch_with_writeback_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_writeback_prefetch_behavior(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0B4, 0x0000_0020, true, 0x0404),
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0B4, 0x0000_0020, true, 0x4404),
        0xE1F0_F0B4,
        RegisterExpectation {
            register_index: 0,
            value: 0x0300_0104,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_byte_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0D0, 0x0000_0020, false, 0x0404),
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0D0, 0x0000_0020, false, 0x4404),
        0xE1D0_F0D0,
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_byte_program_counter_load_fetch_with_writeback_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_writeback_prefetch_behavior(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0D4, 0x0000_0020, true, 0x0404),
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0D4, 0x0000_0020, true, 0x4404),
        0xE1F0_F0D4,
        RegisterExpectation {
            register_index: 0,
            value: 0x0300_0104,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_halfword_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0F0, 0x0000_0020, false, 0x0404),
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0F0, 0x0000_0020, false, 0x4404),
        0xE1D0_F0F0,
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_halfword_program_counter_load_fetch_with_writeback_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_writeback_prefetch_behavior(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0F4, 0x0000_0020, true, 0x0404),
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0F4, 0x0000_0020, true, 0x4404),
        0xE1F0_F0F4,
        RegisterExpectation {
            register_index: 0,
            value: 0x0300_0104,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_load_multiple_program_counter_control_transfer() {
    let mut baseline_machine = build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine(0x0404);
    let baseline_block_transfer_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_block_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_block_transfer_step.opcode_bits(), 0xE8B0_8002);
    assert_eq!(baseline_block_transfer_step.cycle_count(), 23);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xAAAA_0001
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(baseline_target_step.cycle_count(), 6);

    let mut prefetched_machine = build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine(0x4404);
    let prefetched_block_transfer_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_block_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_block_transfer_step.opcode_bits(), 0xE8B0_8002);
    assert_eq!(prefetched_block_transfer_step.cycle_count(), 22);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xAAAA_0001
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(prefetched_target_step.cycle_count(), 6);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_special_load_multiple_program_counter_control_transfer_when_restoring_thumb_mode() {
    let mut baseline_machine = build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine(0x0404);
    let baseline_block_transfer_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_block_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_block_transfer_step.opcode_bits(), 0xE8D0_8002);
    assert_eq!(baseline_block_transfer_step.cycle_count(), 17);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xBBBB_0002
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0x0000_2207);
    assert_eq!(baseline_target_step.cycle_count(), 3);

    let mut prefetched_machine = build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine(0x4404);
    let prefetched_block_transfer_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_block_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_block_transfer_step.opcode_bits(), 0xE8D0_8002);
    assert_eq!(prefetched_block_transfer_step.cycle_count(), 16);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xBBBB_0002
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0x0000_2207);
    assert_eq!(prefetched_target_step.cycle_count(), 3);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_status_restoring_register_move_program_counter_control_transfer_when_restoring_thumb_mode() {
    let mut baseline_machine = build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine(0x0404);
    let expected_program_status_register = baseline_machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap();
    let baseline_source_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_control_transfer_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(baseline_source_step.cycle_count(), 14);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_control_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_control_transfer_step.instruction_address(), 0x0800_0004);
    assert_eq!(baseline_control_transfer_step.opcode_bits(), 0xE1B0_F002);
    assert_eq!(baseline_control_transfer_step.cycle_count(), 13);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0x0000_2505);
    assert_eq!(baseline_target_step.cycle_count(), 3);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        5
    );

    let mut prefetched_machine = build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine(0x4404);
    let expected_program_status_register = prefetched_machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap();
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_control_transfer_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(prefetched_source_step.cycle_count(), 13);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_control_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_control_transfer_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_control_transfer_step.opcode_bits(), 0xE1B0_F002);
    assert_eq!(prefetched_control_transfer_step.cycle_count(), 8);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0x0000_2505);
    assert_eq!(prefetched_target_step.cycle_count(), 3);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        5
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_status_restoring_immediate_program_counter_control_transfer_when_restoring_thumb_mode() {
    let mut baseline_machine = build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine(0x0404);
    let expected_program_status_register = baseline_machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap();
    let baseline_source_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_control_transfer_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(baseline_source_step.cycle_count(), 14);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_control_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_control_transfer_step.instruction_address(), 0x0800_0004);
    assert_eq!(baseline_control_transfer_step.opcode_bits(), 0xE3B0_F001);
    assert_eq!(baseline_control_transfer_step.cycle_count(), 8);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_target_step.instruction_address(), 0x0000_0000);
    assert_eq!(baseline_target_step.opcode_bits(), 0x0000_2505);
    assert_eq!(baseline_target_step.cycle_count(), 1);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        5
    );

    let mut prefetched_machine = build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine(0x4404);
    let expected_program_status_register = prefetched_machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap();
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_control_transfer_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(prefetched_source_step.cycle_count(), 13);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_control_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_control_transfer_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_control_transfer_step.opcode_bits(), 0xE3B0_F001);
    assert_eq!(prefetched_control_transfer_step.cycle_count(), 3);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0000_0000);
    assert_eq!(prefetched_target_step.opcode_bits(), 0x0000_2505);
    assert_eq!(prefetched_target_step.cycle_count(), 1);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        5
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_branch_immediate_control_transfer() {
    assert_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x0404, ARM_BRANCH_PREFETCH_SCENARIO),
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x4404, ARM_BRANCH_PREFETCH_SCENARIO),
        SingleControlTransferPrefetchExpectation {
            source_execution_mode: ArmExecutionMode::Arm,
            source_opcode_bits: 0xE590_1000,
            source_register_expectation: RegisterExpectation {
                register_index: 1,
                value: 0xCAFE_BABE,
            },
            baseline_source_cycles: 14,
            prefetched_source_cycles: 13,
            control_transfer_execution_mode: ArmExecutionMode::Arm,
            control_transfer_instruction_address: 0x0800_0004,
            control_transfer_opcode_bits: 0xEA00_0005,
            baseline_control_transfer_cycles: 19,
            prefetched_control_transfer_cycles: 14,
            post_control_transfer_execution_mode: None,
            post_control_transfer_register_expectation: None,
            target_execution_mode: ArmExecutionMode::Arm,
            target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
            target_opcode_bits: 0xE3A0_4004,
            target_cycle_count: 6,
            target_register_expectation: RegisterExpectation { register_index: 4, value: 4 },
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_branch_with_link_control_transfer() {
    assert_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x0404, ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x4404, ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        SingleControlTransferPrefetchExpectation {
            source_execution_mode: ArmExecutionMode::Arm,
            source_opcode_bits: 0xE590_1000,
            source_register_expectation: RegisterExpectation {
                register_index: 1,
                value: 0xCAFE_BABE,
            },
            baseline_source_cycles: 14,
            prefetched_source_cycles: 13,
            control_transfer_execution_mode: ArmExecutionMode::Arm,
            control_transfer_instruction_address: 0x0800_0004,
            control_transfer_opcode_bits: 0xEB00_0005,
            baseline_control_transfer_cycles: 19,
            prefetched_control_transfer_cycles: 14,
            post_control_transfer_execution_mode: None,
            post_control_transfer_register_expectation: Some(RegisterExpectation {
                register_index: ARM_LINK_REGISTER_INDEX,
                value: 0x0800_0008,
            }),
            target_execution_mode: ArmExecutionMode::Arm,
            target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
            target_opcode_bits: 0xE3A0_5005,
            target_cycle_count: 6,
            target_register_expectation: RegisterExpectation { register_index: 5, value: 5 },
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_register_move_program_counter_control_transfer() {
    assert_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x0404, ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x4404, ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        SingleControlTransferPrefetchExpectation {
            source_execution_mode: ArmExecutionMode::Arm,
            source_opcode_bits: 0xE590_1000,
            source_register_expectation: RegisterExpectation {
                register_index: 1,
                value: 0xCAFE_BABE,
            },
            baseline_source_cycles: 14,
            prefetched_source_cycles: 13,
            control_transfer_execution_mode: ArmExecutionMode::Arm,
            control_transfer_instruction_address: 0x0800_0004,
            control_transfer_opcode_bits: 0xE1A0_F002,
            baseline_control_transfer_cycles: 19,
            prefetched_control_transfer_cycles: 14,
            post_control_transfer_execution_mode: None,
            post_control_transfer_register_expectation: None,
            target_execution_mode: ArmExecutionMode::Arm,
            target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
            target_opcode_bits: 0xE3A0_6006,
            target_cycle_count: 6,
            target_register_expectation: RegisterExpectation { register_index: 6, value: 6 },
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_branch_exchange_control_transfer_when_switching_to_thumb_mode() {
    assert_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x0404, ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO),
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x4404, ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO),
        SingleControlTransferPrefetchExpectation {
            source_execution_mode: ArmExecutionMode::Arm,
            source_opcode_bits: 0xE590_1000,
            source_register_expectation: RegisterExpectation {
                register_index: 1,
                value: 0xCAFE_BABE,
            },
            baseline_source_cycles: 14,
            prefetched_source_cycles: 13,
            control_transfer_execution_mode: ArmExecutionMode::Arm,
            control_transfer_instruction_address: 0x0800_0004,
            control_transfer_opcode_bits: 0xE12F_FF13,
            baseline_control_transfer_cycles: 13,
            prefetched_control_transfer_cycles: 8,
            post_control_transfer_execution_mode: Some(ArmExecutionMode::Thumb),
            post_control_transfer_register_expectation: None,
            target_execution_mode: ArmExecutionMode::Thumb,
            target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
            target_opcode_bits: 0x0000_2505,
            target_cycle_count: 3,
            target_register_expectation: RegisterExpectation { register_index: 5, value: 5 },
        },
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_unconditional_branch_control_transfer() {
    assert_single_control_transfer_prefetch_behavior(
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x0404, THUMB_BRANCH_PREFETCH_SCENARIO),
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x4404, THUMB_BRANCH_PREFETCH_SCENARIO),
        SingleControlTransferPrefetchExpectation {
            source_execution_mode: ArmExecutionMode::Thumb,
            source_opcode_bits: 0x0000_6801,
            source_register_expectation: RegisterExpectation {
                register_index: 1,
                value: 0xCAFE_BABE,
            },
            baseline_source_cycles: 11,
            prefetched_source_cycles: 10,
            control_transfer_execution_mode: ArmExecutionMode::Thumb,
            control_transfer_instruction_address: 0x0800_0002,
            control_transfer_opcode_bits: 0x0000_E00D,
            baseline_control_transfer_cycles: 10,
            prefetched_control_transfer_cycles: 8,
            post_control_transfer_execution_mode: None,
            post_control_transfer_register_expectation: None,
            target_execution_mode: ArmExecutionMode::Thumb,
            target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
            target_opcode_bits: 0x0000_2505,
            target_cycle_count: 3,
            target_register_expectation: RegisterExpectation { register_index: 5, value: 5 },
        },
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_branch_with_link_control_transfer() {
    let mut baseline_machine = build_thumb_game_pak_control_transfer_prefetch_test_machine(0x0404, THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO);
    let baseline_prefetch_source_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_branch_prefix_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_prefetch_source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_prefetch_source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(baseline_prefetch_source_step.cycle_count(), 11);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_branch_prefix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_branch_prefix_step.instruction_address(), 0x0800_0002);
    assert_eq!(baseline_branch_prefix_step.opcode_bits(), 0x0000_F000);
    assert_eq!(baseline_branch_prefix_step.cycle_count(), 3);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0006
    );
    let baseline_branch_suffix_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(baseline_branch_suffix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_branch_suffix_step.instruction_address(), 0x0800_0004);
    assert_eq!(baseline_branch_suffix_step.opcode_bits(), 0x0000_F80D);
    assert_eq!(baseline_branch_suffix_step.cycle_count(), 10);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0007
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 4
    );
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0x0000_2606);
    assert_eq!(baseline_target_step.cycle_count(), 3);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        6
    );

    let mut prefetched_machine = build_thumb_game_pak_control_transfer_prefetch_test_machine(0x4404, THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO);
    let prefetched_prefetch_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_branch_prefix_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_prefetch_source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_prefetch_source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(prefetched_prefetch_source_step.cycle_count(), 10);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_branch_prefix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_branch_prefix_step.instruction_address(), 0x0800_0002);
    assert_eq!(prefetched_branch_prefix_step.opcode_bits(), 0x0000_F000);
    assert_eq!(prefetched_branch_prefix_step.cycle_count(), 1);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0006
    );
    let prefetched_branch_suffix_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(prefetched_branch_suffix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_branch_suffix_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_branch_suffix_step.opcode_bits(), 0x0000_F80D);
    assert_eq!(prefetched_branch_suffix_step.cycle_count(), 8);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0007
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 4
    );
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0x0000_2606);
    assert_eq!(prefetched_target_step.cycle_count(), 3);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        6
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_high_register_move_program_counter_control_transfer() {
    assert_single_control_transfer_prefetch_behavior(
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x0404, THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x4404, THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        SingleControlTransferPrefetchExpectation {
            source_execution_mode: ArmExecutionMode::Thumb,
            source_opcode_bits: 0x0000_6801,
            source_register_expectation: RegisterExpectation {
                register_index: 1,
                value: 0xCAFE_BABE,
            },
            baseline_source_cycles: 11,
            prefetched_source_cycles: 10,
            control_transfer_execution_mode: ArmExecutionMode::Thumb,
            control_transfer_instruction_address: 0x0800_0002,
            control_transfer_opcode_bits: 0x0000_46C7,
            baseline_control_transfer_cycles: 10,
            prefetched_control_transfer_cycles: 8,
            post_control_transfer_execution_mode: None,
            post_control_transfer_register_expectation: None,
            target_execution_mode: ArmExecutionMode::Thumb,
            target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
            target_opcode_bits: 0x0000_2606,
            target_cycle_count: 3,
            target_register_expectation: RegisterExpectation { register_index: 6, value: 6 },
        },
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_pop_program_counter_control_transfer() {
    let mut baseline_machine = build_thumb_game_pak_pop_program_counter_prefetch_test_machine(0x0404);
    let baseline_block_transfer_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_block_transfer_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_block_transfer_step.opcode_bits(), 0x0000_BD01);
    assert_eq!(baseline_block_transfer_step.cycle_count(), 14);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0x0000_2105);
    assert_eq!(baseline_target_step.cycle_count(), 3);

    let mut prefetched_machine = build_thumb_game_pak_pop_program_counter_prefetch_test_machine(0x4404);
    let prefetched_block_transfer_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_block_transfer_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_block_transfer_step.opcode_bits(), 0x0000_BD01);
    assert_eq!(prefetched_block_transfer_step.cycle_count(), 13);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0x0000_2105);
    assert_eq!(prefetched_target_step.cycle_count(), 3);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_branch_exchange_control_transfer_when_switching_to_arm_mode() {
    assert_single_control_transfer_prefetch_behavior(
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x0404, THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO),
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x4404, THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO),
        SingleControlTransferPrefetchExpectation {
            source_execution_mode: ArmExecutionMode::Thumb,
            source_opcode_bits: 0x0000_6801,
            source_register_expectation: RegisterExpectation {
                register_index: 1,
                value: 0xCAFE_BABE,
            },
            baseline_source_cycles: 11,
            prefetched_source_cycles: 10,
            control_transfer_execution_mode: ArmExecutionMode::Thumb,
            control_transfer_instruction_address: 0x0800_0002,
            control_transfer_opcode_bits: 0x0000_4718,
            baseline_control_transfer_cycles: 16,
            prefetched_control_transfer_cycles: 14,
            post_control_transfer_execution_mode: Some(ArmExecutionMode::Arm),
            post_control_transfer_register_expectation: None,
            target_execution_mode: ArmExecutionMode::Arm,
            target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
            target_opcode_bits: 0xE3A0_4004,
            target_cycle_count: 6,
            target_register_expectation: RegisterExpectation { register_index: 4, value: 4 },
        },
    );
}
