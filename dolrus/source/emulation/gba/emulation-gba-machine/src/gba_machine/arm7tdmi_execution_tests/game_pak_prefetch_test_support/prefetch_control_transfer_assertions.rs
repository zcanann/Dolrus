use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::super::control_transfer_test_assertions::assert_block_transfer_program_counter_control_transfer_refill;
use super::prefetch_assertion_support::{
    assert_next_instruction_step, assert_program_status_register, assert_register_expectation, expected_post_refill_program_counter,
    read_saved_program_status_register,
};
use super::prefetch_scenarios::{
    BlockTransferProgramCounterControlTransferPrefetchExpectation, RegisterExpectation, RomBoundarySingleControlTransferPrefetchExpectation,
    SingleControlTransferPrefetchExpectation, StatusRestoringProgramCounterControlTransferPrefetchExpectation,
    ThumbBranchWithLinkControlTransferPrefetchExpectation,
};

const PREFETCH_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const ARM_ROM0_TO_ROM1_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
const ARM_STATUS_RESTORING_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const THUMB_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
const THUMB_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFE;
const ARM_PREFETCH_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
const THUMB_PREFETCH_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;
const PREFETCH_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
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

pub(in super::super) fn assert_rom0_to_rom1_single_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    expectation: RomBoundarySingleControlTransferPrefetchExpectation,
) {
    assert_rom0_to_rom1_single_control_transfer_machine_behavior(&mut baseline_machine, expectation.baseline_control_transfer_cycles, expectation);
    assert_rom0_to_rom1_single_control_transfer_machine_behavior(&mut prefetched_machine, expectation.prefetched_control_transfer_cycles, expectation);
}

pub(in super::super) fn assert_rom0_to_rom1_status_restoring_program_counter_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    expectation: StatusRestoringProgramCounterControlTransferPrefetchExpectation,
) {
    assert_rom0_to_rom1_status_restoring_program_counter_control_transfer_machine_behavior(
        &mut baseline_machine,
        expectation.baseline_control_transfer_cycles,
        expectation,
    );
    assert_rom0_to_rom1_status_restoring_program_counter_control_transfer_machine_behavior(
        &mut prefetched_machine,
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

pub(in super::super) fn assert_rom0_to_rom1_thumb_branch_with_link_control_transfer_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    expectation: ThumbBranchWithLinkControlTransferPrefetchExpectation,
) {
    assert_rom0_to_rom1_thumb_branch_with_link_control_transfer_machine_behavior(
        &mut baseline_machine,
        expectation.baseline_branch_prefix_cycles,
        expectation.baseline_branch_suffix_cycles,
        expectation,
    );
    assert_rom0_to_rom1_thumb_branch_with_link_control_transfer_machine_behavior(
        &mut prefetched_machine,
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
    let expected_program_status_register = read_saved_program_status_register(machine);
    let expected_post_control_transfer_program_counter =
        expected_post_refill_program_counter(expected_program_status_register.execution_mode(), expectation.target_instruction_address);
    assert_prefetch_source_step(machine, ArmExecutionMode::Arm, ARM_PREFETCH_SOURCE_OPCODE_BITS, source_cycle_count);
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        ARM_STATUS_RESTORING_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        expectation.control_transfer_opcode_bits,
        control_transfer_cycle_count,
    );
    assert_program_status_register(machine, expected_program_status_register);
    assert_program_counter(machine, expected_post_control_transfer_program_counter);
    assert_target_step(
        machine,
        expected_program_status_register.execution_mode(),
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation,
    );
}

fn assert_rom0_to_rom1_single_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    control_transfer_cycle_count: u32,
    expectation: RomBoundarySingleControlTransferPrefetchExpectation,
) {
    let expected_post_control_transfer_program_counter =
        expected_post_refill_program_counter(expectation.target_execution_mode, expectation.target_instruction_address);
    assert_next_instruction_step(
        machine,
        expectation.control_transfer_execution_mode,
        expectation.control_transfer_instruction_address,
        expectation.control_transfer_opcode_bits,
        control_transfer_cycle_count,
    );
    assert_program_counter(machine, expected_post_control_transfer_program_counter);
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
    assert_target_step(
        machine,
        expectation.target_execution_mode,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation,
    );
}

fn assert_rom0_to_rom1_status_restoring_program_counter_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    control_transfer_cycle_count: u32,
    expectation: StatusRestoringProgramCounterControlTransferPrefetchExpectation,
) {
    let expected_program_status_register = read_saved_program_status_register(machine);
    let expected_post_control_transfer_program_counter =
        expected_post_refill_program_counter(expected_program_status_register.execution_mode(), expectation.target_instruction_address);
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        expectation.control_transfer_opcode_bits,
        control_transfer_cycle_count,
    );
    assert_program_status_register(machine, expected_program_status_register);
    assert_program_counter(machine, expected_post_control_transfer_program_counter);
    assert_target_step(
        machine,
        expected_program_status_register.execution_mode(),
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation,
    );
}

fn assert_single_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    source_cycle_count: u32,
    control_transfer_cycle_count: u32,
    expectation: SingleControlTransferPrefetchExpectation,
) {
    let expected_post_control_transfer_program_counter =
        expected_post_refill_program_counter(expectation.target_execution_mode, expectation.target_instruction_address);
    assert_source_step(
        machine,
        expectation.source_execution_mode,
        expectation.source_opcode_bits,
        source_cycle_count,
        expectation.source_register_expectation,
    );
    assert_next_instruction_step(
        machine,
        expectation.control_transfer_execution_mode,
        expectation.control_transfer_instruction_address,
        expectation.control_transfer_opcode_bits,
        control_transfer_cycle_count,
    );
    assert_program_counter(machine, expected_post_control_transfer_program_counter);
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
    assert_target_step(
        machine,
        expectation.target_execution_mode,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation,
    );
}

fn assert_thumb_branch_with_link_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    source_cycle_count: u32,
    branch_prefix_cycle_count: u32,
    branch_suffix_cycle_count: u32,
    expectation: ThumbBranchWithLinkControlTransferPrefetchExpectation,
) {
    let expected_post_control_transfer_program_counter = expected_post_refill_program_counter(ArmExecutionMode::Thumb, expectation.target_instruction_address);
    assert_prefetch_source_step(machine, ArmExecutionMode::Thumb, THUMB_PREFETCH_SOURCE_OPCODE_BITS, source_cycle_count);
    assert_link_register_control_transfer_step(
        machine,
        THUMB_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS,
        expectation.branch_prefix_opcode_bits,
        branch_prefix_cycle_count,
        expectation.branch_prefix_link_register_value,
    );
    assert_link_register_control_transfer_step(
        machine,
        THUMB_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS,
        expectation.branch_suffix_opcode_bits,
        branch_suffix_cycle_count,
        expectation.branch_suffix_link_register_value,
    );
    assert_program_counter(machine, expected_post_control_transfer_program_counter);
    assert_target_step(
        machine,
        ArmExecutionMode::Thumb,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation,
    );
}

fn assert_rom0_to_rom1_thumb_branch_with_link_control_transfer_machine_behavior(
    machine: &mut GbaMachine,
    branch_prefix_cycle_count: u32,
    branch_suffix_cycle_count: u32,
    expectation: ThumbBranchWithLinkControlTransferPrefetchExpectation,
) {
    let expected_post_control_transfer_program_counter = expected_post_refill_program_counter(ArmExecutionMode::Thumb, expectation.target_instruction_address);
    assert_link_register_control_transfer_step(
        machine,
        THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFIX_INSTRUCTION_ADDRESS,
        expectation.branch_prefix_opcode_bits,
        branch_prefix_cycle_count,
        expectation.branch_prefix_link_register_value,
    );
    assert_link_register_control_transfer_step(
        machine,
        THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_SUFFIX_INSTRUCTION_ADDRESS,
        expectation.branch_suffix_opcode_bits,
        branch_suffix_cycle_count,
        expectation.branch_suffix_link_register_value,
    );
    assert_program_counter(machine, expected_post_control_transfer_program_counter);
    assert_target_step(
        machine,
        ArmExecutionMode::Thumb,
        expectation.target_instruction_address,
        expectation.target_opcode_bits,
        expectation.target_cycle_count,
        expectation.target_register_expectation,
    );
}

fn assert_prefetch_source_step(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    opcode_bits: u32,
    cycle_count: u32,
) {
    assert_source_step(machine, execution_mode, opcode_bits, cycle_count, PREFETCH_SOURCE_REGISTER_EXPECTATION);
}

fn assert_source_step(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    opcode_bits: u32,
    cycle_count: u32,
    register_expectation: RegisterExpectation,
) {
    assert_next_instruction_step(machine, execution_mode, PREFETCH_SOURCE_INSTRUCTION_ADDRESS, opcode_bits, cycle_count);
    assert_register_expectation(machine, register_expectation);
}

fn assert_link_register_control_transfer_step(
    machine: &mut GbaMachine,
    instruction_address: u32,
    opcode_bits: u32,
    cycle_count: u32,
    link_register_value: u32,
) {
    assert_next_instruction_step(machine, ArmExecutionMode::Thumb, instruction_address, opcode_bits, cycle_count);
    assert_register_expectation(
        machine,
        RegisterExpectation {
            register_index: ARM_LINK_REGISTER_INDEX,
            value: link_register_value,
        },
    );
}

fn assert_target_step(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    cycle_count: u32,
    register_expectation: RegisterExpectation,
) {
    assert_next_instruction_step(machine, execution_mode, instruction_address, opcode_bits, cycle_count);
    assert_register_expectation(machine, register_expectation);
}

fn assert_program_counter(
    machine: &GbaMachine,
    expected_program_counter: u32,
) {
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_program_counter
    );
}
