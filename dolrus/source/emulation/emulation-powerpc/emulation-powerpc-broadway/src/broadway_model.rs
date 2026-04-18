use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

pub(crate) const BROADWAY_HID0_REGISTER: u32 = 0x0011_C664;
pub(crate) const BROADWAY_HID1_REGISTER: u32 = 0x8000_0000;
pub(crate) const BROADWAY_HID2_REGISTER: u32 = 0xE000_0000;
pub(crate) const BROADWAY_PROCESSOR_VERSION_REGISTER: u32 = 0x0008_7000;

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
    use emulation_powerpc_core::PowerPcPrivilegeLevel;

    use super::BroadwayModel;

    #[test]
    fn exposes_expected_boot_defaults() {
        let broadway_model = BroadwayModel::new();

        assert!(broadway_model.supports_paired_single);
        assert_eq!(broadway_model.default_machine_state_register.privilege_level, PowerPcPrivilegeLevel::Supervisor);
    }
}
