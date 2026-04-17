#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PowerPcFixedPointExceptionRegister {
    pub summary_overflow: bool,
    pub overflow: bool,
    pub carry: bool,
    pub byte_count: u8,
}

impl PowerPcFixedPointExceptionRegister {
    pub const POWERPC_FIELD_ZERO_MASK: u32 = 0xF000_0000;
    pub const POWERPC_SUMMARY_OVERFLOW_BIT: u32 = 0x8000_0000;
    pub const POWERPC_OVERFLOW_BIT: u32 = 0x4000_0000;
    pub const POWERPC_CARRY_BIT: u32 = 0x2000_0000;
    pub const POWERPC_BYTE_COUNT_MASK: u32 = 0x0000_007F;

    pub const fn new(
        summary_overflow: bool,
        overflow: bool,
        carry: bool,
        byte_count: u8,
    ) -> Self {
        Self {
            summary_overflow,
            overflow,
            carry,
            byte_count: byte_count & (Self::POWERPC_BYTE_COUNT_MASK as u8),
        }
    }

    pub const fn from_powerpc_bits(powerpc_bits: u32) -> Self {
        Self {
            summary_overflow: (powerpc_bits & Self::POWERPC_SUMMARY_OVERFLOW_BIT) != 0,
            overflow: (powerpc_bits & Self::POWERPC_OVERFLOW_BIT) != 0,
            carry: (powerpc_bits & Self::POWERPC_CARRY_BIT) != 0,
            byte_count: (powerpc_bits & Self::POWERPC_BYTE_COUNT_MASK) as u8,
        }
    }

    pub const fn to_powerpc_bits(self) -> u32 {
        let summary_overflow_bits = if self.summary_overflow { Self::POWERPC_SUMMARY_OVERFLOW_BIT } else { 0 };
        let overflow_bits = if self.overflow { Self::POWERPC_OVERFLOW_BIT } else { 0 };
        let carry_bits = if self.carry { Self::POWERPC_CARRY_BIT } else { 0 };

        summary_overflow_bits | overflow_bits | carry_bits | ((self.byte_count & (Self::POWERPC_BYTE_COUNT_MASK as u8)) as u32)
    }

    pub const fn field_zero_value(self) -> u8 {
        ((self.to_powerpc_bits() & Self::POWERPC_FIELD_ZERO_MASK) >> 28) as u8
    }

    pub const fn with_cleared_field_zero(self) -> Self {
        Self::from_powerpc_bits(self.to_powerpc_bits() & !Self::POWERPC_FIELD_ZERO_MASK)
    }
}

#[cfg(test)]
mod tests {
    use super::PowerPcFixedPointExceptionRegister;

    #[test]
    fn stores_minimal_fixed_point_exception_state() {
        let fixed_point_exception_register = PowerPcFixedPointExceptionRegister::new(true, false, true, 0xA5);

        assert!(fixed_point_exception_register.summary_overflow);
        assert!(!fixed_point_exception_register.overflow);
        assert!(fixed_point_exception_register.carry);
        assert_eq!(fixed_point_exception_register.byte_count, 0x25);
    }

    #[test]
    fn decodes_powerpc_fixed_point_exception_bits_into_the_minimal_shared_representation() {
        let fixed_point_exception_register = PowerPcFixedPointExceptionRegister::from_powerpc_bits(0xE000_0042);

        assert!(fixed_point_exception_register.summary_overflow);
        assert!(fixed_point_exception_register.overflow);
        assert!(fixed_point_exception_register.carry);
        assert_eq!(fixed_point_exception_register.byte_count, 0x42);
    }

    #[test]
    fn encodes_only_the_currently_modeled_powerpc_fixed_point_exception_bits() {
        let fixed_point_exception_register = PowerPcFixedPointExceptionRegister::new(true, true, false, 0x7F);

        assert_eq!(fixed_point_exception_register.to_powerpc_bits(), 0xC000_007F);
    }

    #[test]
    fn exposes_the_current_field_zero_value_for_condition_register_moves() {
        let fixed_point_exception_register = PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12);

        assert_eq!(fixed_point_exception_register.field_zero_value(), 0xA);
    }

    #[test]
    fn clears_only_field_zero_bits_when_requested() {
        let fixed_point_exception_register = PowerPcFixedPointExceptionRegister::new(true, true, true, 0x42);

        assert_eq!(
            fixed_point_exception_register.with_cleared_field_zero(),
            PowerPcFixedPointExceptionRegister::new(false, false, false, 0x42)
        );
    }
}
