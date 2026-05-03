use common_errors::DolrusError;
use emulation_arm_core::{ArmCondition, ArmExecutionMode, ArmRegisterFile};

use crate::arm_condition_gate::decode_arm_opcode_condition;
use crate::arm_data_processing_execution_outcome::ArmDataProcessingExecutionOutcome;
use crate::arm_data_processing_immediate_opcode::{ArmDataProcessingImmediateOpcode, decode_arm_data_processing_immediate_opcode};
use crate::arm_data_processing_program_status_register_update::{
    ArmFlagUpdateAction, apply_data_processing_program_status_register_update, resolve_data_processing_program_status_register_update,
};
use crate::arm_data_processing_result_writeback::commit_arm_data_processing_result;
use crate::arm_immediate_operand::decode_arm_immediate_operand;

pub fn try_execute_arm_data_processing_immediate_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u32,
) -> Result<Option<ArmDataProcessingExecutionOutcome>, DolrusError> {
    let Some(data_processing_opcode) = decode_arm_data_processing_immediate_opcode(opcode) else {
        return Ok(None);
    };

    execute_decoded_arm_data_processing_immediate_opcode(register_file, decode_arm_opcode_condition(opcode), data_processing_opcode).map(Some)
}

pub(crate) fn execute_decoded_arm_data_processing_immediate_opcode(
    register_file: &mut ArmRegisterFile,
    condition: ArmCondition,
    data_processing_opcode: ArmDataProcessingImmediateOpcode,
) -> Result<ArmDataProcessingExecutionOutcome, DolrusError> {
    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Arm {
        return Err(arm_data_processing_immediate_execution_mode_error());
    }

    if !condition.is_met(register_file.program_status_register()) {
        return Ok(ArmDataProcessingExecutionOutcome::ConditionFailed);
    }

    let execution_outcome = match data_processing_opcode {
        ArmDataProcessingImmediateOpcode::And {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand & immediate_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: immediate_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingImmediateOpcode::ExclusiveOr {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand ^ immediate_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: immediate_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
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

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Addition {
                    left_operand,
                    right_operand: immediate_operand.value,
                    carry_in: false,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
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

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Subtraction {
                    left_operand,
                    right_operand: immediate_operand.value,
                    borrow_in: false,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingImmediateOpcode::ReverseSubtract {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = immediate_operand.value.wrapping_sub(left_operand);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Subtraction {
                    left_operand: immediate_operand.value,
                    right_operand: left_operand,
                    borrow_in: false,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingImmediateOpcode::AddWithCarry {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let carry_in = register_file.program_status_register().carry();
            let carry_in_value = if carry_in { 1_u32 } else { 0_u32 };
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand
                .wrapping_add(immediate_operand.value)
                .wrapping_add(carry_in_value);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Addition {
                    left_operand,
                    right_operand: immediate_operand.value,
                    carry_in,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingImmediateOpcode::SubtractWithCarry {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let borrow_in = !register_file.program_status_register().carry();
            let borrow_in_value = if borrow_in { 1_u32 } else { 0_u32 };
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand
                .wrapping_sub(immediate_operand.value)
                .wrapping_sub(borrow_in_value);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Subtraction {
                    left_operand,
                    right_operand: immediate_operand.value,
                    borrow_in,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingImmediateOpcode::ReverseSubtractWithCarry {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let borrow_in = !register_file.program_status_register().carry();
            let borrow_in_value = if borrow_in { 1_u32 } else { 0_u32 };
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = immediate_operand
                .value
                .wrapping_sub(left_operand)
                .wrapping_sub(borrow_in_value);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Subtraction {
                    left_operand: immediate_operand.value,
                    right_operand: left_operand,
                    borrow_in,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingImmediateOpcode::Compare {
            source_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand.wrapping_sub(immediate_operand.value);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                0,
                true,
                ArmFlagUpdateAction::Subtraction {
                    left_operand,
                    right_operand: immediate_operand.value,
                    borrow_in: false,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            ArmDataProcessingExecutionOutcome::StatusOnly
        }
        ArmDataProcessingImmediateOpcode::CompareNegative {
            source_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand.wrapping_add(immediate_operand.value);

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                0,
                true,
                ArmFlagUpdateAction::Addition {
                    left_operand,
                    right_operand: immediate_operand.value,
                    carry_in: false,
                    result_value,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            ArmDataProcessingExecutionOutcome::StatusOnly
        }
        ArmDataProcessingImmediateOpcode::Test {
            source_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand & immediate_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                0,
                true,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: immediate_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            ArmDataProcessingExecutionOutcome::StatusOnly
        }
        ArmDataProcessingImmediateOpcode::TestEquivalence {
            source_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand ^ immediate_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                0,
                true,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: immediate_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            ArmDataProcessingExecutionOutcome::StatusOnly
        }
        ArmDataProcessingImmediateOpcode::InclusiveOr {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand | immediate_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: immediate_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingImmediateOpcode::Move {
            set_condition_flags,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = immediate_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: immediate_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingImmediateOpcode::BitClear {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let left_operand = register_file.read_register(source_register_index)?;
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = left_operand & !immediate_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: immediate_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
        ArmDataProcessingImmediateOpcode::MoveNot {
            set_condition_flags,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        } => {
            let immediate_operand = decode_arm_immediate_operand(rotate_right_bits, immediate_value, register_file.program_status_register());
            let result_value = !immediate_operand.value;

            let updated_program_status_register = resolve_data_processing_program_status_register_update(
                register_file,
                destination_register_index,
                set_condition_flags,
                ArmFlagUpdateAction::Logical {
                    result_value,
                    shifter_carry_out: immediate_operand.carry_out,
                },
            )?;

            apply_data_processing_program_status_register_update(register_file, updated_program_status_register)?;
            commit_arm_data_processing_result(register_file, destination_register_index, result_value)?
        }
    };

    Ok(execution_outcome)
}

fn arm_data_processing_immediate_execution_mode_error() -> DolrusError {
    DolrusError::new("arm data-processing immediate opcode execution requires ARM state")
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{
        ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile,
    };

    use super::try_execute_arm_data_processing_immediate_opcode;
    use crate::ArmDataProcessingExecutionOutcome;

    #[test]
    fn ignores_non_matching_or_unsupported_opcodes() {
        let mut register_file = ArmRegisterFile::default();

        let branch_execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xEA00_0001).unwrap();
        let unsupported_execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE320_0001).unwrap();

        assert_eq!(branch_execution_outcome, None);
        assert_eq!(unsupported_execution_outcome, None);
    }

    #[test]
    fn reports_condition_failures_without_mutating_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_zero(false);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0x1234_5678).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0x03A0_1001).unwrap();

        assert_eq!(execution_outcome, Some(ArmDataProcessingExecutionOutcome::ConditionFailed));
        assert_eq!(register_file.read_register(1).unwrap(), 0x1234_5678);
    }

    #[test]
    fn executes_movs_immediate_with_rotated_operand_carry_semantics() {
        let mut register_file = ArmRegisterFile::default();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE3B0_1480).unwrap();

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
    fn executes_ands_immediate_and_preserves_the_overflow_flag() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(2, 0xF000_0000).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE212_1480).unwrap();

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
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_adds_immediate_and_updates_arithmetic_flags() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x7FFF_FFFF).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE292_1001).unwrap();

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
    fn executes_adcs_immediate_and_consumes_the_carry_flag() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(2, 0xFFFF_FFFF).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE2B2_1000).unwrap();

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
    fn executes_rsbs_immediate_and_updates_reverse_subtraction_flags() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(3, 0x8000_0000).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE273_1001).unwrap();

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
    fn executes_sbcs_immediate_and_uses_inverted_carry_as_borrow() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(false);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(5, 7).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE2D5_4007).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite {
                register_index: 4,
                value: 0xFFFF_FFFF,
            })
        );
        assert_eq!(register_file.read_register(4).unwrap(), 0xFFFF_FFFF);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
    }

    #[test]
    fn owner_rom_style_irq_entry_stack_reservation_preserves_the_misaligned_system_stack_pointer() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7E26)
            .unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE24D_D008).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite {
                register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                value: 0x0300_7E1E,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7E1E
        );
    }

    #[test]
    fn owner_rom_style_irq_entry_frame_base_subtraction_preserves_the_misaligned_stack_derived_address() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(12, 0x0300_7E1E).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE24C_B004).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite {
                register_index: 11,
                value: 0x0300_7E1A,
            })
        );
        assert_eq!(register_file.read_register(11).unwrap(), 0x0300_7E1A);
    }

    #[test]
    fn executes_cmp_immediate_as_a_status_only_operation() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(3, 0).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE353_0001).unwrap();

        assert_eq!(execution_outcome, Some(ArmDataProcessingExecutionOutcome::StatusOnly));
        assert_eq!(register_file.read_register(3).unwrap(), 0);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_cmn_immediate_as_a_status_only_operation() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(3, 0x7FFF_FFFF).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE373_0001).unwrap();

        assert_eq!(execution_outcome, Some(ArmDataProcessingExecutionOutcome::StatusOnly));
        assert_eq!(register_file.read_register(3).unwrap(), 0x7FFF_FFFF);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_teq_immediate_as_a_status_only_operation() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(6, 2).unwrap();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE336_0002).unwrap();

        assert_eq!(execution_outcome, Some(ArmDataProcessingExecutionOutcome::StatusOnly));
        assert_eq!(register_file.read_register(6).unwrap(), 2);
        assert!(!register_file.program_status_register().negative());
        assert!(register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_mvn_immediate_and_inverts_the_shifted_operand() {
        let mut register_file = ArmRegisterFile::default();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE3E0_10F0).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmDataProcessingExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0xFFFF_FF0F,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0xFFFF_FF0F);
    }

    #[test]
    fn writes_the_program_counter_for_move_immediate_results() {
        let mut register_file = ArmRegisterFile::default();

        let execution_outcome = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE3A0_F020).unwrap();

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

        let error = try_execute_arm_data_processing_immediate_opcode(&mut register_file, 0xE3A0_0001).unwrap_err();

        assert_eq!(error.message(), "arm data-processing immediate opcode execution requires ARM state");
    }
}
