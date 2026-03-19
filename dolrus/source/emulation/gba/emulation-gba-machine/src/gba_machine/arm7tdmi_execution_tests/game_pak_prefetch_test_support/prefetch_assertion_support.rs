use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::GbaMachine;
use super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::execution_test_support::execute_instruction_cycle_counts;
use super::prefetch_scenarios::RegisterExpectation;

pub(in super::super) fn assert_prefetch_cycle_counts<const STEP_COUNT: usize>(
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

pub(in super::super) fn assert_next_instruction_step(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    cycle_count: u32,
) {
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), execution_mode);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), opcode_bits);
    assert_eq!(instruction_step.cycle_count(), cycle_count);
}

pub(in super::super) fn expected_post_refill_program_counter(
    execution_mode: ArmExecutionMode,
    target_instruction_address: u32,
) -> u32 {
    target_instruction_address.wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2))
}

pub(in super::super) fn read_program_status_register(machine: &GbaMachine) -> ArmProgramStatusRegister {
    machine.arm7tdmi_register_file().program_status_register()
}

pub(in super::super) fn read_saved_program_status_register(machine: &GbaMachine) -> ArmProgramStatusRegister {
    machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap()
}

pub(in super::super) fn assert_program_status_register(
    machine: &GbaMachine,
    expected_program_status_register: ArmProgramStatusRegister,
) {
    assert_eq!(read_program_status_register(machine), expected_program_status_register);
}

pub(in super::super) fn assert_saved_program_status_register(
    machine: &GbaMachine,
    expected_saved_program_status_register: ArmProgramStatusRegister,
) {
    assert_eq!(read_saved_program_status_register(machine), expected_saved_program_status_register);
}

pub(in super::super) fn assert_missing_saved_program_status_register(machine: &GbaMachine) {
    assert!(
        machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .is_err()
    );
}

pub(in super::super) fn assert_program_status_register_execution_mode(
    program_status_register: ArmProgramStatusRegister,
    expected_execution_mode: ArmExecutionMode,
) {
    assert_eq!(program_status_register.execution_mode(), expected_execution_mode);
}

pub(in super::super) fn assert_program_status_register_privilege_mode(
    program_status_register: ArmProgramStatusRegister,
    expected_privilege_mode: ArmPrivilegeMode,
) {
    assert_eq!(program_status_register.try_privilege_mode().unwrap(), expected_privilege_mode);
}

pub(in super::super) fn assert_register_expectation(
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

pub(in super::super) fn assert_register_expectations(
    machine: &GbaMachine,
    register_expectations: &[RegisterExpectation],
) {
    for register_expectation in register_expectations {
        assert_register_expectation(machine, *register_expectation);
    }
}

pub(in super::super) fn assert_game_pak_prefetch_state(
    machine: &GbaMachine,
    expected_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
) {
    assert_eq!(machine.arm7tdmi_game_pak_prefetch_state, expected_prefetch_state);
}
