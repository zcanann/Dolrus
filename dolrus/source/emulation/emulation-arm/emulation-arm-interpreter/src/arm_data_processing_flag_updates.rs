use emulation_arm_core::ArmProgramStatusRegister;

pub(crate) fn apply_arm_negative_and_zero_flags(
    program_status_register: &mut ArmProgramStatusRegister,
    result_value: u32,
) {
    program_status_register.set_negative(result_value & 0x8000_0000 != 0);
    program_status_register.set_zero(result_value == 0);
}

pub fn apply_arm_logical_flags(
    program_status_register: &mut ArmProgramStatusRegister,
    result_value: u32,
    shifter_carry_out: bool,
) {
    apply_arm_negative_and_zero_flags(program_status_register, result_value);
    program_status_register.set_carry(shifter_carry_out);
}

pub fn apply_arm_addition_flags(
    program_status_register: &mut ArmProgramStatusRegister,
    left_operand: u32,
    right_operand: u32,
    result_value: u32,
) {
    apply_arm_addition_flags_with_carry(program_status_register, left_operand, right_operand, false, result_value);
}

pub fn apply_arm_addition_flags_with_carry(
    program_status_register: &mut ArmProgramStatusRegister,
    left_operand: u32,
    right_operand: u32,
    carry_in: bool,
    result_value: u32,
) {
    let carry_in_value = if carry_in { 1_u32 } else { 0_u32 };

    apply_arm_negative_and_zero_flags(program_status_register, result_value);
    program_status_register.set_carry(u64::from(left_operand) + u64::from(right_operand) + u64::from(carry_in_value) > u64::from(u32::MAX));

    let signed_sum = i64::from(left_operand as i32) + i64::from(right_operand as i32) + i64::from(carry_in_value);
    program_status_register.set_overflow(signed_sum < i64::from(i32::MIN) || signed_sum > i64::from(i32::MAX));
}

pub fn apply_arm_subtraction_flags(
    program_status_register: &mut ArmProgramStatusRegister,
    left_operand: u32,
    right_operand: u32,
    result_value: u32,
) {
    apply_arm_subtraction_flags_with_borrow(program_status_register, left_operand, right_operand, false, result_value);
}

pub fn apply_arm_subtraction_flags_with_borrow(
    program_status_register: &mut ArmProgramStatusRegister,
    left_operand: u32,
    right_operand: u32,
    borrow_in: bool,
    result_value: u32,
) {
    let borrow_in_value = if borrow_in { 1_u32 } else { 0_u32 };

    apply_arm_negative_and_zero_flags(program_status_register, result_value);
    program_status_register.set_carry(u64::from(left_operand) >= u64::from(right_operand) + u64::from(borrow_in_value));

    let signed_difference = i64::from(left_operand as i32) - i64::from(right_operand as i32) - i64::from(borrow_in_value);
    program_status_register.set_overflow(signed_difference < i64::from(i32::MIN) || signed_difference > i64::from(i32::MAX));
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmProgramStatusRegister;

    use super::{
        apply_arm_addition_flags, apply_arm_addition_flags_with_carry, apply_arm_logical_flags, apply_arm_subtraction_flags,
        apply_arm_subtraction_flags_with_borrow,
    };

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

    #[test]
    fn updates_addition_flags_for_carry_instructions_that_wrap() {
        let mut program_status_register = ArmProgramStatusRegister::from_bits(0);

        apply_arm_addition_flags_with_carry(&mut program_status_register, 0xFFFF_FFFF, 0, true, 0);

        assert!(!program_status_register.negative());
        assert!(program_status_register.zero());
        assert!(program_status_register.carry());
        assert!(!program_status_register.overflow());
    }

    #[test]
    fn updates_subtraction_flags_for_borrow_instructions_that_overflow() {
        let mut program_status_register = ArmProgramStatusRegister::from_bits(0);

        apply_arm_subtraction_flags_with_borrow(&mut program_status_register, 0x8000_0000, 0, true, 0x7FFF_FFFF);

        assert!(!program_status_register.negative());
        assert!(!program_status_register.zero());
        assert!(program_status_register.carry());
        assert!(program_status_register.overflow());
    }
}
