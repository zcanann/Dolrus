use common_errors::DolrusError;
use emulation_arm_core::{ArmCondition, ArmExecutionMode, ArmRegisterFile};

use crate::arm_condition_gate::decode_arm_opcode_condition;
use crate::arm_data_processing_execution_outcome::ArmDataProcessingExecutionOutcome;
use crate::arm_data_processing_program_status_register_update::{
    ArmFlagUpdateAction, apply_data_processing_program_status_register_update, resolve_data_processing_program_status_register_update,
};
use crate::arm_data_processing_register_opcode::{ArmDataProcessingRegisterOpcode, decode_arm_data_processing_register_opcode};
use crate::arm_data_processing_result_writeback::commit_arm_data_processing_result;
use crate::arm_shifted_register_operand::evaluate_arm_shifted_register_operand;

pub fn try_execute_arm_data_processing_register_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u32,
) -> Result<Option<ArmDataProcessingExecutionOutcome>, DolrusError> {
    let Some(data_processing_opcode) = decode_arm_data_processing_register_opcode(opcode) else {
        return Ok(None);
    };

    execute_decoded_arm_data_processing_register_opcode(register_file, decode_arm_opcode_condition(opcode), data_processing_opcode).map(Some)
}

pub(crate) fn execute_decoded_arm_data_processing_register_opcode(
    register_file: &mut ArmRegisterFile,
    condition: ArmCondition,
    data_processing_opcode: ArmDataProcessingRegisterOpcode,
) -> Result<ArmDataProcessingExecutionOutcome, DolrusError> {
    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Arm {
        return Err(arm_data_processing_register_execution_mode_error());
    }

    if !condition.is_met(register_file.program_status_register()) {
        return Ok(ArmDataProcessingExecutionOutcome::ConditionFailed);
    }

    let execution_outcome = match data_processing_opcode {
        ArmDataProcessingRegisterOpcode::And {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = left_operand & shifted_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: shifted_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingRegisterOpcode::ExclusiveOr {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = left_operand ^ shifted_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: shifted_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingRegisterOpcode::Add {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = left_operand.wrapping_add(shifted_operand.value);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Addition {
                    left_operand,
                    right_operand: shifted_operand.value,
                    carry_in: false,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingRegisterOpcode::Subtract {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = left_operand.wrapping_sub(shifted_operand.value);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Subtraction {
                    left_operand,
                    right_operand: shifted_operand.value,
                    borrow_in: false,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingRegisterOpcode::ReverseSubtract {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = shifted_operand.value.wrapping_sub(left_operand);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Subtraction {
                    left_operand: shifted_operand.value,
                    right_operand: left_operand,
                    borrow_in: false,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingRegisterOpcode::AddWithCarry {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let carry_in = register_file.program_status_register().carry();
            let carry_in_value = if carry_in { 1_u32 } else { 0_u32 };
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = left_operand
                .wrapping_add(shifted_operand.value)
                .wrapping_add(carry_in_value);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Addition {
                    left_operand,
                    right_operand: shifted_operand.value,
                    carry_in,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingRegisterOpcode::SubtractWithCarry {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let borrow_in = !register_file.program_status_register().carry();
            let borrow_in_value = if borrow_in { 1_u32 } else { 0_u32 };
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = left_operand
                .wrapping_sub(shifted_operand.value)
                .wrapping_sub(borrow_in_value);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Subtraction {
                    left_operand,
                    right_operand: shifted_operand.value,
                    borrow_in,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingRegisterOpcode::ReverseSubtractWithCarry {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let borrow_in = !register_file.program_status_register().carry();
            let borrow_in_value = if borrow_in { 1_u32 } else { 0_u32 };
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = shifted_operand
                .value
                .wrapping_sub(left_operand)
                .wrapping_sub(borrow_in_value);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Subtraction {
                    left_operand: shifted_operand.value,
                    right_operand: left_operand,
                    borrow_in,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingRegisterOpcode::Compare {
            source_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = left_operand.wrapping_sub(shifted_operand.value);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                0,
                true,
                ArmFlagUpdateAction::Subtraction {
                    left_operand,
                    right_operand: shifted_operand.value,
                    borrow_in: false,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            ArmDataProcessingExecutionOutcome::StatusOnly
        }
        ArmDataProcessingRegisterOpcode::CompareNegative {
            source_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = left_operand.wrapping_add(shifted_operand.value);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                0,
                true,
                ArmFlagUpdateAction::Addition {
                    left_operand,
                    right_operand: shifted_operand.value,
                    carry_in: false,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            ArmDataProcessingExecutionOutcome::StatusOnly
        }
        ArmDataProcessingRegisterOpcode::Test {
            source_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = left_operand & shifted_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                0,
                true,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: shifted_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            ArmDataProcessingExecutionOutcome::StatusOnly
        }
        ArmDataProcessingRegisterOpcode::TestEquivalence {
            source_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = left_operand ^ shifted_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                0,
                true,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: shifted_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            ArmDataProcessingExecutionOutcome::StatusOnly
        }
        ArmDataProcessingRegisterOpcode::InclusiveOr {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = left_operand | shifted_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: shifted_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingRegisterOpcode::Move {
            set_condition_flags,
            destination_register_index,
            shifted_operand_spec,
        } => {
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = shifted_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: shifted_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingRegisterOpcode::BitClear {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = left_operand & !shifted_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: shifted_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingRegisterOpcode::MoveNot {
            set_condition_flags,
            destination_register_index,
            shifted_operand_spec,
        } => {
            let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
            let result_value = !shifted_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: shifted_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
    };

    Ok(execution_outcome)
}

fn arm_data_processing_register_execution_mode_error() -> DolrusError {
    DolrusError::new("arm data-processing register opcode execution requires ARM state")
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{
        ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile,
    };

    use super::try_execute_arm_data_processing_register_opcode;
    use crate::ArmDataProcessingExecutionOutcome;

    #[test]
    fn ignores_non_matching_or_unsupported_opcodes() {
        let mut register_file = ArmRegisterFile::default();

        let immediate_execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE3A0_0001).unwrap();
        let unsupported_execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE121_1002).unwrap();

        assert_eq!(immediate_execution_outcome, None);
        assert_eq!(unsupported_execution_outcome, None);
    }

    #[test]
    fn reports_condition_failures_without_mutating_state() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(1, 0x1234_5678).unwrap();
        register_file.write_register(2, 0x8765_4321).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0x01A0_1002).unwrap();

        assert_eq!(execution_outcome, Some(ArmDataProcessingExecutionOutcome::ConditionFailed));
        assert_eq!(register_file.read_register(1).unwrap(), 0x1234_5678);
        assert_eq!(register_file.read_register(2).unwrap(), 0x8765_4321);
    }

    #[test]
    fn executes_movs_register_with_rrx_carry_semantics() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(2, 1).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE1B0_1062).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite {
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
    fn executes_orrs_register_and_preserves_the_overflow_flag() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(2, 1).unwrap();
        register_file.write_register(3, 0x8000_0000).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE192_1083).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite { register_index: 1, value: 1 })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 1);
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_adds_register_and_updates_arithmetic_flags() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x7FFF_FFFE).unwrap();
        register_file.write_register(3, 1).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE092_1083).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite {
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
    fn executes_adcs_register_and_consumes_the_carry_flag() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(2, 0xFFFF_FFFF).unwrap();
        register_file.write_register(3, 0).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE0B2_1003).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite { register_index: 1, value: 0 })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0);
        assert!(!register_file.program_status_register().negative());
        assert!(register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_rsbs_register_and_updates_reverse_subtraction_flags() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x8000_0000).unwrap();
        register_file.write_register(3, 1).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE072_1003).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0x8000_0001,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x8000_0001);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_cmp_register_as_a_status_only_operation() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(3, 0).unwrap();
        register_file.write_register(4, 0x8000_0000).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE153_0FC4).unwrap();

        assert_eq!(execution_outcome, Some(ArmDataProcessingExecutionOutcome::StatusOnly));
        assert_eq!(register_file.read_register(3).unwrap(), 0);
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_cmn_register_as_a_status_only_operation() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(3, 0x7FFF_FFFF).unwrap();
        register_file.write_register(4, 1).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE173_0004).unwrap();

        assert_eq!(execution_outcome, Some(ArmDataProcessingExecutionOutcome::StatusOnly));
        assert_eq!(register_file.read_register(3).unwrap(), 0x7FFF_FFFF);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_rscs_register_and_uses_inverted_carry_as_borrow() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(false);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(5, 3).unwrap();
        register_file.write_register(6, 7).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE0F5_4006).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite { register_index: 4, value: 3 })
        );
        assert_eq!(register_file.read_register(4).unwrap(), 3);
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
    }

    #[test]
    fn owner_rom_style_irq_entry_copies_the_reserved_system_stack_pointer_into_the_frame_base_source_register() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7E1E)
            .unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE1A0_C00D).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite {
                register_index: 12,
                value: 0x0300_7E1E,
            })
        );
        assert_eq!(register_file.read_register(12).unwrap(), 0x0300_7E1E);
    }

    #[test]
    fn executes_tst_register_as_a_status_only_operation() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(3, 0xF0F0_0000).unwrap();
        register_file.write_register(4, 0x0F0F_FFFF).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE113_0004).unwrap();

        assert_eq!(execution_outcome, Some(ArmDataProcessingExecutionOutcome::StatusOnly));
        assert_eq!(register_file.read_register(3).unwrap(), 0xF0F0_0000);
        assert!(!register_file.program_status_register().negative());
        assert!(register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_register_shifted_operands_that_read_the_program_counter() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();
        register_file.write_register(2, 1).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE1B0_121F).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0x1000_0018,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x1000_0018);
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
    }

    #[test]
    fn executes_mvn_register_and_inverts_the_shifted_operand() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 1).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE1E0_1062).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0xFFFF_FFFF,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0xFFFF_FFFF);
    }

    #[test]
    fn writes_the_program_counter_for_move_register_results() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x10).unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE1A0_F082).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::ProgramCounterWrite {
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
        register_file.write_register(1, 0).unwrap();

        let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
        saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
        saved_program_status_register.set_carry(true);
        register_file
            .set_saved_program_status_register(saved_program_status_register)
            .unwrap();

        let execution_outcome = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE1B0_F001).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::ProgramCounterWrite {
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

        let error = try_execute_arm_data_processing_register_opcode(&mut register_file, 0xE1A0_1002).unwrap_err();

        assert_eq!(error.message(), "arm data-processing register opcode execution requires ARM state");
    }
}
