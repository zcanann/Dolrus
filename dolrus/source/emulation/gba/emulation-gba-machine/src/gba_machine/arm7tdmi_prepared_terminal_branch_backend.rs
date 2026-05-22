use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::{
    ArmBranchExecutionOutcome, ThumbBranchExecutionOutcome, ThumbRegisterOperationExecutionOutcome, try_execute_arm_branch_opcode,
    try_execute_thumb_branch_opcode, try_execute_thumb_register_operation_opcode,
};
use emulation_common_effect_graph_representations::{EffectGraphPreparedExitContract, EffectGraphPreparedExitKind};

use super::GbaMachine;
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiGamePakPrefetchState, GbaMachineArm7tdmiInstructionCycleCounter,
    GbaMachineArm7tdmiInstructionFetchTimingPlan, GbaMachineArm7tdmiTimingSurface, register_only_materialized_instruction_timing_outcome,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachinePreparedTerminalBranchQueueAction {
    Sequential {
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    },
    ControlTransfer {
        instruction_address: u32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachinePreparedTerminalBranchExit {
    pub(super) cycle_count: u32,
    pub(super) game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    pub(super) queue_action: GbaMachinePreparedTerminalBranchQueueAction,
}

impl GbaMachine {
    pub(super) fn try_execute_prepared_arm_terminal_branch_exit(
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        exit_contract: EffectGraphPreparedExitContract,
        working_register_file: &mut ArmRegisterFile,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
        prefix_cycle_count: u32,
    ) -> Result<Option<GbaMachinePreparedTerminalBranchExit>, DolrusError> {
        Self::try_execute_prepared_arm_terminal_branch_exit_at_op_index(
            run_contract,
            exit_contract,
            run_contract.op_count(),
            GbaMachineArm7tdmiFetchKind::Sequential,
            working_register_file,
            game_pak_prefetch_state,
            timing_surface,
            prefix_cycle_count,
        )
    }

    pub(super) fn try_execute_prepared_arm_terminal_branch_exit_at_op_index(
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        exit_contract: EffectGraphPreparedExitContract,
        terminal_op_index: u16,
        terminal_fetch_kind: GbaMachineArm7tdmiFetchKind,
        working_register_file: &mut ArmRegisterFile,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
        prefix_cycle_count: u32,
    ) -> Result<Option<GbaMachinePreparedTerminalBranchExit>, DolrusError> {
        if run_contract.execution_mode() != ArmExecutionMode::Arm || !exit_contract.has_dynamic_exit() {
            return Ok(None);
        }
        let terminal_instruction_address = u32::try_from(exit_contract.terminal_instruction_address())
            .map_err(|_| DolrusError::new("gba machine prepared ARM terminal branch address exceeded u32"))?;
        let expected_terminal_instruction_address = run_contract.instruction_address_for_op_index(terminal_op_index)?;
        if terminal_instruction_address != expected_terminal_instruction_address
            || !prepared_terminal_arm_branch_opcode_is_supported(exit_contract.terminal_opcode_bits())
        {
            return Ok(None);
        }

        let instruction_fetch_timing_plan = GbaMachineArm7tdmiInstructionFetchTimingPlan::new(
            GbaMachineArm7tdmiAccessRegion::from_address(terminal_instruction_address),
            ArmExecutionMode::Arm,
        );
        let mut branch_register_file = working_register_file.clone();
        let Some(branch_outcome) = try_execute_arm_branch_opcode(&mut branch_register_file, exit_contract.terminal_opcode_bits())? else {
            return Ok(None);
        };
        let branch_exit = match branch_outcome {
            ArmBranchExecutionOutcome::ConditionFailed => {
                if exit_contract.kind() != EffectGraphPreparedExitKind::ConditionalBranch {
                    return Ok(None);
                }
                advance_program_counter_for_sequential_execution(&mut branch_register_file, ArmExecutionMode::Arm)?;
                if branch_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
                    != u32::try_from(exit_contract.fallthrough_program_counter()).unwrap_or(0)
                {
                    return Ok(None);
                }
                let timing_outcome = register_only_materialized_instruction_timing_outcome(
                    terminal_fetch_kind,
                    terminal_instruction_address,
                    instruction_fetch_timing_plan,
                    game_pak_prefetch_state,
                    timing_surface,
                    0,
                )?;
                GbaMachinePreparedTerminalBranchExit {
                    cycle_count: timing_outcome.total_cycle_count(),
                    game_pak_prefetch_state: timing_outcome.game_pak_prefetch_state(),
                    queue_action: GbaMachinePreparedTerminalBranchQueueAction::Sequential {
                        execution_mode: ArmExecutionMode::Arm,
                        instruction_address: terminal_instruction_address,
                    },
                }
            }
            ArmBranchExecutionOutcome::BranchTaken {
                target_instruction_address,
                target_execution_mode,
            } => {
                if target_execution_mode != ArmExecutionMode::Arm
                    || branch_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
                        != u32::try_from(exit_contract.taken_program_counter()).unwrap_or(0)
                {
                    return Ok(None);
                }
                let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new_with_timing_surface(
                    terminal_fetch_kind,
                    terminal_instruction_address,
                    ArmExecutionMode::Arm,
                    instruction_fetch_timing_plan.access_width(),
                    instruction_fetch_timing_plan.access_region(),
                    game_pak_prefetch_state,
                    timing_surface,
                );
                cycle_counter.record_current_instruction_fetch_with_current_timing_surface()?;
                cycle_counter.record_control_transfer_pipeline_refill_with_current_timing_surface(target_instruction_address, target_execution_mode)?;
                let timing_outcome = cycle_counter.finish();
                GbaMachinePreparedTerminalBranchExit {
                    cycle_count: timing_outcome.total_cycle_count(),
                    game_pak_prefetch_state: timing_outcome.game_pak_prefetch_state(),
                    queue_action: GbaMachinePreparedTerminalBranchQueueAction::ControlTransfer {
                        instruction_address: terminal_instruction_address,
                    },
                }
            }
        };
        if branch_exit.cycle_count == 0 || prefix_cycle_count.saturating_add(branch_exit.cycle_count) > run_contract.max_cycle_count() {
            return Ok(None);
        }
        *working_register_file = branch_register_file;
        Ok(Some(branch_exit))
    }

    pub(super) fn try_execute_prepared_thumb_terminal_branch_exit(
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        exit_contract: EffectGraphPreparedExitContract,
        working_register_file: &mut ArmRegisterFile,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
        prefix_cycle_count: u32,
    ) -> Result<Option<GbaMachinePreparedTerminalBranchExit>, DolrusError> {
        Self::try_execute_prepared_thumb_terminal_branch_exit_at_op_index(
            run_contract,
            exit_contract,
            run_contract.op_count(),
            GbaMachineArm7tdmiFetchKind::Sequential,
            working_register_file,
            game_pak_prefetch_state,
            timing_surface,
            prefix_cycle_count,
        )
    }

    pub(super) fn try_execute_prepared_thumb_terminal_branch_exit_at_op_index(
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        exit_contract: EffectGraphPreparedExitContract,
        terminal_op_index: u16,
        terminal_fetch_kind: GbaMachineArm7tdmiFetchKind,
        working_register_file: &mut ArmRegisterFile,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
        prefix_cycle_count: u32,
    ) -> Result<Option<GbaMachinePreparedTerminalBranchExit>, DolrusError> {
        if run_contract.execution_mode() != ArmExecutionMode::Thumb || !exit_contract.has_dynamic_exit() {
            return Ok(None);
        }
        let terminal_instruction_address = u32::try_from(exit_contract.terminal_instruction_address())
            .map_err(|_| DolrusError::new("gba machine prepared terminal branch address exceeded u32"))?;
        let expected_terminal_instruction_address = run_contract.instruction_address_for_op_index(terminal_op_index)?;
        if terminal_instruction_address != expected_terminal_instruction_address || exit_contract.terminal_opcode_bits() > u32::from(u16::MAX) {
            return Ok(None);
        }

        let terminal_opcode_bits = exit_contract.terminal_opcode_bits() as u16;
        let instruction_fetch_timing_plan = GbaMachineArm7tdmiInstructionFetchTimingPlan::new(
            GbaMachineArm7tdmiAccessRegion::from_address(terminal_instruction_address),
            ArmExecutionMode::Thumb,
        );
        let mut branch_register_file = working_register_file.clone();
        if exit_contract.kind() == EffectGraphPreparedExitKind::IndirectBranch {
            let Some(ThumbRegisterOperationExecutionOutcome::BranchTaken {
                target_instruction_address,
                target_execution_mode,
            }) = try_execute_thumb_register_operation_opcode(&mut branch_register_file, terminal_opcode_bits)?
            else {
                return Ok(None);
            };
            let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new_with_timing_surface(
                terminal_fetch_kind,
                terminal_instruction_address,
                ArmExecutionMode::Thumb,
                instruction_fetch_timing_plan.access_width(),
                instruction_fetch_timing_plan.access_region(),
                game_pak_prefetch_state,
                timing_surface,
            );
            cycle_counter.record_current_instruction_fetch_with_current_timing_surface()?;
            cycle_counter.record_control_transfer_pipeline_refill_with_current_timing_surface(target_instruction_address, target_execution_mode)?;
            let timing_outcome = cycle_counter.finish();
            let branch_exit = GbaMachinePreparedTerminalBranchExit {
                cycle_count: timing_outcome.total_cycle_count(),
                game_pak_prefetch_state: timing_outcome.game_pak_prefetch_state(),
                queue_action: GbaMachinePreparedTerminalBranchQueueAction::ControlTransfer {
                    instruction_address: terminal_instruction_address,
                },
            };
            if branch_exit.cycle_count == 0 || prefix_cycle_count.saturating_add(branch_exit.cycle_count) > run_contract.max_cycle_count() {
                return Ok(None);
            }
            *working_register_file = branch_register_file;
            return Ok(Some(branch_exit));
        }
        let Some(branch_outcome) = try_execute_thumb_branch_opcode(&mut branch_register_file, terminal_opcode_bits)? else {
            return Ok(None);
        };
        let branch_exit = match branch_outcome {
            ThumbBranchExecutionOutcome::ConditionFailed => {
                if exit_contract.kind() != EffectGraphPreparedExitKind::ConditionalBranch {
                    return Ok(None);
                }
                advance_program_counter_for_sequential_execution(&mut branch_register_file, ArmExecutionMode::Thumb)?;
                if branch_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
                    != u32::try_from(exit_contract.fallthrough_program_counter()).unwrap_or(0)
                {
                    return Ok(None);
                }
                let timing_outcome = register_only_materialized_instruction_timing_outcome(
                    terminal_fetch_kind,
                    terminal_instruction_address,
                    instruction_fetch_timing_plan,
                    game_pak_prefetch_state,
                    timing_surface,
                    0,
                )?;
                GbaMachinePreparedTerminalBranchExit {
                    cycle_count: timing_outcome.total_cycle_count(),
                    game_pak_prefetch_state: timing_outcome.game_pak_prefetch_state(),
                    queue_action: GbaMachinePreparedTerminalBranchQueueAction::Sequential {
                        execution_mode: ArmExecutionMode::Thumb,
                        instruction_address: terminal_instruction_address,
                    },
                }
            }
            ThumbBranchExecutionOutcome::BranchTaken {
                target_instruction_address,
                target_execution_mode,
            } => {
                if target_execution_mode != ArmExecutionMode::Thumb
                    || branch_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
                        != u32::try_from(exit_contract.taken_program_counter()).unwrap_or(0)
                {
                    return Ok(None);
                }
                let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new_with_timing_surface(
                    terminal_fetch_kind,
                    terminal_instruction_address,
                    ArmExecutionMode::Thumb,
                    instruction_fetch_timing_plan.access_width(),
                    instruction_fetch_timing_plan.access_region(),
                    game_pak_prefetch_state,
                    timing_surface,
                );
                cycle_counter.record_current_instruction_fetch_with_current_timing_surface()?;
                cycle_counter.record_control_transfer_pipeline_refill_with_current_timing_surface(target_instruction_address, target_execution_mode)?;
                let timing_outcome = cycle_counter.finish();
                GbaMachinePreparedTerminalBranchExit {
                    cycle_count: timing_outcome.total_cycle_count(),
                    game_pak_prefetch_state: timing_outcome.game_pak_prefetch_state(),
                    queue_action: GbaMachinePreparedTerminalBranchQueueAction::ControlTransfer {
                        instruction_address: terminal_instruction_address,
                    },
                }
            }
            ThumbBranchExecutionOutcome::LinkRegisterWrite { .. } => return Ok(None),
        };
        if branch_exit.cycle_count == 0 || prefix_cycle_count.saturating_add(branch_exit.cycle_count) > run_contract.max_cycle_count() {
            return Ok(None);
        }
        *working_register_file = branch_register_file;
        Ok(Some(branch_exit))
    }

    pub(super) fn apply_prepared_terminal_branch_queue_action(
        &mut self,
        queue_action: GbaMachinePreparedTerminalBranchQueueAction,
    ) -> Result<(), DolrusError> {
        match queue_action {
            GbaMachinePreparedTerminalBranchQueueAction::Sequential {
                execution_mode,
                instruction_address,
            } => {
                self.arm7tdmi_sequential_fetch_queue
                    .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);
            }
            GbaMachinePreparedTerminalBranchQueueAction::ControlTransfer { instruction_address } => {
                self.clear_active_arm7tdmi_block_cursor();
                self.latch_external_bios_prefetch_after_bios_control_transfer(instruction_address)?;
                self.arm7tdmi_sequential_fetch_queue.clear();
            }
        }
        Ok(())
    }
}

const fn prepared_terminal_arm_branch_opcode_is_supported(opcode_bits: u32) -> bool {
    opcode_bits & 0x0E00_0000 == 0x0A00_0000 && opcode_bits & (1 << 24) == 0
}
