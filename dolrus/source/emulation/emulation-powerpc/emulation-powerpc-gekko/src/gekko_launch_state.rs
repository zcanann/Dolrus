use common_errors::DolrusError;
use emulation_powerpc_core::MachineStateRegister;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GekkoLaunchState {
    machine_state_register: MachineStateRegister,
    general_purpose_registers: [u32; 32],
    link_register: u32,
    program_counter: u32,
}

impl GekkoLaunchState {
    pub const fn new(
        machine_state_register: MachineStateRegister,
        general_purpose_registers: [u32; 32],
        link_register: u32,
        program_counter: u32,
    ) -> Self {
        Self {
            machine_state_register,
            general_purpose_registers,
            link_register,
            program_counter,
        }
    }

    pub const fn machine_state_register(&self) -> MachineStateRegister {
        self.machine_state_register
    }

    pub const fn general_purpose_registers(&self) -> &[u32; 32] {
        &self.general_purpose_registers
    }

    pub fn general_purpose_register(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.general_purpose_registers
            .get(register_index)
            .copied()
            .ok_or_else(|| DolrusError::new(format!("gekko launch state register index {register_index} is out of range")))
    }

    pub const fn link_register(&self) -> u32 {
        self.link_register
    }

    pub const fn program_counter(&self) -> u32 {
        self.program_counter
    }
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use super::GekkoLaunchState;

    #[test]
    fn stores_the_ready_to_run_gekko_register_snapshot() {
        let launch_state = GekkoLaunchState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [
                0,
                0x817F_FFE0,
                0,
                0x8000_3100,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            0,
            0x8000_3100,
        );

        assert_eq!(launch_state.program_counter(), 0x8000_3100);
        assert_eq!(launch_state.link_register(), 0);
        assert_eq!(launch_state.general_purpose_register(1).unwrap(), 0x817F_FFE0);
        assert_eq!(launch_state.general_purpose_register(3).unwrap(), 0x8000_3100);
        assert_eq!(launch_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
        assert_eq!(launch_state.general_purpose_registers().len(), 32);
    }

    #[test]
    fn rejects_out_of_range_general_purpose_register_indexes() {
        let launch_state = GekkoLaunchState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );

        let read_error = launch_state.general_purpose_register(32).unwrap_err();

        assert_eq!(read_error.message(), "gekko launch state register index 32 is out of range");
    }
}
