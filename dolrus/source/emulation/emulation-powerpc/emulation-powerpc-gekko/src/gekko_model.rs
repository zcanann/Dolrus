use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

pub(crate) const GEKKO_HID0_REGISTER: u32 = 0x0011_C464;
pub(crate) const GEKKO_HID1_REGISTER: u32 = 0x8000_0000;
pub(crate) const GEKKO_HID2_REGISTER: u32 = 0xE000_0000;
pub(crate) const GEKKO_PROCESSOR_VERSION_REGISTER: u32 = 0x0008_3214;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GekkoModel {
    pub default_machine_state_register: MachineStateRegister,
    pub cache_line_bytes: u16,
}

impl GekkoModel {
    pub fn new() -> Self {
        Self {
            default_machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            cache_line_bytes: 32,
        }
    }
}

impl Default for GekkoModel {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::PowerPcPrivilegeLevel;

    use super::GekkoModel;

    #[test]
    fn exposes_expected_boot_defaults() {
        let gekko_model = GekkoModel::new();

        assert_eq!(gekko_model.cache_line_bytes, 32);
        assert_eq!(gekko_model.default_machine_state_register.privilege_level, PowerPcPrivilegeLevel::Supervisor);
    }
}
