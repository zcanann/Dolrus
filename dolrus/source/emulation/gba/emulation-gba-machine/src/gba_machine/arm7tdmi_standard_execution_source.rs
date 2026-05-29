use common_errors::DolrusError;
use emulation_arm_core::ArmExecutionMode;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::{GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiConsumedActiveBlockTailCursor};
use super::arm7tdmi_decode_cache::CachedDecodedInstruction;
use super::arm7tdmi_instruction_addressing::{instruction_address_for_execution, is_bios_address};
use crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionStep;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiStandardExecutionSource {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
}

impl GbaMachineArm7tdmiStandardExecutionSource {
    pub(in crate::gba_machine) const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Self {
        Self {
            instruction_address,
            execution_mode,
        }
    }

    pub(super) const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }
}

pub(super) const fn standard_execution_source_from_consumed_active_block_tail_cursor(
    consumed_tail_cursor: &GbaMachineArm7tdmiConsumedActiveBlockTailCursor,
) -> GbaMachineArm7tdmiStandardExecutionSource {
    GbaMachineArm7tdmiStandardExecutionSource::new(consumed_tail_cursor.instruction_address(), consumed_tail_cursor.execution_mode())
}

impl GbaMachine {
    pub(super) fn standard_arm7tdmi_execution_source_for_current_execution(&self) -> Result<GbaMachineArm7tdmiStandardExecutionSource, DolrusError> {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, execution_mode)?;

        Ok(GbaMachineArm7tdmiStandardExecutionSource::new(instruction_address, execution_mode))
    }

    pub(super) fn peek_cached_arm7tdmi_decoded_instruction_for_current_execution(&mut self) -> Result<Option<CachedDecodedInstruction>, DolrusError> {
        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)
    }

    pub(super) fn peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(
        &mut self,
        standard_execution_source: GbaMachineArm7tdmiStandardExecutionSource,
    ) -> Result<Option<CachedDecodedInstruction>, DolrusError> {
        let execution_mode = standard_execution_source.execution_mode();
        let instruction_address = standard_execution_source.instruction_address();
        if is_bios_address(instruction_address) {
            return Ok(None);
        }

        self.cached_arm7tdmi_decoded_instruction_for_execution_address(instruction_address, execution_mode)
    }

    pub(super) fn active_arm7tdmi_block_tail_cursor_for_current_execution(&mut self) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailCursor>, DolrusError> {
        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        Ok(self.active_arm7tdmi_block_tail_cursor_for_standard_execution_source(standard_execution_source))
    }

    pub(super) fn active_arm7tdmi_block_tail_cursor_for_standard_execution_source(
        &mut self,
        standard_execution_source: GbaMachineArm7tdmiStandardExecutionSource,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        let execution_mode = standard_execution_source.execution_mode();
        let instruction_address = standard_execution_source.instruction_address();
        let active_block_tail_cursor = self.active_arm7tdmi_block_tail_cursor_for_execution(execution_mode, instruction_address);
        self.arm7tdmi_performance_counters
            .record_active_block_tail_cursor_lookup(active_block_tail_cursor.is_some());
        active_block_tail_cursor
    }

    pub(super) fn active_or_activated_arm7tdmi_block_tail_cursor_for_standard_execution_source(
        &mut self,
        standard_execution_source: GbaMachineArm7tdmiStandardExecutionSource,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailCursor>, DolrusError> {
        let execution_mode = standard_execution_source.execution_mode();
        let instruction_address = standard_execution_source.instruction_address();
        let active_block_tail_cursor = match self.active_arm7tdmi_block_tail_cursor_for_execution(execution_mode, instruction_address) {
            Some(active_block_tail_cursor) => Some(active_block_tail_cursor),
            None => self.activate_arm7tdmi_block_tail_cursor_for_execution(execution_mode, instruction_address)?,
        };
        self.arm7tdmi_performance_counters
            .record_active_block_tail_cursor_lookup(active_block_tail_cursor.is_some());
        Ok(active_block_tail_cursor)
    }

    pub(super) fn active_arm7tdmi_block_tail_cursor_for_sequential_fallthrough(
        &mut self,
        instruction_step: &GbaMachineArm7tdmiInstructionStep,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        if instruction_step.writes_program_counter() {
            return None;
        }

        let execution_mode = instruction_step.execution_mode();
        let instruction_address = instruction_step
            .instruction_address()
            .wrapping_add(execution_mode.instruction_width_bytes());
        let active_block_tail_cursor = self.active_arm7tdmi_block_tail_cursor_for_execution(execution_mode, instruction_address);
        self.arm7tdmi_performance_counters
            .record_active_block_tail_cursor_lookup(active_block_tail_cursor.is_some());
        active_block_tail_cursor
    }
}
