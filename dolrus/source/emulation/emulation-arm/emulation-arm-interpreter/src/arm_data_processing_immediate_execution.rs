use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmProgramStatusRegister, ArmRegisterFile};

use crate::arm_data_processing_flag_updates::{apply_arm_addition_flags, apply_arm_logical_flags, apply_arm_subtraction_flags};
use crate::arm_immediate_operand::decode_arm_immediate_operand;
use crate::{
    ArmDataProcessingImmediateExecutionOutcome, ArmDataProcessingImmediateOpcode, decode_arm_data_processing_immediate_opcode,
    prepare_program_counter_for_control_transfer, should_execute_arm_opcode,
};

const ARM_CONTROL_TRANSFER_TARGET_MASK: u32 = 0xFFFF_FFFE;

pub fn try_execute_arm_data_processing_immediate_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u32,
) -> Result<Option<ArmDataProcessingImmediateExecutionOutcome>, DolrusError> {
    let Some(data_processing_opcode) = decode_arm_data_processing_immediate_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Arm {
        return Err(arm_data_processing_immediate_execution_mode_error());
    }

    if !should_execute_arm_opcode(opcode, register_file.program_status_register()) {
        return Ok(Some(ArmDataProcessingImmediateExecutionOutcome::ConditionFailed));
    }

    let execution_outcome = match data_processing_opcode {
        ArmDataProcessingImmediateOpcode::Add {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand.wrapping_add(immediate_operand.value);

            let updated_program_status_register = resolve_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Addition {
                    left_operand,
                    right_operand: immediate_operand.value,
                    result_value,
                },
            )?;

            commit_data_processing_result(register_file, destination_register_index, result_value, updated_program_status_register)?
        }
        ArmDataProcessingImmediateOpcode::Subtract {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand.wrapping_sub(immediate_operand.value);

            let updated_program_status_register = resolve_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Subtraction {
                    left_operand,
                    right_operand: immediate_operand.value,
                    result_value,
                },
            )?;

            commit_data_processing_result(register_file, destination_register_index, result_value, updated_program_status_register)?
        }
        ArmDataProcessingImmediateOpcode::Compare {
            source_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand.wrapping_sub(immediate_operand.value);

            let updated_program_status_register = resolve_program_status_register_update(
                register_file,
                0,
                true,
                ArmFlagUpdateAction::Subtraction {
                    left_operand,
                    right_operand: immediate_operand.value,
                    result_value,
                },
            )?;

            apply_program_status_register_update(register_file, updated_program_status_register)?;
            ArmDataProcessingImmediateExecutionOutcome::StatusOnly
        }
        ArmDataProcessingImmediateOpcode::Move {
            set_condition_flags,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = immediate_operand.value;

            let updated_program_status_register = resolve_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: immediate_operand.carry_out,
                },
            )?;

            commit_data_processing_result(register_file, destination_register_index, result_value, updated_program_status_register)?
        }
    };

    Ok(Some(execution_outcome))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ArmFlagUpdateAction {
    Logical { result_value: u32, shifter_carry_out: bool },
    Addition { left_operand: u32, right_operand: u32, result_value: u32 },
    Subtraction { left_operand: u32, right_operand: u32, result_value: u32 },
}

fn resolve_program_status_register_update(
    register_file: &ArmRegisterFile,
    destination_register_index: usize,
    set_condition_flags: bool,
    flag_update_action: ArmFlagUpdateAction,
) -> Result<Option<ArmProgramStatusRegister>, DolrusError> {
    if !set_condition_flags {
        return Ok(None);
    }

    let current_program_status_register = register_file.program_status_register();
    if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
        && current_program_status_register
            .try_privilege_mode()?
            .has_saved_program_status_register()
    {
        return Ok(Some(register_file.saved_program_status_register()?));
    }

    let mut updated_program_status_register = current_program_status_register;
    apply_flag_update(&mut updated_program_status_register, flag_update_action);
    Ok(Some(updated_program_status_register))
}

fn apply_flag_update(
    program_status_register: &mut ArmProgramStatusRegister,
    flag_update_action: ArmFlagUpdateAction,
) {
    match flag_update_action {
        ArmFlagUpdateAction::Logical {
            result_value,
            shifter_carry_out,
        } => apply_arm_logical_flags(program_status_register, result_value, shifter_carry_out),
        ArmFlagUpdateAction::Addition {
            left_operand,
            right_operand,
            result_value,
        } => apply_arm_addition_flags(program_status_register, left_operand, right_operand, result_value),
        ArmFlagUpdateAction::Subtraction {
            left_operand,
            right_operand,
            result_value,
        } => apply_arm_subtraction_flags(program_status_register, left_operand, right_operand, result_value),
    }
}

fn apply_program_status_register_update(
    register_file: &mut ArmRegisterFile,
    updated_program_status_register: Option<ArmProgramStatusRegister>,
) -> Result<(), DolrusError> {
    if let Some(program_status_register) = updated_program_status_register {
        register_file.apply_cpsr(program_status_register)?;
    }

    Ok(())
}

fn commit_data_processing_result(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    result_value: u32,
    updated_program_status_register: Option<ArmProgramStatusRegister>,
) -> Result<ArmDataProcessingImmediateExecutionOutcome, DolrusError> {
    apply_program_status_register_update(register_file, updated_program_status_register)?;

    if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        let target_execution_mode = register_file.program_status_register().execution_mode();
        let target_instruction_address = result_value & ARM_CONTROL_TRANSFER_TARGET_MASK;
        prepare_program_counter_for_control_transfer(register_file, target_instruction_address, target_execution_mode)?;

        return Ok(ArmDataProcessingImmediateExecutionOutcome::ProgramCounterWrite {
            target_instruction_address,
            target_execution_mode,
        });
    }

    register_file.write_register(destination_register_index, result_value)?;
    Ok(ArmDataProcessingImmediateExecutionOutcome::RegisterWrite {
        register_index: destination_register_index,
        value: result_value,
    })
}

fn arm_data_processing_immediate_execution_mode_error() -> DolrusError {
    DolrusError::new("arm data-processing immediate opcode execution requires ARM state")
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile};

    use super::try_execute_arm_data_processing_immediate_opcode;
    use crate::ArmDataProcessingImmediateExecutionOutcome;

    #[test]
    fn ignores_non_matching_or_unsupported_opcodes() {
        let mut register_file = ArmRegisterFile::default();

        let branch_execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xEA00_0001).unwrap();
        let logical_execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE380_0001).unwrap();

        assert_eq!(branch_execution_outcome, None);
        assert_eq!(logical_execution_outcome, None);
    }

    #[test]
    fn reports_condition_failures_without_mutating_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_zero(false);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0x1234_5678).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0x03A0_1001).unwrap();

        assert_eq!(execution_outcome, Some(ArmDataProcessingImmediateExecutionOutcome::ConditionFailed));
        assert_eq!(register_file.read_register(1).unwrap(), 0x1234_5678);
    }

    #[test]
    fn executes_movs_immediate_with_rotated_operand_carry_semantics() {
        let mut register_file = ArmRegisterFile::default();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE3B0_1480).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingImmediateExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0x8000_0000,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x8000_0000);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
    }

    #[test]
    fn executes_adds_immediate_and_updates_arithmetic_flags() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x7FFF_FFFF).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE292_1001).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingImmediateExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0x8000_0000,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x8000_0000);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_cmp_immediate_as_a_status_only_operation() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(3, 0).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE353_0001).unwrap();

        assert_eq!(execution_outcome, Some(ArmDataProcessingImmediateExecutionOutcome::StatusOnly));
        assert_eq!(register_file.read_register(3).unwrap(), 0);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
    }

    #[test]
    fn writes_the_program_counter_for_move_immediate_results() {
        let mut register_file = ArmRegisterFile::default();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE3A0_F020).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingImmediateExecutionOutcome::ProgramCounterWrite {
                target_instruction_address: 0x20,
                target_execution_mode: ArmExecutionMode::Arm,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x28
        );
    }

    #[test]
    fn restores_spsr_when_movs_writes_the_program_counter_in_a_privileged_mode() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();

        let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
        saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
        saved_program_status_register.set_carry(true);
        register_file
            .set_saved_program_status_register(saved_program_status_register)
            .unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE3B0_F001).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingImmediateExecutionOutcome::ProgramCounterWrite {
                target_instruction_address: 0,
                target_execution_mode: ArmExecutionMode::Thumb,
            })
        );
        assert_eq!(register_file.program_status_register(), saved_program_status_register);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            4
        );
    }

    #[test]
    fn rejects_execution_from_thumb_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();

        let error = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE3A0_0001).unwrap_err();

        assert_eq!(error.message(), "arm data-processing immediate opcode execution requires ARM state");
    }
}
