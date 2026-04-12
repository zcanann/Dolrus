use common_errors::DolrusError;
use emulation_powerpc_core::MachineStateRegister;

use crate::{WiiMachineApploaderPhase, WiiMachineBroadwayBootState};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WiiMachineBroadwayLaunchState {
    machine_state_register: MachineStateRegister,
    general_purpose_registers: [u32; 32],
    link_register: u32,
    program_counter: u32,
}

impl WiiMachineBroadwayLaunchState {
    pub(crate) fn from_boot_state(boot_state: &WiiMachineBroadwayBootState) -> Result<Self, DolrusError> {
        if boot_state.apploader_phase() != WiiMachineApploaderPhase::MainDolReady {
            return Err(DolrusError::new(format!(
                "wii machine broadway launch state requires the main-dol-ready phase but the current phase is {}",
                boot_state.apploader_phase().as_str()
            )));
        }

        let mut general_purpose_registers = [0; 32];
        for register_index in 0..general_purpose_registers.len() {
            general_purpose_registers[register_index] = boot_state.general_purpose_register(register_index)?;
        }

        Ok(Self {
            machine_state_register: boot_state.machine_state_register(),
            general_purpose_registers,
            link_register: boot_state.link_register(),
            program_counter: boot_state.program_counter(),
        })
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
            .ok_or_else(|| DolrusError::new(format!("wii machine broadway launch state register index {register_index} is out of range")))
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
    use emulation_powerpc_core::PowerPcPrivilegeLevel;

    use super::WiiMachineBroadwayLaunchState;
    use crate::{WiiMachineApploaderBootstrapSurface, WiiMachineBroadwayBootState};

    #[test]
    fn captures_the_ready_main_dol_launch_registers() {
        let mut boot_state = WiiMachineBroadwayBootState::new(emulation_powerpc_broadway::BroadwayModel::new());
        let apploader_bootstrap_surface = WiiMachineApploaderBootstrapSurface::new();

        boot_state.begin_apploader_entry(apploader_bootstrap_surface, 0x8123_4560);
        boot_state.set_call_return_value(0x8000_3100);
        boot_state.begin_main_dol(0x8000_3100);
        boot_state.complete_main_dol_staging().unwrap();

        let launch_state = WiiMachineBroadwayLaunchState::from_boot_state(&boot_state).unwrap();

        assert_eq!(launch_state.program_counter(), 0x8000_3100);
        assert_eq!(launch_state.link_register(), 0);
        assert_eq!(launch_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
        assert_eq!(launch_state.general_purpose_register(3).unwrap(), 0x8000_3100);
        assert_eq!(launch_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
        assert_eq!(launch_state.general_purpose_registers().len(), 32);
    }

    #[test]
    fn rejects_capturing_a_launch_state_before_the_main_dol_is_ready() {
        let boot_state = WiiMachineBroadwayBootState::new(emulation_powerpc_broadway::BroadwayModel::new());

        let launch_state_error = WiiMachineBroadwayLaunchState::from_boot_state(&boot_state).unwrap_err();

        assert_eq!(
            launch_state_error.message(),
            "wii machine broadway launch state requires the main-dol-ready phase but the current phase is not-started"
        );
    }

    #[test]
    fn rejects_out_of_range_general_purpose_register_indexes() {
        let mut boot_state = WiiMachineBroadwayBootState::new(emulation_powerpc_broadway::BroadwayModel::new());

        boot_state.begin_apploader_entry(WiiMachineApploaderBootstrapSurface::new(), 0x8123_4560);
        boot_state.set_call_return_value(0x8000_3100);
        boot_state.begin_main_dol(0x8000_3100);
        boot_state.complete_main_dol_staging().unwrap();
        let launch_state = WiiMachineBroadwayLaunchState::from_boot_state(&boot_state).unwrap();

        let read_error = launch_state.general_purpose_register(32).unwrap_err();

        assert_eq!(read_error.message(), "wii machine broadway launch state register index 32 is out of range");
    }
}
