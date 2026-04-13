use common_errors::DolrusError;
use emulation_powerpc_core::MachineStateRegister;

use crate::{GameCubeMachineApploaderCallbackKind, GameCubeMachineGekkoBootPhase};

const GAMECUBE_MACHINE_RETURN_VALUE_REGISTER_NAME: &str = "r3";
const GAMECUBE_MACHINE_CALLBACK_RETURN_ADDRESS: u32 = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameCubeMachineApploaderCallbackCompletionState {
    callback_kind: GameCubeMachineApploaderCallbackKind,
    machine_state_register: MachineStateRegister,
    stack_pointer_register_value: u32,
    small_data_area2_base_register_value: u32,
    small_data_area_base_register_value: u32,
    callback_return_value: Option<u32>,
}

impl GameCubeMachineApploaderCallbackCompletionState {
    pub(crate) const fn new(
        callback_kind: GameCubeMachineApploaderCallbackKind,
        machine_state_register: MachineStateRegister,
        stack_pointer_register_value: u32,
        small_data_area2_base_register_value: u32,
        small_data_area_base_register_value: u32,
        callback_return_value: Option<u32>,
    ) -> Self {
        Self {
            callback_kind,
            machine_state_register,
            stack_pointer_register_value,
            small_data_area2_base_register_value,
            small_data_area_base_register_value,
            callback_return_value,
        }
    }

    pub(crate) fn from_boot_state_values(
        boot_phase: GameCubeMachineGekkoBootPhase,
        machine_state_register: MachineStateRegister,
        stack_pointer_register_value: u32,
        small_data_area2_base_register_value: u32,
        return_value_register_value: u32,
        small_data_area_base_register_value: u32,
        call_return_value_is_available: bool,
        link_register_value: u32,
        program_counter: u32,
    ) -> Result<Self, DolrusError> {
        let callback_kind = callback_kind_from_boot_phase(boot_phase)?;

        if link_register_value != GAMECUBE_MACHINE_CALLBACK_RETURN_ADDRESS {
            return Err(DolrusError::new(format!(
                "gamecube machine apploader callback completion state link register has 0x{link_register_value:08X} instead of 0x{GAMECUBE_MACHINE_CALLBACK_RETURN_ADDRESS:08X}"
            )));
        }
        if program_counter != GAMECUBE_MACHINE_CALLBACK_RETURN_ADDRESS {
            return Err(DolrusError::new(format!(
                "gamecube machine apploader {} callback completion state program counter has 0x{program_counter:08X} instead of the callback return address 0x{GAMECUBE_MACHINE_CALLBACK_RETURN_ADDRESS:08X}",
                callback_kind.as_str()
            )));
        }

        let return_value_is_required = matches!(
            callback_kind,
            GameCubeMachineApploaderCallbackKind::Main | GameCubeMachineApploaderCallbackKind::Close
        );
        if call_return_value_is_available != return_value_is_required {
            let availability_message = if return_value_is_required {
                format!(
                    "gamecube machine apploader {} callback completion state requires a completed return value in {GAMECUBE_MACHINE_RETURN_VALUE_REGISTER_NAME}",
                    callback_kind.as_str()
                )
            } else {
                format!(
                    "gamecube machine apploader {} callback completion state must not expose a completed return value in {GAMECUBE_MACHINE_RETURN_VALUE_REGISTER_NAME}",
                    callback_kind.as_str()
                )
            };

            return Err(DolrusError::new(availability_message));
        }

        Ok(Self::new(
            callback_kind,
            machine_state_register,
            stack_pointer_register_value,
            small_data_area2_base_register_value,
            small_data_area_base_register_value,
            call_return_value_is_available.then_some(return_value_register_value),
        ))
    }

    pub const fn callback_kind(self) -> GameCubeMachineApploaderCallbackKind {
        self.callback_kind
    }

    pub const fn machine_state_register(self) -> MachineStateRegister {
        self.machine_state_register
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

    pub const fn callback_return_value(self) -> Option<u32> {
        self.callback_return_value
    }

    pub const fn return_value_is_available(self) -> bool {
        self.callback_return_value.is_some()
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
            "gamecube machine apploader callback completion state requires the entry, init, main, or close phase but the current phase is {}",
            boot_phase.as_str()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use super::GameCubeMachineApploaderCallbackCompletionState;
    use crate::{GameCubeMachineApploaderCallbackKind, GameCubeMachineGekkoBootPhase};

    #[test]
    fn reconstructs_a_typed_entry_callback_completion_state() {
        let completion_state = GameCubeMachineApploaderCallbackCompletionState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::Entry,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x815E_DCA8,
            0x814B_5B20,
            0x8120_0040,
            0x814B_4FC0,
            false,
            0,
            0,
        )
        .unwrap();

        assert_eq!(
            completion_state,
            GameCubeMachineApploaderCallbackCompletionState::new(
                GameCubeMachineApploaderCallbackKind::Entry,
                MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
                0x815E_DCA8,
                0x814B_5B20,
                0x814B_4FC0,
                None,
            )
        );
        assert!(!completion_state.return_value_is_available());
    }

    #[test]
    fn reconstructs_a_typed_close_callback_completion_state() {
        let completion_state = GameCubeMachineApploaderCallbackCompletionState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::Close,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0x8000_3100,
            0,
            true,
            0,
            0,
        )
        .unwrap();

        assert_eq!(completion_state.callback_kind(), GameCubeMachineApploaderCallbackKind::Close);
        assert_eq!(completion_state.callback_return_value(), Some(0x8000_3100));
    }

    #[test]
    fn rejects_non_callback_phases() {
        let completion_error = GameCubeMachineApploaderCallbackCompletionState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::MainDolReady,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0x8000_3100,
            0,
            true,
            0,
            0,
        )
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "gamecube machine apploader callback completion state requires the entry, init, main, or close phase but the current phase is main-dol-ready"
        );
    }

    #[test]
    fn rejects_a_drifted_program_counter() {
        let completion_error = GameCubeMachineApploaderCallbackCompletionState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::Init,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0,
            0,
            false,
            0,
            4,
        )
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "gamecube machine apploader init callback completion state program counter has 0x00000004 instead of the callback return address 0x00000000"
        );
    }

    #[test]
    fn rejects_a_missing_main_return_value() {
        let completion_error = GameCubeMachineApploaderCallbackCompletionState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::Main,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            1,
            0,
            false,
            0,
            0,
        )
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "gamecube machine apploader main callback completion state requires a completed return value in r3"
        );
    }

    #[test]
    fn rejects_an_unexpected_entry_return_value() {
        let completion_error = GameCubeMachineApploaderCallbackCompletionState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::Entry,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0x8120_0040,
            0,
            true,
            0,
            0,
        )
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "gamecube machine apploader entry callback completion state must not expose a completed return value in r3"
        );
    }
}
