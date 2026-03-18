use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::prefetch_assertion_support::assert_register_expectation;
use super::prefetch_scenarios::RegisterExpectation;

pub(in super::super) fn assert_arm_single_data_transfer_program_counter_load_prefetch_behavior(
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

pub(in super::super) fn assert_arm_single_data_transfer_program_counter_load_writeback_prefetch_behavior(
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

pub(in super::super) fn assert_arm_mode_three_program_counter_load_prefetch_behavior(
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

pub(in super::super) fn assert_arm_mode_three_program_counter_load_writeback_prefetch_behavior(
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
