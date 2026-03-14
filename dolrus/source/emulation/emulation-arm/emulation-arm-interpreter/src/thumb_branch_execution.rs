use common_errors::DolrusError;
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

use crate::arm_control_transfer_program_counter::prepare_program_counter_for_control_transfer;
use crate::thumb_branch_execution_outcome::ThumbBranchExecutionOutcome;
use crate::thumb_branch_opcode::{ThumbBranchOpcode, decode_thumb_branch_opcode};

const THUMB_CONTROL_TRANSFER_TARGET_MASK: u32 = 0xFFFF_FFFE;

pub fn try_execute_thumb_branch_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u16,
) -> Result<Option<ThumbBranchExecutionOutcome>, DolrusError> {
    let Some(branch_opcode) = decode_thumb_branch_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Thumb {
        return Err(thumb_branch_execution_mode_error());
    }

    let execution_outcome = match branch_opcode {
        ThumbBranchOpcode::ConditionalBranch { condition, offset_bytes } => {
            if !condition.is_met(register_file.program_status_register()) {
                ThumbBranchExecutionOutcome::ConditionFailed
            } else {
                execute_thumb_branch_with_offset(register_file, offset_bytes)?
            }
        }
        ThumbBranchOpcode::UnconditionalBranch { offset_bytes } => execute_thumb_branch_with_offset(register_file, offset_bytes)?,
        ThumbBranchOpcode::BranchWithLinkPrefix { offset_bytes } => execute_thumb_branch_with_link_prefix(register_file, offset_bytes)?,
        ThumbBranchOpcode::BranchWithLinkSuffix { offset_bytes } => execute_thumb_branch_with_link_suffix(register_file, offset_bytes)?,
    };

    Ok(Some(execution_outcome))
}

fn execute_thumb_branch_with_offset(
    register_file: &mut ArmRegisterFile,
    offset_bytes: i32,
) -> Result<ThumbBranchExecutionOutcome, DolrusError> {
    let current_program_counter = register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
    let target_instruction_address = align_thumb_control_transfer_target(current_program_counter.wrapping_add(offset_bytes as u32));
    prepare_program_counter_for_control_transfer(register_file, target_instruction_address, ArmExecutionMode::Thumb)?;

    Ok(ThumbBranchExecutionOutcome::BranchTaken {
        target_instruction_address,
        target_execution_mode: ArmExecutionMode::Thumb,
    })
}

fn execute_thumb_branch_with_link_prefix(
    register_file: &mut ArmRegisterFile,
    offset_bytes: i32,
) -> Result<ThumbBranchExecutionOutcome, DolrusError> {
    let current_program_counter = register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
    let link_register_value = current_program_counter.wrapping_add(offset_bytes as u32);
    register_file.write_register(ARM_LINK_REGISTER_INDEX, link_register_value)?;

    Ok(ThumbBranchExecutionOutcome::LinkRegisterWrite { link_register_value })
}

fn execute_thumb_branch_with_link_suffix(
    register_file: &mut ArmRegisterFile,
    offset_bytes: u32,
) -> Result<ThumbBranchExecutionOutcome, DolrusError> {
    let current_program_counter = register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
    let branch_base_address = register_file.read_register(ARM_LINK_REGISTER_INDEX)?;
    let target_instruction_address = align_thumb_control_transfer_target(branch_base_address.wrapping_add(offset_bytes));
    let link_register_value = current_program_counter.wrapping_sub(1);

    register_file.write_register(ARM_LINK_REGISTER_INDEX, link_register_value)?;
    prepare_program_counter_for_control_transfer(register_file, target_instruction_address, ArmExecutionMode::Thumb)?;

    Ok(ThumbBranchExecutionOutcome::BranchTaken {
        target_instruction_address,
        target_execution_mode: ArmExecutionMode::Thumb,
    })
}

const fn align_thumb_control_transfer_target(address: u32) -> u32 {
    address & THUMB_CONTROL_TRANSFER_TARGET_MASK
}

fn thumb_branch_execution_mode_error() -> DolrusError {
    DolrusError::new("thumb branch opcode execution requires Thumb state")
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::try_execute_thumb_branch_opcode;
    use crate::thumb_branch_execution_outcome::ThumbBranchExecutionOutcome;

    #[test]
    fn ignores_non_branch_thumb_opcodes() {
        let mut register_file = thumb_register_file();

        let load_store_execution_outcome = try_execute_thumb_branch_opcode(&mut register_file, 0x4800).unwrap();
        let software_interrupt_execution_outcome = try_execute_thumb_branch_opcode(&mut register_file, 0xDF00).unwrap();

        assert_eq!(load_store_execution_outcome, None);
        assert_eq!(software_interrupt_execution_outcome, None);
    }

    #[test]
    fn reports_condition_failures_without_mutating_program_counter_or_link_register() {
        let mut register_file = thumb_register_file();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0104)
            .unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0x0800_0201)
            .unwrap();

        let execution_outcome = try_execute_thumb_branch_opcode(&mut register_file, 0xD001).unwrap();

        assert_eq!(execution_outcome, Some(ThumbBranchExecutionOutcome::ConditionFailed));
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0104
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_0201);
    }

    #[test]
    fn executes_conditional_thumb_branches_when_the_condition_is_met() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_zero(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0104)
            .unwrap();

        let execution_outcome = try_execute_thumb_branch_opcode(&mut register_file, 0xD001).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbBranchExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_0106,
                target_execution_mode: ArmExecutionMode::Thumb,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_010A
        );
    }

    #[test]
    fn executes_unconditional_thumb_branches_with_pipeline_biased_program_counter_results() {
        let mut register_file = thumb_register_file();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0104)
            .unwrap();

        let execution_outcome = try_execute_thumb_branch_opcode(&mut register_file, 0xE002).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbBranchExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_0108,
                target_execution_mode: ArmExecutionMode::Thumb,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_010C
        );
    }

    #[test]
    fn writes_the_link_register_for_the_first_thumb_branch_with_link_halfword() {
        let mut register_file = thumb_register_file();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0104)
            .unwrap();

        let execution_outcome = try_execute_thumb_branch_opcode(&mut register_file, 0xF001).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbBranchExecutionOutcome::LinkRegisterWrite {
                link_register_value: 0x0800_1104,
            })
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_1104);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0104
        );
    }

    #[test]
    fn executes_the_second_thumb_branch_with_link_halfword_and_writes_the_return_address() {
        let mut register_file = thumb_register_file();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0106)
            .unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0x0800_2000)
            .unwrap();

        let execution_outcome = try_execute_thumb_branch_opcode(&mut register_file, 0xF803).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbBranchExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_2006,
                target_execution_mode: ArmExecutionMode::Thumb,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_200A
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_0105);
    }

    #[test]
    fn rejects_execution_from_arm_state() {
        let mut register_file = ArmRegisterFile::default();

        let error = try_execute_thumb_branch_opcode(&mut register_file, 0xE002).unwrap_err();

        assert_eq!(error.message(), "thumb branch opcode execution requires Thumb state");
    }

    fn thumb_register_file() -> ArmRegisterFile {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
    }
}
