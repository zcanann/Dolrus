use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiArmOpcodeExecutionOutcome, Arm7tdmiThumbOpcodeExecutionOutcome};
use emulation_arm_core::{ArmCondition, ArmExecutionMode, ArmProgramStatusRegister};
use emulation_arm_interpreter::{ArmBranchExecutionOutcome, ThumbBranchExecutionOutcome, should_execute_arm_opcode};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::{GbaMachineArm7tdmiActiveBlockTailInstructionStep, GbaMachineArm7tdmiConsumedActiveBlockTailCursor};
use super::arm7tdmi_decode_cache::{CachedDecodedInstruction, DecodedHandlerKind};
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionFetchTimingPlan, register_only_materialized_instruction_timing_outcome,
};
use crate::gba_machine_arm7tdmi_instruction_step::{GbaMachineArm7tdmiInstructionExecutionOutcome, GbaMachineArm7tdmiInstructionStep};

const THUMB_CONDITIONAL_BRANCH_CLASS_MASK: u32 = 0x0000_F000;
const THUMB_CONDITIONAL_BRANCH_CLASS_BITS: u32 = 0x0000_D000;
const THUMB_CONDITIONAL_BRANCH_CONDITION_MASK: u32 = 0x0000_0F00;

fn condition_failed_branch_execution_outcome(
    cached_decoded_instruction: CachedDecodedInstruction,
    execution_mode: ArmExecutionMode,
    program_status_register: ArmProgramStatusRegister,
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionOutcome>, DolrusError> {
    match (execution_mode, cached_decoded_instruction.handler_kind) {
        (ArmExecutionMode::Arm, DecodedHandlerKind::ArmBranch)
            if !should_execute_arm_opcode(cached_decoded_instruction.raw_opcode_bits, program_status_register) =>
        {
            Ok(Some(GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(
                Arm7tdmiArmOpcodeExecutionOutcome::Branch(ArmBranchExecutionOutcome::ConditionFailed),
            )))
        }
        (ArmExecutionMode::Thumb, DecodedHandlerKind::ThumbBranch)
            if thumb_branch_condition_failed(cached_decoded_instruction.raw_opcode_bits, program_status_register)? =>
        {
            Ok(Some(GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(
                Arm7tdmiThumbOpcodeExecutionOutcome::Branch(ThumbBranchExecutionOutcome::ConditionFailed),
            )))
        }
        _ => Ok(None),
    }
}

fn thumb_branch_condition_failed(
    raw_opcode_bits: u32,
    program_status_register: ArmProgramStatusRegister,
) -> Result<bool, DolrusError> {
    if raw_opcode_bits & THUMB_CONDITIONAL_BRANCH_CLASS_MASK != THUMB_CONDITIONAL_BRANCH_CLASS_BITS {
        return Ok(false);
    }

    let raw_condition_bits = ((raw_opcode_bits & THUMB_CONDITIONAL_BRANCH_CONDITION_MASK) >> 8) as u8;
    if raw_condition_bits >= ArmCondition::Always.bits() {
        return Ok(false);
    }

    Ok(!ArmCondition::from_bits(raw_condition_bits)?.is_met(program_status_register))
}

impl GbaMachine {
    pub(super) fn execute_condition_failed_branch_from_consumed_tail_cursor(
        &mut self,
        consumed_tail_cursor: GbaMachineArm7tdmiConsumedActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let cached_decoded_instruction = consumed_tail_cursor.decoded_instruction();
        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let execution_mode = consumed_tail_cursor.execution_mode();

        self.execute_condition_failed_branch_from_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
        )
        .map(|instruction_step| {
            instruction_step
                .map(|instruction_step| GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, consumed_tail_cursor.next_tail_cursor()))
        })
    }

    pub(super) fn execute_condition_failed_branch_from_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        let Some(execution_outcome) = condition_failed_branch_execution_outcome(
            cached_decoded_instruction,
            execution_mode,
            self.arm7tdmi_register_file.program_status_register(),
        )?
        else {
            return Ok(None);
        };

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
            execution_outcome,
            None,
        );
        Ok(Some(instruction_step))
    }
}
