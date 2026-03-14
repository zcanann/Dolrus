use common_errors::DolrusError;

use crate::ArmRegisterBank;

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

    pub const fn register_bank(self) -> ArmRegisterBank {
        match self {
            Self::User | Self::System => ArmRegisterBank::None,
            Self::Fiq => ArmRegisterBank::Fiq,
            Self::Irq => ArmRegisterBank::Irq,
            Self::Supervisor => ArmRegisterBank::Supervisor,
            Self::Abort => ArmRegisterBank::Abort,
            Self::Undefined => ArmRegisterBank::Undefined,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ArmPrivilegeMode;
    use crate::ArmRegisterBank;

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
    fn maps_modes_to_register_banks() {
        assert_eq!(ArmPrivilegeMode::User.register_bank(), ArmRegisterBank::None);
        assert_eq!(ArmPrivilegeMode::Fiq.register_bank(), ArmRegisterBank::Fiq);
        assert_eq!(ArmPrivilegeMode::Irq.register_bank(), ArmRegisterBank::Irq);
        assert_eq!(ArmPrivilegeMode::Supervisor.register_bank(), ArmRegisterBank::Supervisor);
        assert_eq!(ArmPrivilegeMode::Abort.register_bank(), ArmRegisterBank::Abort);
        assert_eq!(ArmPrivilegeMode::Undefined.register_bank(), ArmRegisterBank::Undefined);
        assert_eq!(ArmPrivilegeMode::System.register_bank(), ArmRegisterBank::None);
    }
}
