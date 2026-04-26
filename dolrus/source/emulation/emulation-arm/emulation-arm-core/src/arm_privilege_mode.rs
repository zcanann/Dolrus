#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmPrivilegeMode {
    User,
    Fiq,
    Irq,
    Supervisor,
    Abort,
    Undefined,
    System,
    Unrecognized(u8),
}

impl ArmPrivilegeMode {
    pub fn from_bits(raw_mode_bits: u8) -> Self {
        let mode_bits = raw_mode_bits & 0x1F;
        match mode_bits {
            0x10 => Self::User,
            0x11 => Self::Fiq,
            0x12 => Self::Irq,
            0x13 => Self::Supervisor,
            0x17 => Self::Abort,
            0x1B => Self::Undefined,
            0x1F => Self::System,
            _ => Self::Unrecognized(mode_bits),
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
            Self::Unrecognized(raw_mode_bits) => raw_mode_bits & 0x1F,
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
            Self::Unrecognized(_) => 0,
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
        assert_eq!(ArmPrivilegeMode::from_bits(0x10), ArmPrivilegeMode::User);
        assert_eq!(ArmPrivilegeMode::from_bits(0x11), ArmPrivilegeMode::Fiq);
        assert_eq!(ArmPrivilegeMode::from_bits(0x12), ArmPrivilegeMode::Irq);
        assert_eq!(ArmPrivilegeMode::from_bits(0x13), ArmPrivilegeMode::Supervisor);
        assert_eq!(ArmPrivilegeMode::from_bits(0x17), ArmPrivilegeMode::Abort);
        assert_eq!(ArmPrivilegeMode::from_bits(0x1B), ArmPrivilegeMode::Undefined);
        assert_eq!(ArmPrivilegeMode::from_bits(0x1F), ArmPrivilegeMode::System);
    }

    #[test]
    fn preserves_unrecognized_mode_bits() {
        assert_eq!(ArmPrivilegeMode::from_bits(0x00), ArmPrivilegeMode::Unrecognized(0x00));
        assert_eq!(ArmPrivilegeMode::from_bits(0x1C), ArmPrivilegeMode::Unrecognized(0x1C));
        assert_eq!(ArmPrivilegeMode::from_bits(0x3C), ArmPrivilegeMode::Unrecognized(0x1C));

        assert_eq!(ArmPrivilegeMode::Unrecognized(0x3C).bits(), 0x1C);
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
        assert!(ArmPrivilegeMode::Unrecognized(0x1C).has_saved_program_status_register());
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
        assert_eq!(ArmPrivilegeMode::Unrecognized(0x1C).bank_slot_index(), 0);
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
