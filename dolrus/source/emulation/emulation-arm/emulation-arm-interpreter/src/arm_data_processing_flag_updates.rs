use emulation_arm_core::ArmProgramStatusRegister;

pub fn apply_arm_logical_flags(
    program_status_register: &mut ArmProgramStatusRegister,
    result_value: u32,
    shifter_carry_out: bool,
) {
    program_status_register.set_negative(result_value & 0x8000_0000 != 0);
    program_status_register.set_zero(result_value == 0);
    program_status_register.set_carry(shifter_carry_out);
}

pub fn apply_arm_addition_flags(
    program_status_register: &mut ArmProgramStatusRegister,
    left_operand: u32,
    right_operand: u32,
    result_value: u32,
) {
    program_status_register.set_negative(result_value & 0x8000_0000 != 0);
    program_status_register.set_zero(result_value == 0);
    program_status_register.set_carry(left_operand.overflowing_add(right_operand).1);
    program_status_register.set_overflow(((left_operand ^ result_value) & (right_operand ^ result_value) & 0x8000_0000) != 0);
}

pub fn apply_arm_subtraction_flags(
    program_status_register: &mut ArmProgramStatusRegister,
    left_operand: u32,
    right_operand: u32,
    result_value: u32,
) {
    program_status_register.set_negative(result_value & 0x8000_0000 != 0);
    program_status_register.set_zero(result_value == 0);
    program_status_register.set_carry(left_operand >= right_operand);
    program_status_register.set_overflow(((left_operand ^ right_operand) & (left_operand ^ result_value) & 0x8000_0000) != 0);
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmProgramStatusRegister;

    use super::{apply_arm_addition_flags, apply_arm_logical_flags, apply_arm_subtraction_flags};

    #[test]
    fn updates_logical_flags_from_the_result_and_shifter_carry() {
        let mut program_status_register = ArmProgramStatusRegister::from_bits(0);

        apply_arm_logical_flags(&mut program_status_register, 0x8000_0000, true);

        assert!(program_status_register.negative());
        assert!(!program_status_register.zero());
        assert!(program_status_register.carry());
    }

    #[test]
    fn updates_addition_flags_for_signed_overflow_without_unsigned_carry() {
        let mut program_status_register = ArmProgramStatusRegister::from_bits(0);

        apply_arm_addition_flags(&mut program_status_register, 0x7FFF_FFFF, 1, 0x8000_0000);

        assert!(program_status_register.negative());
        assert!(!program_status_register.zero());
        assert!(!program_status_register.carry());
        assert!(program_status_register.overflow());
    }

    #[test]
    fn updates_subtraction_flags_for_borrow_and_negative_results() {
        let mut program_status_register = ArmProgramStatusRegister::from_bits(0);

        apply_arm_subtraction_flags(&mut program_status_register, 0, 1, 0xFFFF_FFFF);

        assert!(program_status_register.negative());
        assert!(!program_status_register.zero());
        assert!(!program_status_register.carry());
        assert!(!program_status_register.overflow());
    }
}
