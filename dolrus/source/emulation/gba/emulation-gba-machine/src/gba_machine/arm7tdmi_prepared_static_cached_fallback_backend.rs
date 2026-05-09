use common_errors::DolrusError;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_prepared_effect_instruction_filter::{
    prepared_static_block_memory_decoded_instruction_is_supported, prepared_static_register_only_decoded_instruction_is_supported,
};
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;
use crate::gba_machine_arm7tdmi_performance_counters::{GbaMachineArm7tdmiPreparedEffectBlockEntryClass, GbaMachineArm7tdmiPreparedEffectBlockFallbackReason};

impl GbaMachine {
    pub(in crate::gba_machine) fn try_execute_prepared_static_register_cached_fallback_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        for op_index in 0..run_contract.op_count() {
            let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
            let expected_execution_source = run_contract.source_for_op_index(op_index)?;
            if standard_execution_source != expected_execution_source {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback();
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution_with_class(
                        executed_instruction_count,
                        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback,
                    );
                return Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)));
            }

            let cached_decoded_instruction = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)?;
            if !cached_decoded_instruction.is_some_and(prepared_static_register_only_decoded_instruction_is_supported) {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback();
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution_with_class(
                        executed_instruction_count,
                        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback,
                    );
                return Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)));
            }

            let instruction_step = self.execute_next_arm7tdmi_instruction_with_standard_execution_source_and_cached_decoded_instruction_hint(
                standard_execution_source,
                cached_decoded_instruction,
            )?;
            if instruction_step.writes_program_counter() {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution_with_class(
                        executed_instruction_count.saturating_add(1),
                        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback,
                    );
                return Ok(Some(run_contract.run_step(
                    total_cycle_count.saturating_add(instruction_step.cycle_count()),
                    executed_instruction_count.saturating_add(1),
                )));
            }
            total_cycle_count = total_cycle_count
                .checked_add(instruction_step.cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static register-only effect block cycle count overflowed"))?;
            executed_instruction_count = executed_instruction_count.saturating_add(1);
        }

        if executed_instruction_count == u32::from(run_contract.op_count()) {
            run_contract.validate_static_exit(self, "prepared static register-only effect block")?;
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(
                executed_instruction_count,
                GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback,
            );
        Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)))
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_block_memory_cached_fallback_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        for op_index in 0..run_contract.op_count() {
            let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
            let expected_execution_source = run_contract.source_for_op_index(op_index)?;
            if standard_execution_source != expected_execution_source {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch);
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution_with_class(
                        executed_instruction_count,
                        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback,
                    );
                return Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)));
            }

            let cached_decoded_instruction = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)?;
            let Some(cached_decoded_instruction) = cached_decoded_instruction else {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::DecodeMiss);
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution_with_class(
                        executed_instruction_count,
                        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback,
                    );
                return Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)));
            };
            if !prepared_static_block_memory_decoded_instruction_is_supported(cached_decoded_instruction) {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::UnsupportedInstruction);
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution_with_class(
                        executed_instruction_count,
                        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback,
                    );
                return Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)));
            }

            let instruction_step = self.execute_next_arm7tdmi_instruction_with_standard_execution_source_and_cached_decoded_instruction_hint(
                standard_execution_source,
                Some(cached_decoded_instruction),
            )?;
            if instruction_step.writes_program_counter() {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution_with_class(
                        executed_instruction_count.saturating_add(1),
                        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback,
                    );
                return Ok(Some(run_contract.run_step(
                    total_cycle_count.saturating_add(instruction_step.cycle_count()),
                    executed_instruction_count.saturating_add(1),
                )));
            }
            total_cycle_count = total_cycle_count
                .checked_add(instruction_step.cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static block-memory effect block cycle count overflowed"))?;
            executed_instruction_count = executed_instruction_count.saturating_add(1);
        }

        if executed_instruction_count == u32::from(run_contract.op_count()) {
            run_contract.validate_static_exit(self, "prepared static block-memory effect block")?;
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(
                executed_instruction_count,
                GbaMachineArm7tdmiPreparedEffectBlockEntryClass::CachedFallback,
            );
        Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)))
    }
}
