use common_errors::DolrusError;
use emulation_arm_core::ArmRegisterFile;

use crate::thumb_data_processing_effect::ThumbDataProcessingEffect;
use crate::thumb_data_processing_execution_outcome::ThumbDataProcessingExecutionOutcome;

pub fn try_execute_thumb_data_processing_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u16,
) -> Result<Option<ThumbDataProcessingExecutionOutcome>, DolrusError> {
    let Some(effect) = ThumbDataProcessingEffect::from_opcode_bits(opcode) else {
        return Ok(None);
    };

    effect.apply(register_file).map(Some)
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ArmExecutionMode, ArmRegisterFile};

    use super::try_execute_thumb_data_processing_opcode;
    use crate::thumb_data_processing_execution_outcome::ThumbDataProcessingExecutionOutcome;

    #[test]
    fn ignores_non_matching_or_unsupported_opcodes() {
        let mut register_file = thumb_register_file();

        let format_four_execution_outcome = try_execute_thumb_data_processing_opcode(&mut register_file, 0x4001).unwrap();
        let literal_load_execution_outcome = try_execute_thumb_data_processing_opcode(&mut register_file, 0x4800).unwrap();

        assert_eq!(format_four_execution_outcome, None);
        assert_eq!(literal_load_execution_outcome, None);
    }

    #[test]
    fn executes_logical_left_shift_zero_and_preserves_existing_carry_and_overflow() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(0, 0x1234_5678).unwrap();

        let execution_outcome = try_execute_thumb_data_processing_opcode(&mut register_file, 0x0001).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbDataProcessingExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0x1234_5678,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x1234_5678);
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_logical_right_shift_zero_as_a_thirty_two_bit_shift() {
        let mut register_file = thumb_register_file();
        register_file.write_register(2, 0x8000_0000).unwrap();

        let execution_outcome = try_execute_thumb_data_processing_opcode(&mut register_file, 0x0811).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbDataProcessingExecutionOutcome::RegisterWrite { register_index: 1, value: 0 })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0);
        assert!(!register_file.program_status_register().negative());
        assert!(register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
    }

    #[test]
    fn executes_add_register_and_updates_arithmetic_flags() {
        let mut register_file = thumb_register_file();
        register_file.write_register(2, 0x7FFF_FFFF).unwrap();
        register_file.write_register(3, 1).unwrap();

        let execution_outcome = try_execute_thumb_data_processing_opcode(&mut register_file, 0x18D1).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbDataProcessingExecutionOutcome::RegisterWrite {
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
    fn executes_subtract_immediate_and_updates_arithmetic_flags() {
        let mut register_file = thumb_register_file();
        register_file.write_register(2, 3).unwrap();

        let execution_outcome = try_execute_thumb_data_processing_opcode(&mut register_file, 0x1F51).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbDataProcessingExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0xFFFF_FFFE,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0xFFFF_FFFE);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_move_immediate_and_preserves_carry_and_overflow() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();

        let execution_outcome = try_execute_thumb_data_processing_opcode(&mut register_file, 0x21AB).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbDataProcessingExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0xAB,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0xAB);
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_compare_immediate_as_a_status_only_operation() {
        let mut register_file = thumb_register_file();
        register_file.write_register(1, 1).unwrap();

        let execution_outcome = try_execute_thumb_data_processing_opcode(&mut register_file, 0x2901).unwrap();

        assert_eq!(execution_outcome, Some(ThumbDataProcessingExecutionOutcome::StatusOnly));
        assert_eq!(register_file.read_register(1).unwrap(), 1);
        assert!(!register_file.program_status_register().negative());
        assert!(register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_add_immediate_and_writes_back_to_the_destination_register() {
        let mut register_file = thumb_register_file();
        register_file.write_register(1, 0x7FFF_FFFF).unwrap();

        let execution_outcome = try_execute_thumb_data_processing_opcode(&mut register_file, 0x3102).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbDataProcessingExecutionOutcome::RegisterWrite {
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
    fn rejects_execution_from_arm_state() {
        let mut register_file = ArmRegisterFile::default();

        let error = try_execute_thumb_data_processing_opcode(&mut register_file, 0x21AB).unwrap_err();

        assert_eq!(error.message(), "thumb data-processing opcode execution requires Thumb state");
    }

    fn thumb_register_file() -> ArmRegisterFile {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
    }
}
