use common_errors::DolrusError;
use emulation_arm_core::{
    ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmRegisterFile,
};

use super::super::GbaMachine;

const GBA_SOFT_RESET_CLEARED_IWRAM_START_ADDRESS: u32 = 0x0300_7E00;
const GBA_SOFT_RESET_CLEARED_IWRAM_END_ADDRESS: u32 = 0x0300_8000;
const GBA_SOFT_RESET_REENTRY_FLAG_ADDRESS: u32 = 0x03FF_FFFA;
const GBA_SOFT_RESET_ROM_ENTRY_ADDRESS: u32 = 0x0800_0000;
const GBA_SOFT_RESET_RAM_ENTRY_ADDRESS: u32 = 0x0200_0000;
const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
const GBA_SUPERVISOR_STACK_POINTER: u32 = 0x0300_7FE0;

impl GbaMachine {
    pub(super) fn apply_soft_reset(&mut self) -> Result<(), DolrusError> {
        let reentry_flag = self.memory_map.read_u8(GBA_SOFT_RESET_REENTRY_FLAG_ADDRESS)?;
        let return_address = if reentry_flag == 0 {
            GBA_SOFT_RESET_ROM_ENTRY_ADDRESS
        } else {
            GBA_SOFT_RESET_RAM_ENTRY_ADDRESS
        };

        for address in GBA_SOFT_RESET_CLEARED_IWRAM_START_ADDRESS..GBA_SOFT_RESET_CLEARED_IWRAM_END_ADDRESS {
            self.write_hle_byte(address, 0)?;
        }

        self.arm7tdmi_register_file = build_soft_reset_register_file(return_address)?;
        self.arm7tdmi_audio_mmio_replay_overrun = None;
        self.arm7tdmi_cycle_overrun = 0;
        self.arm7tdmi_execution_enabled = true;
        self.arm7tdmi_irq_entry_delay_remaining_cycles = None;
        self.arm7tdmi_low_power_state = None;
        self.pending_no_bios_intr_wait_interrupt_mask = None;
        self.pending_no_bios_intr_wait_return_state = None;
        self.arm7tdmi_sequential_fetch_queue.clear();
        self.active_game_pak_irq_entry_delay_cycles = None;
        self.pending_game_pak_irq_entry_delay_cycles = None;
        self.arm7tdmi_game_pak_prefetch_state = None;
        self.arm7tdmi_next_instruction_fetch_is_sequential = false;
        self.invalidate_all_runtime_deadlines();
        Ok(())
    }
}

fn build_soft_reset_register_file(return_address: u32) -> Result<ArmRegisterFile, DolrusError> {
    let mut register_file = ArmRegisterFile::default();

    register_file.write_register(ARM_LINK_REGISTER_INDEX, return_address)?;
    register_file.write_register(
        ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        pipeline_biased_program_counter(return_address, ArmExecutionMode::Arm),
    )?;
    register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, GBA_SYSTEM_STACK_POINTER)?;
    register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
    register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, GBA_IRQ_STACK_POINTER)?;
    register_file.write_register(ARM_LINK_REGISTER_INDEX, 0)?;
    register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
    register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, GBA_SUPERVISOR_STACK_POINTER)?;
    register_file.write_register(ARM_LINK_REGISTER_INDEX, 0)?;
    register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
    Ok(register_file)
}

fn pipeline_biased_program_counter(
    entry_address: u32,
    execution_mode: ArmExecutionMode,
) -> u32 {
    entry_address.wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2))
}
