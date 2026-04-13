use common_errors::DolrusError;
use emulation_powerpc_core::MachineStateRegister;

use crate::{WiiMachineApploaderPhase, wii_machine_broadway_boot_state::WII_MACHINE_APPLOADER_STACK_POINTER};

const WII_MACHINE_STACK_POINTER_REGISTER_NAME: &str = "r1";
const WII_MACHINE_RETURN_VALUE_REGISTER_NAME: &str = "r3";
const WII_MACHINE_CALLBACK_RETURN_ADDRESS: u32 = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiMachineApploaderCallbackCompletionState {
    apploader_phase: WiiMachineApploaderPhase,
    machine_state_register: MachineStateRegister,
    stack_pointer_register_value: u32,
    callback_return_value: Option<u32>,
}

impl WiiMachineApploaderCallbackCompletionState {
    pub(crate) const fn new(
        apploader_phase: WiiMachineApploaderPhase,
        machine_state_register: MachineStateRegister,
        stack_pointer_register_value: u32,
        callback_return_value: Option<u32>,
    ) -> Self {
        Self {
            apploader_phase,
            machine_state_register,
            stack_pointer_register_value,
            callback_return_value,
        }
    }

    pub(crate) fn from_boot_state_values(
        apploader_phase: WiiMachineApploaderPhase,
        machine_state_register: MachineStateRegister,
        stack_pointer_register_value: u32,
        return_value_register_value: u32,
        call_return_value_is_available: bool,
        link_register_value: u32,
        program_counter: u32,
    ) -> Result<Self, DolrusError> {
        if !matches!(
            apploader_phase,
            WiiMachineApploaderPhase::Entry | WiiMachineApploaderPhase::Init | WiiMachineApploaderPhase::Main | WiiMachineApploaderPhase::Close
        ) {
            return Err(DolrusError::new(format!(
                "wii machine apploader callback completion state requires the entry, init, main, or close phase but the current phase is {}",
                apploader_phase.as_str()
            )));
        }
        if stack_pointer_register_value != WII_MACHINE_APPLOADER_STACK_POINTER {
            return Err(DolrusError::new(format!(
                "wii machine apploader callback completion state {WII_MACHINE_STACK_POINTER_REGISTER_NAME} has 0x{stack_pointer_register_value:08X} instead of 0x{WII_MACHINE_APPLOADER_STACK_POINTER:08X}"
            )));
        }
        if link_register_value != WII_MACHINE_CALLBACK_RETURN_ADDRESS {
            return Err(DolrusError::new(format!(
                "wii machine apploader callback completion state link register has 0x{link_register_value:08X} instead of 0x{WII_MACHINE_CALLBACK_RETURN_ADDRESS:08X}"
            )));
        }
        if program_counter != WII_MACHINE_CALLBACK_RETURN_ADDRESS {
            return Err(DolrusError::new(format!(
                "wii machine apploader {} callback completion state program counter has 0x{program_counter:08X} instead of the callback return address 0x{WII_MACHINE_CALLBACK_RETURN_ADDRESS:08X}",
                apploader_phase.as_str()
            )));
        }

        let return_value_is_required = matches!(apploader_phase, WiiMachineApploaderPhase::Main | WiiMachineApploaderPhase::Close);
        if call_return_value_is_available != return_value_is_required {
            let availability_message = if return_value_is_required {
                format!(
                    "wii machine apploader {} callback completion state requires a completed return value in {WII_MACHINE_RETURN_VALUE_REGISTER_NAME}",
                    apploader_phase.as_str()
                )
            } else {
                format!(
                    "wii machine apploader {} callback completion state must not expose a completed return value in {WII_MACHINE_RETURN_VALUE_REGISTER_NAME}",
                    apploader_phase.as_str()
                )
            };

            return Err(DolrusError::new(availability_message));
        }

        Ok(Self::new(
            apploader_phase,
            machine_state_register,
            stack_pointer_register_value,
            call_return_value_is_available.then_some(return_value_register_value),
        ))
    }

    pub const fn apploader_phase(self) -> WiiMachineApploaderPhase {
        self.apploader_phase
    }

    pub const fn machine_state_register(self) -> MachineStateRegister {
        self.machine_state_register
    }

    pub const fn stack_pointer_register_value(self) -> u32 {
        self.stack_pointer_register_value
    }

    pub const fn callback_return_value(self) -> Option<u32> {
        self.callback_return_value
    }

    pub const fn return_value_is_available(self) -> bool {
        self.callback_return_value.is_some()
    }
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use super::WiiMachineApploaderCallbackCompletionState;
    use crate::WiiMachineApploaderPhase;

    #[test]
    fn reconstructs_a_typed_entry_callback_completion_state() {
        let completion_state = WiiMachineApploaderCallbackCompletionState::from_boot_state_values(
            WiiMachineApploaderPhase::Entry,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8120_0040,
            false,
            0,
            0,
        )
        .unwrap();

        assert_eq!(
            completion_state,
            WiiMachineApploaderCallbackCompletionState::new(
                WiiMachineApploaderPhase::Entry,
                MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
                0x816F_FFF0,
                None,
            )
        );
        assert!(!completion_state.return_value_is_available());
    }

    #[test]
    fn reconstructs_a_typed_close_callback_completion_state() {
        let completion_state = WiiMachineApploaderCallbackCompletionState::from_boot_state_values(
            WiiMachineApploaderPhase::Close,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8000_3100,
            true,
            0,
            0,
        )
        .unwrap();

        assert_eq!(completion_state.apploader_phase(), WiiMachineApploaderPhase::Close);
        assert_eq!(completion_state.callback_return_value(), Some(0x8000_3100));
    }

    #[test]
    fn rejects_non_callback_phases() {
        let completion_error = WiiMachineApploaderCallbackCompletionState::from_boot_state_values(
            WiiMachineApploaderPhase::MainDolReady,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8000_3100,
            true,
            0,
            0,
        )
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "wii machine apploader callback completion state requires the entry, init, main, or close phase but the current phase is main-dol-ready"
        );
    }

    #[test]
    fn rejects_a_drifted_program_counter() {
        let completion_error = WiiMachineApploaderCallbackCompletionState::from_boot_state_values(
            WiiMachineApploaderPhase::Init,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            false,
            0,
            4,
        )
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "wii machine apploader init callback completion state program counter has 0x00000004 instead of the callback return address 0x00000000"
        );
    }

    #[test]
    fn rejects_a_missing_main_return_value() {
        let completion_error = WiiMachineApploaderCallbackCompletionState::from_boot_state_values(
            WiiMachineApploaderPhase::Main,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            1,
            false,
            0,
            0,
        )
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "wii machine apploader main callback completion state requires a completed return value in r3"
        );
    }

    #[test]
    fn rejects_an_unexpected_entry_return_value() {
        let completion_error = WiiMachineApploaderCallbackCompletionState::from_boot_state_values(
            WiiMachineApploaderPhase::Entry,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8120_0040,
            true,
            0,
            0,
        )
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "wii machine apploader entry callback completion state must not expose a completed return value in r3"
        );
    }
}
