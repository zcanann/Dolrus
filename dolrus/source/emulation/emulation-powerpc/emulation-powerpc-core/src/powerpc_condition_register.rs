use common_errors::DolrusError;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PowerPcConditionRegister(u32);

impl PowerPcConditionRegister {
    pub const fn new() -> Self {
        Self(0)
    }

    pub const fn value(&self) -> u32 {
        self.0
    }

    pub fn set_value(
        &mut self,
        condition_register: u32,
    ) {
        self.0 = condition_register;
    }

    pub fn bit(
        &self,
        bit_index: usize,
    ) -> Result<bool, DolrusError> {
        if bit_index >= 32 {
            return Err(DolrusError::new(format!("powerpc condition register bit index {bit_index} is out of range")));
        }

        Ok(((self.0 >> (31 - bit_index)) & 1) != 0)
    }

    pub fn set_bit(
        &mut self,
        bit_index: usize,
        bit_value: bool,
    ) -> Result<(), DolrusError> {
        if bit_index >= 32 {
            return Err(DolrusError::new(format!("powerpc condition register bit index {bit_index} is out of range")));
        }

        let bit_mask = 1u32 << (31 - bit_index);
        if bit_value {
            self.0 |= bit_mask;
        } else {
            self.0 &= !bit_mask;
        }

        Ok(())
    }

    pub fn field(
        &self,
        field_index: usize,
    ) -> Result<u8, DolrusError> {
        if field_index >= 8 {
            return Err(DolrusError::new(format!(
                "powerpc condition register field index {field_index} is out of range"
            )));
        }

        let shift = 28 - (field_index * 4);
        Ok(((self.0 >> shift) & 0xF) as u8)
    }

    pub fn set_field(
        &mut self,
        field_index: usize,
        field_value: u8,
    ) -> Result<(), DolrusError> {
        if field_index >= 8 {
            return Err(DolrusError::new(format!(
                "powerpc condition register field index {field_index} is out of range"
            )));
        }

        let shift = 28 - (field_index * 4);
        self.0 = (self.0 & !(0xFu32 << shift)) | ((u32::from(field_value) & 0xF) << shift);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::PowerPcConditionRegister;

    #[test]
    fn reads_and_writes_condition_register_bits_and_fields() {
        let mut condition_register = PowerPcConditionRegister::new();

        condition_register.set_value(0x4000_0000);
        condition_register.set_bit(2, true).unwrap();
        condition_register.set_field(4, 0x2).unwrap();

        assert_eq!(condition_register.value(), 0x6000_2000);
        assert_eq!(condition_register.field(0).unwrap(), 0x6);
        assert_eq!(condition_register.field(4).unwrap(), 0x2);
        assert!(condition_register.bit(1).unwrap());
        assert!(condition_register.bit(18).unwrap());
        assert!(condition_register.bit(2).unwrap());
    }

    #[test]
    fn rejects_out_of_range_indexes() {
        let mut condition_register = PowerPcConditionRegister::new();

        let bit_error = condition_register.bit(32).unwrap_err();
        let field_error = condition_register.set_field(8, 0xF).unwrap_err();

        assert_eq!(bit_error.message(), "powerpc condition register bit index 32 is out of range");
        assert_eq!(field_error.message(), "powerpc condition register field index 8 is out of range");
    }
}
