use common_errors::DolrusError;
use emulation_powerpc_core::MachineStateRegister;

use crate::{WiiMachineApploaderPhase, wii_machine_broadway_boot_state::WII_MACHINE_APPLOADER_STACK_POINTER};

const WII_MACHINE_STACK_POINTER_REGISTER_NAME: &str = "r1";
const WII_MACHINE_ENTRY_POINT_REGISTER_NAME: &str = "r3";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WiiMachineMainDolHandoffState {
    apploader_phase: WiiMachineApploaderPhase,
    machine_state_register: MachineStateRegister,
    stack_pointer_register_value: u32,
    entry_point_address: u32,
}

impl WiiMachineMainDolHandoffState {
    pub(crate) const fn new(
        apploader_phase: WiiMachineApploaderPhase,
        machine_state_register: MachineStateRegister,
        stack_pointer_register_value: u32,
        entry_point_address: u32,
    ) -> Self {
        Self {
            apploader_phase,
            machine_state_register,
            stack_pointer_register_value,
            entry_point_address,
        }
    }

    pub(crate) fn from_boot_state_values(
        apploader_phase: WiiMachineApploaderPhase,
        machine_state_register: MachineStateRegister,
        expected_machine_state_register: MachineStateRegister,
        stack_pointer_register_value: u32,
        entry_point_register_value: u32,
        expected_entry_point_address: u32,
        call_return_value_is_available: bool,
        link_register_value: u32,
        program_counter: u32,
    ) -> Result<Self, DolrusError> {
        if !matches!(apploader_phase, WiiMachineApploaderPhase::BootDol | WiiMachineApploaderPhase::MainDolReady) {
            return Err(DolrusError::new(format!(
                "wii machine main DOL handoff state requires the boot-dol or main-dol-ready phase but the current phase is {}",
                apploader_phase.as_str()
            )));
        }
        if machine_state_register != expected_machine_state_register {
            return Err(DolrusError::new(format!(
                "wii machine broadway main DOL handoff machine state register has {} instead of {}",
                format_machine_state_register(machine_state_register),
                format_machine_state_register(expected_machine_state_register)
            )));
        }
        if stack_pointer_register_value != WII_MACHINE_APPLOADER_STACK_POINTER {
            return Err(DolrusError::new(format!(
                "wii machine broadway main DOL handoff {WII_MACHINE_STACK_POINTER_REGISTER_NAME} has 0x{stack_pointer_register_value:08X} instead of 0x{WII_MACHINE_APPLOADER_STACK_POINTER:08X}"
            )));
        }
        if entry_point_register_value != expected_entry_point_address {
            return Err(DolrusError::new(format!(
                "wii machine broadway main DOL handoff {WII_MACHINE_ENTRY_POINT_REGISTER_NAME} has 0x{entry_point_register_value:08X} instead of the staged entry point 0x{expected_entry_point_address:08X}"
            )));
        }
        if program_counter != expected_entry_point_address {
            return Err(DolrusError::new(format!(
                "wii machine broadway main DOL handoff program counter has 0x{program_counter:08X} instead of the staged entry point 0x{expected_entry_point_address:08X}"
            )));
        }
        if call_return_value_is_available {
            return Err(DolrusError::new(
                "wii machine broadway main DOL handoff must not expose a completed call return value after the apploader close result has been consumed",
            ));
        }
        if link_register_value != 0 {
            return Err(DolrusError::new(format!(
                "wii machine broadway main DOL handoff link register has 0x{link_register_value:08X} instead of 0x00000000"
            )));
        }

        Ok(Self::new(
            apploader_phase,
            machine_state_register,
            stack_pointer_register_value,
            expected_entry_point_address,
        ))
    }

    #[cfg(test)]
    pub(crate) const fn apploader_phase(self) -> WiiMachineApploaderPhase {
        self.apploader_phase
    }

    #[cfg(test)]
    pub(crate) const fn machine_state_register(self) -> MachineStateRegister {
        self.machine_state_register
    }

    #[cfg(test)]
    pub(crate) const fn stack_pointer_register_value(self) -> u32 {
        self.stack_pointer_register_value
    }

    pub(crate) const fn entry_point_address(self) -> u32 {
        self.entry_point_address
    }

    #[cfg(test)]
    pub(crate) const fn payload_is_staged(self) -> bool {
        matches!(self.apploader_phase, WiiMachineApploaderPhase::MainDolReady)
    }
}

fn format_machine_state_register(machine_state_register: MachineStateRegister) -> String {
    let privilege_level = match machine_state_register.privilege_level {
        emulation_powerpc_core::PowerPcPrivilegeLevel::User => "user",
        emulation_powerpc_core::PowerPcPrivilegeLevel::Supervisor => "supervisor",
    };

    format!(
        "privilege level {privilege_level} with instruction relocation enabled={} and data relocation enabled={}",
        machine_state_register.instruction_relocation_enabled, machine_state_register.data_relocation_enabled
    )
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use super::WiiMachineMainDolHandoffState;
    use crate::WiiMachineApploaderPhase;

    #[test]
    fn reconstructs_a_typed_main_dol_handoff_state_from_boot_dol_values() {
        let handoff_state = WiiMachineMainDolHandoffState::from_boot_state_values(
            WiiMachineApploaderPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8000_3100,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap();

        assert_eq!(
            handoff_state,
            WiiMachineMainDolHandoffState::new(
                WiiMachineApploaderPhase::BootDol,
                MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
                0x816F_FFF0,
                0x8000_3100,
            )
        );
        assert_eq!(handoff_state.apploader_phase(), WiiMachineApploaderPhase::BootDol);
        assert!(!handoff_state.payload_is_staged());
        assert_eq!(handoff_state.entry_point_address(), 0x8000_3100);
        assert_eq!(handoff_state.stack_pointer_register_value(), 0x816F_FFF0);
        assert_eq!(
            handoff_state.machine_state_register(),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
        );
    }

    #[test]
    fn reconstructs_a_typed_main_dol_handoff_state_from_main_dol_ready_values() {
        let handoff_state = WiiMachineMainDolHandoffState::from_boot_state_values(
            WiiMachineApploaderPhase::MainDolReady,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8000_3100,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap();

        assert_eq!(handoff_state.apploader_phase(), WiiMachineApploaderPhase::MainDolReady);
        assert!(handoff_state.payload_is_staged());
    }

    #[test]
    fn rejects_non_main_dol_boundary_phases() {
        let handoff_error = WiiMachineMainDolHandoffState::from_boot_state_values(
            WiiMachineApploaderPhase::Close,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8000_3100,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine main DOL handoff state requires the boot-dol or main-dol-ready phase but the current phase is close"
        );
    }

    #[test]
    fn rejects_a_drifted_stack_pointer_register_value() {
        let handoff_error = WiiMachineMainDolHandoffState::from_boot_state_values(
            WiiMachineApploaderPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFE0,
            0x8000_3100,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine broadway main DOL handoff r1 has 0x816FFFE0 instead of 0x816FFFF0"
        );
    }

    #[test]
    fn rejects_a_drifted_entry_point_register_value() {
        let handoff_error = WiiMachineMainDolHandoffState::from_boot_state_values(
            WiiMachineApploaderPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8000_3400,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine broadway main DOL handoff r3 has 0x80003400 instead of the staged entry point 0x80003100"
        );
    }

    #[test]
    fn rejects_a_drifted_program_counter() {
        let handoff_error = WiiMachineMainDolHandoffState::from_boot_state_values(
            WiiMachineApploaderPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8000_3100,
            0x8000_3100,
            false,
            0,
            0x8000_3400,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine broadway main DOL handoff program counter has 0x80003400 instead of the staged entry point 0x80003100"
        );
    }

    #[test]
    fn rejects_a_nonzero_link_register() {
        let handoff_error = WiiMachineMainDolHandoffState::from_boot_state_values(
            WiiMachineApploaderPhase::MainDolReady,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8000_3100,
            0x8000_3100,
            false,
            0x8123_4567,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine broadway main DOL handoff link register has 0x81234567 instead of 0x00000000"
        );
    }

    #[test]
    fn rejects_an_exposed_completed_return_value_after_the_close_result_has_been_consumed() {
        let handoff_error = WiiMachineMainDolHandoffState::from_boot_state_values(
            WiiMachineApploaderPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8000_3100,
            0x8000_3100,
            true,
            0,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine broadway main DOL handoff must not expose a completed call return value after the apploader close result has been consumed"
        );
    }

    #[test]
    fn rejects_a_drifted_machine_state_register() {
        let handoff_error = WiiMachineMainDolHandoffState::from_boot_state_values(
            WiiMachineApploaderPhase::MainDolReady,
            MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x8000_3100,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine broadway main DOL handoff machine state register has privilege level user with instruction relocation enabled=true and data relocation enabled=true instead of privilege level supervisor with instruction relocation enabled=false and data relocation enabled=false"
        );
    }
}
