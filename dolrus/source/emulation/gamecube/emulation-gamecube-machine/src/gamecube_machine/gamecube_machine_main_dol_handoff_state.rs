use common_errors::DolrusError;
use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use crate::GameCubeMachineGekkoBootPhase;

const GAMECUBE_MACHINE_STACK_POINTER_REGISTER_NAME: &str = "r1";
const GAMECUBE_MACHINE_SMALL_DATA_AREA2_BASE_REGISTER_NAME: &str = "r2";
const GAMECUBE_MACHINE_ENTRY_POINT_REGISTER_NAME: &str = "r3";
const GAMECUBE_MACHINE_SMALL_DATA_AREA_BASE_REGISTER_NAME: &str = "r13";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GameCubeMachineMainDolHandoffState {
    boot_phase: GameCubeMachineGekkoBootPhase,
    machine_state_register: MachineStateRegister,
    stack_pointer_register_value: u32,
    small_data_area2_base_register_value: u32,
    small_data_area_base_register_value: u32,
    entry_point_address: u32,
}

impl GameCubeMachineMainDolHandoffState {
    pub(crate) const fn new(
        boot_phase: GameCubeMachineGekkoBootPhase,
        machine_state_register: MachineStateRegister,
        stack_pointer_register_value: u32,
        small_data_area2_base_register_value: u32,
        small_data_area_base_register_value: u32,
        entry_point_address: u32,
    ) -> Self {
        Self {
            boot_phase,
            machine_state_register,
            stack_pointer_register_value,
            small_data_area2_base_register_value,
            small_data_area_base_register_value,
            entry_point_address,
        }
    }

    pub(crate) fn from_boot_state_values(
        boot_phase: GameCubeMachineGekkoBootPhase,
        machine_state_register: MachineStateRegister,
        expected_machine_state_register: MachineStateRegister,
        stack_pointer_register_value: u32,
        small_data_area2_base_register_value: u32,
        entry_point_register_value: u32,
        small_data_area_base_register_value: u32,
        expected_stack_pointer_register_value: u32,
        expected_small_data_area2_base_register_value: u32,
        expected_small_data_area_base_register_value: u32,
        expected_entry_point_address: u32,
        call_return_value_is_available: bool,
        link_register_value: u32,
        program_counter: u32,
    ) -> Result<Self, DolrusError> {
        if !matches!(boot_phase, GameCubeMachineGekkoBootPhase::BootDol | GameCubeMachineGekkoBootPhase::MainDolReady) {
            return Err(DolrusError::new(format!(
                "gamecube machine main DOL handoff state requires the boot-dol or main-dol-ready phase but the current phase is {}",
                boot_phase.as_str()
            )));
        }
        if machine_state_register != expected_machine_state_register {
            return Err(DolrusError::new(format!(
                "gamecube machine gekko main DOL handoff machine state register has {} instead of {}",
                format_machine_state_register(machine_state_register),
                format_machine_state_register(expected_machine_state_register)
            )));
        }
        if stack_pointer_register_value != expected_stack_pointer_register_value {
            return Err(DolrusError::new(format!(
                "gamecube machine gekko main DOL handoff {GAMECUBE_MACHINE_STACK_POINTER_REGISTER_NAME} has 0x{stack_pointer_register_value:08X} instead of the retained bootstrap stack pointer 0x{expected_stack_pointer_register_value:08X}"
            )));
        }
        if small_data_area2_base_register_value != expected_small_data_area2_base_register_value {
            return Err(DolrusError::new(format!(
                "gamecube machine gekko main DOL handoff {GAMECUBE_MACHINE_SMALL_DATA_AREA2_BASE_REGISTER_NAME} has 0x{small_data_area2_base_register_value:08X} instead of the retained bootstrap small data area 2 base 0x{expected_small_data_area2_base_register_value:08X}"
            )));
        }
        if entry_point_register_value != expected_entry_point_address {
            return Err(DolrusError::new(format!(
                "gamecube machine gekko main DOL handoff {GAMECUBE_MACHINE_ENTRY_POINT_REGISTER_NAME} has 0x{entry_point_register_value:08X} instead of the staged entry point 0x{expected_entry_point_address:08X}"
            )));
        }
        if small_data_area_base_register_value != expected_small_data_area_base_register_value {
            return Err(DolrusError::new(format!(
                "gamecube machine gekko main DOL handoff {GAMECUBE_MACHINE_SMALL_DATA_AREA_BASE_REGISTER_NAME} has 0x{small_data_area_base_register_value:08X} instead of the retained bootstrap small data area base 0x{expected_small_data_area_base_register_value:08X}"
            )));
        }
        if program_counter != expected_entry_point_address {
            return Err(DolrusError::new(format!(
                "gamecube machine gekko main DOL handoff program counter has 0x{program_counter:08X} instead of the staged entry point 0x{expected_entry_point_address:08X}"
            )));
        }
        if call_return_value_is_available {
            return Err(DolrusError::new(
                "gamecube machine gekko main DOL handoff must not expose a completed call return value after the apploader close result has been consumed",
            ));
        }
        if link_register_value != 0 {
            return Err(DolrusError::new(format!(
                "gamecube machine gekko main DOL handoff link register has 0x{link_register_value:08X} instead of 0x00000000"
            )));
        }

        Ok(Self::new(
            boot_phase,
            machine_state_register,
            stack_pointer_register_value,
            small_data_area2_base_register_value,
            small_data_area_base_register_value,
            expected_entry_point_address,
        ))
    }

    pub(crate) const fn machine_state_register(self) -> MachineStateRegister {
        self.machine_state_register
    }

    #[cfg(test)]
    pub(crate) const fn stack_pointer_register_value(self) -> u32 {
        self.stack_pointer_register_value
    }

    #[cfg(test)]
    pub(crate) const fn small_data_area2_base_register_value(self) -> u32 {
        self.small_data_area2_base_register_value
    }

    #[cfg(test)]
    pub(crate) const fn small_data_area_base_register_value(self) -> u32 {
        self.small_data_area_base_register_value
    }

    pub(crate) const fn entry_point_address(self) -> u32 {
        self.entry_point_address
    }

    #[cfg(test)]
    pub(crate) const fn payload_is_staged(self) -> bool {
        matches!(self.boot_phase, GameCubeMachineGekkoBootPhase::MainDolReady)
    }
}

fn format_machine_state_register(machine_state_register: MachineStateRegister) -> String {
    let privilege_level = match machine_state_register.privilege_level {
        PowerPcPrivilegeLevel::User => "user",
        PowerPcPrivilegeLevel::Supervisor => "supervisor",
    };

    format!(
        "privilege level {privilege_level} with instruction relocation enabled={} and data relocation enabled={}",
        machine_state_register.instruction_relocation_enabled, machine_state_register.data_relocation_enabled
    )
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use super::GameCubeMachineMainDolHandoffState;
    use crate::GameCubeMachineGekkoBootPhase;

    #[test]
    fn reconstructs_a_typed_main_dol_handoff_state_from_boot_dol_values() {
        let handoff_state = GameCubeMachineMainDolHandoffState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0x814B_5B20,
            0x8000_3100,
            0x814B_4FC0,
            0x816F_FFF0,
            0x814B_5B20,
            0x814B_4FC0,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap();

        assert_eq!(
            handoff_state,
            GameCubeMachineMainDolHandoffState::new(
                GameCubeMachineGekkoBootPhase::BootDol,
                MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
                0x816F_FFF0,
                0x814B_5B20,
                0x814B_4FC0,
                0x8000_3100,
            )
        );
        assert_eq!(
            handoff_state.machine_state_register(),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
        );
        assert_eq!(handoff_state.stack_pointer_register_value(), 0x816F_FFF0);
        assert_eq!(handoff_state.small_data_area2_base_register_value(), 0x814B_5B20);
        assert_eq!(handoff_state.small_data_area_base_register_value(), 0x814B_4FC0);
        assert_eq!(handoff_state.entry_point_address(), 0x8000_3100);
        assert!(!handoff_state.payload_is_staged());
    }

    #[test]
    fn reconstructs_a_typed_main_dol_handoff_state_from_main_dol_ready_values() {
        let handoff_state = GameCubeMachineMainDolHandoffState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::MainDolReady,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x815E_DCA8,
            0x814B_5B20,
            0x8000_3100,
            0x814B_4FC0,
            0x815E_DCA8,
            0x814B_5B20,
            0x814B_4FC0,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap();

        assert!(handoff_state.payload_is_staged());
        assert_eq!(handoff_state.stack_pointer_register_value(), 0x815E_DCA8);
        assert_eq!(handoff_state.small_data_area2_base_register_value(), 0x814B_5B20);
        assert_eq!(handoff_state.small_data_area_base_register_value(), 0x814B_4FC0);
    }

    #[test]
    fn rejects_non_main_dol_boundary_phases() {
        let handoff_error = GameCubeMachineMainDolHandoffState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::Close,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0x8000_3100,
            0,
            0x816F_FFF0,
            0,
            0,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "gamecube machine main DOL handoff state requires the boot-dol or main-dol-ready phase but the current phase is close"
        );
    }

    #[test]
    fn rejects_a_drifted_stack_pointer_register_value() {
        let handoff_error = GameCubeMachineMainDolHandoffState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFE0,
            0,
            0x8000_3100,
            0,
            0x816F_FFF0,
            0,
            0,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "gamecube machine gekko main DOL handoff r1 has 0x816FFFE0 instead of the retained bootstrap stack pointer 0x816FFFF0"
        );
    }

    #[test]
    fn rejects_a_drifted_small_data_area2_base_register_value() {
        let handoff_error = GameCubeMachineMainDolHandoffState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x815E_DCA8,
            0x814B_5B00,
            0x8000_3100,
            0x814B_4FC0,
            0x815E_DCA8,
            0x814B_5B20,
            0x814B_4FC0,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "gamecube machine gekko main DOL handoff r2 has 0x814B5B00 instead of the retained bootstrap small data area 2 base 0x814B5B20"
        );
    }

    #[test]
    fn rejects_a_drifted_entry_point_register_value() {
        let handoff_error = GameCubeMachineMainDolHandoffState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0x8000_3400,
            0,
            0x816F_FFF0,
            0,
            0,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "gamecube machine gekko main DOL handoff r3 has 0x80003400 instead of the staged entry point 0x80003100"
        );
    }

    #[test]
    fn rejects_a_drifted_small_data_area_base_register_value() {
        let handoff_error = GameCubeMachineMainDolHandoffState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x815E_DCA8,
            0x814B_5B20,
            0x8000_3100,
            0x814B_4F00,
            0x815E_DCA8,
            0x814B_5B20,
            0x814B_4FC0,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "gamecube machine gekko main DOL handoff r13 has 0x814B4F00 instead of the retained bootstrap small data area base 0x814B4FC0"
        );
    }

    #[test]
    fn rejects_a_drifted_program_counter() {
        let handoff_error = GameCubeMachineMainDolHandoffState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0x8000_3100,
            0,
            0x816F_FFF0,
            0,
            0,
            0x8000_3100,
            false,
            0,
            0x8000_3400,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "gamecube machine gekko main DOL handoff program counter has 0x80003400 instead of the staged entry point 0x80003100"
        );
    }

    #[test]
    fn rejects_a_nonzero_link_register() {
        let handoff_error = GameCubeMachineMainDolHandoffState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::MainDolReady,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0x8000_3100,
            0,
            0x816F_FFF0,
            0,
            0,
            0x8000_3100,
            false,
            0x8123_4567,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "gamecube machine gekko main DOL handoff link register has 0x81234567 instead of 0x00000000"
        );
    }

    #[test]
    fn rejects_an_exposed_completed_return_value_after_the_close_result_has_been_consumed() {
        let handoff_error = GameCubeMachineMainDolHandoffState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0x8000_3100,
            0,
            0x816F_FFF0,
            0,
            0,
            0x8000_3100,
            true,
            0,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "gamecube machine gekko main DOL handoff must not expose a completed call return value after the apploader close result has been consumed"
        );
    }

    #[test]
    fn preserves_bootstrap_register_values_for_post_ipl_handoffs() {
        let handoff_state = GameCubeMachineMainDolHandoffState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::BootDol,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x815E_DCA8,
            0x814B_5B20,
            0x8000_3100,
            0x814B_4FC0,
            0x815E_DCA8,
            0x814B_5B20,
            0x814B_4FC0,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap();

        assert_eq!(handoff_state.stack_pointer_register_value(), 0x815E_DCA8);
        assert_eq!(handoff_state.small_data_area2_base_register_value(), 0x814B_5B20);
        assert_eq!(handoff_state.small_data_area_base_register_value(), 0x814B_4FC0);
    }

    #[test]
    fn rejects_a_drifted_machine_state_register() {
        let handoff_error = GameCubeMachineMainDolHandoffState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::MainDolReady,
            MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            0x816F_FFF0,
            0,
            0x8000_3100,
            0,
            0x816F_FFF0,
            0,
            0,
            0x8000_3100,
            false,
            0,
            0x8000_3100,
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "gamecube machine gekko main DOL handoff machine state register has privilege level user with instruction relocation enabled=true and data relocation enabled=true instead of privilege level supervisor with instruction relocation enabled=false and data relocation enabled=false"
        );
    }
}
