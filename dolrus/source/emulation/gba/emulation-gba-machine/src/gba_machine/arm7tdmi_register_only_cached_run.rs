use common_errors::DolrusError;
use emulation_arm_core::{ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::{ArmDataProcessingExecutionOutcome, ThumbRegisterOperationExecutionOutcome};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::{
    GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiActiveBlockTailCursorAdvance, GbaMachineArm7tdmiActiveBlockTailRun,
    GbaMachineArm7tdmiActiveBlockTailRunOp, GbaMachineArm7tdmiActiveBlockTailRunStep,
};
use super::arm7tdmi_block_store::{
    GbaMachineArm7tdmiArmRegisterOnlyEffect, GbaMachineArm7tdmiRegisterOnlyInternalWaitKind, GbaMachineArm7tdmiThumbRegisterOnlyEffect,
};
use super::arm7tdmi_decode_cache::DecodedHandlerKind;
use super::arm7tdmi_execution::unsupported_opcode_error;
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
#[cfg(debug_assertions)]
use super::arm7tdmi_instruction_addressing::instruction_address_for_execution;
use super::arm7tdmi_performance_handler_kind::performance_handler_kind;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiGamePakPrefetchState, GbaMachineArm7tdmiTimingSurface, arm_instruction_multiply_wait_cycle_count,
    arm_instruction_register_shift_wait_cycle_count, register_only_materialized_instruction_timing_outcome, thumb_instruction_multiply_wait_cycle_count,
    thumb_instruction_register_shift_wait_cycle_count,
};
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiBlockFallbackReason;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RegisterOnlyCachedArm7tdmiRunInstructionOutcome {
    cycle_count: u32,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    instruction_address: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RegisterOnlyCachedArm7tdmiBlockRunOutcome {
    executed_instruction_count: u32,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    last_instruction_address: u32,
    last_execution_mode: ArmExecutionMode,
    total_cycle_count: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ArmRegisterOnlyEffectTapeOp {
    run_op: GbaMachineArm7tdmiActiveBlockTailRunOp,
    effect: GbaMachineArm7tdmiArmRegisterOnlyEffect,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ThumbRegisterOnlyEffectTapeOp {
    run_op: GbaMachineArm7tdmiActiveBlockTailRunOp,
    effect: GbaMachineArm7tdmiThumbRegisterOnlyEffect,
}

impl GbaMachine {
    pub(super) fn execute_register_only_cached_arm7tdmi_active_block_tail_run(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        max_cycle_count: u32,
        max_op_count: u16,
        run_setup_is_trusted: bool,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if max_cycle_count == 0 || max_op_count == 0 || self.execution_diagnostics_enabled() {
            let fallback_reason = if self.execution_diagnostics_enabled() {
                GbaMachineArm7tdmiBlockFallbackReason::DiagnosticsEnabled
            } else {
                GbaMachineArm7tdmiBlockFallbackReason::RuntimeBudgetEmpty
            };
            self.arm7tdmi_performance_counters
                .record_fallback_reason(fallback_reason);
            return Ok(None);
        }

        // The runtime-safe loop only enters this run path with a current or carried cursor.
        #[cfg(debug_assertions)]
        {
            let execution_mode = self
                .arm7tdmi_register_file
                .program_status_register()
                .execution_mode();
            let instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, execution_mode)?;
            if active_block_tail_cursor.execution_mode() != execution_mode || active_block_tail_cursor.instruction_address() != instruction_address {
                self.clear_active_arm7tdmi_block_cursor();
                self.arm7tdmi_performance_counters
                    .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMismatch);
                return Ok(None);
            }
        }

        let register_only_max_op_count = max_op_count.min(active_block_tail_cursor.remaining_register_only_run_op_count());
        let run = if run_setup_is_trusted {
            self.peek_trusted_active_arm7tdmi_block_tail_run(active_block_tail_cursor, register_only_max_op_count)
        } else {
            self.peek_active_arm7tdmi_block_tail_run(active_block_tail_cursor, register_only_max_op_count)
        };
        let Some(run) = run else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::RegisterOnlyRunUnavailable);
            self.arm7tdmi_performance_counters
                .record_register_only_run_unavailable_handler(performance_handler_kind(active_block_tail_cursor.decoded_instruction().handler_kind));
            if active_block_tail_cursor.decoded_instruction().handler_kind == DecodedHandlerKind::ThumbLoadStore {
                self.arm7tdmi_performance_counters
                    .record_register_only_run_unavailable_thumb_load_store_shape(active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16);
            } else if active_block_tail_cursor.decoded_instruction().handler_kind == DecodedHandlerKind::ThumbBlockDataTransfer {
                self.arm7tdmi_performance_counters
                    .record_register_only_run_unavailable_thumb_block_data_transfer_shape(
                        active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16,
                    );
            }
            return Ok(None);
        };

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let run_outcome = match run.execution_mode() {
            ArmExecutionMode::Arm => {
                self.execute_register_only_cached_active_block_tail_arm_run_core(&run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)?
            }
            ArmExecutionMode::Thumb => {
                self.execute_register_only_cached_active_block_tail_thumb_run_core(&run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)?
            }
        };

        self.arm7tdmi_game_pak_prefetch_state = run_outcome.game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, run_outcome.last_execution_mode, run_outcome.last_instruction_address);
        #[cfg(test)]
        {
            self.arm7tdmi_register_only_cached_block_run_fetch_queue_refresh_count = self
                .arm7tdmi_register_only_cached_block_run_fetch_queue_refresh_count
                .saturating_add(1);
        }

        let executed_instruction_count = run_outcome.executed_instruction_count as usize;
        let next_tail_cursor_advance = if executed_instruction_count == run.op_count() {
            let next_tail_cursor_after_full_run = run.trusted_next_tail_cursor_after_full_run();
            if !next_tail_cursor_after_full_run.is_untrusted() {
                self.advance_active_arm7tdmi_block_tail_cursor_after_trusted_full_run(
                    active_block_tail_cursor,
                    executed_instruction_count,
                    next_tail_cursor_after_full_run,
                )
            } else {
                self.advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(active_block_tail_cursor, executed_instruction_count)
            }
        } else {
            self.advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(active_block_tail_cursor, executed_instruction_count)
        };
        let next_tail_cursor = match next_tail_cursor_advance {
            GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted => return Ok(None),
            GbaMachineArm7tdmiActiveBlockTailCursorAdvance::BlockEnd => None,
            GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(next_tail_cursor) => Some(next_tail_cursor),
        };
        #[cfg(test)]
        {
            self.arm7tdmi_register_only_cached_block_run_count = self
                .arm7tdmi_register_only_cached_block_run_count
                .saturating_add(1);
            self.arm7tdmi_register_only_cached_block_run_instruction_count = self
                .arm7tdmi_register_only_cached_block_run_instruction_count
                .saturating_add(run_outcome.executed_instruction_count);
        }
        self.arm7tdmi_performance_counters
            .record_register_only_cached_block_run(run_outcome.executed_instruction_count);

        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            run_outcome.total_cycle_count,
            run_outcome.executed_instruction_count,
            next_tail_cursor,
        )))
    }

    fn execute_register_only_cached_active_block_tail_arm_run_core(
        &mut self,
        run: &GbaMachineArm7tdmiActiveBlockTailRun,
        max_cycle_count: u32,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiBlockRunOutcome, DolrusError> {
        match run.handler_kind() {
            DecodedHandlerKind::ArmMultiply => {
                self.execute_arm_register_only_effect_tape_active_block_tail_run(run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)
            }
            DecodedHandlerKind::ArmProgramStatusTransfer => {
                self.execute_arm_register_only_effect_tape_active_block_tail_run(run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)
            }
            DecodedHandlerKind::ArmDataProcessingImmediate => {
                self.execute_arm_register_only_effect_tape_active_block_tail_run(run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)
            }
            DecodedHandlerKind::ArmDataProcessingRegister => {
                self.execute_arm_register_only_effect_tape_active_block_tail_run(run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)
            }
            other_handler_kind => Err(DolrusError::new(format!(
                "gba machine register-only active-tail ARM run does not support handler kind {:?}",
                other_handler_kind
            ))),
        }
    }

    fn execute_arm_register_only_effect_tape_active_block_tail_run(
        &mut self,
        run: &GbaMachineArm7tdmiActiveBlockTailRun,
        max_cycle_count: u32,
        mut fetch_kind: GbaMachineArm7tdmiFetchKind,
        mut game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiBlockRunOutcome, DolrusError> {
        let mut executed_instruction_count = 0u32;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;

        for run_op_offset in 0..run.op_count() {
            let Some(run_op) = self.active_arm7tdmi_block_tail_run_op(run, run_op_offset) else {
                return Err(DolrusError::new(
                    "gba machine register-only active-tail run op disappeared before ARM register-only effect execution",
                ));
            };
            let Some(effect) = run_op.arm_register_only_effect() else {
                return Err(unsupported_opcode_error(
                    ArmExecutionMode::Arm,
                    run_op.instruction_address(),
                    run_op.raw_opcode_bits(),
                ));
            };
            let tape_op = ArmRegisterOnlyEffectTapeOp { run_op, effect };
            #[cfg(test)]
            {
                self.arm7tdmi_active_block_burst_execution_count = self
                    .arm7tdmi_active_block_burst_execution_count
                    .saturating_add(1);
                self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                    .arm7tdmi_runtime_safe_active_block_fast_execution_count
                    .saturating_add(1);
                self.arm7tdmi_register_only_cached_execution_count = self
                    .arm7tdmi_register_only_cached_execution_count
                    .saturating_add(1);
            }
            self.arm7tdmi_performance_counters
                .record_register_only_cached_instruction();

            let instruction_outcome = self.execute_arm_register_only_effect_tape_op(tape_op, fetch_kind, game_pak_prefetch_state, timing_surface)?;
            if instruction_outcome.cycle_count == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle ARM register-only effect-tape instruction",
                ));
            }

            total_cycle_count = total_cycle_count
                .checked_add(instruction_outcome.cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine ARM register-only effect-tape run cycle count overflowed"))?;
            executed_instruction_count = executed_instruction_count
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("gba machine ARM register-only effect-tape run instruction count overflowed"))?;
            last_instruction_address = Some(instruction_outcome.instruction_address);
            game_pak_prefetch_state = instruction_outcome.game_pak_prefetch_state;
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
            if total_cycle_count >= max_cycle_count {
                break;
            }
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Err(DolrusError::new("gba machine ARM register-only effect-tape run executed no instructions"));
        };

        Ok(RegisterOnlyCachedArm7tdmiBlockRunOutcome {
            executed_instruction_count,
            game_pak_prefetch_state,
            last_instruction_address,
            last_execution_mode: ArmExecutionMode::Arm,
            total_cycle_count,
        })
    }

    fn execute_arm_register_only_effect_tape_op(
        &mut self,
        tape_op: ArmRegisterOnlyEffectTapeOp,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiRunInstructionOutcome, DolrusError> {
        let register_file = &mut self.arm7tdmi_register_file;
        let wait_cycle_count = register_only_internal_wait_cycle_count(
            register_file,
            tape_op.run_op.raw_opcode_bits(),
            tape_op.run_op.register_only_internal_wait_kind(),
        )?;
        let execution_writes_program_counter = match tape_op.effect {
            GbaMachineArm7tdmiArmRegisterOnlyEffect::DataProcessingImmediate(effect) => {
                matches!(effect.apply(register_file)?, ArmDataProcessingExecutionOutcome::ProgramCounterWrite { .. })
            }
            GbaMachineArm7tdmiArmRegisterOnlyEffect::DataProcessingRegister(effect) => {
                matches!(effect.apply(register_file)?, ArmDataProcessingExecutionOutcome::ProgramCounterWrite { .. })
            }
            GbaMachineArm7tdmiArmRegisterOnlyEffect::Multiply(effect) => {
                effect.apply(register_file)?;
                false
            }
            GbaMachineArm7tdmiArmRegisterOnlyEffect::ProgramStatusTransfer(effect) => {
                effect.apply(register_file)?;
                false
            }
        };

        finish_register_only_cached_arm7tdmi_run_instruction_outcome(
            register_file,
            tape_op.run_op.instruction_address(),
            tape_op.run_op.instruction_fetch_timing_plan(),
            ArmExecutionMode::Arm,
            fetch_kind,
            game_pak_prefetch_state,
            timing_surface,
            wait_cycle_count,
            execution_writes_program_counter,
        )
    }

    fn execute_register_only_cached_active_block_tail_thumb_run_core(
        &mut self,
        run: &GbaMachineArm7tdmiActiveBlockTailRun,
        max_cycle_count: u32,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiBlockRunOutcome, DolrusError> {
        match run.handler_kind() {
            DecodedHandlerKind::ThumbRegisterOperation | DecodedHandlerKind::ThumbAddressOperation | DecodedHandlerKind::ThumbDataProcessing => {
                self.execute_thumb_register_only_effect_tape_active_block_tail_run(run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)
            }
            other_handler_kind => Err(DolrusError::new(format!(
                "gba machine register-only active-tail Thumb run does not support handler kind {:?}",
                other_handler_kind
            ))),
        }
    }

    fn execute_thumb_register_only_effect_tape_active_block_tail_run(
        &mut self,
        run: &GbaMachineArm7tdmiActiveBlockTailRun,
        max_cycle_count: u32,
        mut fetch_kind: GbaMachineArm7tdmiFetchKind,
        mut game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiBlockRunOutcome, DolrusError> {
        let mut executed_instruction_count = 0u32;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;

        for run_op_offset in 0..run.op_count() {
            let Some(run_op) = self.active_arm7tdmi_block_tail_run_op(run, run_op_offset) else {
                return Err(DolrusError::new(
                    "gba machine register-only active-tail run op disappeared before Thumb register-only effect execution",
                ));
            };
            let Some(effect) = run_op.thumb_register_only_effect() else {
                return Err(unsupported_opcode_error(
                    ArmExecutionMode::Thumb,
                    run_op.instruction_address(),
                    run_op.raw_opcode_bits(),
                ));
            };
            let tape_op = ThumbRegisterOnlyEffectTapeOp { run_op, effect };
            #[cfg(test)]
            {
                self.arm7tdmi_active_block_burst_execution_count = self
                    .arm7tdmi_active_block_burst_execution_count
                    .saturating_add(1);
                self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                    .arm7tdmi_runtime_safe_active_block_fast_execution_count
                    .saturating_add(1);
                self.arm7tdmi_register_only_cached_execution_count = self
                    .arm7tdmi_register_only_cached_execution_count
                    .saturating_add(1);
            }
            self.arm7tdmi_performance_counters
                .record_register_only_cached_instruction();

            let instruction_outcome = self.execute_thumb_register_only_effect_tape_op(tape_op, fetch_kind, game_pak_prefetch_state, timing_surface)?;
            if instruction_outcome.cycle_count == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle Thumb register-only effect-tape instruction",
                ));
            }

            total_cycle_count = total_cycle_count
                .checked_add(instruction_outcome.cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine Thumb register-only effect-tape run cycle count overflowed"))?;
            executed_instruction_count = executed_instruction_count
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("gba machine Thumb register-only effect-tape run instruction count overflowed"))?;
            last_instruction_address = Some(instruction_outcome.instruction_address);
            game_pak_prefetch_state = instruction_outcome.game_pak_prefetch_state;
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
            if total_cycle_count >= max_cycle_count {
                break;
            }
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Err(DolrusError::new("gba machine Thumb register-only effect-tape run executed no instructions"));
        };

        Ok(RegisterOnlyCachedArm7tdmiBlockRunOutcome {
            executed_instruction_count,
            game_pak_prefetch_state,
            last_instruction_address,
            last_execution_mode: ArmExecutionMode::Thumb,
            total_cycle_count,
        })
    }

    fn execute_thumb_register_only_effect_tape_op(
        &mut self,
        tape_op: ThumbRegisterOnlyEffectTapeOp,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiRunInstructionOutcome, DolrusError> {
        let register_file = &mut self.arm7tdmi_register_file;
        let wait_cycle_count = register_only_internal_wait_cycle_count(
            register_file,
            tape_op.run_op.raw_opcode_bits(),
            tape_op.run_op.register_only_internal_wait_kind(),
        )?;
        let execution_writes_program_counter = match tape_op.effect {
            GbaMachineArm7tdmiThumbRegisterOnlyEffect::AddressOperation(effect) => {
                effect.apply(register_file)?;
                false
            }
            GbaMachineArm7tdmiThumbRegisterOnlyEffect::DataProcessing(effect) => {
                effect.apply(register_file)?;
                false
            }
            GbaMachineArm7tdmiThumbRegisterOnlyEffect::RegisterOperation(effect) => {
                let execution_outcome = effect.apply(register_file)?;
                matches!(
                    execution_outcome,
                    ThumbRegisterOperationExecutionOutcome::ProgramCounterWrite { .. } | ThumbRegisterOperationExecutionOutcome::BranchTaken { .. }
                )
            }
        };

        finish_register_only_cached_arm7tdmi_run_instruction_outcome(
            register_file,
            tape_op.run_op.instruction_address(),
            tape_op.run_op.instruction_fetch_timing_plan(),
            ArmExecutionMode::Thumb,
            fetch_kind,
            game_pak_prefetch_state,
            timing_surface,
            wait_cycle_count,
            execution_writes_program_counter,
        )
    }
}

fn finish_register_only_cached_arm7tdmi_run_instruction_outcome(
    register_file: &mut ArmRegisterFile,
    instruction_address: u32,
    instruction_fetch_timing_plan: super::arm7tdmi_timing::GbaMachineArm7tdmiInstructionFetchTimingPlan,
    execution_mode: ArmExecutionMode,
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    wait_cycle_count: u32,
    execution_writes_program_counter: bool,
) -> Result<RegisterOnlyCachedArm7tdmiRunInstructionOutcome, DolrusError> {
    if execution_writes_program_counter {
        return Err(DolrusError::new(
            "gba machine register-only cached ARM7TDMI run execution unexpectedly wrote the program counter",
        ));
    }
    advance_program_counter_for_sequential_execution(register_file, execution_mode)?;
    let timing_outcome = register_only_materialized_instruction_timing_outcome(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        game_pak_prefetch_state,
        timing_surface,
        wait_cycle_count,
    )?;

    Ok(RegisterOnlyCachedArm7tdmiRunInstructionOutcome {
        cycle_count: timing_outcome.total_cycle_count(),
        game_pak_prefetch_state: timing_outcome.game_pak_prefetch_state(),
        instruction_address,
    })
}

fn register_only_internal_wait_cycle_count(
    register_file: &ArmRegisterFile,
    opcode_bits: u32,
    internal_wait_kind: GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
) -> Result<u32, DolrusError> {
    match internal_wait_kind {
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::None => Ok(0),
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ArmRegisterShift => {
            Ok(arm_instruction_register_shift_wait_cycle_count(register_file, opcode_bits).unwrap_or(0))
        }
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ArmMultiply => {
            arm_instruction_multiply_wait_cycle_count(register_file, opcode_bits).map(|wait_cycle_count| wait_cycle_count.unwrap_or(0))
        }
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ThumbRegisterShift => {
            Ok(thumb_instruction_register_shift_wait_cycle_count(opcode_bits as u16).unwrap_or(0))
        }
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ThumbMultiply => {
            thumb_instruction_multiply_wait_cycle_count(register_file, opcode_bits as u16).map(|wait_cycle_count| wait_cycle_count.unwrap_or(0))
        }
    }
}
