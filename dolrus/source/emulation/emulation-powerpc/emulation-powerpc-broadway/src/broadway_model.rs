use emulation_powerpc_core::machine_state_register::{MachineStateRegister, PowerPcPrivilegeLevel};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BroadwayModel {
    pub default_machine_state_register: MachineStateRegister,
    pub supports_paired_single: bool,
}

impl BroadwayModel {
    pub fn new() -> Self {
        Self {
            default_machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            supports_paired_single: true,
        }
    }
}

impl Default for BroadwayModel {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::machine_state_register::PowerPcPrivilegeLevel;

    use super::BroadwayModel;

    #[test]
    fn exposes_expected_boot_defaults() {
        let broadway_model = BroadwayModel::new();

        assert!(broadway_model.supports_paired_single);
        assert_eq!(broadway_model.default_machine_state_register.privilege_level, PowerPcPrivilegeLevel::Supervisor);
    }
}
