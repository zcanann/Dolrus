use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmRegisterFile};

use super::GbaMachine;

const GBA_BIOS_ENTRY_ADDRESS: u32 = 0x0000_0000;
const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
const GBA_SUPERVISOR_STACK_POINTER: u32 = 0x0300_7FE0;

impl GbaMachine {
    /// Initializes the ARM7TDMI register file for a fresh BIOS boot entry.
    pub fn initialize_bios_boot_state(&mut self) -> Result<(), DolrusError> {
        self.arm7tdmi_register_file = build_bios_boot_register_file()?;
        Ok(())
    }
}

fn build_bios_boot_register_file() -> Result<ArmRegisterFile, DolrusError> {
    let mut register_file = ArmRegisterFile::default();
    let mut program_status_register = register_file.program_status_register();
    program_status_register.set_execution_mode(ArmExecutionMode::Arm);
    program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
    register_file.apply_cpsr(program_status_register)?;

    register_file.write_register(
        ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        pipeline_biased_program_counter(GBA_BIOS_ENTRY_ADDRESS, ArmExecutionMode::Arm),
    )?;
    configure_banked_stack_pointers(&mut register_file)?;
    Ok(register_file)
}

fn configure_banked_stack_pointers(register_file: &mut ArmRegisterFile) -> Result<(), DolrusError> {
    register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, GBA_SYSTEM_STACK_POINTER)?;
    register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
    register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, GBA_IRQ_STACK_POINTER)?;
    register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
    register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, GBA_SUPERVISOR_STACK_POINTER)?;
    register_file.set_privilege_mode(ArmPrivilegeMode::System)
}

fn pipeline_biased_program_counter(
    entry_address: u32,
    execution_mode: ArmExecutionMode,
) -> u32 {
    entry_address.wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2))
}
