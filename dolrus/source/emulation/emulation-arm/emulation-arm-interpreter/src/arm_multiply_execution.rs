use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

use crate::arm_condition_gate::should_execute_arm_opcode;
use crate::arm_multiply_execution_outcome::ArmMultiplyExecutionOutcome;
use crate::arm_multiply_flag_updates::{apply_arm_long_multiply_flags, apply_arm_multiply_flags};
use crate::arm_multiply_opcode::{ArmMultiplyOpcode, decode_arm_multiply_opcode};

pub fn try_execute_arm_multiply_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u32,
) -> Result<Option<ArmMultiplyExecutionOutcome>, DolrusError> {
    let Some(multiply_opcode) = decode_arm_multiply_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Arm {
        return Err(arm_multiply_execution_mode_error());
    }

    if !should_execute_arm_opcode(opcode, register_file.program_status_register()) {
        return Ok(Some(ArmMultiplyExecutionOutcome::ConditionFailed));
    }

    let execution_outcome = match multiply_opcode {
        ArmMultiplyOpcode::Multiply {
            set_condition_flags,
            destination_register_index,
            multiplier_register_index,
            multiplicand_register_index,
        } => execute_arm_multiply(
            register_file,
            destination_register_index,
            multiplier_register_index,
            multiplicand_register_index,
            set_condition_flags,
        )?,
        ArmMultiplyOpcode::MultiplyAccumulate {
            set_condition_flags,
            destination_register_index,
            accumulator_register_index,
            multiplier_register_index,
            multiplicand_register_index,
        } => execute_arm_multiply_accumulate(
            register_file,
            destination_register_index,
            accumulator_register_index,
            multiplier_register_index,
            multiplicand_register_index,
            set_condition_flags,
        )?,
        ArmMultiplyOpcode::UnsignedLongMultiply {
            set_condition_flags,
            high_destination_register_index,
            low_destination_register_index,
            multiplier_register_index,
            multiplicand_register_index,
        } => execute_arm_unsigned_long_multiply(
            register_file,
            high_destination_register_index,
            low_destination_register_index,
            multiplier_register_index,
            multiplicand_register_index,
            set_condition_flags,
        )?,
        ArmMultiplyOpcode::UnsignedLongMultiplyAccumulate {
            set_condition_flags,
            high_destination_register_index,
            low_destination_register_index,
            multiplier_register_index,
            multiplicand_register_index,
        } => execute_arm_unsigned_long_multiply_accumulate(
            register_file,
            high_destination_register_index,
            low_destination_register_index,
            multiplier_register_index,
            multiplicand_register_index,
            set_condition_flags,
        )?,
        ArmMultiplyOpcode::SignedLongMultiply {
            set_condition_flags,
            high_destination_register_index,
            low_destination_register_index,
            multiplier_register_index,
            multiplicand_register_index,
        } => execute_arm_signed_long_multiply(
            register_file,
            high_destination_register_index,
            low_destination_register_index,
            multiplier_register_index,
            multiplicand_register_index,
            set_condition_flags,
        )?,
        ArmMultiplyOpcode::SignedLongMultiplyAccumulate {
            set_condition_flags,
            high_destination_register_index,
            low_destination_register_index,
            multiplier_register_index,
            multiplicand_register_index,
        } => execute_arm_signed_long_multiply_accumulate(
            register_file,
            high_destination_register_index,
            low_destination_register_index,
            multiplier_register_index,
            multiplicand_register_index,
            set_condition_flags,
        )?,
    };

    Ok(Some(execution_outcome))
}

fn execute_arm_multiply(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    multiplier_register_index: usize,
    multiplicand_register_index: usize,
    set_condition_flags: bool,
) -> Result<ArmMultiplyExecutionOutcome, DolrusError> {
    if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        return Ok(ArmMultiplyExecutionOutcome::NoWrite);
    }

    let multiplier_value = register_file.read_register(multiplier_register_index)?;
    let multiplicand_value = register_file.read_register(multiplicand_register_index)?;
    let result_value = multiplicand_value.wrapping_mul(multiplier_value);

    if set_condition_flags {
        let mut updated_program_status_register = register_file.program_status_register();
        apply_arm_multiply_flags(&mut updated_program_status_register, result_value);
        register_file.apply_cpsr(updated_program_status_register)?;
    }

    register_file.write_register(destination_register_index, result_value)?;
    Ok(ArmMultiplyExecutionOutcome::RegisterWrite {
        register_index: destination_register_index,
        value: result_value,
    })
}

fn execute_arm_multiply_accumulate(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    accumulator_register_index: usize,
    multiplier_register_index: usize,
    multiplicand_register_index: usize,
    set_condition_flags: bool,
) -> Result<ArmMultiplyExecutionOutcome, DolrusError> {
    if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        return Ok(ArmMultiplyExecutionOutcome::NoWrite);
    }

    let accumulator_value = register_file.read_register(accumulator_register_index)?;
    let multiplier_value = register_file.read_register(multiplier_register_index)?;
    let multiplicand_value = register_file.read_register(multiplicand_register_index)?;
    let result_value = multiplicand_value
        .wrapping_mul(multiplier_value)
        .wrapping_add(accumulator_value);

    if set_condition_flags {
        let mut updated_program_status_register = register_file.program_status_register();
        apply_arm_multiply_flags(&mut updated_program_status_register, result_value);
        register_file.apply_cpsr(updated_program_status_register)?;
    }

    register_file.write_register(destination_register_index, result_value)?;
    Ok(ArmMultiplyExecutionOutcome::RegisterWrite {
        register_index: destination_register_index,
        value: result_value,
    })
}

fn execute_arm_unsigned_long_multiply(
    register_file: &mut ArmRegisterFile,
    high_destination_register_index: usize,
    low_destination_register_index: usize,
    multiplier_register_index: usize,
    multiplicand_register_index: usize,
    set_condition_flags: bool,
) -> Result<ArmMultiplyExecutionOutcome, DolrusError> {
    let multiplier_value = register_file.read_register(multiplier_register_index)?;
    let multiplicand_value = register_file.read_register(multiplicand_register_index)?;
    let result_value = u64::from(multiplicand_value) * u64::from(multiplier_value);

    finalize_arm_long_multiply_execution(
        register_file,
        high_destination_register_index,
        low_destination_register_index,
        result_value,
        set_condition_flags,
    )
}

fn execute_arm_unsigned_long_multiply_accumulate(
    register_file: &mut ArmRegisterFile,
    high_destination_register_index: usize,
    low_destination_register_index: usize,
    multiplier_register_index: usize,
    multiplicand_register_index: usize,
    set_condition_flags: bool,
) -> Result<ArmMultiplyExecutionOutcome, DolrusError> {
    let accumulator_value = read_arm_register_pair(register_file, high_destination_register_index, low_destination_register_index)?;
    let multiplier_value = register_file.read_register(multiplier_register_index)?;
    let multiplicand_value = register_file.read_register(multiplicand_register_index)?;
    let product_value = u64::from(multiplicand_value) * u64::from(multiplier_value);
    let result_value = accumulator_value.wrapping_add(product_value);

    finalize_arm_long_multiply_execution(
        register_file,
        high_destination_register_index,
        low_destination_register_index,
        result_value,
        set_condition_flags,
    )
}

fn execute_arm_signed_long_multiply(
    register_file: &mut ArmRegisterFile,
    high_destination_register_index: usize,
    low_destination_register_index: usize,
    multiplier_register_index: usize,
    multiplicand_register_index: usize,
    set_condition_flags: bool,
) -> Result<ArmMultiplyExecutionOutcome, DolrusError> {
    let multiplier_value = register_file.read_register(multiplier_register_index)?;
    let multiplicand_value = register_file.read_register(multiplicand_register_index)?;
    let result_value = arm_signed_long_multiply_result(multiplicand_value, multiplier_value);

    finalize_arm_long_multiply_execution(
        register_file,
        high_destination_register_index,
        low_destination_register_index,
        result_value,
        set_condition_flags,
    )
}

fn execute_arm_signed_long_multiply_accumulate(
    register_file: &mut ArmRegisterFile,
    high_destination_register_index: usize,
    low_destination_register_index: usize,
    multiplier_register_index: usize,
    multiplicand_register_index: usize,
    set_condition_flags: bool,
) -> Result<ArmMultiplyExecutionOutcome, DolrusError> {
    let accumulator_value = read_arm_register_pair(register_file, high_destination_register_index, low_destination_register_index)?;
    let multiplier_value = register_file.read_register(multiplier_register_index)?;
    let multiplicand_value = register_file.read_register(multiplicand_register_index)?;
    let product_value = arm_signed_long_multiply_result(multiplicand_value, multiplier_value);
    let result_value = accumulator_value.wrapping_add(product_value);

    finalize_arm_long_multiply_execution(
        register_file,
        high_destination_register_index,
        low_destination_register_index,
        result_value,
        set_condition_flags,
    )
}

fn finalize_arm_long_multiply_execution(
    register_file: &mut ArmRegisterFile,
    high_destination_register_index: usize,
    low_destination_register_index: usize,
    result_value: u64,
    set_condition_flags: bool,
) -> Result<ArmMultiplyExecutionOutcome, DolrusError> {
    if high_destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX || low_destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        return Ok(ArmMultiplyExecutionOutcome::NoWrite);
    }

    if set_condition_flags {
        let mut updated_program_status_register = register_file.program_status_register();
        apply_arm_long_multiply_flags(&mut updated_program_status_register, result_value);
        register_file.apply_cpsr(updated_program_status_register)?;
    }

    let low_result_value = result_value as u32;
    let high_result_value = (result_value >> 32) as u32;
    register_file.write_register(low_destination_register_index, low_result_value)?;
    register_file.write_register(high_destination_register_index, high_result_value)?;

    Ok(ArmMultiplyExecutionOutcome::RegisterPairWrite {
        low_register_index: low_destination_register_index,
        low_value: low_result_value,
        high_register_index: high_destination_register_index,
        high_value: high_result_value,
    })
}

fn read_arm_register_pair(
    register_file: &ArmRegisterFile,
    high_register_index: usize,
    low_register_index: usize,
) -> Result<u64, DolrusError> {
    let low_value = u64::from(register_file.read_register(low_register_index)?);
    let high_value = u64::from(register_file.read_register(high_register_index)?);

    Ok((high_value << 32) | low_value)
}

fn arm_signed_long_multiply_result(
    multiplicand_value: u32,
    multiplier_value: u32,
) -> u64 {
    let multiplicand_value = i64::from(multiplicand_value as i32);
    let multiplier_value = i64::from(multiplier_value as i32);

    multiplicand_value.wrapping_mul(multiplier_value) as u64
}

fn arm_multiply_execution_mode_error() -> DolrusError {
    DolrusError::new("arm multiply opcode execution requires ARM state")
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::try_execute_arm_multiply_opcode;
    use crate::ArmMultiplyExecutionOutcome;

    #[test]
    fn ignores_non_matching_opcodes() {
        let mut register_file = ArmRegisterFile::default();

        let execution_outcome = try_execute_arm_multiply_opcode(&mut register_file, 0xE3A0_0001).unwrap();

        assert_eq!(execution_outcome, None);
    }

    #[test]
    fn reports_condition_failures_without_mutating_state() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(1, 0x1234_5678).unwrap();
        register_file.write_register(2, 3).unwrap();
        register_file.write_register(3, 4).unwrap();

        let execution_outcome = try_execute_arm_multiply_opcode(&mut register_file, 0x0001_0392).unwrap();

        assert_eq!(execution_outcome, Some(ArmMultiplyExecutionOutcome::ConditionFailed));
        assert_eq!(register_file.read_register(1).unwrap(), 0x1234_5678);
    }

    #[test]
    fn executes_muls_and_updates_only_negative_and_zero_flags() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(2, 0x4000_0000).unwrap();
        register_file.write_register(3, 2).unwrap();

        let execution_outcome = try_execute_arm_multiply_opcode(&mut register_file, 0xE011_0392).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmMultiplyExecutionOutcome::RegisterWrite {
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
    fn executes_mla_with_wrapping_accumulation() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0xFFFF_FFFF).unwrap();
        register_file.write_register(3, 2).unwrap();
        register_file.write_register(5, 3).unwrap();

        let execution_outcome = try_execute_arm_multiply_opcode(&mut register_file, 0xE024_5392).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmMultiplyExecutionOutcome::RegisterWrite { register_index: 4, value: 1 })
        );
        assert_eq!(register_file.read_register(4).unwrap(), 1);
    }

    #[test]
    fn executes_umulls_and_updates_flags_from_the_full_64_bit_result() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(2, 0x4000_0000).unwrap();
        register_file.write_register(3, 8).unwrap();

        let execution_outcome = try_execute_arm_multiply_opcode(&mut register_file, 0xE091_4392).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmMultiplyExecutionOutcome::RegisterPairWrite {
                low_register_index: 4,
                low_value: 0,
                high_register_index: 1,
                high_value: 2,
            })
        );
        assert_eq!(register_file.read_register(4).unwrap(), 0);
        assert_eq!(register_file.read_register(1).unwrap(), 2);
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_umlal_with_wrapping_64_bit_accumulation() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(4, 0xFFFF_FFFE).unwrap();
        register_file.write_register(5, 0xFFFF_FFFF).unwrap();
        register_file.write_register(2, 2).unwrap();
        register_file.write_register(3, 3).unwrap();

        let execution_outcome = try_execute_arm_multiply_opcode(&mut register_file, 0xE0A5_4392).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmMultiplyExecutionOutcome::RegisterPairWrite {
                low_register_index: 4,
                low_value: 4,
                high_register_index: 5,
                high_value: 0,
            })
        );
        assert_eq!(register_file.read_register(4).unwrap(), 4);
        assert_eq!(register_file.read_register(5).unwrap(), 0);
    }

    #[test]
    fn executes_smulls_with_signed_operands() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x8000_0000).unwrap();
        register_file.write_register(3, 2).unwrap();

        let execution_outcome = try_execute_arm_multiply_opcode(&mut register_file, 0xE0D1_4392).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmMultiplyExecutionOutcome::RegisterPairWrite {
                low_register_index: 4,
                low_value: 0,
                high_register_index: 1,
                high_value: 0xFFFF_FFFF,
            })
        );
        assert_eq!(register_file.read_register(4).unwrap(), 0);
        assert_eq!(register_file.read_register(1).unwrap(), 0xFFFF_FFFF);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
    }

    #[test]
    fn executes_smlal_with_signed_product_and_existing_accumulator() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(4, 3).unwrap();
        register_file.write_register(5, 0).unwrap();
        register_file.write_register(2, 0xFFFF_FFFF).unwrap();
        register_file.write_register(3, 2).unwrap();

        let execution_outcome = try_execute_arm_multiply_opcode(&mut register_file, 0xE0E5_4392).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmMultiplyExecutionOutcome::RegisterPairWrite {
                low_register_index: 4,
                low_value: 1,
                high_register_index: 5,
                high_value: 0,
            })
        );
        assert_eq!(register_file.read_register(4).unwrap(), 1);
        assert_eq!(register_file.read_register(5).unwrap(), 0);
    }

    #[test]
    fn uses_the_program_counter_value_directly_as_a_source_operand() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();
        register_file.write_register(3, 2).unwrap();

        let execution_outcome = try_execute_arm_multiply_opcode(&mut register_file, 0xE001_039F).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmMultiplyExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0x1000_0010,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x1000_0010);
    }

    #[test]
    fn uses_the_program_counter_value_directly_as_a_long_multiply_source_operand() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();
        register_file.write_register(2, 2).unwrap();

        let execution_outcome = try_execute_arm_multiply_opcode(&mut register_file, 0xE081_4F92).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ArmMultiplyExecutionOutcome::RegisterPairWrite {
                low_register_index: 4,
                low_value: 0x1000_0010,
                high_register_index: 1,
                high_value: 0,
            })
        );
        assert_eq!(register_file.read_register(4).unwrap(), 0x1000_0010);
        assert_eq!(register_file.read_register(1).unwrap(), 0);
    }

    #[test]
    fn suppresses_destination_program_counter_writes_like_mgba() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();
        register_file.write_register(2, 7).unwrap();
        register_file.write_register(3, 9).unwrap();

        let execution_outcome = try_execute_arm_multiply_opcode(&mut register_file, 0xE01F_0392).unwrap();

        assert_eq!(execution_outcome, Some(ArmMultiplyExecutionOutcome::NoWrite));
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0008
        );
        assert!(register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
    }

    #[test]
    fn suppresses_long_multiply_program_counter_writes_like_mgba() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_zero(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(2, 7).unwrap();
        register_file.write_register(3, 9).unwrap();
        register_file.write_register(4, 0x1234_5678).unwrap();

        let execution_outcome = try_execute_arm_multiply_opcode(&mut register_file, 0xE08F_4392).unwrap();

        assert_eq!(execution_outcome, Some(ArmMultiplyExecutionOutcome::NoWrite));
        assert_eq!(register_file.read_register(4).unwrap(), 0x1234_5678);
        assert!(register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().negative());
    }

    #[test]
    fn rejects_execution_from_thumb_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();

        let error = try_execute_arm_multiply_opcode(&mut register_file, 0xE001_0392).unwrap_err();

        assert_eq!(error.message(), "arm multiply opcode execution requires ARM state");
    }
}
