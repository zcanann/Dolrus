use emulation_arm_core::{ArmCondition, ArmProgramStatusRegister};

pub(crate) const fn decode_arm_opcode_condition(opcode: u32) -> ArmCondition {
    match ((opcode >> 28) & 0x0F) as u8 {
        0x0 => ArmCondition::Equal,
        0x1 => ArmCondition::NotEqual,
        0x2 => ArmCondition::CarrySet,
        0x3 => ArmCondition::CarryClear,
        0x4 => ArmCondition::Minus,
        0x5 => ArmCondition::Plus,
        0x6 => ArmCondition::OverflowSet,
        0x7 => ArmCondition::OverflowClear,
        0x8 => ArmCondition::Higher,
        0x9 => ArmCondition::LowerOrSame,
        0xA => ArmCondition::GreaterOrEqual,
        0xB => ArmCondition::LessThan,
        0xC => ArmCondition::GreaterThan,
        0xD => ArmCondition::LessOrEqual,
        0xE => ArmCondition::Always,
        _ => ArmCondition::Never,
    }
}

pub const fn should_execute_arm_opcode(
    opcode: u32,
    program_status_register: ArmProgramStatusRegister,
) -> bool {
    decode_arm_opcode_condition(opcode).is_met(program_status_register)
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmProgramStatusRegister;

    use super::{decode_arm_opcode_condition, should_execute_arm_opcode};

    #[test]
    fn decodes_condition_bits_from_the_top_opcode_nibble() {
        assert_eq!(decode_arm_opcode_condition(0x0A00_0000).bits(), 0x0);
        assert_eq!(decode_arm_opcode_condition(0x1A00_0000).bits(), 0x1);
        assert_eq!(decode_arm_opcode_condition(0xEA00_0000).bits(), 0xE);
        assert_eq!(decode_arm_opcode_condition(0xFA00_0000).bits(), 0xF);
    }

    #[test]
    fn executes_always_condition_without_flag_checks() {
        let program_status_register = ArmProgramStatusRegister::from_bits(0);

        assert!(should_execute_arm_opcode(0xEA00_0000, program_status_register));
    }

    #[test]
    fn rejects_mismatched_condition_flags() {
        let mut program_status_register = ArmProgramStatusRegister::from_bits(0);
        program_status_register.set_zero(false);

        assert!(!should_execute_arm_opcode(0x0A00_0000, program_status_register));
    }
}
