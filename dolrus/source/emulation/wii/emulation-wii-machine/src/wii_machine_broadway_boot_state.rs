use common_errors::DolrusError;
use emulation_powerpc_broadway::BroadwayModel;
use emulation_powerpc_core::MachineStateRegister;

use crate::WiiMachineApploaderBootstrapSurface;

const WII_MACHINE_APPLOADER_STACK_POINTER: u32 = 0x816F_FFF0;
const WII_MACHINE_STACK_POINTER_REGISTER_INDEX: usize = 1;
const WII_MACHINE_APPLOADER_INIT_POINTER_REGISTER_INDEX: usize = 3;
const WII_MACHINE_APPLOADER_MAIN_POINTER_REGISTER_INDEX: usize = 4;
const WII_MACHINE_APPLOADER_CLOSE_POINTER_REGISTER_INDEX: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WiiMachineBroadwayBootState {
    cpu_model: BroadwayModel,
    machine_state_register: MachineStateRegister,
    general_purpose_registers: [u32; 32],
    link_register: u32,
    program_counter: u32,
}

impl WiiMachineBroadwayBootState {
    pub fn new(cpu_model: BroadwayModel) -> Self {
        Self {
            machine_state_register: cpu_model.default_machine_state_register,
            cpu_model,
            general_purpose_registers: [0; 32],
            link_register: 0,
            program_counter: 0,
        }
    }

    pub(crate) fn begin_apploader_entry(
        &mut self,
        apploader_bootstrap_surface: WiiMachineApploaderBootstrapSurface,
        entry_point_address: u32,
    ) {
        self.program_counter = entry_point_address;
        self.link_register = 0;
        self.general_purpose_registers[WII_MACHINE_STACK_POINTER_REGISTER_INDEX] = WII_MACHINE_APPLOADER_STACK_POINTER;
        self.general_purpose_registers[WII_MACHINE_APPLOADER_INIT_POINTER_REGISTER_INDEX] = apploader_bootstrap_surface.init_function_pointer_address();
        self.general_purpose_registers[WII_MACHINE_APPLOADER_MAIN_POINTER_REGISTER_INDEX] = apploader_bootstrap_surface.main_function_pointer_address();
        self.general_purpose_registers[WII_MACHINE_APPLOADER_CLOSE_POINTER_REGISTER_INDEX] = apploader_bootstrap_surface.close_function_pointer_address();
    }

    pub const fn cpu_model(&self) -> BroadwayModel {
        self.cpu_model
    }

    pub const fn machine_state_register(&self) -> MachineStateRegister {
        self.machine_state_register
    }

    pub const fn link_register(&self) -> u32 {
        self.link_register
    }

    pub const fn program_counter(&self) -> u32 {
        self.program_counter
    }

    pub fn general_purpose_register(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.general_purpose_registers
            .get(register_index)
            .copied()
            .ok_or_else(|| DolrusError::new(format!("wii machine broadway boot state register index {register_index} is out of range")))
    }
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::PowerPcPrivilegeLevel;

    use super::WiiMachineBroadwayBootState;
    use crate::WiiMachineApploaderBootstrapSurface;

    #[test]
    fn seeds_broadway_registers_for_the_first_apploader_entry_call() {
        let mut boot_state = WiiMachineBroadwayBootState::new(emulation_powerpc_broadway::BroadwayModel::new());

        boot_state.begin_apploader_entry(WiiMachineApploaderBootstrapSurface::new(), 0x8123_4560);

        assert_eq!(boot_state.program_counter(), 0x8123_4560);
        assert_eq!(boot_state.link_register(), 0);
        assert_eq!(boot_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0x8000_4000);
        assert_eq!(boot_state.general_purpose_register(4).unwrap(), 0x8000_4004);
        assert_eq!(boot_state.general_purpose_register(5).unwrap(), 0x8000_4008);
        assert_eq!(boot_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
    }

    #[test]
    fn rejects_out_of_range_general_purpose_register_indexes() {
        let boot_state = WiiMachineBroadwayBootState::new(emulation_powerpc_broadway::BroadwayModel::new());

        let read_error = boot_state.general_purpose_register(32).unwrap_err();

        assert_eq!(read_error.message(), "wii machine broadway boot state register index 32 is out of range");
    }
}
