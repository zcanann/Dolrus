#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PowerPcPrivilegeLevel {
    User,
    Supervisor,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MachineStateRegister {
    pub privilege_level: PowerPcPrivilegeLevel,
    pub external_interrupt_enabled: bool,
    pub instruction_relocation_enabled: bool,
    pub data_relocation_enabled: bool,
}

impl MachineStateRegister {
    pub const POWERPC_EXTERNAL_INTERRUPT_ENABLE_BIT: u32 = 0x8000;
    pub const POWERPC_DATA_RELOCATION_BIT: u32 = 0x0010;
    pub const POWERPC_INSTRUCTION_RELOCATION_BIT: u32 = 0x0020;
    pub const POWERPC_PROBLEM_STATE_BIT: u32 = 0x4000;

    pub fn new(
        privilege_level: PowerPcPrivilegeLevel,
        instruction_relocation_enabled: bool,
        data_relocation_enabled: bool,
    ) -> Self {
        Self {
            privilege_level,
            external_interrupt_enabled: false,
            instruction_relocation_enabled,
            data_relocation_enabled,
        }
    }

    pub fn new_with_external_interrupt_enabled(
        privilege_level: PowerPcPrivilegeLevel,
        instruction_relocation_enabled: bool,
        data_relocation_enabled: bool,
        external_interrupt_enabled: bool,
    ) -> Self {
        Self {
            privilege_level,
            external_interrupt_enabled,
            instruction_relocation_enabled,
            data_relocation_enabled,
        }
    }

    pub const fn from_powerpc_bits(powerpc_bits: u32) -> Self {
        Self {
            privilege_level: if (powerpc_bits & Self::POWERPC_PROBLEM_STATE_BIT) != 0 {
                PowerPcPrivilegeLevel::User
            } else {
                PowerPcPrivilegeLevel::Supervisor
            },
            external_interrupt_enabled: (powerpc_bits & Self::POWERPC_EXTERNAL_INTERRUPT_ENABLE_BIT) != 0,
            instruction_relocation_enabled: (powerpc_bits & Self::POWERPC_INSTRUCTION_RELOCATION_BIT) != 0,
            data_relocation_enabled: (powerpc_bits & Self::POWERPC_DATA_RELOCATION_BIT) != 0,
        }
    }

    pub const fn to_powerpc_bits(self) -> u32 {
        let privilege_level_bits = match self.privilege_level {
            PowerPcPrivilegeLevel::User => Self::POWERPC_PROBLEM_STATE_BIT,
            PowerPcPrivilegeLevel::Supervisor => 0,
        };
        let external_interrupt_enable_bits = if self.external_interrupt_enabled {
            Self::POWERPC_EXTERNAL_INTERRUPT_ENABLE_BIT
        } else {
            0
        };
        let instruction_relocation_bits = if self.instruction_relocation_enabled {
            Self::POWERPC_INSTRUCTION_RELOCATION_BIT
        } else {
            0
        };
        let data_relocation_bits = if self.data_relocation_enabled { Self::POWERPC_DATA_RELOCATION_BIT } else { 0 };

        privilege_level_bits | external_interrupt_enable_bits | instruction_relocation_bits | data_relocation_bits
    }
}

#[cfg(test)]
mod tests {
    use super::{MachineStateRegister, PowerPcPrivilegeLevel};

    #[test]
    fn stores_minimal_machine_state() {
        let machine_state_register = MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false);

        assert_eq!(machine_state_register.privilege_level, PowerPcPrivilegeLevel::Supervisor);
        assert!(!machine_state_register.external_interrupt_enabled);
        assert!(machine_state_register.instruction_relocation_enabled);
        assert!(!machine_state_register.data_relocation_enabled);
    }

    #[test]
    fn decodes_powerpc_machine_state_bits_into_the_minimal_shared_representation() {
        let machine_state_register = MachineStateRegister::from_powerpc_bits(0xFFFF_C030);

        assert_eq!(machine_state_register.privilege_level, PowerPcPrivilegeLevel::User);
        assert!(machine_state_register.external_interrupt_enabled);
        assert!(machine_state_register.instruction_relocation_enabled);
        assert!(machine_state_register.data_relocation_enabled);
    }

    #[test]
    fn encodes_only_the_currently_modeled_powerpc_machine_state_bits() {
        let machine_state_register = MachineStateRegister::new_with_external_interrupt_enabled(PowerPcPrivilegeLevel::User, true, false, true);

        assert_eq!(machine_state_register.to_powerpc_bits(), 0xC020);
    }
}
