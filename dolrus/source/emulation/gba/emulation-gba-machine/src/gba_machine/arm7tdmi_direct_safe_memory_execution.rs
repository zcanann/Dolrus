use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmLoadStoreExecutionOutcome, Arm7tdmiArmOpcodeExecutionOutcome, Arm7tdmiThumbLoadStoreExecutionOutcome, Arm7tdmiThumbOpcodeExecutionOutcome,
};
use emulation_arm_core::ArmExecutionMode;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::{
    GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiActiveBlockTailInstructionStep, GbaMachineArm7tdmiConsumedActiveBlockTailCursor,
};
use super::arm7tdmi_block_memory_plan::GbaMachineArm7tdmiDirectSafeBlockMemoryPlan;
use super::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;
use super::arm7tdmi_decode_cache::{CachedDecodedInstruction, DecodedHandlerKind};
use super::arm7tdmi_direct_safe_load_value::{direct_safe_arm_halfword_signed_load_value, direct_safe_thumb_register_offset_load_value};
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_performance_handler_kind::performance_handler_kind;
use super::arm7tdmi_store_value::direct_safe_arm_store_value;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionFetchTimingPlan, direct_safe_load_materialized_instruction_timing_outcome,
    direct_safe_store_materialized_instruction_timing_outcome,
};
use crate::gba_machine_arm7tdmi_instruction_step::{GbaMachineArm7tdmiInstructionExecutionOutcome, GbaMachineArm7tdmiInstructionStep};
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiBlockFallbackReason;

impl GbaMachine {
    pub(super) fn execute_proven_direct_safe_arm7tdmi_memory_plan_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        direct_safe_plan: &GbaMachineArm7tdmiDirectSafeBlockMemoryPlan,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };

        self.execute_proven_direct_safe_arm7tdmi_memory_plan_from_consumed_tail_cursor(consumed_tail_cursor, direct_safe_plan)
            .map(Some)
    }

    pub(super) fn prove_current_executable_direct_safe_arm7tdmi_memory_plan_for_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DiagnosticsEnabled);
            return Ok(None);
        }

        let Some(direct_safe_plan) = self.prove_direct_safe_arm7tdmi_block_memory_plan_for_trusted_cursor(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DirectSafeMemoryPlanMissing);
            self.arm7tdmi_performance_counters
                .record_direct_safe_memory_plan_missing_handler(performance_handler_kind(active_block_tail_cursor.decoded_instruction().handler_kind));
            if active_block_tail_cursor.decoded_instruction().handler_kind == DecodedHandlerKind::ThumbLoadStore {
                self.arm7tdmi_performance_counters
                    .record_direct_safe_memory_plan_missing_thumb_load_store_shape(active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16);
                let diagnostic = self.direct_safe_thumb_load_store_memory_plan_miss_diagnostic(active_block_tail_cursor)?;
                self.arm7tdmi_performance_counters
                    .record_direct_safe_memory_plan_missing_thumb_load_store_shape_diagnostic(
                        active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16,
                        diagnostic.reason,
                        diagnostic.address,
                    );
                self.record_direct_safe_memory_plan_missing_diagnostic(active_block_tail_cursor.memory_plan_kind(), diagnostic);
            } else if active_block_tail_cursor.decoded_instruction().handler_kind == DecodedHandlerKind::ThumbBlockDataTransfer {
                self.arm7tdmi_performance_counters
                    .record_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape(
                        active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16,
                    );
            } else if active_block_tail_cursor.decoded_instruction().handler_kind == DecodedHandlerKind::ArmSingleDataTransfer {
                let diagnostic = self.direct_safe_arm_single_data_transfer_memory_plan_miss_diagnostic(active_block_tail_cursor)?;
                self.record_direct_safe_memory_plan_missing_diagnostic(active_block_tail_cursor.memory_plan_kind(), diagnostic);
            } else if active_block_tail_cursor.decoded_instruction().handler_kind == DecodedHandlerKind::ArmHalfwordSignedDataTransfer {
                let diagnostic = self.direct_safe_arm_halfword_signed_data_transfer_memory_plan_miss_diagnostic(active_block_tail_cursor)?;
                self.record_direct_safe_memory_plan_missing_diagnostic(active_block_tail_cursor.memory_plan_kind(), diagnostic);
            }
            return Ok(None);
        };
        if !direct_safe_memory_plan_kind_is_single_memory(direct_safe_plan.memory_plan_kind()) {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DirectSafeMemoryPlanUnsupported);
            return Ok(None);
        }
        if !direct_safe_plan.proof_is_current(self)? {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DirectSafeMemoryPlanStale);
            return Ok(None);
        }

        Ok(Some(direct_safe_plan))
    }

    fn execute_proven_direct_safe_arm7tdmi_memory_plan_from_consumed_tail_cursor(
        &mut self,
        consumed_tail_cursor: GbaMachineArm7tdmiConsumedActiveBlockTailCursor,
        direct_safe_plan: &GbaMachineArm7tdmiDirectSafeBlockMemoryPlan,
    ) -> Result<GbaMachineArm7tdmiActiveBlockTailInstructionStep, DolrusError> {
        self.execute_proven_direct_safe_arm7tdmi_memory_plan_from_cached_instruction(
            consumed_tail_cursor.decoded_instruction(),
            consumed_tail_cursor.instruction_address(),
            consumed_tail_cursor.instruction_fetch_timing_plan(),
            consumed_tail_cursor.execution_mode(),
            consumed_tail_cursor.next_tail_cursor(),
            direct_safe_plan,
        )
    }

    pub(in crate::gba_machine) fn execute_direct_safe_arm7tdmi_memory_plan_from_standard_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        let Some(direct_safe_plan) = self.prove_direct_safe_arm7tdmi_block_memory_plan_for_cached_instruction(cached_decoded_instruction)? else {
            return Ok(None);
        };
        if !direct_safe_memory_plan_kind_is_single_memory(direct_safe_plan.memory_plan_kind()) {
            return Ok(None);
        }
        if !direct_safe_plan.proof_is_current(self)? {
            return Ok(None);
        }
        let execution_block_handle = self.execution_block_handle_for_execution_address(instruction_address, execution_mode);
        let executable_direct_memory_plan_run_op_count = self
            .execution_block_for_execution_block_handle(execution_block_handle)
            .direct_memory_plan()
            .map(|run| run.op_count())
            .unwrap_or_default();
        self.arm7tdmi_performance_counters
            .record_standard_direct_safe_preproved_memory_tail_hit(executable_direct_memory_plan_run_op_count);

        let (instruction_step, _) = self
            .execute_proven_direct_safe_arm7tdmi_memory_plan_from_cached_instruction(
                cached_decoded_instruction,
                instruction_address,
                instruction_fetch_timing_plan,
                execution_mode,
                None,
                &direct_safe_plan,
            )?
            .into_parts();
        Ok(Some(instruction_step))
    }

    fn execute_proven_direct_safe_arm7tdmi_memory_plan_from_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
        direct_safe_plan: &GbaMachineArm7tdmiDirectSafeBlockMemoryPlan,
    ) -> Result<GbaMachineArm7tdmiActiveBlockTailInstructionStep, DolrusError> {
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        let expected_execution_mode = match direct_safe_plan.memory_plan_kind() {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset => {
                ArmExecutionMode::Arm
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset => {
                ArmExecutionMode::Arm
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset => ArmExecutionMode::Arm,
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset => {
                ArmExecutionMode::Arm
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset => ArmExecutionMode::Thumb,
            _ => return Err(DolrusError::new("gba machine proven direct-safe memory plan kind was not executable")),
        };
        if execution_mode != expected_execution_mode {
            return Err(DolrusError::new("gba machine direct-safe memory plan execution mode mismatch"));
        }

        let opcode_bits = cached_decoded_instruction.raw_opcode_bits;
        let destination_register_index = direct_safe_plan.destination_register_index();

        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
            self.arm7tdmi_direct_safe_memory_plan_execution_count = self
                .arm7tdmi_direct_safe_memory_plan_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_instruction();

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        let (timing_outcome, execution_outcome, next_tail_cursor) = match direct_safe_plan.memory_plan_kind() {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset => {
                let load_surface = direct_safe_plan
                    .load_surface()
                    .ok_or_else(|| DolrusError::new("gba machine direct-safe load plan had no load surface"))?;
                let loaded_value = self
                    .memory_map
                    .load_direct_safe_value(load_surface, direct_safe_plan.access_width())?;
                let loaded_value = match direct_safe_plan.memory_plan_kind() {
                    GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
                    | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset => {
                        direct_safe_arm_halfword_signed_load_value(opcode_bits, direct_safe_plan.address(), loaded_value)?
                    }
                    GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset => {
                        direct_safe_thumb_register_offset_load_value(opcode_bits as u16, loaded_value)
                    }
                    _ => loaded_value,
                };
                if let Some(base_writeback) = direct_safe_plan.base_writeback() {
                    self.arm7tdmi_register_file
                        .write_register(base_writeback.register_index(), base_writeback.value())?;
                }
                self.arm7tdmi_register_file
                    .write_register(destination_register_index, loaded_value)?;
                advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;

                let timing_outcome = direct_safe_load_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    instruction_access_width,
                    direct_safe_plan.address(),
                    direct_safe_plan.access_width(),
                    game_pak_prefetch_state,
                    timing_surface,
                )?;
                let execution_outcome = match execution_mode {
                    ArmExecutionMode::Arm => {
                        let load_store_outcome = match direct_safe_plan.base_writeback() {
                            Some(base_writeback) => Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegisterWithWriteback {
                                register_index: destination_register_index,
                                value: loaded_value,
                                base_register_index: base_writeback.register_index(),
                                base_value: base_writeback.value(),
                            },
                            None => Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegister {
                                register_index: destination_register_index,
                                value: loaded_value,
                            },
                        };
                        match direct_safe_plan.memory_plan_kind() {
                            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
                            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset => GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(
                                Arm7tdmiArmOpcodeExecutionOutcome::HalfwordSignedDataTransfer(load_store_outcome),
                            ),
                            _ => GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::SingleDataTransfer(load_store_outcome)),
                        }
                    }
                    ArmExecutionMode::Thumb => GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::LoadStore(
                        Arm7tdmiThumbLoadStoreExecutionOutcome::LoadRegister {
                            register_index: destination_register_index,
                            value: loaded_value,
                        },
                    )),
                };

                (timing_outcome, execution_outcome, next_tail_cursor)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset => {
                let store_surface = direct_safe_plan
                    .store_surface()
                    .ok_or_else(|| DolrusError::new("gba machine direct-safe store plan had no store surface"))?;
                let mut stored_value = self
                    .arm7tdmi_register_file
                    .read_register(destination_register_index)?;
                if execution_mode == ArmExecutionMode::Arm {
                    stored_value = direct_safe_arm_store_value(destination_register_index, stored_value);
                }
                self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(direct_safe_plan.address(), direct_safe_plan.access_width());
                self.memory_map
                    .store_direct_safe_value(store_surface, direct_safe_plan.access_width(), stored_value)?;
                if let Some(base_writeback) = direct_safe_plan.base_writeback() {
                    self.arm7tdmi_register_file
                        .write_register(base_writeback.register_index(), base_writeback.value())?;
                }
                advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
                let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
                    next_tail_cursor
                } else {
                    None
                };

                let timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    instruction_access_width,
                    direct_safe_plan.address(),
                    direct_safe_plan.access_width(),
                    game_pak_prefetch_state,
                    timing_surface,
                )?;
                let execution_outcome = match execution_mode {
                    ArmExecutionMode::Arm => {
                        let load_store_outcome = match direct_safe_plan.base_writeback() {
                            Some(base_writeback) => Arm7tdmiArmLoadStoreExecutionOutcome::StoreWithWriteback {
                                base_register_index: base_writeback.register_index(),
                                value: base_writeback.value(),
                            },
                            None => Arm7tdmiArmLoadStoreExecutionOutcome::Store,
                        };
                        match direct_safe_plan.memory_plan_kind() {
                            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
                            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset => GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(
                                Arm7tdmiArmOpcodeExecutionOutcome::HalfwordSignedDataTransfer(load_store_outcome),
                            ),
                            _ => GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::SingleDataTransfer(load_store_outcome)),
                        }
                    }
                    ArmExecutionMode::Thumb => GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::LoadStore(
                        Arm7tdmiThumbLoadStoreExecutionOutcome::Store,
                    )),
                };

                (timing_outcome, execution_outcome, next_tail_cursor)
            }
            _ => return Err(DolrusError::new("gba machine proven direct-safe memory plan kind was not executable")),
        };

        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            opcode_bits,
            execution_outcome,
            None,
        );
        if direct_safe_plan.requires_runtime_flush_after_read() {
            Ok(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new_with_runtime_flush_after_read(
                instruction_step,
                next_tail_cursor,
            ))
        } else {
            Ok(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor))
        }
    }
}

const fn direct_safe_memory_plan_kind_is_single_memory(memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind) -> bool {
    matches!(
        memory_plan_kind,
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
    )
}
