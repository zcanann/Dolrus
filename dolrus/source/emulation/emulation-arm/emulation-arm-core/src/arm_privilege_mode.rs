use common_errors::DolrusError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmPrivilegeMode {
    User,
    Fiq,
    Irq,
    Supervisor,
    Abort,
    Undefined,
    System,
}

impl ArmPrivilegeMode {
    pub fn from_bits(raw_mode_bits: u8) -> Result<Self, DolrusError> {
        match raw_mode_bits {
            0x10 => Ok(Self::User),
            0x11 => Ok(Self::Fiq),
            0x12 => Ok(Self::Irq),
            0x13 => Ok(Self::Supervisor),
            0x17 => Ok(Self::Abort),
            0x1B => Ok(Self::Undefined),
            0x1F => Ok(Self::System),
            _ => Err(DolrusError::new(format!("arm privilege mode bits 0x{raw_mode_bits:02X} are invalid"))),
        }
    }

    pub const fn bits(self) -> u8 {
        match self {
            Self::User => 0x10,
            Self::Fiq => 0x11,
            Self::Irq => 0x12,
            Self::Supervisor => 0x13,
            Self::Abort => 0x17,
            Self::Undefined => 0x1B,
            Self::System => 0x1F,
        }
    }

    pub const fn has_saved_program_status_register(self) -> bool {
        !matches!(self, Self::User | Self::System)
    }

    pub(crate) const fn bank_slot_index(self) -> usize {
        match self {
            Self::User | Self::System => 0,
            Self::Fiq => 1,
            Self::Irq => 2,
            Self::Supervisor => 3,
            Self::Abort => 4,
            Self::Undefined => 5,
        }
    }

    pub(crate) const fn uses_fiq_banked_high_registers(self) -> bool {
        matches!(self, Self::Fiq)
    }
}

#[cfg(test)]
mod tests {
    use super::ArmPrivilegeMode;

    #[test]
    fn decodes_all_architectural_mode_bits() {
        assert_eq!(ArmPrivilegeMode::from_bits(0x10).unwrap(), ArmPrivilegeMode::User);
        assert_eq!(ArmPrivilegeMode::from_bits(0x11).unwrap(), ArmPrivilegeMode::Fiq);
        assert_eq!(ArmPrivilegeMode::from_bits(0x12).unwrap(), ArmPrivilegeMode::Irq);
        assert_eq!(ArmPrivilegeMode::from_bits(0x13).unwrap(), ArmPrivilegeMode::Supervisor);
        assert_eq!(ArmPrivilegeMode::from_bits(0x17).unwrap(), ArmPrivilegeMode::Abort);
        assert_eq!(ArmPrivilegeMode::from_bits(0x1B).unwrap(), ArmPrivilegeMode::Undefined);
        assert_eq!(ArmPrivilegeMode::from_bits(0x1F).unwrap(), ArmPrivilegeMode::System);
    }

    #[test]
    fn rejects_invalid_mode_bits() {
        let error = ArmPrivilegeMode::from_bits(0x00).unwrap_err();

        assert_eq!(error.message(), "arm privilege mode bits 0x00 are invalid");
    }

    #[test]
    fn reports_saved_program_status_register_ownership() {
        assert!(!ArmPrivilegeMode::User.has_saved_program_status_register());
        assert!(ArmPrivilegeMode::Fiq.has_saved_program_status_register());
        assert!(ArmPrivilegeMode::Irq.has_saved_program_status_register());
        assert!(ArmPrivilegeMode::Supervisor.has_saved_program_status_register());
        assert!(ArmPrivilegeMode::Abort.has_saved_program_status_register());
        assert!(ArmPrivilegeMode::Undefined.has_saved_program_status_register());
        assert!(!ArmPrivilegeMode::System.has_saved_program_status_register());
    }

    #[test]
    fn maps_modes_to_internal_bank_slots() {
        assert_eq!(ArmPrivilegeMode::User.bank_slot_index(), 0);
        assert_eq!(ArmPrivilegeMode::Fiq.bank_slot_index(), 1);
        assert_eq!(ArmPrivilegeMode::Irq.bank_slot_index(), 2);
        assert_eq!(ArmPrivilegeMode::Supervisor.bank_slot_index(), 3);
        assert_eq!(ArmPrivilegeMode::Abort.bank_slot_index(), 4);
        assert_eq!(ArmPrivilegeMode::Undefined.bank_slot_index(), 5);
        assert_eq!(ArmPrivilegeMode::System.bank_slot_index(), 0);
    }

    #[test]
    fn identifies_fiq_high_register_banking() {
        assert!(!ArmPrivilegeMode::User.uses_fiq_banked_high_registers());
        assert!(ArmPrivilegeMode::Fiq.uses_fiq_banked_high_registers());
        assert!(!ArmPrivilegeMode::Irq.uses_fiq_banked_high_registers());
        assert!(!ArmPrivilegeMode::Supervisor.uses_fiq_banked_high_registers());
        assert!(!ArmPrivilegeMode::Abort.uses_fiq_banked_high_registers());
        assert!(!ArmPrivilegeMode::Undefined.uses_fiq_banked_high_registers());
        assert!(!ArmPrivilegeMode::System.uses_fiq_banked_high_registers());
    }
}
