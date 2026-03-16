use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ArmExecutionMode};

use super::super::GbaMachine;
use super::execution_test_support::{
    ArmGamePakPrefetchControlTransferScenario, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS, GamePakPrefetchTargetOpcode,
    ThumbGamePakPrefetchControlTransferScenario, build_arm_game_pak_condition_failed_branch_prefetch_test_machine,
    build_arm_game_pak_condition_failed_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_control_transfer_prefetch_test_machine, build_arm_game_pak_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_iwram_load_multiple_prefetch_test_machine, build_arm_game_pak_literal_load_test_machine,
    build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine, build_arm_game_pak_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_multiply_prefetch_test_machine, build_arm_game_pak_prefetch_test_machine, build_arm_game_pak_register_shift_prefetch_test_machine,
    build_arm_game_pak_signed_byte_load_program_counter_prefetch_test_machine, build_arm_game_pak_signed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine, build_thumb_game_pak_condition_failed_branch_prefetch_test_machine,
    build_thumb_game_pak_control_transfer_prefetch_test_machine, build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine,
    build_thumb_game_pak_literal_load_test_machine, build_thumb_game_pak_pop_program_counter_prefetch_test_machine, build_thumb_game_pak_prefetch_test_machine,
    execute_instruction_cycle_counts,
};

const EMPTY_REGISTER_WRITES: &[(usize, u32)] = &[];
const ARM_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES: &[(usize, u32)] = &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS)];
const ARM_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES: &[(usize, u32)] = &[(3, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)];
const THUMB_BRANCH_CONTROL_TRANSFER_OPCODES: &[u16] = &[0xE00D];
const THUMB_BRANCH_WITH_LINK_CONTROL_TRANSFER_OPCODES: &[u16] = &[0xF000, 0xF80D];
const THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_CONTROL_TRANSFER_OPCODES: &[u16] = &[0x46C7];
const THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES: &[(usize, u32)] = &[(8, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)];
const THUMB_BRANCH_EXCHANGE_TO_ARM_CONTROL_TRANSFER_OPCODES: &[u16] = &[0x4718];
const THUMB_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES: &[(usize, u32)] = &[(3, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS)];

const ARM_BRANCH_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> = ArmGamePakPrefetchControlTransferScenario {
    control_transfer_opcode: 0xEA00_0005,
    target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
    register_writes: EMPTY_REGISTER_WRITES,
};
const ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> = ArmGamePakPrefetchControlTransferScenario {
    control_transfer_opcode: 0xEB00_0005,
    target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_5005),
    register_writes: EMPTY_REGISTER_WRITES,
};
const ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> = ArmGamePakPrefetchControlTransferScenario {
    control_transfer_opcode: 0xE1A0_F002,
    target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_6006),
    register_writes: ARM_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
};
const ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> = ArmGamePakPrefetchControlTransferScenario {
    control_transfer_opcode: 0xE12F_FF13,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
    register_writes: ARM_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES,
};
const THUMB_BRANCH_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_BRANCH_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
    register_writes: EMPTY_REGISTER_WRITES,
};
const THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_BRANCH_WITH_LINK_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
    register_writes: EMPTY_REGISTER_WRITES,
};
const THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
        register_writes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
const THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_BRANCH_EXCHANGE_TO_ARM_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
    register_writes: THUMB_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES,
};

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
fn arm_game_pak_prefetch_does_not_carry_across_single_data_transfer_program_counter_control_transfer() {
    let mut baseline_machine = build_arm_game_pak_load_program_counter_prefetch_test_machine(0x0404);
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

    let mut prefetched_machine = build_arm_game_pak_load_program_counter_prefetch_test_machine(0x4404);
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
fn arm_game_pak_prefetch_reduces_halfword_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_halfword_load_program_counter_prefetch_test_machine(0x0404),
        build_arm_game_pak_halfword_load_program_counter_prefetch_test_machine(0x4404),
        0xE1D0_F0B0,
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_byte_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_signed_byte_load_program_counter_prefetch_test_machine(0x0404),
        build_arm_game_pak_signed_byte_load_program_counter_prefetch_test_machine(0x4404),
        0xE1D0_F0D0,
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_halfword_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_signed_halfword_load_program_counter_prefetch_test_machine(0x0404),
        build_arm_game_pak_signed_halfword_load_program_counter_prefetch_test_machine(0x4404),
        0xE1D0_F0F0,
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
fn arm_game_pak_prefetch_survives_a_condition_failed_branch_and_accelerates_the_fallthrough_fetches() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_game_pak_condition_failed_branch_prefetch_test_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_game_pak_condition_failed_branch_prefetch_test_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [14, 6, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [13, 1, 3, 6]);

    let mut prefetched_machine = build_arm_game_pak_condition_failed_branch_prefetch_test_machine(0x4404);
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_branch_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_first_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_second_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(prefetched_source_step.cycle_count(), 13);
    assert_register_expectation(
        &prefetched_machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    assert_eq!(prefetched_branch_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_branch_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_branch_step.opcode_bits(), 0x1A00_0005);
    assert_eq!(prefetched_branch_step.cycle_count(), 1);
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );

    assert_eq!(prefetched_first_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_first_fallthrough_step.instruction_address(), 0x0800_0008);
    assert_eq!(prefetched_first_fallthrough_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(prefetched_first_fallthrough_step.cycle_count(), 3);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 4, value: 4 });

    assert_eq!(prefetched_second_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_second_fallthrough_step.instruction_address(), 0x0800_000C);
    assert_eq!(prefetched_second_fallthrough_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(prefetched_second_fallthrough_step.cycle_count(), 6);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 5, value: 5 });
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_register_move_program_counter_write_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_condition_failed_register_move_program_counter_prefetch_test_machine,
        0x11A0_F002,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_immediate_program_counter_write_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_condition_failed_immediate_program_counter_prefetch_test_machine,
        0x128F_F014,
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
fn thumb_game_pak_prefetch_survives_a_condition_failed_branch_and_accelerates_the_fallthrough_fetches() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_game_pak_condition_failed_branch_prefetch_test_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_game_pak_condition_failed_branch_prefetch_test_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [11, 3, 3, 3]);
    assert_eq!(prefetched_cycle_counts, [10, 1, 1, 1]);

    let mut prefetched_machine = build_thumb_game_pak_condition_failed_branch_prefetch_test_machine(0x4404);
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_branch_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(prefetched_source_step.cycle_count(), 10);
    assert_register_expectation(
        &prefetched_machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    assert_eq!(prefetched_branch_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_branch_step.instruction_address(), 0x0800_0002);
    assert_eq!(prefetched_branch_step.opcode_bits(), 0x0000_D10D);
    assert_eq!(prefetched_branch_step.cycle_count(), 1);
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );

    let prefetched_first_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_second_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_first_fallthrough_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_first_fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_first_fallthrough_step.opcode_bits(), 0x0000_2505);
    assert_eq!(prefetched_first_fallthrough_step.cycle_count(), 1);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 5, value: 5 });

    assert_eq!(prefetched_second_fallthrough_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_second_fallthrough_step.instruction_address(), 0x0800_0006);
    assert_eq!(prefetched_second_fallthrough_step.opcode_bits(), 0x0000_2606);
    assert_eq!(prefetched_second_fallthrough_step.cycle_count(), 1);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 6, value: 6 });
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

#[test]
fn arm_game_pak_prefetch_banks_future_fetches_from_the_corrected_iwram_load_multiple_body() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<3>(build_arm_game_pak_iwram_load_multiple_prefetch_test_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<3>(build_arm_game_pak_iwram_load_multiple_prefetch_test_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [10, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [9, 3, 6]);
}

#[test]
fn thumb_game_pak_prefetch_banks_future_fetches_from_the_corrected_iwram_load_multiple_body() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<3>(build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<3>(build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [7, 3, 3]);
    assert_eq!(prefetched_cycle_counts, [6, 1, 3]);
}

#[test]
fn game_pak_prefetch_converts_the_current_arm_fetch_after_a_short_register_shift_wait() {
    let baseline_cycle_count = build_arm_game_pak_register_shift_prefetch_test_machine(0x0414)
        .execute_next_arm7tdmi_instruction()
        .unwrap()
        .cycle_count();
    let prefetched_cycle_count = build_arm_game_pak_register_shift_prefetch_test_machine(0x4414)
        .execute_next_arm7tdmi_instruction()
        .unwrap()
        .cycle_count();

    assert_eq!(baseline_cycle_count, 7);
    assert_eq!(prefetched_cycle_count, 5);
}

#[test]
fn game_pak_prefetch_partially_hides_the_following_arm_fetch_after_a_short_register_shift_wait() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<2>(build_arm_game_pak_register_shift_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<2>(build_arm_game_pak_register_shift_prefetch_test_machine(0x4414));

    assert_eq!(baseline_cycle_counts, [7, 4]);
    assert_eq!(prefetched_cycle_counts, [5, 2]);
}

#[test]
fn game_pak_prefetch_can_partially_hide_the_second_future_arm_fetch_after_a_rom_multiply_wait() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<3>(build_arm_game_pak_multiply_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<3>(build_arm_game_pak_multiply_prefetch_test_machine(0x4414));

    assert_eq!(baseline_cycle_counts, [10, 4, 4]);
    assert_eq!(prefetched_cycle_counts, [8, 1, 2]);
}

#[derive(Clone, Copy)]
struct RegisterExpectation {
    register_index: usize,
    value: u32,
}

#[derive(Clone, Copy)]
struct SingleControlTransferPrefetchExpectation {
    source_execution_mode: ArmExecutionMode,
    source_opcode_bits: u32,
    source_register_expectation: RegisterExpectation,
    baseline_source_cycles: u32,
    prefetched_source_cycles: u32,
    control_transfer_execution_mode: ArmExecutionMode,
    control_transfer_instruction_address: u32,
    control_transfer_opcode_bits: u32,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    post_control_transfer_register_expectation: Option<RegisterExpectation>,
    target_execution_mode: ArmExecutionMode,
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_expectation: RegisterExpectation,
}

fn assert_single_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    expectation: SingleControlTransferPrefetchExpectation,
) {
    assert_single_control_transfer_machine_behavior(
        &mut baseline_machine,
        expectation.baseline_source_cycles,
        expectation.baseline_control_transfer_cycles,
        expectation,
    );
    assert_single_control_transfer_machine_behavior(
        &mut prefetched_machine,
        expectation.prefetched_source_cycles,
        expectation.prefetched_control_transfer_cycles,
        expectation,
    );
}

fn assert_single_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    source_cycle_count: u32,
    control_transfer_cycle_count: u32,
    expectation: SingleControlTransferPrefetchExpectation,
) {
    let source_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(source_step.execution_mode(), expectation.source_execution_mode);
    assert_eq!(source_step.instruction_address(), 0x0800_0000);
    assert_eq!(source_step.opcode_bits(), expectation.source_opcode_bits);
    assert_eq!(source_step.cycle_count(), source_cycle_count);
    assert_register_expectation(machine, expectation.source_register_expectation);

    let control_transfer_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(control_transfer_step.execution_mode(), expectation.control_transfer_execution_mode);
    assert_eq!(control_transfer_step.instruction_address(), expectation.control_transfer_instruction_address);
    assert_eq!(control_transfer_step.opcode_bits(), expectation.control_transfer_opcode_bits);
    assert_eq!(control_transfer_step.cycle_count(), control_transfer_cycle_count);
    if let Some(execution_mode) = expectation.post_control_transfer_execution_mode {
        assert_eq!(
            machine
                .arm7tdmi_register_file()
                .program_status_register()
                .execution_mode(),
            execution_mode
        );
    }
    if let Some(register_expectation) = expectation.post_control_transfer_register_expectation {
        assert_register_expectation(machine, register_expectation);
    }

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), expectation.target_execution_mode);
    assert_eq!(target_step.instruction_address(), expectation.target_instruction_address);
    assert_eq!(target_step.opcode_bits(), expectation.target_opcode_bits);
    assert_eq!(target_step.cycle_count(), expectation.target_cycle_count);
    assert_register_expectation(machine, expectation.target_register_expectation);
}

fn assert_register_expectation(
    machine: &GbaMachine,
    register_expectation: RegisterExpectation,
) {
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(register_expectation.register_index)
            .unwrap(),
        register_expectation.value
    );
}

fn assert_arm_condition_failed_program_counter_data_processing_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [14, 6, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [13, 1, 3, 6]);

    let mut prefetched_machine = build_machine(0x4404);
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_condition_failed_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_first_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_second_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(prefetched_source_step.cycle_count(), 13);
    assert_register_expectation(
        &prefetched_machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    assert_eq!(prefetched_condition_failed_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_condition_failed_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_condition_failed_step.opcode_bits(), condition_failed_opcode_bits);
    assert_eq!(prefetched_condition_failed_step.cycle_count(), 1);
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );

    assert_eq!(prefetched_first_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_first_fallthrough_step.instruction_address(), 0x0800_0008);
    assert_eq!(prefetched_first_fallthrough_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(prefetched_first_fallthrough_step.cycle_count(), 3);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 4, value: 4 });

    assert_eq!(prefetched_second_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_second_fallthrough_step.instruction_address(), 0x0800_000C);
    assert_eq!(prefetched_second_fallthrough_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(prefetched_second_fallthrough_step.cycle_count(), 6);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 5, value: 5 });
}

fn assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [14, 6, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [13, 1, 3, 6]);

    let mut prefetched_machine = build_machine(0x4404);
    let expected_program_status_register = prefetched_machine
        .arm7tdmi_register_file()
        .program_status_register();
    let expected_saved_program_status_register = prefetched_machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap();
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_condition_failed_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_first_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_second_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(expected_program_status_register.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(expected_saved_program_status_register.execution_mode(), ArmExecutionMode::Thumb);

    assert_eq!(prefetched_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(prefetched_source_step.cycle_count(), 13);
    assert_register_expectation(
        &prefetched_machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );

    assert_eq!(prefetched_condition_failed_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_condition_failed_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_condition_failed_step.opcode_bits(), condition_failed_opcode_bits);
    assert_eq!(prefetched_condition_failed_step.cycle_count(), 1);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );

    assert_eq!(prefetched_first_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_first_fallthrough_step.instruction_address(), 0x0800_0008);
    assert_eq!(prefetched_first_fallthrough_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(prefetched_first_fallthrough_step.cycle_count(), 3);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 4, value: 4 });
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );

    assert_eq!(prefetched_second_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_second_fallthrough_step.instruction_address(), 0x0800_000C);
    assert_eq!(prefetched_second_fallthrough_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(prefetched_second_fallthrough_step.cycle_count(), 6);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 5, value: 5 });
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );
}

fn assert_arm_mode_three_program_counter_load_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
) {
    let baseline_load_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_load_step.opcode_bits(), opcode_bits);
    assert_eq!(baseline_load_step.cycle_count(), 11);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        0x0000_0028
    );
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0000_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(baseline_target_step.cycle_count(), 1);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        3
    );

    let prefetched_load_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_load_step.opcode_bits(), opcode_bits);
    assert_eq!(prefetched_load_step.cycle_count(), 10);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        0x0000_0028
    );
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0000_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(prefetched_target_step.cycle_count(), 1);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        3
    );
}
