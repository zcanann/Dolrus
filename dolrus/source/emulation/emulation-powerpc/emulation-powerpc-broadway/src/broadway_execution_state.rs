use common_errors::DolrusError;
use emulation_powerpc_core::MachineStateRegister;

use crate::BroadwayLaunchState;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BroadwayExecutionState {
    machine_state_register: MachineStateRegister,
    general_purpose_registers: [u32; 32],
    count_register: u32,
    link_register: u32,
    program_counter: u32,
}

impl BroadwayExecutionState {
    pub const fn new(
        machine_state_register: MachineStateRegister,
        general_purpose_registers: [u32; 32],
        link_register: u32,
        program_counter: u32,
    ) -> Self {
        Self {
            machine_state_register,
            general_purpose_registers,
            count_register: 0,
            link_register,
            program_counter,
        }
    }

    pub const fn machine_state_register(&self) -> MachineStateRegister {
        self.machine_state_register
    }

    pub fn set_machine_state_register(
        &mut self,
        machine_state_register: MachineStateRegister,
    ) {
        self.machine_state_register = machine_state_register;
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
            .ok_or_else(|| DolrusError::new(format!("broadway execution state register index {register_index} is out of range")))
    }

    pub fn set_general_purpose_register(
        &mut self,
        register_index: usize,
        register_value: u32,
    ) -> Result<(), DolrusError> {
        let register = self
            .general_purpose_registers
            .get_mut(register_index)
            .ok_or_else(|| DolrusError::new(format!("broadway execution state register index {register_index} is out of range")))?;
        *register = register_value;
        Ok(())
    }

    pub const fn link_register(&self) -> u32 {
        self.link_register
    }

    pub const fn count_register(&self) -> u32 {
        self.count_register
    }

    pub fn set_count_register(
        &mut self,
        count_register: u32,
    ) {
        self.count_register = count_register;
    }

    pub fn set_link_register(
        &mut self,
        link_register: u32,
    ) {
        self.link_register = link_register;
    }

    pub const fn program_counter(&self) -> u32 {
        self.program_counter
    }

    pub fn set_program_counter(
        &mut self,
        program_counter: u32,
    ) {
        self.program_counter = program_counter;
    }
}

impl From<BroadwayLaunchState> for BroadwayExecutionState {
    fn from(launch_state: BroadwayLaunchState) -> Self {
        Self::new(
            launch_state.machine_state_register(),
            *launch_state.general_purpose_registers(),
            launch_state.link_register(),
            launch_state.program_counter(),
        )
    }
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use crate::BroadwayLaunchState;

    use super::BroadwayExecutionState;

    #[test]
    fn builds_execution_state_from_a_ready_to_run_launch_snapshot() {
        let execution_state = BroadwayExecutionState::from(BroadwayLaunchState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [
                0,
                0x816F_FFF0,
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
        ));

        assert_eq!(execution_state.program_counter(), 0x8000_3100);
        assert_eq!(execution_state.link_register(), 0);
        assert_eq!(execution_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
        assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8000_3100);
        assert_eq!(execution_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
    }

    #[test]
    fn allows_mutating_the_broadway_execution_state() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );

        execution_state.set_machine_state_register(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true));
        execution_state
            .set_general_purpose_register(3, 0x8000_3200)
            .unwrap();
        execution_state.set_count_register(0x8123_4567);
        execution_state.set_link_register(0x9000_0000);
        execution_state.set_program_counter(0x8000_3200);

        assert_eq!(
            execution_state.machine_state_register(),
            MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true)
        );
        assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8000_3200);
        assert_eq!(execution_state.count_register(), 0x8123_4567);
        assert_eq!(execution_state.link_register(), 0x9000_0000);
        assert_eq!(execution_state.program_counter(), 0x8000_3200);
        assert_eq!(execution_state.general_purpose_registers().len(), 32);
    }

    #[test]
    fn rejects_out_of_range_general_purpose_register_indexes() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );

        let read_error = execution_state.general_purpose_register(32).unwrap_err();
        let write_error = execution_state
            .set_general_purpose_register(32, 0x1234_5678)
            .unwrap_err();

        assert_eq!(read_error.message(), "broadway execution state register index 32 is out of range");
        assert_eq!(write_error.message(), "broadway execution state register index 32 is out of range");
    }
}
