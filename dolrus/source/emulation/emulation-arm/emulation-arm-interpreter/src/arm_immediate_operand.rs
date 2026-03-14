use emulation_arm_core::ArmProgramStatusRegister;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArmImmediateOperand {
    pub value: u32,
    pub carry_out: bool,
}

pub fn decode_arm_immediate_operand(
    rotate_right_bits: u8,
    immediate_value: u8,
    program_status_register: ArmProgramStatusRegister,
) -> ArmImmediateOperand {
    if rotate_right_bits == 0 {
        return ArmImmediateOperand {
            value: u32::from(immediate_value),
            carry_out: program_status_register.carry(),
        };
    }

    let value = u32::from(immediate_value).rotate_right(u32::from(rotate_right_bits));
    ArmImmediateOperand {
        value,
        carry_out: value & 0x8000_0000 != 0,
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmProgramStatusRegister;

    use super::{ArmImmediateOperand, decode_arm_immediate_operand};

    #[test]
    fn preserves_carry_when_immediate_rotation_is_zero() {
        let mut program_status_register = ArmProgramStatusRegister::from_bits(0);
        program_status_register.set_carry(true);

        let operand = decode_arm_immediate_operand(0, 0x7F, program_status_register);

        assert_eq!(operand, ArmImmediateOperand { value: 0x7F, carry_out: true });
    }

    #[test]
    fn derives_carry_from_bit_thirty_one_after_rotation() {
        let operand = decode_arm_immediate_operand(8, 0x80, ArmProgramStatusRegister::from_bits(0));

        assert_eq!(
            operand,
            ArmImmediateOperand {
                value: 0x8000_0000,
                carry_out: true,
            }
        );
    }
}
