use common_errors::DolrusError;

use crate::{ArmExecutionMode, ArmPrivilegeMode};

const PRIVILEGE_MODE_MASK: u32 = 0x1F;
const THUMB_STATE_MASK: u32 = 1 << 5;
const FIQ_DISABLE_MASK: u32 = 1 << 6;
const IRQ_DISABLE_MASK: u32 = 1 << 7;
const OVERFLOW_MASK: u32 = 1 << 28;
const CARRY_MASK: u32 = 1 << 29;
const ZERO_MASK: u32 = 1 << 30;
const NEGATIVE_MASK: u32 = 1 << 31;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ArmProgramStatusRegister {
    bits: u32,
}

impl ArmProgramStatusRegister {
    #[inline(always)]
    pub const fn from_bits(bits: u32) -> Self {
        Self { bits }
    }

    #[inline(always)]
    pub const fn bits(self) -> u32 {
        self.bits
    }

    pub const fn negative(self) -> bool {
        self.bits & NEGATIVE_MASK != 0
    }

    pub fn set_negative(
        &mut self,
        negative: bool,
    ) {
        set_masked_bit(&mut self.bits, NEGATIVE_MASK, negative);
    }

    pub const fn zero(self) -> bool {
        self.bits & ZERO_MASK != 0
    }

    pub fn set_zero(
        &mut self,
        zero: bool,
    ) {
        set_masked_bit(&mut self.bits, ZERO_MASK, zero);
    }

    pub const fn carry(self) -> bool {
        self.bits & CARRY_MASK != 0
    }

    pub fn set_carry(
        &mut self,
        carry: bool,
    ) {
        set_masked_bit(&mut self.bits, CARRY_MASK, carry);
    }

    pub const fn overflow(self) -> bool {
        self.bits & OVERFLOW_MASK != 0
    }

    pub fn set_overflow(
        &mut self,
        overflow: bool,
    ) {
        set_masked_bit(&mut self.bits, OVERFLOW_MASK, overflow);
    }

    pub const fn irq_disabled(self) -> bool {
        self.bits & IRQ_DISABLE_MASK != 0
    }

    pub fn set_irq_disabled(
        &mut self,
        irq_disabled: bool,
    ) {
        set_masked_bit(&mut self.bits, IRQ_DISABLE_MASK, irq_disabled);
    }

    pub const fn fiq_disabled(self) -> bool {
        self.bits & FIQ_DISABLE_MASK != 0
    }

    pub fn set_fiq_disabled(
        &mut self,
        fiq_disabled: bool,
    ) {
        set_masked_bit(&mut self.bits, FIQ_DISABLE_MASK, fiq_disabled);
    }

    #[inline(always)]
    pub const fn execution_mode(self) -> ArmExecutionMode {
        if self.bits & THUMB_STATE_MASK == 0 {
            ArmExecutionMode::Arm
        } else {
            ArmExecutionMode::Thumb
        }
    }

    #[inline(always)]
    pub fn set_execution_mode(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) {
        set_masked_bit(&mut self.bits, THUMB_STATE_MASK, matches!(execution_mode, ArmExecutionMode::Thumb));
    }

    pub fn try_privilege_mode(self) -> Result<ArmPrivilegeMode, DolrusError> {
        Ok(ArmPrivilegeMode::from_bits((self.bits & PRIVILEGE_MODE_MASK) as u8))
    }

    pub fn set_privilege_mode(
        &mut self,
        privilege_mode: ArmPrivilegeMode,
    ) {
        self.bits = (self.bits & !PRIVILEGE_MODE_MASK) | u32::from(privilege_mode.bits());
    }
}

fn set_masked_bit(
    bits: &mut u32,
    mask: u32,
    enabled: bool,
) {
    if enabled {
        *bits |= mask;
    } else {
        *bits &= !mask;
    }
}

#[cfg(test)]
mod tests {
    use super::ArmProgramStatusRegister;
    use crate::{ArmExecutionMode, ArmPrivilegeMode};

    #[test]
    fn preserves_unmodeled_bits_while_toggling_known_fields() {
        let mut program_status_register = ArmProgramStatusRegister::from_bits(0x0FFF_FF00);

        program_status_register.set_negative(true);
        program_status_register.set_zero(true);
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        program_status_register.set_irq_disabled(true);
        program_status_register.set_fiq_disabled(true);
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        program_status_register.set_privilege_mode(ArmPrivilegeMode::Supervisor);

        assert_eq!(program_status_register.bits(), 0xFFFF_FFF3);
    }

    #[test]
    fn decodes_control_and_flag_fields_from_raw_bits() {
        let program_status_register = ArmProgramStatusRegister::from_bits(0xD000_00F2);

        assert!(program_status_register.negative());
        assert!(program_status_register.zero());
        assert!(!program_status_register.carry());
        assert!(program_status_register.overflow());
        assert!(program_status_register.irq_disabled());
        assert!(program_status_register.fiq_disabled());
        assert_eq!(program_status_register.execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(program_status_register.try_privilege_mode().unwrap(), ArmPrivilegeMode::Irq);
    }

    #[test]
    fn preserves_unrecognized_privilege_mode_bits() {
        let program_status_register = ArmProgramStatusRegister::from_bits(0xE000_0000);

        assert_eq!(program_status_register.try_privilege_mode().unwrap(), ArmPrivilegeMode::Unrecognized(0x00));
    }
}
