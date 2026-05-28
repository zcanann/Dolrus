use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

use super::arm7tdmi_timing::{GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiInstructionFetchTimingPlan};

const GBA_BIOS_END_ADDRESS: u32 = 0x0000_3FFF;

pub(in crate::gba_machine) fn advance_program_counter_for_sequential_execution(
    register_file: &mut ArmRegisterFile,
    execution_mode: ArmExecutionMode,
) -> Result<(), DolrusError> {
    let next_program_counter = register_file
        .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
        .wrapping_add(execution_mode.instruction_width_bytes());
    register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, next_program_counter)
}

pub(in crate::gba_machine) fn advance_program_counter_for_sequential_execution_count(
    register_file: &mut ArmRegisterFile,
    execution_mode: ArmExecutionMode,
    instruction_count: u32,
) -> Result<(), DolrusError> {
    let next_program_counter = register_file
        .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
        .wrapping_add(
            execution_mode
                .instruction_width_bytes()
                .wrapping_mul(instruction_count),
        );
    register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, next_program_counter)
}

#[inline]
pub(in crate::gba_machine) fn instruction_address_for_execution(
    register_file: &ArmRegisterFile,
    execution_mode: ArmExecutionMode,
) -> Result<u32, DolrusError> {
    let biased_program_counter = register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
    let pipeline_bias = execution_mode.instruction_width_bytes().wrapping_mul(2);

    Ok(biased_program_counter.wrapping_sub(pipeline_bias))
}

pub(in crate::gba_machine) fn static_instruction_address_for_op(
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    op_index: u32,
) -> Result<u32, DolrusError> {
    instruction_address
        .checked_add(op_index.saturating_mul(execution_mode.instruction_width_bytes()))
        .ok_or_else(|| DolrusError::new("gba machine prepared static bulk instruction address overflowed"))
}

pub(in crate::gba_machine) const fn static_instruction_fetch_timing_plan(
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> GbaMachineArm7tdmiInstructionFetchTimingPlan {
    GbaMachineArm7tdmiInstructionFetchTimingPlan::new(GbaMachineArm7tdmiAccessRegion::from_address(instruction_address), execution_mode)
}

pub(in crate::gba_machine) const fn is_bios_address(address: u32) -> bool {
    address <= GBA_BIOS_END_ADDRESS
}
