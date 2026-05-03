use common_errors::DolrusError;
use emulation_arm_core::ArmRegisterFile;

use crate::thumb_register_operation_effect::ThumbRegisterOperationEffect;
use crate::thumb_register_operation_execution_outcome::ThumbRegisterOperationExecutionOutcome;

pub fn try_execute_thumb_register_operation_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u16,
) -> Result<Option<ThumbRegisterOperationExecutionOutcome>, DolrusError> {
    let Some(effect) = ThumbRegisterOperationEffect::from_opcode_bits(opcode) else {
        return Ok(None);
    };

    effect.apply(register_file).map(Some)
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::try_execute_thumb_register_operation_opcode;
    use crate::thumb_register_operation_execution_outcome::ThumbRegisterOperationExecutionOutcome;

    #[test]
    fn ignores_non_matching_or_unsupported_opcodes() {
        let mut register_file = thumb_register_file();

        let literal_load_execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4800).unwrap();
        let invalid_branch_exchange_execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4780).unwrap();

        assert_eq!(literal_load_execution_outcome, None);
        assert_eq!(invalid_branch_exchange_execution_outcome, None);
    }

    #[test]
    fn executes_register_logical_shift_left_and_preserves_existing_carry_when_the_shift_amount_is_zero() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0x1234_5678).unwrap();
        register_file.write_register(2, 0).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4091).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::RegisterWrite { register_index: 1 })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x1234_5678);
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_add_with_carry_and_updates_arithmetic_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0x7FFF_FFFF).unwrap();
        register_file.write_register(2, 0).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4151).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::RegisterWrite { register_index: 1 })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x8000_0000);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_subtract_with_carry_using_the_inverted_carry_as_a_borrow() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(false);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0x8000_0000).unwrap();
        register_file.write_register(2, 0).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4191).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::RegisterWrite { register_index: 1 })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x7FFF_FFFF);
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_test_as_a_status_only_operation_and_preserves_carry_and_overflow() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0x8000_0000).unwrap();
        register_file.write_register(2, 0x8000_0001).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4211).unwrap();

        assert_eq!(execution_outcome, Some(ThumbRegisterOperationExecutionOutcome::StatusOnly));
        assert_eq!(register_file.read_register(1).unwrap(), 0x8000_0000);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_multiply_and_updates_only_negative_and_zero_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0x4000_0000).unwrap();
        register_file.write_register(2, 2).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4351).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::RegisterWrite { register_index: 1 })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x8000_0000);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_high_register_add_without_touching_condition_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_negative(true);
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(8, 1).unwrap();
        register_file.write_register(1, 2).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4488).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::RegisterWrite { register_index: 8 })
        );
        assert_eq!(register_file.read_register(8).unwrap(), 3);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_high_register_compare_as_a_status_only_operation() {
        let mut register_file = thumb_register_file();
        register_file.write_register(8, 1).unwrap();
        register_file.write_register(9, 1).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x45C8).unwrap();

        assert_eq!(execution_outcome, Some(ThumbRegisterOperationExecutionOutcome::StatusOnly));
        assert_eq!(register_file.read_register(8).unwrap(), 1);
        assert!(!register_file.program_status_register().negative());
        assert!(register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_high_register_move_to_program_counter_and_keeps_thumb_state() {
        let mut register_file = thumb_register_file();
        register_file.write_register(8, 0x0800_0101).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x46C7).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::ProgramCounterWrite {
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
    fn executes_branch_exchange_and_switches_to_arm_state() {
        let mut register_file = thumb_register_file();
        register_file.write_register(8, 0x0800_0100).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4740).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_0100,
                target_execution_mode: ArmExecutionMode::Arm,
            })
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0108
        );
    }

    #[test]
    fn executes_branch_exchange_to_arm_state_on_a_word_aligned_target() {
        let mut register_file = thumb_register_file();
        register_file.write_register(8, 0x0300_01C2).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4740).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::BranchTaken {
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
    fn rejects_execution_from_arm_state() {
        let mut register_file = ArmRegisterFile::default();

        let error = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4011).unwrap_err();

        assert_eq!(error.message(), "thumb register-operation opcode execution requires Thumb state");
    }

    fn thumb_register_file() -> ArmRegisterFile {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
    }
}
