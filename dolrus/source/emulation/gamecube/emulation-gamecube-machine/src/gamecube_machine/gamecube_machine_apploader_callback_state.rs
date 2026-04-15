use common_errors::DolrusError;
use emulation_common_loader::{
    GcWiiApploaderCallbackInFlightRegisters, GcWiiApploaderCallbackKind, gc_wii_apploader_callback_register_update,
    validate_gc_wii_apploader_callback_in_flight_registers,
};
use emulation_powerpc_core::MachineStateRegister;

use crate::{
    GameCubeMachineApploaderBootstrapState, GameCubeMachineApploaderBootstrapSurface, GameCubeMachineApploaderCallbackKind, GameCubeMachineGekkoBootPhase,
};

const GAMECUBE_MACHINE_LINK_REGISTER_NAME: &str = "link register";
const GAMECUBE_MACHINE_FIRST_ARGUMENT_REGISTER_NAME: &str = "r3";
const GAMECUBE_MACHINE_SECOND_ARGUMENT_REGISTER_NAME: &str = "r4";
const GAMECUBE_MACHINE_THIRD_ARGUMENT_REGISTER_NAME: &str = "r5";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GameCubeMachineApploaderCallbackState {
    callback_kind: GameCubeMachineApploaderCallbackKind,
    machine_state_register: MachineStateRegister,
    stack_pointer_register_value: u32,
    small_data_area2_base_register_value: u32,
    small_data_area_base_register_value: u32,
    callback_entry_point_address: u32,
    first_argument_register_value: u32,
    second_argument_register_value: u32,
    third_argument_register_value: u32,
}

impl GameCubeMachineApploaderCallbackState {
    pub(crate) const fn new(
        callback_kind: GameCubeMachineApploaderCallbackKind,
        machine_state_register: MachineStateRegister,
        stack_pointer_register_value: u32,
        small_data_area2_base_register_value: u32,
        small_data_area_base_register_value: u32,
        callback_entry_point_address: u32,
        first_argument_register_value: u32,
        second_argument_register_value: u32,
        third_argument_register_value: u32,
    ) -> Self {
        Self {
            callback_kind,
            machine_state_register,
            stack_pointer_register_value,
            small_data_area2_base_register_value,
            small_data_area_base_register_value,
            callback_entry_point_address,
            first_argument_register_value,
            second_argument_register_value,
            third_argument_register_value,
        }
    }

    pub(crate) fn from_boot_state_values(
        boot_phase: GameCubeMachineGekkoBootPhase,
        machine_state_register: MachineStateRegister,
        stack_pointer_register_value: u32,
        small_data_area2_base_register_value: u32,
        first_argument_register_value: u32,
        second_argument_register_value: u32,
        third_argument_register_value: u32,
        small_data_area_base_register_value: u32,
        call_return_value_is_available: bool,
        link_register_value: u32,
        program_counter: u32,
        apploader_bootstrap_state: GameCubeMachineApploaderBootstrapState,
    ) -> Result<Self, DolrusError> {
        let callback_kind = callback_kind_from_boot_phase(boot_phase)?;
        let apploader_bootstrap_surface = GameCubeMachineApploaderBootstrapSurface::new();
        let function_table = apploader_bootstrap_state.entry_function_table();
        let callback_register_update = gc_wii_apploader_callback_register_update(&apploader_bootstrap_surface, shared_callback_kind(callback_kind));
        let (callback_word_address, expected_callback_entry_point_address) = match callback_kind {
            GameCubeMachineApploaderCallbackKind::Entry => (0, 0),
            GameCubeMachineApploaderCallbackKind::Init => (
                apploader_bootstrap_surface.init_function_pointer_address(),
                function_table.init_function_address(),
            ),
            GameCubeMachineApploaderCallbackKind::Main => (
                apploader_bootstrap_surface.main_function_pointer_address(),
                function_table.main_function_address(),
            ),
            GameCubeMachineApploaderCallbackKind::Close => (
                apploader_bootstrap_surface.close_function_pointer_address(),
                function_table.close_function_address(),
            ),
        };
        validate_gc_wii_apploader_callback_in_flight_registers(GcWiiApploaderCallbackInFlightRegisters::new(
            "gamecube machine",
            shared_callback_kind(callback_kind),
            GAMECUBE_MACHINE_LINK_REGISTER_NAME,
            GAMECUBE_MACHINE_FIRST_ARGUMENT_REGISTER_NAME,
            GAMECUBE_MACHINE_SECOND_ARGUMENT_REGISTER_NAME,
            GAMECUBE_MACHINE_THIRD_ARGUMENT_REGISTER_NAME,
            first_argument_register_value,
            second_argument_register_value,
            third_argument_register_value,
            call_return_value_is_available,
            link_register_value,
            program_counter,
            callback_word_address,
            expected_callback_entry_point_address,
            callback_register_update,
        ))?;

        Ok(Self::new(
            callback_kind,
            machine_state_register,
            stack_pointer_register_value,
            small_data_area2_base_register_value,
            small_data_area_base_register_value,
            program_counter,
            first_argument_register_value,
            second_argument_register_value,
            third_argument_register_value,
        ))
    }

    pub const fn callback_kind(self) -> GameCubeMachineApploaderCallbackKind {
        self.callback_kind
    }

    pub const fn stack_pointer_register_value(self) -> u32 {
        self.stack_pointer_register_value
    }

    pub const fn small_data_area2_base_register_value(self) -> u32 {
        self.small_data_area2_base_register_value
    }

    pub const fn small_data_area_base_register_value(self) -> u32 {
        self.small_data_area_base_register_value
    }

    pub const fn callback_entry_point_address(self) -> u32 {
        self.callback_entry_point_address
    }

    pub const fn first_argument_register_value(self) -> u32 {
        self.first_argument_register_value
    }

    pub const fn second_argument_register_value(self) -> u32 {
        self.second_argument_register_value
    }

    pub const fn third_argument_register_value(self) -> u32 {
        self.third_argument_register_value
    }
}

fn callback_kind_from_boot_phase(boot_phase: GameCubeMachineGekkoBootPhase) -> Result<GameCubeMachineApploaderCallbackKind, DolrusError> {
    match boot_phase {
        GameCubeMachineGekkoBootPhase::Entry => Ok(GameCubeMachineApploaderCallbackKind::Entry),
        GameCubeMachineGekkoBootPhase::Init => Ok(GameCubeMachineApploaderCallbackKind::Init),
        GameCubeMachineGekkoBootPhase::Main => Ok(GameCubeMachineApploaderCallbackKind::Main),
        GameCubeMachineGekkoBootPhase::Close => Ok(GameCubeMachineApploaderCallbackKind::Close),
        GameCubeMachineGekkoBootPhase::NotStarted
        | GameCubeMachineGekkoBootPhase::Ipl
        | GameCubeMachineGekkoBootPhase::BootDol
        | GameCubeMachineGekkoBootPhase::MainDolReady => Err(DolrusError::new(format!(
            "gamecube machine apploader callback state requires the entry, init, main, or close phase but the current phase is {}",
            boot_phase.as_str()
        ))),
    }
}

fn shared_callback_kind(callback_kind: GameCubeMachineApploaderCallbackKind) -> GcWiiApploaderCallbackKind {
    match callback_kind {
        GameCubeMachineApploaderCallbackKind::Entry => GcWiiApploaderCallbackKind::Entry,
        GameCubeMachineApploaderCallbackKind::Init => GcWiiApploaderCallbackKind::Init,
        GameCubeMachineApploaderCallbackKind::Main => GcWiiApploaderCallbackKind::Main,
        GameCubeMachineApploaderCallbackKind::Close => GcWiiApploaderCallbackKind::Close,
    }
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use super::GameCubeMachineApploaderCallbackState;
    use crate::{GameCubeMachineApploaderBootstrapState, GameCubeMachineApploaderCallbackKind, GameCubeMachineGekkoBootPhase};

    #[test]
    fn reconstructs_a_typed_entry_callback_state() {
        let callback_state = GameCubeMachineApploaderCallbackState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::Entry,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x815E_DCA8,
            0x814B_5B20,
            0x8000_3100,
            0x8000_3104,
            0x8000_3108,
            0x814B_4FC0,
            false,
            0,
            0x8120_0000,
            GameCubeMachineApploaderBootstrapState::new(0, 0, 0, 0, 0, 0),
        )
        .unwrap();

        assert_eq!(callback_state.callback_kind(), GameCubeMachineApploaderCallbackKind::Entry);
        assert_eq!(callback_state.stack_pointer_register_value(), 0x815E_DCA8);
        assert_eq!(callback_state.small_data_area2_base_register_value(), 0x814B_5B20);
        assert_eq!(callback_state.small_data_area_base_register_value(), 0x814B_4FC0);
        assert_eq!(callback_state.callback_entry_point_address(), 0x8120_0000);
        assert_eq!(callback_state.first_argument_register_value(), 0x8000_3100);
        assert_eq!(callback_state.second_argument_register_value(), 0x8000_3104);
        assert_eq!(callback_state.third_argument_register_value(), 0x8000_3108);
    }

    #[test]
    fn reconstructs_a_typed_main_callback_state() {
        let callback_state = GameCubeMachineApploaderCallbackState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::Main,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0x8130_0004,
            0x8130_0008,
            0x8130_000C,
            0,
            false,
            0,
            0x8120_0060,
            GameCubeMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0x8120_00A0, 0, 0, 0),
        )
        .unwrap();

        assert_eq!(callback_state.callback_kind(), GameCubeMachineApploaderCallbackKind::Main);
        assert_eq!(callback_state.callback_entry_point_address(), 0x8120_0060);
        assert_eq!(callback_state.first_argument_register_value(), 0x8130_0004);
        assert_eq!(callback_state.second_argument_register_value(), 0x8130_0008);
        assert_eq!(callback_state.third_argument_register_value(), 0x8130_000C);
    }

    #[test]
    fn rejects_non_callback_phases() {
        let callback_error = GameCubeMachineApploaderCallbackState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::MainDolReady,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0,
            0,
            0,
            0,
            false,
            0,
            0x8000_3100,
            GameCubeMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0x8120_00A0, 0, 0, 0),
        )
        .unwrap_err();

        assert_eq!(
            callback_error.message(),
            "gamecube machine apploader callback state requires the entry, init, main, or close phase but the current phase is main-dol-ready"
        );
    }
}
