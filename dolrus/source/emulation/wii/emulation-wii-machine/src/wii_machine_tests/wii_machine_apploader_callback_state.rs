use common_errors::DolrusError;
use emulation_common_loader::{GcWiiApploaderCallbackKind, GcWiiApploaderCallbackRegisterUpdate, gc_wii_apploader_callback_register_update};
use emulation_powerpc_core::MachineStateRegister;

use crate::{
    WiiMachineApploaderBootstrapState, WiiMachineApploaderBootstrapSurface, WiiMachineApploaderPhase,
    wii_machine_broadway_boot_state::WII_MACHINE_APPLOADER_STACK_POINTER,
};

const WII_MACHINE_STACK_POINTER_REGISTER_NAME: &str = "r1";
const WII_MACHINE_FIRST_ARGUMENT_REGISTER_NAME: &str = "r3";
const WII_MACHINE_SECOND_ARGUMENT_REGISTER_NAME: &str = "r4";
const WII_MACHINE_THIRD_ARGUMENT_REGISTER_NAME: &str = "r5";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WiiMachineApploaderCallbackState {
    apploader_phase: WiiMachineApploaderPhase,
    machine_state_register: MachineStateRegister,
    stack_pointer_register_value: u32,
    callback_entry_point_address: u32,
    first_argument_register_value: u32,
    second_argument_register_value: u32,
    third_argument_register_value: u32,
}

impl WiiMachineApploaderCallbackState {
    pub(crate) const fn new(
        apploader_phase: WiiMachineApploaderPhase,
        machine_state_register: MachineStateRegister,
        stack_pointer_register_value: u32,
        callback_entry_point_address: u32,
        first_argument_register_value: u32,
        second_argument_register_value: u32,
        third_argument_register_value: u32,
    ) -> Self {
        Self {
            apploader_phase,
            machine_state_register,
            stack_pointer_register_value,
            callback_entry_point_address,
            first_argument_register_value,
            second_argument_register_value,
            third_argument_register_value,
        }
    }

    pub(crate) fn from_boot_state_values(
        apploader_phase: WiiMachineApploaderPhase,
        machine_state_register: MachineStateRegister,
        stack_pointer_register_value: u32,
        first_argument_register_value: u32,
        second_argument_register_value: u32,
        third_argument_register_value: u32,
        call_return_value_is_available: bool,
        link_register_value: u32,
        program_counter: u32,
        apploader_bootstrap_state: WiiMachineApploaderBootstrapState,
    ) -> Result<Self, DolrusError> {
        if !matches!(
            apploader_phase,
            WiiMachineApploaderPhase::Entry | WiiMachineApploaderPhase::Init | WiiMachineApploaderPhase::Main | WiiMachineApploaderPhase::Close
        ) {
            return Err(DolrusError::new(format!(
                "wii machine apploader callback state requires the entry, init, main, or close phase but the current phase is {}",
                apploader_phase.as_str()
            )));
        }
        if stack_pointer_register_value != WII_MACHINE_APPLOADER_STACK_POINTER {
            return Err(DolrusError::new(format!(
                "wii machine apploader callback state {WII_MACHINE_STACK_POINTER_REGISTER_NAME} has 0x{stack_pointer_register_value:08X} instead of 0x{WII_MACHINE_APPLOADER_STACK_POINTER:08X}"
            )));
        }
        if link_register_value != 0 {
            return Err(DolrusError::new(format!(
                "wii machine apploader callback state link register has 0x{link_register_value:08X} instead of 0x00000000"
            )));
        }
        if call_return_value_is_available {
            return Err(DolrusError::new(format!(
                "wii machine apploader {} callback state must not expose a completed return value in {WII_MACHINE_FIRST_ARGUMENT_REGISTER_NAME} while the callback is still in flight",
                apploader_phase.as_str()
            )));
        }

        let apploader_bootstrap_surface = WiiMachineApploaderBootstrapSurface::new();
        let function_table = apploader_bootstrap_state.entry_function_table();
        let callback_register_update = gc_wii_apploader_callback_register_update(&apploader_bootstrap_surface, shared_callback_kind(apploader_phase));
        match apploader_phase {
            WiiMachineApploaderPhase::Entry => {
                if program_counter == 0 {
                    return Err(DolrusError::new(
                        "wii machine apploader entry callback state program counter is 0x00000000 instead of a staged nonzero entry address",
                    ));
                }
                validate_callback_register_update(
                    "entry",
                    callback_register_update,
                    first_argument_register_value,
                    second_argument_register_value,
                    third_argument_register_value,
                )?;
            }
            WiiMachineApploaderPhase::Init => {
                validate_populated_callback_word(
                    apploader_phase,
                    apploader_bootstrap_surface.init_function_pointer_address(),
                    function_table.init_function_address(),
                    "init",
                )?;
                validate_callback_entry_point(apploader_phase, program_counter, function_table.init_function_address())?;
                validate_callback_register_update(
                    "init",
                    callback_register_update,
                    first_argument_register_value,
                    second_argument_register_value,
                    third_argument_register_value,
                )?;
            }
            WiiMachineApploaderPhase::Main => {
                validate_populated_callback_word(
                    apploader_phase,
                    apploader_bootstrap_surface.main_function_pointer_address(),
                    function_table.main_function_address(),
                    "main",
                )?;
                validate_callback_entry_point(apploader_phase, program_counter, function_table.main_function_address())?;
                validate_callback_register_update(
                    "main",
                    callback_register_update,
                    first_argument_register_value,
                    second_argument_register_value,
                    third_argument_register_value,
                )?;
            }
            WiiMachineApploaderPhase::Close => {
                validate_populated_callback_word(
                    apploader_phase,
                    apploader_bootstrap_surface.close_function_pointer_address(),
                    function_table.close_function_address(),
                    "close",
                )?;
                validate_callback_entry_point(apploader_phase, program_counter, function_table.close_function_address())?;
            }
            WiiMachineApploaderPhase::NotStarted | WiiMachineApploaderPhase::BootDol | WiiMachineApploaderPhase::MainDolReady => unreachable!(),
        }

        Ok(Self::new(
            apploader_phase,
            machine_state_register,
            stack_pointer_register_value,
            program_counter,
            first_argument_register_value,
            second_argument_register_value,
            third_argument_register_value,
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

fn shared_callback_kind(apploader_phase: WiiMachineApploaderPhase) -> GcWiiApploaderCallbackKind {
    match apploader_phase {
        WiiMachineApploaderPhase::Entry => GcWiiApploaderCallbackKind::Entry,
        WiiMachineApploaderPhase::Init => GcWiiApploaderCallbackKind::Init,
        WiiMachineApploaderPhase::Main => GcWiiApploaderCallbackKind::Main,
        WiiMachineApploaderPhase::Close => GcWiiApploaderCallbackKind::Close,
        WiiMachineApploaderPhase::NotStarted | WiiMachineApploaderPhase::BootDol | WiiMachineApploaderPhase::MainDolReady => {
            unreachable!()
        }
    }
}

fn validate_callback_register_update(
    callback_label: &str,
    callback_register_update: GcWiiApploaderCallbackRegisterUpdate,
    first_argument_register_value: u32,
    second_argument_register_value: u32,
    third_argument_register_value: u32,
) -> Result<(), DolrusError> {
    if let Some(expected_register_value) = callback_register_update.first_argument_register_value() {
        validate_argument_register_value(
            callback_label,
            WII_MACHINE_FIRST_ARGUMENT_REGISTER_NAME,
            first_argument_register_value,
            expected_register_value,
        )?;
    }
    if let Some(expected_register_value) = callback_register_update.second_argument_register_value() {
        validate_argument_register_value(
            callback_label,
            WII_MACHINE_SECOND_ARGUMENT_REGISTER_NAME,
            second_argument_register_value,
            expected_register_value,
        )?;
    }
    if let Some(expected_register_value) = callback_register_update.third_argument_register_value() {
        validate_argument_register_value(
            callback_label,
            WII_MACHINE_THIRD_ARGUMENT_REGISTER_NAME,
            third_argument_register_value,
            expected_register_value,
        )?;
    }

    Ok(())
}

fn validate_populated_callback_word(
    apploader_phase: WiiMachineApploaderPhase,
    callback_word_address: u32,
    callback_function_address: u32,
    callback_label: &str,
) -> Result<(), DolrusError> {
    if callback_function_address == 0 {
        return Err(DolrusError::new(format!(
            "wii machine apploader {callback_label} function word at 0x{callback_word_address:08X} is still zero even though the current phase is {}",
            apploader_phase.as_str()
        )));
    }

    Ok(())
}

fn validate_callback_entry_point(
    apploader_phase: WiiMachineApploaderPhase,
    callback_entry_point_address: u32,
    expected_callback_entry_point_address: u32,
) -> Result<(), DolrusError> {
    if callback_entry_point_address != expected_callback_entry_point_address {
        return Err(DolrusError::new(format!(
            "wii machine apploader {} callback state program counter has 0x{callback_entry_point_address:08X} but the staged callback entry point is 0x{expected_callback_entry_point_address:08X}",
            apploader_phase.as_str()
        )));
    }

    Ok(())
}

fn validate_argument_register_value(
    callback_label: &str,
    register_name: &str,
    register_value: u32,
    expected_register_value: u32,
) -> Result<(), DolrusError> {
    if register_value != expected_register_value {
        return Err(DolrusError::new(format!(
            "wii machine apploader {callback_label} callback state {register_name} has 0x{register_value:08X} instead of 0x{expected_register_value:08X}"
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use super::WiiMachineApploaderCallbackState;
    use crate::{WiiMachineApploaderBootstrapState, WiiMachineApploaderPhase};

    #[test]
    fn reconstructs_a_typed_entry_callback_state() {
        let callback_state = WiiMachineApploaderCallbackState::from_boot_state_values(
            WiiMachineApploaderPhase::Entry,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8000_4000,
            0x8000_4004,
            0x8000_4008,
            false,
            0,
            0x8120_0000,
            WiiMachineApploaderBootstrapState::new(0, 0, 0, 0, 0, 0),
        )
        .unwrap();

        assert_eq!(callback_state.apploader_phase(), WiiMachineApploaderPhase::Entry);
        assert_eq!(callback_state.stack_pointer_register_value(), 0x816F_FFF0);
        assert_eq!(callback_state.callback_entry_point_address(), 0x8120_0000);
        assert_eq!(callback_state.first_argument_register_value(), 0x8000_4000);
        assert_eq!(callback_state.second_argument_register_value(), 0x8000_4004);
        assert_eq!(callback_state.third_argument_register_value(), 0x8000_4008);
        assert_eq!(
            callback_state.machine_state_register(),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
        );
    }

    #[test]
    fn reconstructs_a_typed_main_callback_state() {
        let callback_state = WiiMachineApploaderCallbackState::from_boot_state_values(
            WiiMachineApploaderPhase::Main,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8130_0004,
            0x8130_0008,
            0x8130_000C,
            false,
            0,
            0x8120_0098,
            WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0, 0, 0),
        )
        .unwrap();

        assert_eq!(callback_state.apploader_phase(), WiiMachineApploaderPhase::Main);
        assert_eq!(callback_state.callback_entry_point_address(), 0x8120_0098);
        assert_eq!(callback_state.first_argument_register_value(), 0x8130_0004);
        assert_eq!(callback_state.second_argument_register_value(), 0x8130_0008);
        assert_eq!(callback_state.third_argument_register_value(), 0x8130_000C);
    }

    #[test]
    fn rejects_non_callback_phases() {
        let callback_error = WiiMachineApploaderCallbackState::from_boot_state_values(
            WiiMachineApploaderPhase::MainDolReady,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0,
            0,
            false,
            0,
            0x8000_3100,
            WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0, 0, 0),
        )
        .unwrap_err();

        assert_eq!(
            callback_error.message(),
            "wii machine apploader callback state requires the entry, init, main, or close phase but the current phase is main-dol-ready"
        );
    }

    #[test]
    fn rejects_a_drifted_stack_pointer_register_value() {
        let callback_error = WiiMachineApploaderCallbackState::from_boot_state_values(
            WiiMachineApploaderPhase::Init,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFE0,
            0x8130_0000,
            0x8000_4004,
            0x8000_4008,
            false,
            0,
            0x8120_0040,
            WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0, 0, 0),
        )
        .unwrap_err();

        assert_eq!(
            callback_error.message(),
            "wii machine apploader callback state r1 has 0x816FFFE0 instead of 0x816FFFF0"
        );
    }

    #[test]
    fn rejects_a_drifted_main_transfer_length_pointer_argument() {
        let callback_error = WiiMachineApploaderCallbackState::from_boot_state_values(
            WiiMachineApploaderPhase::Main,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8130_0004,
            0x8130_0010,
            0x8130_000C,
            false,
            0,
            0x8120_0098,
            WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0, 0, 0),
        )
        .unwrap_err();

        assert_eq!(
            callback_error.message(),
            "wii machine apploader main callback state r4 has 0x81300010 instead of 0x81300008"
        );
    }

    #[test]
    fn rejects_a_close_callback_program_counter_that_no_longer_matches_the_function_table() {
        let callback_error = WiiMachineApploaderCallbackState::from_boot_state_values(
            WiiMachineApploaderPhase::Close,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0,
            0,
            false,
            0,
            0x8120_00A4,
            WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0, 0, 0),
        )
        .unwrap_err();

        assert_eq!(
            callback_error.message(),
            "wii machine apploader close callback state program counter has 0x812000A4 but the staged callback entry point is 0x812000A0"
        );
    }

    #[test]
    fn rejects_a_callback_state_with_an_unexpected_completed_return_value() {
        let callback_error = WiiMachineApploaderCallbackState::from_boot_state_values(
            WiiMachineApploaderPhase::Main,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8130_0004,
            0x8130_0008,
            0x8130_000C,
            true,
            0,
            0x8120_0098,
            WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0, 0, 0),
        )
        .unwrap_err();

        assert_eq!(
            callback_error.message(),
            "wii machine apploader main callback state must not expose a completed return value in r3 while the callback is still in flight"
        );
    }
}
