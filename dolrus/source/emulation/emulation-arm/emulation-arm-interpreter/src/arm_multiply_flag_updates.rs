use emulation_arm_core::ArmProgramStatusRegister;

pub(crate) fn apply_arm_multiply_flags(
    program_status_register: &mut ArmProgramStatusRegister,
    result_value: u32,
) {
    program_status_register.set_negative(result_value & 0x8000_0000 != 0);
    program_status_register.set_zero(result_value == 0);
}

pub(crate) fn apply_arm_long_multiply_flags(
    program_status_register: &mut ArmProgramStatusRegister,
    result_value: u64,
) {
    program_status_register.set_negative(result_value & 0x8000_0000_0000_0000 != 0);
    program_status_register.set_zero(result_value == 0);
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmProgramStatusRegister;

    use super::{apply_arm_long_multiply_flags, apply_arm_multiply_flags};

    #[test]
    fn updates_only_the_negative_and_zero_flags() {
        let mut program_status_register = ArmProgramStatusRegister::from_bits(0);
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);

        apply_arm_multiply_flags(&mut program_status_register, 0x8000_0000);

        assert!(program_status_register.negative());
        assert!(!program_status_register.zero());
        assert!(program_status_register.carry());
        assert!(program_status_register.overflow());
    }

    #[test]
    fn marks_zero_results_without_disturbing_other_status_bits() {
        let mut program_status_register = ArmProgramStatusRegister::from_bits(0);
        program_status_register.set_negative(true);
        program_status_register.set_carry(true);

        apply_arm_multiply_flags(&mut program_status_register, 0);

        assert!(!program_status_register.negative());
        assert!(program_status_register.zero());
        assert!(program_status_register.carry());
    }

    #[test]
    fn updates_long_multiply_flags_from_the_full_64_bit_result() {
        let mut program_status_register = ArmProgramStatusRegister::from_bits(0);
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);

        apply_arm_long_multiply_flags(&mut program_status_register, 0x8000_0000_0000_0000);

        assert!(program_status_register.negative());
        assert!(!program_status_register.zero());
        assert!(program_status_register.carry());
        assert!(program_status_register.overflow());
    }

    #[test]
    fn marks_zero_long_multiply_results_without_disturbing_other_status_bits() {
        let mut program_status_register = ArmProgramStatusRegister::from_bits(0);
        program_status_register.set_negative(true);
        program_status_register.set_carry(true);

        apply_arm_long_multiply_flags(&mut program_status_register, 0);

        assert!(!program_status_register.negative());
        assert!(program_status_register.zero());
        assert!(program_status_register.carry());
    }
}
