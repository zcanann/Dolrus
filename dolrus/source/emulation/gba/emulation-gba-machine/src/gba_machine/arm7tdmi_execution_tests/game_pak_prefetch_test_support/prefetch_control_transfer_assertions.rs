use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::super::control_transfer_test_assertions::assert_block_transfer_program_counter_control_transfer_refill;
use super::prefetch_assertion_support::assert_register_expectation;
use super::prefetch_scenarios::{
    BlockTransferProgramCounterControlTransferPrefetchExpectation, RegisterExpectation, SingleControlTransferPrefetchExpectation,
    StatusRestoringProgramCounterControlTransferPrefetchExpectation, ThumbBranchWithLinkControlTransferPrefetchExpectation,
};

pub(in super::super) fn assert_single_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    expectation: SingleControlTransferPrefetchExpectation,
) {
    assert_single_control_transfer_machine_behavior(
        &mut baseline_machine,
        expected_game_pak_prefetch_source_cycle_count(expectation.source_execution_mode, false),
        expectation.baseline_control_transfer_cycles,
        expectation,
    );
    assert_single_control_transfer_machine_behavior(
        &mut prefetched_machine,
        expected_game_pak_prefetch_source_cycle_count(expectation.source_execution_mode, true),
        expectation.prefetched_control_transfer_cycles,
        expectation,
    );
}

pub(in super::super) fn assert_status_restoring_program_counter_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    expectation: StatusRestoringProgramCounterControlTransferPrefetchExpectation,
) {
    assert_status_restoring_program_counter_control_transfer_machine_behavior(
        &mut baseline_machine,
        expected_game_pak_prefetch_source_cycle_count(ArmExecutionMode::Arm, false),
        expectation.baseline_control_transfer_cycles,
        expectation,
    );
    assert_status_restoring_program_counter_control_transfer_machine_behavior(
        &mut prefetched_machine,
        expected_game_pak_prefetch_source_cycle_count(ArmExecutionMode::Arm, true),
        expectation.prefetched_control_transfer_cycles,
        expectation,
    );
}

pub(in super::super) fn assert_thumb_branch_with_link_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    expectation: ThumbBranchWithLinkControlTransferPrefetchExpectation,
) {
    assert_thumb_branch_with_link_control_transfer_machine_behavior(
        &mut baseline_machine,
        expected_game_pak_prefetch_source_cycle_count(ArmExecutionMode::Thumb, false),
        expectation.baseline_branch_prefix_cycles,
        expectation.baseline_branch_suffix_cycles,
        expectation,
    );
    assert_thumb_branch_with_link_control_transfer_machine_behavior(
        &mut prefetched_machine,
        expected_game_pak_prefetch_source_cycle_count(ArmExecutionMode::Thumb, true),
        expectation.prefetched_branch_prefix_cycles,
        expectation.prefetched_branch_suffix_cycles,
        expectation,
    );
}

pub(in super::super) fn assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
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

fn expected_game_pak_prefetch_source_cycle_count(
    execution_mode: ArmExecutionMode,
    prefetched: bool,
) -> u32 {
    match (execution_mode, prefetched) {
        (ArmExecutionMode::Arm, false) => 14,
        (ArmExecutionMode::Arm, true) => 13,
        (ArmExecutionMode::Thumb, false) => 11,
        (ArmExecutionMode::Thumb, true) => 10,
    }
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
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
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
