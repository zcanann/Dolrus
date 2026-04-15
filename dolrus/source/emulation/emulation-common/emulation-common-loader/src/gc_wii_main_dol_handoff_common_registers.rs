use common_errors::DolrusError;
use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GcWiiMainDolHandoffCommonRegisters<'registers> {
    console_label: &'registers str,
    cpu_label: &'registers str,
    stack_pointer_register_name: &'registers str,
    stack_pointer_register_value: u32,
    expected_stack_pointer_register_value: u32,
    stack_pointer_expectation_context: Option<&'registers str>,
    entry_point_register_name: &'registers str,
    entry_point_register_value: u32,
    expected_entry_point_address: u32,
    machine_state_register: MachineStateRegister,
    expected_machine_state_register: MachineStateRegister,
    call_return_value_is_available: bool,
    link_register_value: u32,
    program_counter: u32,
}

impl<'registers> GcWiiMainDolHandoffCommonRegisters<'registers> {
    pub const fn new(
        console_label: &'registers str,
        cpu_label: &'registers str,
        stack_pointer_register_name: &'registers str,
        stack_pointer_register_value: u32,
        expected_stack_pointer_register_value: u32,
        stack_pointer_expectation_context: Option<&'registers str>,
        entry_point_register_name: &'registers str,
        entry_point_register_value: u32,
        expected_entry_point_address: u32,
        machine_state_register: MachineStateRegister,
        expected_machine_state_register: MachineStateRegister,
        call_return_value_is_available: bool,
        link_register_value: u32,
        program_counter: u32,
    ) -> Self {
        Self {
            console_label,
            cpu_label,
            stack_pointer_register_name,
            stack_pointer_register_value,
            expected_stack_pointer_register_value,
            stack_pointer_expectation_context,
            entry_point_register_name,
            entry_point_register_value,
            expected_entry_point_address,
            machine_state_register,
            expected_machine_state_register,
            call_return_value_is_available,
            link_register_value,
            program_counter,
        }
    }
}

pub fn validate_gc_wii_main_dol_handoff_common_registers(common_registers: GcWiiMainDolHandoffCommonRegisters<'_>) -> Result<(), DolrusError> {
    if common_registers.machine_state_register != common_registers.expected_machine_state_register {
        return Err(DolrusError::new(format!(
            "{} {} main DOL handoff machine state register has {} instead of {}",
            common_registers.console_label,
            common_registers.cpu_label,
            format_machine_state_register(common_registers.machine_state_register),
            format_machine_state_register(common_registers.expected_machine_state_register)
        )));
    }
    let stack_pointer_expectation = match common_registers.stack_pointer_expectation_context {
        Some(expectation_context) => format!("{expectation_context} 0x{:08X}", common_registers.expected_stack_pointer_register_value),
        None => format!("0x{:08X}", common_registers.expected_stack_pointer_register_value),
    };
    if common_registers.stack_pointer_register_value != common_registers.expected_stack_pointer_register_value {
        return Err(DolrusError::new(format!(
            "{} {} main DOL handoff {} has 0x{:08X} instead of {}",
            common_registers.console_label,
            common_registers.cpu_label,
            common_registers.stack_pointer_register_name,
            common_registers.stack_pointer_register_value,
            stack_pointer_expectation,
        )));
    }
    if common_registers.entry_point_register_value != common_registers.expected_entry_point_address {
        return Err(DolrusError::new(format!(
            "{} {} main DOL handoff {} has 0x{:08X} instead of the staged entry point 0x{:08X}",
            common_registers.console_label,
            common_registers.cpu_label,
            common_registers.entry_point_register_name,
            common_registers.entry_point_register_value,
            common_registers.expected_entry_point_address,
        )));
    }
    if common_registers.program_counter != common_registers.expected_entry_point_address {
        return Err(DolrusError::new(format!(
            "{} {} main DOL handoff program counter has 0x{:08X} instead of the staged entry point 0x{:08X}",
            common_registers.console_label, common_registers.cpu_label, common_registers.program_counter, common_registers.expected_entry_point_address,
        )));
    }
    if common_registers.call_return_value_is_available {
        return Err(DolrusError::new(format!(
            "{} {} main DOL handoff must not expose a completed call return value after the apploader close result has been consumed",
            common_registers.console_label, common_registers.cpu_label
        )));
    }
    if common_registers.link_register_value != 0 {
        return Err(DolrusError::new(format!(
            "{} {} main DOL handoff link register has 0x{:08X} instead of 0x00000000",
            common_registers.console_label, common_registers.cpu_label, common_registers.link_register_value
        )));
    }

    Ok(())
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

    use super::{GcWiiMainDolHandoffCommonRegisters, validate_gc_wii_main_dol_handoff_common_registers};

    fn build_common_registers() -> GcWiiMainDolHandoffCommonRegisters<'static> {
        GcWiiMainDolHandoffCommonRegisters::new(
            "wii machine",
            "broadway",
            "r1",
            0x816F_FFF0,
            0x816F_FFF0,
            None,
            "r3",
            0x8000_3100,
            0x8000_3100,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            false,
            0,
            0x8000_3100,
        )
    }

    #[test]
    fn validates_matching_common_main_dol_handoff_registers() {
        validate_gc_wii_main_dol_handoff_common_registers(build_common_registers()).unwrap();
    }

    #[test]
    fn rejects_a_drifted_machine_state_register() {
        let validation_error = validate_gc_wii_main_dol_handoff_common_registers(GcWiiMainDolHandoffCommonRegisters::new(
            "gamecube machine",
            "gekko",
            "r1",
            0x816F_FFF0,
            0x816F_FFF0,
            None,
            "r3",
            0x8000_3100,
            0x8000_3100,
            MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            false,
            0,
            0x8000_3100,
        ))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gamecube machine gekko main DOL handoff machine state register has privilege level user with instruction relocation enabled=true and data relocation enabled=true instead of privilege level supervisor with instruction relocation enabled=false and data relocation enabled=false"
        );
    }

    #[test]
    fn rejects_a_drifted_stack_pointer_register_value() {
        let validation_error = validate_gc_wii_main_dol_handoff_common_registers(GcWiiMainDolHandoffCommonRegisters::new(
            "wii machine",
            "broadway",
            "r1",
            0x816F_FFE0,
            0x816F_FFF0,
            None,
            "r3",
            0x8000_3100,
            0x8000_3100,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            false,
            0,
            0x8000_3100,
        ))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "wii machine broadway main DOL handoff r1 has 0x816FFFE0 instead of 0x816FFFF0"
        );
    }

    #[test]
    fn rejects_a_drifted_entry_point_register_value() {
        let validation_error = validate_gc_wii_main_dol_handoff_common_registers(GcWiiMainDolHandoffCommonRegisters::new(
            "gamecube machine",
            "gekko",
            "r1",
            0x816F_FFF0,
            0x816F_FFF0,
            None,
            "r3",
            0x8000_3400,
            0x8000_3100,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            false,
            0,
            0x8000_3100,
        ))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gamecube machine gekko main DOL handoff r3 has 0x80003400 instead of the staged entry point 0x80003100"
        );
    }

    #[test]
    fn rejects_a_drifted_program_counter() {
        let validation_error = validate_gc_wii_main_dol_handoff_common_registers(GcWiiMainDolHandoffCommonRegisters::new(
            "wii machine",
            "broadway",
            "r1",
            0x816F_FFF0,
            0x816F_FFF0,
            None,
            "r3",
            0x8000_3100,
            0x8000_3100,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            false,
            0,
            0x8000_3400,
        ))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "wii machine broadway main DOL handoff program counter has 0x80003400 instead of the staged entry point 0x80003100"
        );
    }

    #[test]
    fn rejects_an_exposed_completed_return_value() {
        let validation_error = validate_gc_wii_main_dol_handoff_common_registers(GcWiiMainDolHandoffCommonRegisters::new(
            "gamecube machine",
            "gekko",
            "r1",
            0x816F_FFF0,
            0x816F_FFF0,
            None,
            "r3",
            0x8000_3100,
            0x8000_3100,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            true,
            0,
            0x8000_3100,
        ))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gamecube machine gekko main DOL handoff must not expose a completed call return value after the apploader close result has been consumed"
        );
    }

    #[test]
    fn rejects_a_nonzero_link_register() {
        let validation_error = validate_gc_wii_main_dol_handoff_common_registers(GcWiiMainDolHandoffCommonRegisters::new(
            "wii machine",
            "broadway",
            "r1",
            0x816F_FFF0,
            0x816F_FFF0,
            None,
            "r3",
            0x8000_3100,
            0x8000_3100,
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            false,
            0x8123_4567,
            0x8000_3100,
        ))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "wii machine broadway main DOL handoff link register has 0x81234567 instead of 0x00000000"
        );
    }
}
