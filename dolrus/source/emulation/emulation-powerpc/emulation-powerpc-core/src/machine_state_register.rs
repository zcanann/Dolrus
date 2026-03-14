#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PowerPcPrivilegeLevel {
    User,
    Supervisor,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MachineStateRegister {
    pub privilege_level: PowerPcPrivilegeLevel,
    pub instruction_relocation_enabled: bool,
    pub data_relocation_enabled: bool,
}

impl MachineStateRegister {
    pub fn new(
        privilege_level: PowerPcPrivilegeLevel,
        instruction_relocation_enabled: bool,
        data_relocation_enabled: bool,
    ) -> Self {
        Self {
            privilege_level,
            instruction_relocation_enabled,
            data_relocation_enabled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MachineStateRegister, PowerPcPrivilegeLevel};

    #[test]
    fn stores_minimal_machine_state() {
        let machine_state_register = MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false);

        assert_eq!(machine_state_register.privilege_level, PowerPcPrivilegeLevel::Supervisor);
        assert!(machine_state_register.instruction_relocation_enabled);
        assert!(!machine_state_register.data_relocation_enabled);
    }
}
