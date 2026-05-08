use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedMemoryEntryKind;
use super::arm7tdmi_prepared_effect_instruction_filter::{
    prepared_static_block_memory_decoded_instruction_is_supported, prepared_static_register_only_decoded_instruction_is_supported,
};
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiPreparedEffectBlockFallbackReason;

impl GbaMachine {
    pub(super) fn execute_prepared_static_register_only_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_register_run_op_count: u16,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if max_cycle_count == 0 || prepared_register_run_op_count == 0 {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback();
            return Ok(None);
        }

        let prepared_register_payload = self.prepared_register_effect_payload_for_execution_address(instruction_address, execution_mode);
        if let Some(prepared_run_step) = self.try_execute_prepared_static_register_payload_effect_block_entry_run(
            instruction_address,
            execution_mode,
            max_cycle_count,
            prepared_register_run_op_count,
            static_exit_program_counter,
            prepared_register_payload,
        )? {
            return Ok(Some(prepared_run_step));
        }

        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        for op_index in 0..prepared_register_run_op_count {
            let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
            let expected_instruction_address = instruction_address.wrapping_add(u32::from(op_index).saturating_mul(execution_mode.instruction_width_bytes()));
            if standard_execution_source.instruction_address() != expected_instruction_address || standard_execution_source.execution_mode() != execution_mode {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback();
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count);
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            }

            let cached_decoded_instruction = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)?;
            if !cached_decoded_instruction.is_some_and(prepared_static_register_only_decoded_instruction_is_supported) {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback();
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count);
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            }

            let instruction_step = self.execute_next_arm7tdmi_instruction_with_standard_execution_source_and_cached_decoded_instruction_hint(
                standard_execution_source,
                cached_decoded_instruction,
            )?;
            if instruction_step.writes_program_counter() {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count.saturating_add(1));
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count.saturating_add(instruction_step.cycle_count()),
                    executed_instruction_count.saturating_add(1),
                    None,
                )));
            }
            total_cycle_count = total_cycle_count
                .checked_add(instruction_step.cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static register-only effect block cycle count overflowed"))?;
            executed_instruction_count = executed_instruction_count.saturating_add(1);
        }

        if executed_instruction_count == u32::from(prepared_register_run_op_count) {
            let actual_exit_address = self
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
            if actual_exit_address != static_exit_program_counter {
                return Err(DolrusError::new(format!(
                    "gba machine prepared static register-only effect block exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
                )));
            }
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            None,
        )))
    }

    pub(super) fn execute_prepared_static_block_memory_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if max_cycle_count == 0 || prepared_block_memory_op_count == 0 {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::EmptyRun);
            return Ok(None);
        }
        if self.dma_controller.pending_channel().is_some() {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::PendingDma);
            return Ok(None);
        }
        if !matches!(memory_entry_kind, GbaMachineArm7tdmiPreparedMemoryEntryKind::None) {
            let prepared_memory_payload = self.prepared_memory_effect_payload_for_execution_address(instruction_address, execution_mode);
            if prepared_memory_payload.op_count() != 0
                && (prepared_memory_payload.kind() != memory_entry_kind || prepared_memory_payload.op_count() != prepared_block_memory_op_count)
            {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch);
                return Ok(None);
            }
            let _prepared_memory_effect_layout_is_known = prepared_memory_payload.memory_effect_layout().is_known();
            let prepared_direct_memory_payload = self.prepared_direct_memory_effect_payload_for_execution_address(instruction_address, execution_mode);
            if let Some(prepared_run_step) = self.try_execute_prepared_static_arm_block_transfer_layout_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
                prepared_memory_payload.memory_effect_layout(),
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_thumb_store_multiple_layout_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
                prepared_memory_payload.memory_effect_layout(),
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_thumb_load_multiple_layout_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
                prepared_memory_payload.memory_effect_layout(),
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_direct_memory_layout_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
                prepared_memory_payload.memory_effect_layout(),
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_composed_direct_memory_layout_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
                prepared_memory_payload.memory_effect_layout(),
                prepared_direct_memory_payload,
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_table_init_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
                prepared_memory_payload.memory_effect_layout(),
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_bulk_memory_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_direct_memory_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
            )? {
                return Ok(Some(prepared_run_step));
            }
        }

        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        for op_index in 0..prepared_block_memory_op_count {
            let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
            let expected_instruction_address = instruction_address.wrapping_add(u32::from(op_index).saturating_mul(execution_mode.instruction_width_bytes()));
            if standard_execution_source.instruction_address() != expected_instruction_address || standard_execution_source.execution_mode() != execution_mode {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch);
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count);
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            }

            let cached_decoded_instruction = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)?;
            let Some(cached_decoded_instruction) = cached_decoded_instruction else {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::DecodeMiss);
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count);
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            };
            if !prepared_static_block_memory_decoded_instruction_is_supported(cached_decoded_instruction) {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::UnsupportedInstruction);
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count);
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            }

            let instruction_step = self.execute_next_arm7tdmi_instruction_with_standard_execution_source_and_cached_decoded_instruction_hint(
                standard_execution_source,
                Some(cached_decoded_instruction),
            )?;
            if instruction_step.writes_program_counter() {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count.saturating_add(1));
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count.saturating_add(instruction_step.cycle_count()),
                    executed_instruction_count.saturating_add(1),
                    None,
                )));
            }
            total_cycle_count = total_cycle_count
                .checked_add(instruction_step.cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static block-memory effect block cycle count overflowed"))?;
            executed_instruction_count = executed_instruction_count.saturating_add(1);
        }

        if executed_instruction_count == u32::from(prepared_block_memory_op_count) {
            let actual_exit_address = self
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
            if actual_exit_address != static_exit_program_counter {
                return Err(DolrusError::new(format!(
                    "gba machine prepared static block-memory effect block exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
                )));
            }
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            None,
        )))
    }
}
