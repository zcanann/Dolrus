use common_errors::DolrusError;
use emulation_common_loader::{GcWiiApploaderCallbackKind, gc_wii_apploader_callback_register_update};
use emulation_gamecube_loader::GameCubeIplApploaderHandoffState;
use emulation_powerpc_core::{MachineStateRegister, PowerPcFixedPointExceptionRegister};
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoModel};

use crate::{GameCubeMachineApploaderBootstrapSurface, GameCubeMachineGekkoBootPhase};

const GAMECUBE_MACHINE_APPLOADER_STACK_POINTER: u32 = 0x816F_FFF0;
const GAMECUBE_MACHINE_STACK_POINTER_REGISTER_INDEX: usize = 1;
const GAMECUBE_MACHINE_SMALL_DATA_AREA2_BASE_REGISTER_INDEX: usize = 2;
const GAMECUBE_MACHINE_RETURN_VALUE_REGISTER_INDEX: usize = 3;
const GAMECUBE_MACHINE_FIRST_ARGUMENT_REGISTER_INDEX: usize = 3;
const GAMECUBE_MACHINE_SECOND_ARGUMENT_REGISTER_INDEX: usize = 4;
const GAMECUBE_MACHINE_THIRD_ARGUMENT_REGISTER_INDEX: usize = 5;
const GAMECUBE_MACHINE_SMALL_DATA_AREA_BASE_REGISTER_INDEX: usize = 13;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GameCubeMachineGekkoBootState {
    boot_phase: GameCubeMachineGekkoBootPhase,
    machine_state_register: MachineStateRegister,
    general_purpose_registers: [u32; 32],
    call_return_value_is_available: bool,
    condition_register: u32,
    fixed_point_exception_register: PowerPcFixedPointExceptionRegister,
    count_register: u32,
    data_storage_interrupt_status_register: u32,
    data_address_register: u32,
    decrementer: u32,
    pending_decrementer_exception: bool,
    link_register: u32,
    bat_registers: [u32; 16],
    hid0_register: u32,
    hid1_register: u32,
    hid2_register: u32,
    sdr1: u32,
    segment_registers: [u32; 16],
    sprg_registers: [u32; 4],
    srr0: u32,
    srr1: u32,
    time_base: u64,
    program_counter: u32,
}

impl GameCubeMachineGekkoBootState {
    pub(crate) fn new(cpu_model: GekkoModel) -> Self {
        let default_execution_state = GekkoExecutionState::new(cpu_model.default_machine_state_register, [0; 32], 0, 0);
        Self {
            boot_phase: GameCubeMachineGekkoBootPhase::NotStarted,
            machine_state_register: cpu_model.default_machine_state_register,
            general_purpose_registers: [0; 32],
            call_return_value_is_available: false,
            condition_register: 0,
            fixed_point_exception_register: default_execution_state.fixed_point_exception_register(),
            count_register: 0,
            data_storage_interrupt_status_register: 0,
            data_address_register: 0,
            decrementer: 0,
            pending_decrementer_exception: false,
            link_register: 0,
            bat_registers: [0; 16],
            hid0_register: default_execution_state.hid0_register(),
            hid1_register: default_execution_state.hid1_register(),
            hid2_register: default_execution_state.hid2_register(),
            sdr1: 0,
            segment_registers: [0; 16],
            sprg_registers: [0; 4],
            srr0: 0,
            srr1: 0,
            time_base: 0,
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
        self.condition_register = 0;
        self.fixed_point_exception_register = PowerPcFixedPointExceptionRegister::new(false, false, false, 0);
        self.count_register = 0;
        self.data_storage_interrupt_status_register = 0;
        self.data_address_register = 0;
        self.decrementer = 0;
        self.pending_decrementer_exception = false;
        self.link_register = 0;
        self.bat_registers = [0; 16];
        self.hid0_register = GekkoExecutionState::new(self.machine_state_register, [0; 32], 0, 0).hid0_register();
        self.hid1_register = GekkoExecutionState::new(self.machine_state_register, [0; 32], 0, 0).hid1_register();
        self.hid2_register = GekkoExecutionState::new(self.machine_state_register, [0; 32], 0, 0).hid2_register();
        self.sdr1 = 0;
        self.segment_registers = [0; 16];
        self.sprg_registers = [0; 4];
        self.srr0 = 0;
        self.srr1 = 0;
        self.time_base = 0;
        self.program_counter = entry_point_address;
    }

    pub(crate) fn begin_apploader_entry(
        &mut self,
        apploader_bootstrap_surface: GameCubeMachineApploaderBootstrapSurface,
        entry_point_address: u32,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::Entry;
        self.call_return_value_is_available = false;
        self.condition_register = 0;
        self.count_register = 0;
        self.program_counter = entry_point_address;
        self.link_register = 0;
        self.general_purpose_registers[GAMECUBE_MACHINE_STACK_POINTER_REGISTER_INDEX] = GAMECUBE_MACHINE_APPLOADER_STACK_POINTER;
        self.apply_apploader_callback_register_update(apploader_bootstrap_surface, GcWiiApploaderCallbackKind::Entry);
    }

    pub(crate) fn begin_apploader_entry_from_ipl_handoff(
        &mut self,
        apploader_bootstrap_surface: GameCubeMachineApploaderBootstrapSurface,
        handoff_state: &GameCubeIplApploaderHandoffState,
        entry_point_address: u32,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::Entry;
        self.call_return_value_is_available = false;
        self.condition_register = 0;
        self.count_register = 0;
        self.program_counter = entry_point_address;
        self.link_register = 0;
        self.general_purpose_registers[GAMECUBE_MACHINE_STACK_POINTER_REGISTER_INDEX] = handoff_state.stack_pointer_register_value();
        self.general_purpose_registers[GAMECUBE_MACHINE_SMALL_DATA_AREA2_BASE_REGISTER_INDEX] = handoff_state.small_data_area2_base_register_value();
        self.general_purpose_registers[GAMECUBE_MACHINE_SMALL_DATA_AREA_BASE_REGISTER_INDEX] = handoff_state.small_data_area_base_register_value();
        self.apply_apploader_callback_register_update(apploader_bootstrap_surface, GcWiiApploaderCallbackKind::Entry);
    }

    fn apply_apploader_callback_register_update(
        &mut self,
        apploader_bootstrap_surface: GameCubeMachineApploaderBootstrapSurface,
        callback_kind: GcWiiApploaderCallbackKind,
    ) {
        let register_update = gc_wii_apploader_callback_register_update(&apploader_bootstrap_surface, callback_kind);
        if let Some(first_argument_register_value) = register_update.first_argument_register_value() {
            self.general_purpose_registers[GAMECUBE_MACHINE_FIRST_ARGUMENT_REGISTER_INDEX] = first_argument_register_value;
        }
        if let Some(second_argument_register_value) = register_update.second_argument_register_value() {
            self.general_purpose_registers[GAMECUBE_MACHINE_SECOND_ARGUMENT_REGISTER_INDEX] = second_argument_register_value;
        }
        if let Some(third_argument_register_value) = register_update.third_argument_register_value() {
            self.general_purpose_registers[GAMECUBE_MACHINE_THIRD_ARGUMENT_REGISTER_INDEX] = third_argument_register_value;
        }
    }

    pub(crate) fn begin_apploader_init(
        &mut self,
        apploader_bootstrap_surface: GameCubeMachineApploaderBootstrapSurface,
        init_function_address: u32,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::Init;
        self.call_return_value_is_available = false;
        self.condition_register = 0;
        self.count_register = 0;
        self.program_counter = init_function_address;
        self.link_register = 0;
        self.apply_apploader_callback_register_update(apploader_bootstrap_surface, GcWiiApploaderCallbackKind::Init);
    }

    pub(crate) fn begin_apploader_main(
        &mut self,
        apploader_bootstrap_surface: GameCubeMachineApploaderBootstrapSurface,
        main_function_address: u32,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::Main;
        self.call_return_value_is_available = false;
        self.condition_register = 0;
        self.count_register = 0;
        self.program_counter = main_function_address;
        self.link_register = 0;
        self.apply_apploader_callback_register_update(apploader_bootstrap_surface, GcWiiApploaderCallbackKind::Main);
    }

    pub(crate) fn begin_apploader_close(
        &mut self,
        close_function_address: u32,
    ) {
        self.boot_phase = GameCubeMachineGekkoBootPhase::Close;
        self.call_return_value_is_available = false;
        self.condition_register = 0;
        self.count_register = 0;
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
        self.condition_register = 0;
        self.count_register = 0;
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
        self.condition_register = execution_state.condition_register();
        self.fixed_point_exception_register = execution_state.fixed_point_exception_register();
        self.count_register = execution_state.count_register();
        self.data_storage_interrupt_status_register = execution_state.data_storage_interrupt_status_register();
        self.data_address_register = execution_state.data_address_register();
        self.decrementer = execution_state.decrementer();
        self.pending_decrementer_exception = execution_state.pending_decrementer_exception();
        self.link_register = execution_state.link_register();
        for bat_register_index in 0..self.bat_registers.len() {
            self.bat_registers[bat_register_index] = execution_state.bat_register(bat_register_index).unwrap_or(0);
        }
        self.hid0_register = execution_state.hid0_register();
        self.hid1_register = execution_state.hid1_register();
        self.hid2_register = execution_state.hid2_register();
        self.sdr1 = execution_state.sdr1();
        for segment_register_index in 0..self.segment_registers.len() {
            self.segment_registers[segment_register_index] = execution_state
                .segment_register(segment_register_index)
                .unwrap_or(0);
        }
        for sprg_register_index in 0..self.sprg_registers.len() {
            self.sprg_registers[sprg_register_index] = execution_state.sprg_register(sprg_register_index).unwrap_or(0);
        }
        self.srr0 = execution_state.srr0();
        self.srr1 = execution_state.srr1();
        self.time_base = execution_state.time_base();
        self.program_counter = execution_state.program_counter();
    }

    pub(crate) fn apply_captured_control_state_to_execution_state(
        &self,
        execution_state: &mut GekkoExecutionState,
    ) {
        execution_state.set_condition_register(self.condition_register);
        execution_state.set_fixed_point_exception_register(self.fixed_point_exception_register);
        execution_state.set_count_register(self.count_register);
        execution_state.set_data_storage_interrupt_status_register(self.data_storage_interrupt_status_register);
        execution_state.set_data_address_register(self.data_address_register);
        execution_state.set_decrementer(self.decrementer);
        execution_state.set_pending_decrementer_exception(self.pending_decrementer_exception);
        execution_state.set_hid0_register(self.hid0_register);
        execution_state.set_hid1_register(self.hid1_register);
        execution_state.set_hid2_register(self.hid2_register);
        execution_state.set_sdr1(self.sdr1);
        execution_state.set_srr0(self.srr0);
        execution_state.set_srr1(self.srr1);
        execution_state.set_time_base(self.time_base);

        for bat_register_index in 0..self.bat_registers.len() {
            let _ = execution_state.set_bat_register(bat_register_index, self.bat_registers[bat_register_index]);
        }

        for segment_register_index in 0..self.segment_registers.len() {
            let _ = execution_state.set_segment_register(segment_register_index, self.segment_registers[segment_register_index]);
        }

        for sprg_register_index in 0..self.sprg_registers.len() {
            let _ = execution_state.set_sprg_register(sprg_register_index, self.sprg_registers[sprg_register_index]);
        }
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

    #[cfg(test)]
    pub(crate) const fn condition_register(&self) -> u32 {
        self.condition_register
    }

    #[cfg(test)]
    pub(crate) const fn count_register(&self) -> u32 {
        self.count_register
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

    pub(crate) const fn call_return_value_is_available(&self) -> bool {
        self.call_return_value_is_available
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
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0x8000_3100);
        assert_eq!(boot_state.general_purpose_register(4).unwrap(), 0x8000_3104);
        assert_eq!(boot_state.general_purpose_register(5).unwrap(), 0x8000_3108);
        assert_eq!(boot_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
    }

    #[test]
    fn seeds_gekko_registers_for_the_first_apploader_entry_call_from_ipl_handoff_state() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());

        boot_state.begin_apploader_entry_from_ipl_handoff(
            GameCubeMachineApploaderBootstrapSurface::new(),
            &emulation_gamecube_loader::GameCubeIplApploaderHandoffState::from_disc_region_code_and_blocks(
                'E',
                emulation_gamecube_loader::GameCubeIplBootHeaderBlock::new([
                    b'G', b'Z', b'L', b'E', b'0', b'1', 1, 2, 1, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xC2, 0x33, 0x9F, 0x3D,
                ]),
                emulation_gamecube_loader::GameCubeIplBi2Block::new(build_bi2_bytes()),
            ),
            0x8120_0000,
        );

        assert_eq!(boot_state.boot_phase(), GameCubeMachineGekkoBootPhase::Entry);
        assert_eq!(boot_state.program_counter(), 0x8120_0000);
        assert_eq!(boot_state.link_register(), 0);
        assert_eq!(boot_state.general_purpose_register(1).unwrap(), 0x815E_DCA8);
        assert_eq!(boot_state.general_purpose_register(2).unwrap(), 0x814B_5B20);
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0x8000_3100);
        assert_eq!(boot_state.general_purpose_register(4).unwrap(), 0x8000_3104);
        assert_eq!(boot_state.general_purpose_register(5).unwrap(), 0x8000_3108);
        assert_eq!(boot_state.general_purpose_register(13).unwrap(), 0x814B_4FC0);
        assert_eq!(boot_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
    }

    fn build_bi2_bytes() -> [u8; 0x2000] {
        let mut bi2_bytes = [0u8; 0x2000];
        bi2_bytes[0x04..0x08].copy_from_slice(&0x0180_0000u32.to_be_bytes());
        bi2_bytes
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
        execution_state.set_condition_register(0x4000_2000);
        execution_state.set_fixed_point_exception_register(emulation_powerpc_core::PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12));
        execution_state.set_count_register(0x1357_9BDF);
        execution_state.set_data_storage_interrupt_status_register(0x4200_0000);
        execution_state.set_data_address_register(0x9000_3200);
        execution_state.set_decrementer(0xCAFE_BABE);
        execution_state.set_pending_decrementer_exception(true);
        execution_state.set_hid0_register(0x1357_0001);
        execution_state.set_hid1_register(0x2468_0002);
        execution_state.set_hid2_register(0x369C_0003);
        execution_state.set_sdr1(0x1234_0000);
        execution_state.set_segment_register(2, 0x9000_0002).unwrap();
        execution_state.set_segment_register(15, 0xF000_000F).unwrap();
        execution_state.set_bat_register(0, 0x9123_1FFE).unwrap();
        execution_state.set_bat_register(9, 0x0123_0002).unwrap();
        execution_state.set_sprg_register(0, 0x1111_0000).unwrap();
        execution_state.set_sprg_register(3, 0x4444_0003).unwrap();
        execution_state.set_srr0(0x8000_3400);
        execution_state.set_srr1(0x4000_0020);
        execution_state.set_time_base(0x0123_4567_89AB_CDEF);

        boot_state.capture_execution_state(&execution_state, true);

        assert_eq!(
            boot_state.machine_state_register(),
            MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true)
        );
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0x8000_3100);
        assert_eq!(boot_state.general_purpose_register(7).unwrap(), 0x2468_ACE0);
        assert_eq!(boot_state.condition_register(), 0x4000_2000);
        assert_eq!(boot_state.count_register(), 0x1357_9BDF);
        assert_eq!(boot_state.link_register(), 0x8123_4567);
        assert_eq!(boot_state.program_counter(), 0);
        assert_eq!(
            boot_state.fixed_point_exception_register,
            emulation_powerpc_core::PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12)
        );
        assert_eq!(boot_state.data_storage_interrupt_status_register, 0x4200_0000);
        assert_eq!(boot_state.data_address_register, 0x9000_3200);
        assert_eq!(boot_state.decrementer, 0xCAFE_BABE);
        assert!(boot_state.pending_decrementer_exception);
        assert_eq!(boot_state.hid0_register, 0x1357_0001);
        assert_eq!(boot_state.hid1_register, 0x2468_0002);
        assert_eq!(boot_state.hid2_register, 0x369C_0003);
        assert_eq!(boot_state.sdr1, 0x1234_0000);
        assert_eq!(boot_state.segment_registers[2], 0x9000_0002);
        assert_eq!(boot_state.segment_registers[15], 0xF000_000F);
        assert_eq!(boot_state.bat_registers[0], 0x9123_1FFE);
        assert_eq!(boot_state.bat_registers[9], 0x0123_0002);
        assert_eq!(boot_state.sprg_registers[0], 0x1111_0000);
        assert_eq!(boot_state.sprg_registers[3], 0x4444_0003);
        assert_eq!(boot_state.srr0, 0x8000_3400);
        assert_eq!(boot_state.srr1, 0x4000_0020);
        assert_eq!(boot_state.time_base, 0x0123_4567_89AB_CDEF);
        assert_eq!(boot_state.try_call_return_value().unwrap(), 0x8000_3100);
    }

    #[test]
    fn retargets_gekko_registers_for_the_apploader_init_call() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());
        let bootstrap_surface = GameCubeMachineApploaderBootstrapSurface::new();

        boot_state.begin_apploader_entry(bootstrap_surface, 0x8120_0000);
        boot_state.begin_apploader_init(bootstrap_surface, 0x8120_0040);

        assert_eq!(boot_state.boot_phase(), GameCubeMachineGekkoBootPhase::Init);
        assert_eq!(boot_state.program_counter(), 0x8120_0040);
        assert_eq!(boot_state.link_register(), 0);
        assert_eq!(boot_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
        assert_eq!(boot_state.general_purpose_register(3).unwrap(), 0x8130_0000);
        assert_eq!(boot_state.general_purpose_register(4).unwrap(), 0x8000_3104);
        assert_eq!(boot_state.general_purpose_register(5).unwrap(), 0x8000_3108);
    }

    #[test]
    fn retargets_gekko_registers_for_the_apploader_main_call() {
        let mut boot_state = GameCubeMachineGekkoBootState::new(emulation_powerpc_gekko::GekkoModel::new());
        let bootstrap_surface = GameCubeMachineApploaderBootstrapSurface::new();

        boot_state.begin_apploader_entry(bootstrap_surface, 0x8120_0000);
        boot_state.begin_apploader_main(bootstrap_surface, 0x8120_0060);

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
        boot_state.begin_apploader_main(bootstrap_surface, 0x8120_0060);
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
        boot_state.begin_apploader_main(GameCubeMachineApploaderBootstrapSurface::new(), 0x8120_0060);

        let read_error = boot_state.try_call_return_value().unwrap_err();

        assert_eq!(
            read_error.message(),
            "gamecube machine gekko boot state does not have a completed call return value available yet"
        );
    }
}
