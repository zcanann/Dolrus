use common_errors::DolrusError;
use emulation_powerpc_core::MachineStateRegister;
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoModel};

use crate::{GameCubeMachineApploaderBootstrapSurface, GameCubeMachineGekkoBootPhase};

const GAMECUBE_MACHINE_APPLOADER_STACK_POINTER: u32 = 0x816F_FFF0;
const GAMECUBE_MACHINE_STACK_POINTER_REGISTER_INDEX: usize = 1;
const GAMECUBE_MACHINE_FIRST_ARGUMENT_REGISTER_INDEX: usize = 3;
const GAMECUBE_MACHINE_SECOND_ARGUMENT_REGISTER_INDEX: usize = 4;
const GAMECUBE_MACHINE_THIRD_ARGUMENT_REGISTER_INDEX: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GameCubeMachineGekkoBootState {
    boot_phase: GameCubeMachineGekkoBootPhase,
    machine_state_register: MachineStateRegister,
    general_purpose_registers: [u32; 32],
    link_register: u32,
    program_counter: u32,
}

impl GameCubeMachineGekkoBootState {
    pub(crate) fn new(cpu_model: GekkoModel) -> Self {
        Self {
            boot_phase: GameCubeMachineGekkoBootPhase::NotStarted,
            machine_state_register: cpu_model.default_machine_state_register,
            general_purpose_registers: [0; 32],
            link_register: 0,
            program_counter: 0,
        }
    }

    pub(crate) fn begin_apploader_entry(
        &mut self,
        apploader_bootstrap_surface: GameCubeMachineApploaderBootstrapSurface,
        entry_point_address: u32,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::Entry;
        self.program_counter = entry_point_address;
        self.link_register = 0;
        self.general_purpose_registers[GAMECUBE_MACHINE_STACK_POINTER_REGISTER_INDEX] = GAMECUBE_MACHINE_APPLOADER_STACK_POINTER;
        self.general_purpose_registers[GAMECUBE_MACHINE_FIRST_ARGUMENT_REGISTER_INDEX] = apploader_bootstrap_surface.init_function_pointer_address();
        self.general_purpose_registers[GAMECUBE_MACHINE_SECOND_ARGUMENT_REGISTER_INDEX] = apploader_bootstrap_surface.main_function_pointer_address();
        self.general_purpose_registers[GAMECUBE_MACHINE_THIRD_ARGUMENT_REGISTER_INDEX] = apploader_bootstrap_surface.close_function_pointer_address();
    }

    pub(crate) fn begin_direct_main_dol(
        &mut self,
        main_dol_entry_point_address: u32,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::BootDol;
        self.general_purpose_registers[3] = main_dol_entry_point_address;
        self.link_register = 0;
        self.program_counter = main_dol_entry_point_address;
    }

    pub(crate) fn complete_main_dol_staging(&mut self) -> Result<(), DolrusError> {
        if self.boot_phase != GameCubeMachineGekkoBootPhase::BootDol {
            return Err(DolrusError::new(format!(
                "gamecube machine gekko boot state can only complete main DOL staging from the boot-dol phase but the current phase is {}",
                self.boot_phase.as_str()
            )));
        }

        self.boot_phase = GameCubeMachineGekkoBootPhase::MainDolReady;
        Ok(())
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn capture_execution_state(
        &mut self,
        execution_state: &GekkoExecutionState,
    ) {
        self.machine_state_register = execution_state.machine_state_register();
        self.general_purpose_registers = *execution_state.general_purpose_registers();
        self.link_register = execution_state.link_register();
        self.program_counter = execution_state.program_counter();
    }

    pub(crate) const fn boot_phase(&self) -> GameCubeMachineGekkoBootPhase {
        self.boot_phase
    }

    pub(crate) const fn machine_state_register(&self) -> MachineStateRegister {
        self.machine_state_register
    }

    pub(crate) const fn link_register(&self) -> u32 {
        self.link_register
    }

    pub(crate) const fn program_counter(&self) -> u32 {
        self.program_counter
    }

    pub(crate) fn general_purpose_register(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.general_purpose_registers
            .get(register_index)
            .copied()
            .ok_or_else(|| DolrusError::new(format!("gamecube machine gekko boot state register index {register_index} is out of range")))
    }
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};
    use emulation_powerpc_gekko::GekkoExecutionState;

    use super::GameCubeMachineGekkoBootState;
    use crate::{GameCubeMachineApploaderBootstrapSurface, GameCubeMachineGekkoBootPhase};

    #[test]
    fn seeds_gekko_registers_for_the_first_apploader_entry_call() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());

        boot_state.begin_apploader_entry(GameCubeMachineApploaderBootstrapSurface::new(), 0x8120_0000);

        assert_eq!(boot_state.boot_phase(), GameCubeMachineGekkoBootPhase::Entry);
        assert_eq!(boot_state.program_counter(), 0x8120_0000);
        assert_eq!(boot_state.link_register(), 0);
        assert_eq!(boot_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0x8000_4000);
        assert_eq!(boot_state.general_purpose_register(4).unwrap(), 0x8000_4004);
        assert_eq!(boot_state.general_purpose_register(5).unwrap(), 0x8000_4008);
        assert_eq!(boot_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
    }

    #[test]
    fn advances_the_boot_state_to_the_direct_main_dol_entry_point() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());

        boot_state.begin_apploader_entry(GameCubeMachineApploaderBootstrapSurface::new(), 0x8120_0000);
        boot_state.begin_direct_main_dol(0x8000_3100);

        assert_eq!(boot_state.boot_phase(), GameCubeMachineGekkoBootPhase::BootDol);
        assert_eq!(boot_state.program_counter(), 0x8000_3100);
        assert_eq!(boot_state.link_register(), 0);
        assert_eq!(boot_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0x8000_3100);
        assert_eq!(boot_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
    }

    #[test]
    fn marks_the_main_dol_as_ready_after_payload_staging_completes() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());

        boot_state.begin_apploader_entry(GameCubeMachineApploaderBootstrapSurface::new(), 0x8120_0000);
        boot_state.begin_direct_main_dol(0x8000_3100);
        boot_state.complete_main_dol_staging().unwrap();

        assert_eq!(boot_state.boot_phase(), GameCubeMachineGekkoBootPhase::MainDolReady);
        assert_eq!(boot_state.program_counter(), 0x8000_3100);
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    }

    #[test]
    fn rejects_completing_main_dol_staging_outside_the_boot_dol_phase() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());

        let phase_error = boot_state.complete_main_dol_staging().unwrap_err();

        assert_eq!(
            phase_error.message(),
            "gamecube machine gekko boot state can only complete main DOL staging from the boot-dol phase but the current phase is not-started"
        );
    }

    #[test]
    fn rejects_out_of_range_general_purpose_register_indexes() {
        let boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());

        let read_error = boot_state.general_purpose_register(32).unwrap_err();

        assert_eq!(read_error.message(), "gamecube machine gekko boot state register index 32 is out of range");
    }

    #[test]
    fn captures_post_boot_execution_state_into_the_boot_snapshot() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());
        let mut execution_state = GekkoExecutionState::new(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true), [0; 32], 0x8123_4567, 0);
        execution_state
            .set_general_purpose_register(3, 0x8000_3100)
            .unwrap();
        execution_state
            .set_general_purpose_register(7, 0x2468_ACE0)
            .unwrap();

        boot_state.capture_execution_state(&execution_state);

        assert_eq!(
            boot_state.machine_state_register(),
            MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true)
        );
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0x8000_3100);
        assert_eq!(boot_state.general_purpose_register(7).unwrap(), 0x2468_ACE0);
        assert_eq!(boot_state.link_register(), 0x8123_4567);
        assert_eq!(boot_state.program_counter(), 0);
    }
}
