use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiArmOpcodeExecutionOutcome;
use emulation_arm_core::{ArmExecutionMode, ArmProgramStatusRegister};
use emulation_arm_interpreter::should_execute_arm_opcode;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::{GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiActiveBlockTailInstructionStep};
use super::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;
use super::arm7tdmi_decode_cache::{CachedDecodedInstruction, DecodedHandlerKind};
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionFetchTimingPlan, register_only_materialized_instruction_timing_outcome,
};
use crate::gba_machine_arm7tdmi_instruction_step::{GbaMachineArm7tdmiInstructionExecutionOutcome, GbaMachineArm7tdmiInstructionStep};
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiBlockFallbackReason;

pub(super) fn active_tail_cursor_is_condition_failed_arm_memory_plan(
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    program_status_register: ArmProgramStatusRegister,
) -> bool {
    if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Arm {
        return false;
    }
    if !matches!(
        active_block_tail_cursor.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset
    ) {
        return false;
    }

    !should_execute_arm_opcode(active_block_tail_cursor.decoded_instruction().raw_opcode_bits, program_status_register)
}

impl GbaMachine {
    pub(super) fn execute_condition_failed_arm_memory_plan_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        if !active_tail_cursor_is_condition_failed_arm_memory_plan(active_block_tail_cursor, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(None);
        }

        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };

        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let execution_mode = consumed_tail_cursor.execution_mode();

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
            .record_direct_safe_memory_plan_instruction(instruction_address, execution_mode);

        self.execute_condition_failed_arm_memory_plan_from_cached_instruction(
            consumed_tail_cursor.decoded_instruction(),
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
        )
        .map(|instruction_step| {
            instruction_step
                .map(|instruction_step| GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, consumed_tail_cursor.next_tail_cursor()))
        })
    }

    pub(in crate::gba_machine) fn execute_condition_failed_arm_memory_plan_from_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        if execution_mode != ArmExecutionMode::Arm {
            return Ok(None);
        }
        if !matches!(
            cached_decoded_instruction.handler_kind,
            DecodedHandlerKind::ArmSingleDataTransfer | DecodedHandlerKind::ArmHalfwordSignedDataTransfer
        ) {
            return Ok(None);
        }
        if should_execute_arm_opcode(
            cached_decoded_instruction.raw_opcode_bits,
            self.arm7tdmi_register_file.program_status_register(),
        ) {
            return Ok(None);
        }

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

        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        let timing_outcome = register_only_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            game_pak_prefetch_state,
            timing_surface,
            0,
        )?;
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            cached_decoded_instruction.raw_opcode_bits,
            GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::ConditionFailed),
            None,
        );
        Ok(Some(instruction_step))
    }
}
