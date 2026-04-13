use common_errors::DolrusError;
use emulation_powerpc_core::MachineStateRegister;
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoModel};

use crate::{GameCubeMachineApploaderBootstrapSurface, GameCubeMachineApploaderEntryFunctionTable, GameCubeMachineGekkoBootPhase};

const GAMECUBE_MACHINE_APPLOADER_STACK_POINTER: u32 = 0x816F_FFF0;
const GAMECUBE_MACHINE_STACK_POINTER_REGISTER_INDEX: usize = 1;
const GAMECUBE_MACHINE_RETURN_VALUE_REGISTER_INDEX: usize = 3;
const GAMECUBE_MACHINE_FIRST_ARGUMENT_REGISTER_INDEX: usize = 3;
const GAMECUBE_MACHINE_SECOND_ARGUMENT_REGISTER_INDEX: usize = 4;
const GAMECUBE_MACHINE_THIRD_ARGUMENT_REGISTER_INDEX: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GameCubeMachineGekkoBootState {
    boot_phase: GameCubeMachineGekkoBootPhase,
    machine_state_register: MachineStateRegister,
    general_purpose_registers: [u32; 32],
    call_return_value_is_available: bool,
    link_register: u32,
    program_counter: u32,
}

impl GameCubeMachineGekkoBootState {
    pub(crate) fn new(cpu_model: GekkoModel) -> Self {
        Self {
            boot_phase: GameCubeMachineGekkoBootPhase::NotStarted,
            machine_state_register: cpu_model.default_machine_state_register,
            general_purpose_registers: [0; 32],
            call_return_value_is_available: false,
            link_register: 0,
            program_counter: 0,
        }
    }

    pub(crate) fn begin_ipl(
        &mut self,
        entry_point_address: u32,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::Ipl;
        self.machine_state_register.instruction_relocation_enabled = false;
        self.machine_state_register.data_relocation_enabled = false;
        self.general_purpose_registers = [0; 32];
        self.call_return_value_is_available = false;
        self.link_register = 0;
        self.program_counter = entry_point_address;
    }

    pub(crate) fn begin_apploader_entry(
        &mut self,
        apploader_bootstrap_surface: GameCubeMachineApploaderBootstrapSurface,
        entry_point_address: u32,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::Entry;
        self.call_return_value_is_available = false;
        self.program_counter = entry_point_address;
        self.link_register = 0;
        self.general_purpose_registers[GAMECUBE_MACHINE_STACK_POINTER_REGISTER_INDEX] = GAMECUBE_MACHINE_APPLOADER_STACK_POINTER;
        self.general_purpose_registers[GAMECUBE_MACHINE_FIRST_ARGUMENT_REGISTER_INDEX] = apploader_bootstrap_surface.init_function_pointer_address();
        self.general_purpose_registers[GAMECUBE_MACHINE_SECOND_ARGUMENT_REGISTER_INDEX] = apploader_bootstrap_surface.main_function_pointer_address();
        self.general_purpose_registers[GAMECUBE_MACHINE_THIRD_ARGUMENT_REGISTER_INDEX] = apploader_bootstrap_surface.close_function_pointer_address();
    }

    pub(crate) fn begin_apploader_init(
        &mut self,
        apploader_bootstrap_surface: GameCubeMachineApploaderBootstrapSurface,
        function_table: GameCubeMachineApploaderEntryFunctionTable,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::Init;
        self.call_return_value_is_available = false;
        self.program_counter = function_table.init_function_address();
        self.link_register = 0;
        self.general_purpose_registers[GAMECUBE_MACHINE_FIRST_ARGUMENT_REGISTER_INDEX] = apploader_bootstrap_surface.report_stub_address();
    }

    pub(crate) fn begin_apploader_main(
        &mut self,
        apploader_bootstrap_surface: GameCubeMachineApploaderBootstrapSurface,
        function_table: GameCubeMachineApploaderEntryFunctionTable,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::Main;
        self.call_return_value_is_available = false;
        self.program_counter = function_table.main_function_address();
        self.link_register = 0;
        self.general_purpose_registers[GAMECUBE_MACHINE_FIRST_ARGUMENT_REGISTER_INDEX] = apploader_bootstrap_surface.transfer_target_pointer_address();
        self.general_purpose_registers[GAMECUBE_MACHINE_SECOND_ARGUMENT_REGISTER_INDEX] = apploader_bootstrap_surface.transfer_length_pointer_address();
        self.general_purpose_registers[GAMECUBE_MACHINE_THIRD_ARGUMENT_REGISTER_INDEX] = apploader_bootstrap_surface.transfer_disc_offset_pointer_address();
    }

    pub(crate) fn begin_apploader_close(
        &mut self,
        close_function_address: u32,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::Close;
        self.call_return_value_is_available = false;
        self.program_counter = close_function_address;
        self.link_register = 0;
    }

    pub(crate) fn begin_main_dol(
        &mut self,
        main_dol_entry_point_address: u32,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::BootDol;
        self.call_return_value_is_available = false;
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

    pub(crate) fn capture_execution_state(
        &mut self,
        execution_state: &GekkoExecutionState,
        call_return_value_is_available: bool,
    ) {
        self.machine_state_register = execution_state.machine_state_register();
        self.general_purpose_registers = *execution_state.general_purpose_registers();
        self.call_return_value_is_available = call_return_value_is_available;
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

    #[cfg(test)]
    pub(crate) fn set_call_return_value(
        &mut self,
        return_value: u32,
    ) {
        self.general_purpose_registers[GAMECUBE_MACHINE_RETURN_VALUE_REGISTER_INDEX] = return_value;
        self.call_return_value_is_available = true;
    }

    pub(crate) fn try_call_return_value(&self) -> Result<u32, DolrusError> {
        if !self.call_return_value_is_available {
            return Err(DolrusError::new(
                "gamecube machine gekko boot state does not have a completed call return value available yet",
            ));
        }

        Ok(self.general_purpose_registers[GAMECUBE_MACHINE_RETURN_VALUE_REGISTER_INDEX])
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
    use crate::{GameCubeMachineApploaderBootstrapSurface, GameCubeMachineApploaderEntryFunctionTable, GameCubeMachineGekkoBootPhase};

    #[test]
    fn seeds_the_gekko_for_bs2_execution() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());

        boot_state.begin_ipl(0x8130_0000);

        assert_eq!(boot_state.boot_phase(), GameCubeMachineGekkoBootPhase::Ipl);
        assert_eq!(boot_state.program_counter(), 0x8130_0000);
        assert_eq!(boot_state.link_register(), 0);
        assert_eq!(boot_state.general_purpose_register(1).unwrap(), 0);
        assert_eq!(boot_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
        assert!(
            !boot_state
                .machine_state_register()
                .instruction_relocation_enabled
        );
        assert!(!boot_state.machine_state_register().data_relocation_enabled);
    }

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
        boot_state.set_call_return_value(0x8000_3100);
        boot_state.begin_main_dol(0x8000_3100);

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

        boot_state.set_call_return_value(0x8000_3100);
        boot_state.begin_main_dol(0x8000_3100);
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

        boot_state.capture_execution_state(&execution_state, true);

        assert_eq!(
            boot_state.machine_state_register(),
            MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true)
        );
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0x8000_3100);
        assert_eq!(boot_state.general_purpose_register(7).unwrap(), 0x2468_ACE0);
        assert_eq!(boot_state.link_register(), 0x8123_4567);
        assert_eq!(boot_state.program_counter(), 0);
        assert_eq!(boot_state.try_call_return_value().unwrap(), 0x8000_3100);
    }

    #[test]
    fn retargets_gekko_registers_for_the_apploader_init_call() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());
        let bootstrap_surface = GameCubeMachineApploaderBootstrapSurface::new();

        boot_state.begin_apploader_entry(bootstrap_surface, 0x8120_0000);
        boot_state.begin_apploader_init(
            bootstrap_surface,
            GameCubeMachineApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0060, 0x8120_00A0),
        );

        assert_eq!(boot_state.boot_phase(), GameCubeMachineGekkoBootPhase::Init);
        assert_eq!(boot_state.program_counter(), 0x8120_0040);
        assert_eq!(boot_state.link_register(), 0);
        assert_eq!(boot_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0x8130_0000);
        assert_eq!(boot_state.general_purpose_register(4).unwrap(), 0x8000_4004);
        assert_eq!(boot_state.general_purpose_register(5).unwrap(), 0x8000_4008);
    }

    #[test]
    fn retargets_gekko_registers_for_the_apploader_main_call() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());
        let bootstrap_surface = GameCubeMachineApploaderBootstrapSurface::new();

        boot_state.begin_apploader_entry(bootstrap_surface, 0x8120_0000);
        boot_state.begin_apploader_main(
            bootstrap_surface,
            GameCubeMachineApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0060, 0x8120_00A0),
        );

        assert_eq!(boot_state.boot_phase(), GameCubeMachineGekkoBootPhase::Main);
        assert_eq!(boot_state.program_counter(), 0x8120_0060);
        assert_eq!(boot_state.link_register(), 0);
        assert_eq!(boot_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0x8130_0004);
        assert_eq!(boot_state.general_purpose_register(4).unwrap(), 0x8130_0008);
        assert_eq!(boot_state.general_purpose_register(5).unwrap(), 0x8130_000C);
        let read_error = boot_state.try_call_return_value().unwrap_err();

        assert_eq!(
            read_error.message(),
            "gamecube machine gekko boot state does not have a completed call return value available yet"
        );
    }

    #[test]
    fn retargets_gekko_program_counter_for_the_apploader_close_call() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());
        let bootstrap_surface = GameCubeMachineApploaderBootstrapSurface::new();

        boot_state.begin_apploader_entry(bootstrap_surface, 0x8120_0000);
        boot_state.begin_apploader_main(
            bootstrap_surface,
            GameCubeMachineApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0060, 0x8120_00A0),
        );
        boot_state.set_call_return_value(0);
        boot_state.begin_apploader_close(0x8120_00A0);

        assert_eq!(boot_state.boot_phase(), GameCubeMachineGekkoBootPhase::Close);
        assert_eq!(boot_state.program_counter(), 0x8120_00A0);
        assert_eq!(boot_state.link_register(), 0);
        assert_eq!(boot_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0);
        assert_eq!(boot_state.general_purpose_register(4).unwrap(), 0x8130_0008);
        assert_eq!(boot_state.general_purpose_register(5).unwrap(), 0x8130_000C);
        let read_error = boot_state.try_call_return_value().unwrap_err();

        assert_eq!(
            read_error.message(),
            "gamecube machine gekko boot state does not have a completed call return value available yet"
        );
    }

    #[test]
    fn rejects_reading_a_call_return_value_before_a_callback_has_completed() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());
        boot_state.begin_apploader_main(
            GameCubeMachineApploaderBootstrapSurface::new(),
            GameCubeMachineApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0060, 0x8120_00A0),
        );

        let read_error = boot_state.try_call_return_value().unwrap_err();

        assert_eq!(
            read_error.message(),
            "gamecube machine gekko boot state does not have a completed call return value available yet"
        );
    }
}
