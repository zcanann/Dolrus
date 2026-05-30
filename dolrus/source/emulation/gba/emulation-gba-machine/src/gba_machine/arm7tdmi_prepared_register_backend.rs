use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_arm_interpreter::{ArmDataProcessingExecutionOutcome, ThumbRegisterOperationExecutionOutcome};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_effect_block::{GbaMachineArm7tdmiPreparedRegisterEffectOp, GbaMachineArm7tdmiPreparedRegisterEffectPayload};
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;
use super::arm7tdmi_timing::{GbaMachineArm7tdmiFetchKind, register_only_materialized_instruction_timing_outcome};
use crate::gba_machine_arm7tdmi_performance_counters::{GbaMachineArm7tdmiPreparedEffectBlockEntryClass, GbaMachineArm7tdmiPreparedEffectBlockFallbackReason};

pub(in crate::gba_machine) enum GbaMachineArm7tdmiPreparedRegisterRunAttempt {
    Executed(GbaMachineArm7tdmiActiveBlockTailRunStep),
    Rejected(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason),
    Declined,
}

const PREPARED_REGISTER_SELF_LOOP_CONTINUATION_MIN_CYCLE_COUNT: u32 = 32;

const fn prepared_register_effect_op_matches_execution_mode(
    execution_mode: ArmExecutionMode,
    op: GbaMachineArm7tdmiPreparedRegisterEffectOp,
) -> bool {
    match execution_mode {
        ArmExecutionMode::Arm => matches!(
            op,
            GbaMachineArm7tdmiPreparedRegisterEffectOp::ArmDataProcessingImmediate(_)
                | GbaMachineArm7tdmiPreparedRegisterEffectOp::ArmDataProcessingRegister(_)
        ),
        ArmExecutionMode::Thumb => matches!(
            op,
            GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(_)
                | GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbDataProcessing(_)
                | GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbRegisterOperation(_)
        ),
    }
}

const fn prepared_register_self_loop_has_continuation_budget(
    total_cycle_count: u32,
    max_cycle_count: u32,
) -> bool {
    total_cycle_count.saturating_add(PREPARED_REGISTER_SELF_LOOP_CONTINUATION_MIN_CYCLE_COUNT) <= max_cycle_count
}

impl GbaMachine {
    pub(super) fn try_execute_prepared_static_register_payload_effect_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) -> Result<GbaMachineArm7tdmiPreparedRegisterRunAttempt, DolrusError> {
        if run_contract.max_cycle_count() == 0
            || payload.op_count() == 0
            || payload.op_count() != run_contract.op_count()
            || self.execution_diagnostics_enabled()
        {
            return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Declined);
        }

        if !run_contract.validate_current_execution(self)? {
            return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Rejected(
                GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard,
            ));
        }

        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let initial_fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        let mut last_instruction_address = run_contract.instruction_address();
        let mut working_register_file = None;
        let mut first_op_fetch_kind = initial_fetch_kind;
        let mut pending_same_entry_terminal_branch_exit = None;

        let terminal_branch_exit = loop {
            let mut completed_body = true;
            for op_offset in 0..usize::from(payload.op_count()) {
                let op = payload.op(op_offset);
                if matches!(op, GbaMachineArm7tdmiPreparedRegisterEffectOp::None) {
                    return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Declined);
                }
                if !prepared_register_effect_op_matches_execution_mode(run_contract.execution_mode(), op) {
                    return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Declined);
                }
                let op_index = u16::try_from(op_offset).map_err(|_| DolrusError::new("gba machine prepared static register payload op offset exceeded u16"))?;
                let current_instruction_address = run_contract.instruction_address_for_op_index(op_index)?;

                let instruction_fetch_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(op_index)?;
                let timing_outcome = register_only_materialized_instruction_timing_outcome(
                    if op_offset == 0 {
                        first_op_fetch_kind
                    } else {
                        GbaMachineArm7tdmiFetchKind::Sequential
                    },
                    current_instruction_address,
                    instruction_fetch_timing_plan,
                    game_pak_prefetch_state,
                    timing_surface,
                    0,
                )?;
                let instruction_cycle_count = timing_outcome.total_cycle_count();
                if instruction_cycle_count == 0 {
                    return Err(DolrusError::new(
                        "gba machine prepared static register payload recorded a zero-cycle instruction",
                    ));
                }
                let next_total_cycle_count = total_cycle_count
                    .checked_add(instruction_cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared static register payload cycle count overflowed"))?;
                if next_total_cycle_count > run_contract.max_cycle_count() {
                    if executed_instruction_count == 0 {
                        self.record_prepared_static_entry_runtime_cycle_floor_for_entry_contract(&run_contract, instruction_cycle_count);
                        return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Rejected(
                            GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget,
                        ));
                    }
                    completed_body = false;
                    break;
                }

                let working_register_file = working_register_file.get_or_insert_with(|| self.arm7tdmi_register_file.clone());
                match op {
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ArmDataProcessingImmediate(effect) => {
                        if matches!(
                            effect.apply(&mut *working_register_file)?,
                            ArmDataProcessingExecutionOutcome::ProgramCounterWrite { .. }
                        ) {
                            return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Declined);
                        }
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ArmDataProcessingRegister(effect) => {
                        if matches!(
                            effect.apply(&mut *working_register_file)?,
                            ArmDataProcessingExecutionOutcome::ProgramCounterWrite { .. }
                        ) {
                            return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Declined);
                        }
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(effect) => {
                        effect.apply(&mut *working_register_file)?;
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbDataProcessing(effect) => {
                        effect.apply(&mut *working_register_file)?;
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbRegisterOperation(effect) => {
                        let outcome = effect.apply(&mut *working_register_file)?;
                        if matches!(
                            outcome,
                            ThumbRegisterOperationExecutionOutcome::ProgramCounterWrite { .. } | ThumbRegisterOperationExecutionOutcome::BranchTaken { .. }
                        ) {
                            return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Declined);
                        }
                    }
                    GbaMachineArm7tdmiPreparedRegisterEffectOp::None => return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Declined),
                }
                advance_program_counter_for_sequential_execution(&mut *working_register_file, run_contract.execution_mode())?;

                total_cycle_count = next_total_cycle_count;
                game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
                last_instruction_address = current_instruction_address;
                executed_instruction_count = executed_instruction_count.saturating_add(1);
                pending_same_entry_terminal_branch_exit = None;
            }

            let Some(working_register_file) = working_register_file.as_mut() else {
                return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Declined);
            };
            if completed_body && working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)? != run_contract.static_exit_program_counter() {
                return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Declined);
            }
            let exit_contract = payload.exit_contract();
            let terminal_branch_exit = if completed_body && exit_contract.has_dynamic_exit() {
                match run_contract.execution_mode() {
                    ArmExecutionMode::Arm => Self::try_execute_prepared_arm_terminal_branch_exit(
                        run_contract,
                        exit_contract,
                        working_register_file,
                        game_pak_prefetch_state,
                        timing_surface,
                        total_cycle_count,
                    )?,
                    ArmExecutionMode::Thumb => Self::try_execute_prepared_thumb_terminal_branch_exit(
                        run_contract,
                        exit_contract,
                        working_register_file,
                        game_pak_prefetch_state,
                        timing_surface,
                        total_cycle_count,
                    )?,
                }
            } else {
                None
            };
            if let Some(terminal_branch_exit) = terminal_branch_exit {
                total_cycle_count = total_cycle_count
                    .checked_add(terminal_branch_exit.cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared static register terminal branch cycle count overflowed"))?;
                if total_cycle_count > run_contract.max_cycle_count() {
                    return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Rejected(
                        GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget,
                    ));
                }
                game_pak_prefetch_state = terminal_branch_exit.game_pak_prefetch_state;
                executed_instruction_count = executed_instruction_count.saturating_add(1);
                let taken_program_counter = u32::try_from(exit_contract.taken_program_counter()).unwrap_or(0);
                let same_entry_taken_program_counter = run_contract
                    .instruction_address()
                    .wrapping_add(match run_contract.execution_mode() {
                        ArmExecutionMode::Arm => 8,
                        ArmExecutionMode::Thumb => 4,
                    });
                if working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)? == taken_program_counter
                    && taken_program_counter == same_entry_taken_program_counter
                    && prepared_register_self_loop_has_continuation_budget(total_cycle_count, run_contract.max_cycle_count())
                {
                    pending_same_entry_terminal_branch_exit = Some(terminal_branch_exit);
                    first_op_fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
                    continue;
                }
            }
            break terminal_branch_exit.or(pending_same_entry_terminal_branch_exit);
        };

        let Some(working_register_file) = working_register_file else {
            return Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Declined);
        };
        self.arm7tdmi_register_file = working_register_file;

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }

        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if let Some(terminal_branch_exit) = terminal_branch_exit {
            self.apply_prepared_terminal_branch_queue_action(terminal_branch_exit.queue_action)?;
        } else {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), last_instruction_address);
        }
        #[cfg(test)]
        {
            self.arm7tdmi_prepared_register_payload_execution_count = self
                .arm7tdmi_prepared_register_payload_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(
                executed_instruction_count,
                GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
            );

        Ok(GbaMachineArm7tdmiPreparedRegisterRunAttempt::Executed(
            run_contract.run_step(total_cycle_count, executed_instruction_count),
        ))
    }
}
