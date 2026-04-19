use common_errors::DolrusError;
use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;

use super::{GbaMachine, arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState};
use crate::{GbaMachineLowPowerState, GbaMachineRuntimeState};

const GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS: u32 = 0x03FF_FFF8;
const GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS: u32 = 0x03FF_FFFC;
const GBA_SHARED_CALLBACK_GATE_BYTE_ADDRESS: u32 = 0x0300_0C28;
const GBA_SHARED_CALLBACK_ALTERNATE_STACK_WORD_ADDRESS: u32 = 0x0300_0C6C;
const GBA_SHARED_CALLBACK_SAVED_STACK_WORD_ADDRESS: u32 = 0x0300_0C70;
const GBA_SHARED_CALLBACK_SAVED_CONTEXT_WORD_ADDRESS: u32 = 0x0300_0C74;
const GBA_SHARED_CALLBACK_ENTRY_WORD_ADDRESS: u32 = 0x0300_0C78;
const GBA_SHARED_CALLBACK_COUNTER_HALFWORD_ADDRESS: u32 = 0x0300_0C7C;

impl GbaMachine {
    pub fn runtime_state(&self) -> Result<GbaMachineRuntimeState, DolrusError> {
        let program_status_register = self.arm7tdmi_register_file().program_status_register();
        let execution_mode = program_status_register.execution_mode();
        let privilege_mode = program_status_register.try_privilege_mode()?;
        let current_instruction_address = if self.arm7tdmi_execution_enabled {
            Some(
                self.arm7tdmi_register_file()
                    .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
                    .wrapping_sub(execution_mode.instruction_width_bytes().wrapping_mul(2)),
            )
        } else {
            None
        };
        let no_bios_irq_acknowledge_flags_raw_value = self
            .memory_map
            .read_halfword(GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS)?;
        let no_bios_irq_handler_pointer_raw_value = self
            .memory_map
            .read_word(GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS)?;
        let shared_callback_gate_byte_raw_value = self.memory_map.read_u8(GBA_SHARED_CALLBACK_GATE_BYTE_ADDRESS)?;
        let shared_callback_alternate_stack_word_raw_value = self
            .memory_map
            .read_word(GBA_SHARED_CALLBACK_ALTERNATE_STACK_WORD_ADDRESS)?;
        let shared_callback_saved_stack_word_raw_value = self
            .memory_map
            .read_word(GBA_SHARED_CALLBACK_SAVED_STACK_WORD_ADDRESS)?;
        let shared_callback_saved_context_word_raw_value = self
            .memory_map
            .read_word(GBA_SHARED_CALLBACK_SAVED_CONTEXT_WORD_ADDRESS)?;
        let shared_callback_entry_word_raw_value = self
            .memory_map
            .read_word(GBA_SHARED_CALLBACK_ENTRY_WORD_ADDRESS)?;
        let shared_callback_counter_halfword_raw_value = self
            .memory_map
            .read_halfword(GBA_SHARED_CALLBACK_COUNTER_HALFWORD_ADDRESS)?;
        let (master_interrupt_enable_raw_value, interrupt_enable_raw_value, interrupt_request_raw_value, post_boot_flag) =
            self.memory_map.with_io_register_bank(|register_bank| {
                Ok((
                    register_bank.master_interrupt_enable(),
                    register_bank.interrupt_enable(),
                    register_bank.interrupt_request(),
                    register_bank.post_boot_flag(),
                ))
            })?;

        Ok(GbaMachineRuntimeState::new(
            self.arm7tdmi_execution_enabled,
            current_instruction_address,
            execution_mode,
            privilege_mode,
            program_status_register.irq_disabled(),
            map_low_power_state(self.arm7tdmi_low_power_state),
            self.pending_no_bios_intr_wait_interrupt_mask,
            no_bios_irq_acknowledge_flags_raw_value,
            no_bios_irq_handler_pointer_raw_value,
            shared_callback_gate_byte_raw_value,
            shared_callback_alternate_stack_word_raw_value,
            shared_callback_saved_stack_word_raw_value,
            shared_callback_saved_context_word_raw_value,
            shared_callback_entry_word_raw_value,
            shared_callback_counter_halfword_raw_value,
            master_interrupt_enable_raw_value,
            interrupt_enable_raw_value,
            interrupt_request_raw_value,
            post_boot_flag,
        ))
    }
}

const fn map_low_power_state(low_power_state: Option<GbaMachineArm7tdmiLowPowerState>) -> Option<GbaMachineLowPowerState> {
    match low_power_state {
        Some(GbaMachineArm7tdmiLowPowerState::Halt) => Some(GbaMachineLowPowerState::Halt),
        Some(GbaMachineArm7tdmiLowPowerState::Stop) => Some(GbaMachineLowPowerState::Stop),
        None => None,
    }
}
