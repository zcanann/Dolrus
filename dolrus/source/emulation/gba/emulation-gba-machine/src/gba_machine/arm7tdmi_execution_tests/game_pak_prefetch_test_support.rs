use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};

use super::super::GbaMachine;
use super::control_transfer_test_assertions::assert_block_transfer_program_counter_control_transfer_refill;
pub(super) use super::execution_test_support::GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS;
use super::execution_test_support::{
    ArmGamePakPrefetchControlTransferScenario, GamePakPrefetchTargetOpcode, ThumbGamePakPrefetchControlTransferScenario, execute_instruction_cycle_counts,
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

pub(super) const ARM_BRANCH_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> = ArmGamePakPrefetchControlTransferScenario {
    control_transfer_opcode: 0xEA00_0005,
    target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
    register_writes: EMPTY_REGISTER_WRITES,
};
pub(super) const ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> = ArmGamePakPrefetchControlTransferScenario {
    control_transfer_opcode: 0xEB00_0005,
    target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_5005),
    register_writes: EMPTY_REGISTER_WRITES,
};
pub(super) const ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE1A0_F002,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_6006),
        register_writes: ARM_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
pub(super) const ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE12F_FF13,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
        register_writes: ARM_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES,
    };
pub(super) const THUMB_BRANCH_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_BRANCH_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
    register_writes: EMPTY_REGISTER_WRITES,
};
pub(super) const THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_BRANCH_WITH_LINK_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
    register_writes: EMPTY_REGISTER_WRITES,
};
pub(super) const THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
        register_writes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
pub(super) const THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_BRANCH_EXCHANGE_TO_ARM_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
        register_writes: THUMB_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES,
    };

#[derive(Clone, Copy)]
pub(super) struct RegisterExpectation {
    pub register_index: usize,
    pub value: u32,
}

#[derive(Clone, Copy)]
pub(super) struct SingleControlTransferPrefetchExpectation {
    pub source_execution_mode: ArmExecutionMode,
    pub source_opcode_bits: u32,
    pub source_register_expectation: RegisterExpectation,
    pub baseline_source_cycles: u32,
    pub prefetched_source_cycles: u32,
    pub control_transfer_execution_mode: ArmExecutionMode,
    pub control_transfer_instruction_address: u32,
    pub control_transfer_opcode_bits: u32,
    pub baseline_control_transfer_cycles: u32,
    pub prefetched_control_transfer_cycles: u32,
    pub post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    pub post_control_transfer_register_expectation: Option<RegisterExpectation>,
    pub target_execution_mode: ArmExecutionMode,
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(super) struct StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    pub control_transfer_opcode_bits: u32,
    pub baseline_control_transfer_cycles: u32,
    pub prefetched_control_transfer_cycles: u32,
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(super) struct BlockTransferProgramCounterControlTransferPrefetchExpectation<'expectation> {
    pub instruction_execution_mode: ArmExecutionMode,
    pub instruction_address: u32,
    pub opcode_bits: u32,
    pub baseline_control_transfer_cycles: u32,
    pub prefetched_control_transfer_cycles: u32,
    pub post_control_transfer_execution_mode: ArmExecutionMode,
    pub post_control_transfer_register_expectations: &'expectation [(usize, u32)],
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(super) struct ThumbBranchWithLinkControlTransferPrefetchExpectation {
    pub branch_prefix_opcode_bits: u32,
    pub baseline_branch_prefix_cycles: u32,
    pub prefetched_branch_prefix_cycles: u32,
    pub branch_prefix_link_register_value: u32,
    pub branch_suffix_opcode_bits: u32,
    pub baseline_branch_suffix_cycles: u32,
    pub prefetched_branch_suffix_cycles: u32,
    pub branch_suffix_link_register_value: u32,
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(super) struct ExceptionPrefetchExpectation {
    pub exception_opcode_bits: u32,
    pub vector_instruction_address: u32,
    pub vector_opcode_bits: u32,
    pub target_register_expectation: RegisterExpectation,
    pub expected_privilege_mode: ArmPrivilegeMode,
}

pub(super) fn assert_single_control_transfer_prefetch_behavior(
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

pub(super) fn assert_status_restoring_program_counter_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    expectation: StatusRestoringProgramCounterControlTransferPrefetchExpectation,
) {
    assert_status_restoring_program_counter_control_transfer_machine_behavior(
        &mut baseline_machine,
        14,
        expectation.baseline_control_transfer_cycles,
        expectation,
    );
    assert_status_restoring_program_counter_control_transfer_machine_behavior(
        &mut prefetched_machine,
        13,
        expectation.prefetched_control_transfer_cycles,
        expectation,
    );
}

pub(super) fn assert_thumb_branch_with_link_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    expectation: ThumbBranchWithLinkControlTransferPrefetchExpectation,
) {
    assert_thumb_branch_with_link_control_transfer_machine_behavior(
        &mut baseline_machine,
        11,
        expectation.baseline_branch_prefix_cycles,
        expectation.baseline_branch_suffix_cycles,
        expectation,
    );
    assert_thumb_branch_with_link_control_transfer_machine_behavior(
        &mut prefetched_machine,
        10,
        expectation.prefetched_branch_prefix_cycles,
        expectation.prefetched_branch_suffix_cycles,
        expectation,
    );
}

pub(super) fn assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
    baseline_machine: GbaMachine,
    prefetched_machine: GbaMachine,
    expectation: BlockTransferProgramCounterControlTransferPrefetchExpectation<'_>,
) {
    assert_block_transfer_program_counter_control_transfer_refill(
        baseline_machine,
        expectation.instruction_execution_mode,
        expectation.instruction_address,
        expectation.opcode_bits,
        expectation.baseline_control_transfer_cycles,
        expectation.post_control_transfer_execution_mode,
        expectation.post_control_transfer_register_expectations,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation.register_index,
        expectation.target_register_expectation.value,
    );
    assert_block_transfer_program_counter_control_transfer_refill(
        prefetched_machine,
        expectation.instruction_execution_mode,
        expectation.instruction_address,
        expectation.opcode_bits,
        expectation.prefetched_control_transfer_cycles,
        expectation.post_control_transfer_execution_mode,
        expectation.post_control_transfer_register_expectations,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation.register_index,
        expectation.target_register_expectation.value,
    );
}

pub(super) fn assert_arm_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    let mut baseline_machine = build_machine(0x0404);
    assert_arm_exception_machine_behavior(&mut baseline_machine, 14, 8, expectation);

    let mut prefetched_machine = build_machine(0x4404);
    assert_arm_exception_machine_behavior(&mut prefetched_machine, 13, 3, expectation);
}

pub(super) fn assert_thumb_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    let mut baseline_machine = build_machine(0x0404);
    assert_thumb_exception_machine_behavior(&mut baseline_machine, 11, 5, expectation);

    let mut prefetched_machine = build_machine(0x4404);
    assert_thumb_exception_machine_behavior(&mut prefetched_machine, 10, 3, expectation);
}

pub(super) fn assert_prefetch_cycle_counts<const STEP_COUNT: usize>(
    build_machine: fn(u16) -> GbaMachine,
    baseline_waitcnt: u16,
    prefetched_waitcnt: u16,
    expected_baseline_cycle_counts: [u32; STEP_COUNT],
    expected_prefetched_cycle_counts: [u32; STEP_COUNT],
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<STEP_COUNT>(build_machine(baseline_waitcnt));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<STEP_COUNT>(build_machine(prefetched_waitcnt));

    assert_eq!(baseline_cycle_counts, expected_baseline_cycle_counts);
    assert_eq!(prefetched_cycle_counts, expected_prefetched_cycle_counts);
}

pub(super) fn assert_prefetched_first_instruction_cycle_count(
    build_machine: fn(u16) -> GbaMachine,
    baseline_waitcnt: u16,
    prefetched_waitcnt: u16,
    expected_baseline_cycle_count: u32,
    expected_prefetched_cycle_count: u32,
) {
    let baseline_cycle_count = build_machine(baseline_waitcnt)
        .execute_next_arm7tdmi_instruction()
        .unwrap()
        .cycle_count();
    let prefetched_cycle_count = build_machine(prefetched_waitcnt)
        .execute_next_arm7tdmi_instruction()
        .unwrap()
        .cycle_count();

    assert_eq!(baseline_cycle_count, expected_baseline_cycle_count);
    assert_eq!(prefetched_cycle_count, expected_prefetched_cycle_count);
}

pub(super) fn assert_register_expectation(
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

fn assert_register_expectations(
    machine: &GbaMachine,
    register_expectations: &[RegisterExpectation],
) {
    for register_expectation in register_expectations {
        assert_register_expectation(machine, *register_expectation);
    }
}

pub(super) fn assert_arm_condition_failed_program_counter_write_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    preserved_register_expectations: &[RegisterExpectation],
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [14, 6, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [13, 1, 3, 6]);

    let mut prefetched_machine = build_machine(0x4404);
    let expected_program_status_register = prefetched_machine
        .arm7tdmi_register_file()
        .program_status_register();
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
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);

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
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);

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
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);
}

pub(super) fn assert_arm_condition_failed_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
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
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }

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
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }
}

pub(super) fn assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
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

pub(super) fn assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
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
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }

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
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }
}

pub(super) fn assert_thumb_condition_failed_branch_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [11, 3, 3, 3]);
    assert_eq!(prefetched_cycle_counts, [10, 1, 1, 1]);

    let mut prefetched_machine = build_machine(0x4404);
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_condition_failed_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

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

    assert_eq!(prefetched_condition_failed_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_condition_failed_step.instruction_address(), 0x0800_0002);
    assert_eq!(prefetched_condition_failed_step.opcode_bits(), condition_failed_opcode_bits);
    assert_eq!(prefetched_condition_failed_step.cycle_count(), 1);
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

pub(super) fn assert_arm_condition_failed_exception_prefetch_behavior(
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
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_condition_failed_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_first_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_second_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(expected_program_status_register.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(expected_program_status_register.try_privilege_mode().unwrap(), ArmPrivilegeMode::System);
    assert!(expected_program_status_register.zero());
    assert!(expected_program_status_register.carry());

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
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .is_err()
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0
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
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .is_err()
    );
}

pub(super) fn assert_arm_single_data_transfer_program_counter_load_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
) {
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
        &mut baseline_machine,
        &mut prefetched_machine,
        opcode_bits,
        22,
        21,
        0x0800_0020,
        0xE3A0_3003,
        6,
        RegisterExpectation { register_index: 3, value: 3 },
        None,
    );
}

pub(super) fn assert_arm_single_data_transfer_program_counter_load_writeback_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
    base_writeback_expectation: RegisterExpectation,
) {
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
        &mut baseline_machine,
        &mut prefetched_machine,
        opcode_bits,
        22,
        21,
        0x0800_0020,
        0xE3A0_3003,
        6,
        RegisterExpectation { register_index: 3, value: 3 },
        Some(base_writeback_expectation),
    );
}

pub(super) fn assert_arm_mode_three_program_counter_load_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
) {
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
        &mut baseline_machine,
        &mut prefetched_machine,
        opcode_bits,
        11,
        10,
        0x0000_0020,
        0xE3A0_3003,
        1,
        RegisterExpectation { register_index: 3, value: 3 },
        None,
    );
}

pub(super) fn assert_arm_mode_three_program_counter_load_writeback_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
    base_writeback_expectation: RegisterExpectation,
) {
    assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
        &mut baseline_machine,
        &mut prefetched_machine,
        opcode_bits,
        11,
        10,
        0x0000_0020,
        0xE3A0_3003,
        1,
        RegisterExpectation { register_index: 3, value: 3 },
        Some(base_writeback_expectation),
    );
}

fn assert_arm_program_counter_load_prefetch_behavior_with_optional_writeback(
    baseline_machine: &mut GbaMachine,
    prefetched_machine: &mut GbaMachine,
    opcode_bits: u32,
    baseline_load_cycle_count: u32,
    prefetched_load_cycle_count: u32,
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_expectation: RegisterExpectation,
    base_writeback_expectation: Option<RegisterExpectation>,
) {
    let baseline_load_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_load_step.opcode_bits(), opcode_bits);
    assert_eq!(baseline_load_step.cycle_count(), baseline_load_cycle_count);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        target_instruction_address + 8
    );
    if let Some(register_expectation) = base_writeback_expectation {
        assert_register_expectation(baseline_machine, register_expectation);
    }
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), target_instruction_address);
    assert_eq!(baseline_target_step.opcode_bits(), target_opcode_bits);
    assert_eq!(baseline_target_step.cycle_count(), target_cycle_count);
    assert_register_expectation(baseline_machine, target_register_expectation);

    let prefetched_load_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_load_step.opcode_bits(), opcode_bits);
    assert_eq!(prefetched_load_step.cycle_count(), prefetched_load_cycle_count);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        target_instruction_address + 8
    );
    if let Some(register_expectation) = base_writeback_expectation {
        assert_register_expectation(prefetched_machine, register_expectation);
    }
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), target_instruction_address);
    assert_eq!(prefetched_target_step.opcode_bits(), target_opcode_bits);
    assert_eq!(prefetched_target_step.cycle_count(), target_cycle_count);
    assert_register_expectation(prefetched_machine, target_register_expectation);
}

fn assert_arm_exception_machine_behavior(
    machine: &mut GbaMachine,
    expected_source_cycle_count: u32,
    expected_exception_cycle_count: u32,
    expectation: ExceptionPrefetchExpectation,
) {
    let expected_saved_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let expected_post_exception_program_counter = expectation
        .vector_instruction_address
        .wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes().wrapping_mul(2));
    let source_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let exception_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(source_step.instruction_address(), 0x0800_0000);
    assert_eq!(source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(source_step.cycle_count(), expected_source_cycle_count);
    assert_register_expectation(
        machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    assert_eq!(exception_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(exception_step.instruction_address(), 0x0800_0004);
    assert_eq!(exception_step.opcode_bits(), expectation.exception_opcode_bits);
    assert_eq!(exception_step.cycle_count(), expected_exception_cycle_count);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Arm
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        expectation.expected_privilege_mode
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .irq_disabled()
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .negative()
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .carry()
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0008
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_exception_program_counter
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), expectation.vector_instruction_address);
    assert_eq!(target_step.opcode_bits(), expectation.vector_opcode_bits);
    assert_eq!(target_step.cycle_count(), 1);
    assert_register_expectation(machine, expectation.target_register_expectation);
}

fn assert_thumb_exception_machine_behavior(
    machine: &mut GbaMachine,
    expected_source_cycle_count: u32,
    expected_exception_cycle_count: u32,
    expectation: ExceptionPrefetchExpectation,
) {
    let expected_saved_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let expected_post_exception_program_counter = expectation
        .vector_instruction_address
        .wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes().wrapping_mul(2));
    let source_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let exception_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(expected_saved_program_status_register.execution_mode(), ArmExecutionMode::Thumb);

    assert_eq!(source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(source_step.instruction_address(), 0x0800_0000);
    assert_eq!(source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(source_step.cycle_count(), expected_source_cycle_count);
    assert_register_expectation(
        machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    assert_eq!(exception_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(exception_step.instruction_address(), 0x0800_0002);
    assert_eq!(exception_step.opcode_bits(), expectation.exception_opcode_bits);
    assert_eq!(exception_step.cycle_count(), expected_exception_cycle_count);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Arm
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        expectation.expected_privilege_mode
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .irq_disabled()
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .negative()
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .carry()
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0004
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_exception_program_counter
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), expectation.vector_instruction_address);
    assert_eq!(target_step.opcode_bits(), expectation.vector_opcode_bits);
    assert_eq!(target_step.cycle_count(), 1);
    assert_register_expectation(machine, expectation.target_register_expectation);
}

fn assert_status_restoring_program_counter_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    source_cycle_count: u32,
    control_transfer_cycle_count: u32,
    expectation: StatusRestoringProgramCounterControlTransferPrefetchExpectation,
) {
    let expected_program_status_register = machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap();
    let expected_post_control_transfer_program_counter = expectation.target_instruction_address
        + match expected_program_status_register.execution_mode() {
            ArmExecutionMode::Arm => 8,
            ArmExecutionMode::Thumb => 4,
        };
    let source_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(source_step.instruction_address(), 0x0800_0000);
    assert_eq!(source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(source_step.cycle_count(), source_cycle_count);
    assert_register_expectation(
        machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    let control_transfer_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(control_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(control_transfer_step.instruction_address(), 0x0800_0004);
    assert_eq!(control_transfer_step.opcode_bits(), expectation.control_transfer_opcode_bits);
    assert_eq!(control_transfer_step.cycle_count(), control_transfer_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_control_transfer_program_counter
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), expected_program_status_register.execution_mode());
    assert_eq!(target_step.instruction_address(), expectation.target_instruction_address);
    assert_eq!(target_step.opcode_bits(), expectation.target_opcode_bits);
    assert_eq!(target_step.cycle_count(), expectation.target_cycle_count);
    assert_register_expectation(machine, expectation.target_register_expectation);
}

fn assert_single_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    source_cycle_count: u32,
    control_transfer_cycle_count: u32,
    expectation: SingleControlTransferPrefetchExpectation,
) {
    let expected_post_control_transfer_program_counter = expectation.target_instruction_address
        + match expectation.target_execution_mode {
            ArmExecutionMode::Arm => 8,
            ArmExecutionMode::Thumb => 4,
        };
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
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(15).unwrap(),
        expected_post_control_transfer_program_counter
    );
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

fn assert_thumb_branch_with_link_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    source_cycle_count: u32,
    branch_prefix_cycle_count: u32,
    branch_suffix_cycle_count: u32,
    expectation: ThumbBranchWithLinkControlTransferPrefetchExpectation,
) {
    let expected_post_control_transfer_program_counter = expectation.target_instruction_address + 4;
    let source_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(source_step.instruction_address(), 0x0800_0000);
    assert_eq!(source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(source_step.cycle_count(), source_cycle_count);
    assert_register_expectation(
        machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    let branch_prefix_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_prefix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(branch_prefix_step.instruction_address(), 0x0800_0002);
    assert_eq!(branch_prefix_step.opcode_bits(), expectation.branch_prefix_opcode_bits);
    assert_eq!(branch_prefix_step.cycle_count(), branch_prefix_cycle_count);
    assert_register_expectation(
        machine,
        RegisterExpectation {
            register_index: ARM_LINK_REGISTER_INDEX,
            value: expectation.branch_prefix_link_register_value,
        },
    );

    let branch_suffix_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_suffix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(branch_suffix_step.instruction_address(), 0x0800_0004);
    assert_eq!(branch_suffix_step.opcode_bits(), expectation.branch_suffix_opcode_bits);
    assert_eq!(branch_suffix_step.cycle_count(), branch_suffix_cycle_count);
    assert_register_expectation(
        machine,
        RegisterExpectation {
            register_index: ARM_LINK_REGISTER_INDEX,
            value: expectation.branch_suffix_link_register_value,
        },
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_control_transfer_program_counter
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(target_step.instruction_address(), expectation.target_instruction_address);
    assert_eq!(target_step.opcode_bits(), expectation.target_opcode_bits);
    assert_eq!(target_step.cycle_count(), expectation.target_cycle_count);
    assert_register_expectation(machine, expectation.target_register_expectation);
}
