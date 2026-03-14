use common_errors::DolrusError;

use crate::ArmProgramStatusRegister;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmCondition {
    Equal,
    NotEqual,
    CarrySet,
    CarryClear,
    Minus,
    Plus,
    OverflowSet,
    OverflowClear,
    Higher,
    LowerOrSame,
    GreaterOrEqual,
    LessThan,
    GreaterThan,
    LessOrEqual,
    Always,
    Never,
}

impl ArmCondition {
    pub fn from_bits(raw_condition_bits: u8) -> Result<Self, DolrusError> {
        match raw_condition_bits {
            0x0 => Ok(Self::Equal),
            0x1 => Ok(Self::NotEqual),
            0x2 => Ok(Self::CarrySet),
            0x3 => Ok(Self::CarryClear),
            0x4 => Ok(Self::Minus),
            0x5 => Ok(Self::Plus),
            0x6 => Ok(Self::OverflowSet),
            0x7 => Ok(Self::OverflowClear),
            0x8 => Ok(Self::Higher),
            0x9 => Ok(Self::LowerOrSame),
            0xA => Ok(Self::GreaterOrEqual),
            0xB => Ok(Self::LessThan),
            0xC => Ok(Self::GreaterThan),
            0xD => Ok(Self::LessOrEqual),
            0xE => Ok(Self::Always),
            0xF => Ok(Self::Never),
            _ => Err(DolrusError::new(format!("arm condition bits 0x{raw_condition_bits:02X} are invalid"))),
        }
    }

    pub const fn bits(self) -> u8 {
        match self {
            Self::Equal => 0x0,
            Self::NotEqual => 0x1,
            Self::CarrySet => 0x2,
            Self::CarryClear => 0x3,
            Self::Minus => 0x4,
            Self::Plus => 0x5,
            Self::OverflowSet => 0x6,
            Self::OverflowClear => 0x7,
            Self::Higher => 0x8,
            Self::LowerOrSame => 0x9,
            Self::GreaterOrEqual => 0xA,
            Self::LessThan => 0xB,
            Self::GreaterThan => 0xC,
            Self::LessOrEqual => 0xD,
            Self::Always => 0xE,
            Self::Never => 0xF,
        }
    }

    pub const fn is_met(
        self,
        program_status_register: ArmProgramStatusRegister,
    ) -> bool {
        match self {
            Self::Equal => program_status_register.zero(),
            Self::NotEqual => !program_status_register.zero(),
            Self::CarrySet => program_status_register.carry(),
            Self::CarryClear => !program_status_register.carry(),
            Self::Minus => program_status_register.negative(),
            Self::Plus => !program_status_register.negative(),
            Self::OverflowSet => program_status_register.overflow(),
            Self::OverflowClear => !program_status_register.overflow(),
            Self::Higher => program_status_register.carry() && !program_status_register.zero(),
            Self::LowerOrSame => !program_status_register.carry() || program_status_register.zero(),
            Self::GreaterOrEqual => program_status_register.negative() == program_status_register.overflow(),
            Self::LessThan => program_status_register.negative() != program_status_register.overflow(),
            Self::GreaterThan => !program_status_register.zero() && program_status_register.negative() == program_status_register.overflow(),
            Self::LessOrEqual => program_status_register.zero() || program_status_register.negative() != program_status_register.overflow(),
            Self::Always => true,
            Self::Never => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ArmCondition;
    use crate::ArmProgramStatusRegister;

    const MGBA_CONDITION_LUT: [u16; 16] = [
        0xF0F0, 0x0F0F, 0xCCCC, 0x3333, 0xFF00, 0x00FF, 0xAAAA, 0x5555, 0x0C0C, 0xF3F3, 0xAA55, 0x55AA, 0x0A05, 0xF5FA, 0xFFFF, 0x0000,
    ];

    #[test]
    fn rejects_invalid_condition_bits() {
        let error = ArmCondition::from_bits(0x10).unwrap_err();

        assert_eq!(error.message(), "arm condition bits 0x10 are invalid");
    }

    #[test]
    fn matches_mgba_condition_lut_for_all_flag_combinations() {
        for raw_condition_bits in 0_u8..=0x0F {
            let condition = ArmCondition::from_bits(raw_condition_bits).unwrap();

            for flag_index in 0_u8..=0x0F {
                let program_status_register = ArmProgramStatusRegister::from_bits(u32::from(flag_index) << 28);
                let expected = MGBA_CONDITION_LUT[usize::from(raw_condition_bits)] & (1 << flag_index) != 0;

                assert_eq!(
                    condition.is_met(program_status_register),
                    expected,
                    "condition 0x{raw_condition_bits:X} mismatched for flag index 0x{flag_index:X}"
                );
            }
        }
    }
}
