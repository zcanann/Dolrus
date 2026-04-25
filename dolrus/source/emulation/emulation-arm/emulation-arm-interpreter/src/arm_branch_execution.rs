use common_errors::DolrusError;
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

use crate::arm_branch_execution_outcome::ArmBranchExecutionOutcome;
use crate::arm_branch_opcode::{ArmBranchOpcode, decode_arm_branch_opcode};
use crate::arm_condition_gate::should_execute_arm_opcode;
use crate::arm_control_transfer_program_counter::{align_control_transfer_target_for_execution_mode, prepare_program_counter_for_control_transfer};

pub fn try_execute_arm_branch_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u32,
) -> Result<Option<ArmBranchExecutionOutcome>, DolrusError> {
    let Some(branch_opcode) = decode_arm_branch_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Arm {
        return Err(arm_branch_execution_mode_error());
    }

    if !should_execute_arm_opcode(opcode, register_file.program_status_register()) {
        return Ok(Some(ArmBranchExecutionOutcome::ConditionFailed));
    }

    let current_program_counter = register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;

    let execution_outcome = match branch_opcode {
        ArmBranchOpcode::Branch { offset_bytes } => {
            let target_instruction_address = current_program_counter.wrapping_add(offset_bytes as u32);
            prepare_program_counter_for_control_transfer(register_file, target_instruction_address, ArmExecutionMode::Arm)?;

            ArmBranchExecutionOutcome::BranchTaken {
                target_instruction_address,
                target_execution_mode: ArmExecutionMode::Arm,
            }
        }
        ArmBranchOpcode::BranchWithLink { offset_bytes } => {
            let link_register_value = current_program_counter.wrapping_sub(ArmExecutionMode::Arm.instruction_width_bytes());
            let target_instruction_address = current_program_counter.wrapping_add(offset_bytes as u32);

            register_file.write_register(ARM_LINK_REGISTER_INDEX, link_register_value)?;
            prepare_program_counter_for_control_transfer(register_file, target_instruction_address, ArmExecutionMode::Arm)?;

            ArmBranchExecutionOutcome::BranchTaken {
                target_instruction_address,
                target_execution_mode: ArmExecutionMode::Arm,
            }
        }
        ArmBranchOpcode::BranchExchange { register_index } => {
            let branch_register_value = register_file.read_register(register_index)?;
            let target_execution_mode = if branch_register_value & 1 == 0 {
                ArmExecutionMode::Arm
            } else {
                ArmExecutionMode::Thumb
            };
            let target_instruction_address = align_control_transfer_target_for_execution_mode(branch_register_value, target_execution_mode);

            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(target_execution_mode);
            register_file.apply_cpsr(program_status_register)?;
            prepare_program_counter_for_control_transfer(register_file, target_instruction_address, target_execution_mode)?;

            ArmBranchExecutionOutcome::BranchTaken {
                target_instruction_address,
                target_execution_mode,
            }
        }
    };

    Ok(Some(execution_outcome))
}

fn arm_branch_execution_mode_error() -> DolrusError {
    DolrusError::new("arm branch opcode execution requires ARM state")
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::try_execute_arm_branch_opcode;
    use crate::ArmBranchExecutionOutcome;

    #[test]
    fn ignores_non_branch_opcodes() {
        let mut register_file = ArmRegisterFile::default();

        let execution_outcome = try_execute_arm_branch_opcode(&mut register_file, 0xE3A0_0001).unwrap();

        assert_eq!(execution_outcome, None);
    }

    #[test]
    fn reports_condition_failures_without_mutating_registers() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();

        let execution_outcome = try_execute_arm_branch_opcode(&mut register_file, 0x0A00_0001).unwrap();

        assert_eq!(execution_outcome, Some(ArmBranchExecutionOutcome::ConditionFailed));
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0008
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0);
    }

    #[test]
    fn executes_arm_branch_opcodes_with_pipeline_biased_program_counter_results() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();

        let execution_outcome = try_execute_arm_branch_opcode(&mut register_file, 0xEA00_0001).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmBranchExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_000C,
                target_execution_mode: ArmExecutionMode::Arm,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0014
        );
    }

    #[test]
    fn writes_link_register_for_branch_with_link() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();

        let execution_outcome = try_execute_arm_branch_opcode(&mut register_file, 0xEB00_0002).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmBranchExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_0010,
                target_execution_mode: ArmExecutionMode::Arm,
            })
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_0004);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0018
        );
    }

    #[test]
    fn executes_branch_exchange_and_switches_to_thumb_state() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(1, 0x0800_0101).unwrap();

        let execution_outcome = try_execute_arm_branch_opcode(&mut register_file, 0xE12F_FF11).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmBranchExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_0100,
                target_execution_mode: ArmExecutionMode::Thumb,
            })
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0104
        );
    }

    #[test]
    fn executes_branch_exchange_to_arm_state_on_a_word_aligned_target() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(1, 0x0300_01C2).unwrap();

        let execution_outcome = try_execute_arm_branch_opcode(&mut register_file, 0xE12F_FF11).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmBranchExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0300_01C0,
                target_execution_mode: ArmExecutionMode::Arm,
            })
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_01C8
        );
    }

    #[test]
    fn rejects_arm_branch_execution_from_thumb_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();

        let error = try_execute_arm_branch_opcode(&mut register_file, 0xEA00_0001).unwrap_err();

        assert_eq!(error.message(), "arm branch opcode execution requires ARM state");
    }
}
