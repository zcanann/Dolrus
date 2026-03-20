use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;

pub(in super::super::super) fn assert_next_instruction_step(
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

pub(in super::super::super) fn expected_post_refill_program_counter(
    execution_mode: ArmExecutionMode,
    target_instruction_address: u32,
) -> u32 {
    target_instruction_address.wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2))
}
