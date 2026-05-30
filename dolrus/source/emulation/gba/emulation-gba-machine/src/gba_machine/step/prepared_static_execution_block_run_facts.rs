use common_errors::DolrusError;

use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;
use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::{GbaMachineArm7tdmiActiveBlockTailRunStep, GbaMachineArm7tdmiRunAudioMmioReplayStep};
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticEntryContract,
};
use crate::gba_machine::arm7tdmi_prepared_static_execution_block_trusted_exit::GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit;
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass, GbaMachineArm7tdmiPreparedRuntimeSuppressionReason, GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
};

const RUNTIME_BOUNDARY_FLUSH_SUPPRESSION_SOURCE: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
    GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::RuntimeBoundaryFlush,
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown,
);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts {
    total_cycle_count: u32,
    total_executed_instruction_count: u32,
    executed_block_count: u16,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    requires_runtime_flush_after_read: bool,
    requires_post_instruction_dma_service: bool,
    audio_mmio_replay_step: Option<GbaMachineArm7tdmiRunAudioMmioReplayStep>,
}

pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    prepared_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
    pub(super) fn new(
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        prepared_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep,
        trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    ) -> Self {
        Self {
            entry_contract,
            prepared_run_step,
            trusted_static_exit,
        }
    }
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts {
    pub(super) fn has_executed(&self) -> bool {
        self.total_executed_instruction_count != 0
    }

    pub(super) fn remaining_cycle_budget(
        &self,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<u32> {
        runtime_window_lease
            .cycle_budget()
            .checked_sub(self.total_cycle_count)
            .filter(|remaining_cycle_budget| *remaining_cycle_budget != 0)
    }

    fn record_executed_step(
        &mut self,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> Result<u32, DolrusError> {
        let run_cycle_count = prepared_run_step.cycle_count();
        if run_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared static execution block step",
            ));
        }

        let member_preceding_cycle_count = self.total_cycle_count;
        self.total_cycle_count = self
            .total_cycle_count
            .checked_add(run_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine prepared static execution block cycle count overflowed"))?;
        self.total_executed_instruction_count = self
            .total_executed_instruction_count
            .checked_add(prepared_run_step.executed_instruction_count())
            .ok_or_else(|| DolrusError::new("gba machine prepared static execution block instruction count overflowed"))?;
        self.executed_block_count = self
            .executed_block_count
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine prepared static execution block step count overflowed"))?;
        self.requires_runtime_flush_after_read = prepared_run_step.requires_runtime_flush_after_read();
        self.requires_post_instruction_dma_service = prepared_run_step.requires_post_instruction_dma_service();
        if let Some(member_audio_mmio_replay_step) = prepared_run_step.audio_mmio_replay_step() {
            self.audio_mmio_replay_step = Some(
                member_audio_mmio_replay_step
                    .with_preceding_cycle_count_offset(member_preceding_cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared static execution block audio MMIO replay cycle offset overflowed"))?,
            );
        }

        Ok(run_cycle_count)
    }

    fn should_stop_after_step(
        &self,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
        op_count: u16,
    ) -> bool {
        self.requires_runtime_flush_after_read
            || self.requires_post_instruction_dma_service
            || prepared_run_step.executed_instruction_count() != op_count as u32
    }

    fn record_trusted_static_exit_after_step(
        &mut self,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
        trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
        member_op_count: u16,
    ) {
        self.trusted_static_exit = if prepared_run_step.executed_instruction_count() == member_op_count as u32 {
            trusted_static_exit
        } else {
            None
        };
    }

    pub(super) fn record_performance_counters(
        &self,
        machine: &mut GbaMachine,
    ) {
        machine
            .arm7tdmi_performance_counters
            .record_prepared_static_execution_block_span_run(self.executed_block_count, self.total_executed_instruction_count);
    }

    pub(super) fn into_run_step(self) -> GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep {
        let trusted_static_exit = self.trusted_static_exit;
        let active_block_tail_run_step = if self.requires_runtime_flush_after_read {
            if let Some(audio_mmio_replay_step) = self.audio_mmio_replay_step {
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_audio_mmio_replay_runtime_flush(
                    self.total_cycle_count,
                    self.total_executed_instruction_count,
                    None,
                    audio_mmio_replay_step,
                )
            } else if self.requires_post_instruction_dma_service {
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read_and_post_instruction_dma_service(
                    self.total_cycle_count,
                    self.total_executed_instruction_count,
                    None,
                )
            } else {
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read(self.total_cycle_count, self.total_executed_instruction_count, None)
            }
        } else if self.requires_post_instruction_dma_service {
            GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_post_instruction_dma_service(self.total_cycle_count, self.total_executed_instruction_count, None)
        } else {
            GbaMachineArm7tdmiActiveBlockTailRunStep::new(self.total_cycle_count, self.total_executed_instruction_count, None)
        };

        GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep::new(active_block_tail_run_step, trusted_static_exit)
    }

    pub(super) fn record_explicit_trusted_successor_source(
        &mut self,
        successor_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    ) {
        let Some(trusted_static_exit) = self.trusted_static_exit else {
            return;
        };
        if successor_source.instruction_address() != trusted_static_exit.instruction_address()
            || successor_source.execution_mode() != trusted_static_exit.execution_mode()
        {
            return;
        }
        self.trusted_static_exit = Some(trusted_static_exit.with_successor_source(successor_source));
    }
}

pub(super) fn record_prepared_static_execution_block_span_member_run_facts(
    machine: &mut GbaMachine,
    run_facts: &mut GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts,
    member_run: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun,
    op_count: u16,
) -> Result<bool, DolrusError> {
    record_prepared_static_execution_block_entry_run_facts(
        machine,
        run_facts,
        member_run.entry_contract,
        &member_run.prepared_run_step,
        member_run.trusted_static_exit,
        op_count,
    )
}

pub(super) fn complete_prepared_static_execution_block_single_entry_run(
    machine: &mut GbaMachine,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    prepared_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    op_count: u16,
) -> Result<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep, DolrusError> {
    let run_cycle_count = prepared_run_step.cycle_count();
    if run_cycle_count == 0 {
        return Err(DolrusError::new(
            "gba machine ARM7TDMI timing recorded a zero-cycle prepared static execution block step",
        ));
    }

    let executed_instruction_count = prepared_run_step.executed_instruction_count();
    let trusted_static_exit = if executed_instruction_count == op_count as u32 {
        trusted_static_exit
    } else {
        None
    };
    if prepared_run_step.suppresses_prepared_static_entry_after_run() {
        machine.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
            &entry_contract,
            RUNTIME_BOUNDARY_FLUSH_SUPPRESSION_SOURCE,
        );
    } else {
        machine.record_prepared_static_entry_runtime_success_for_entry_contract(&entry_contract, run_cycle_count);
    }
    machine
        .arm7tdmi_performance_counters
        .record_prepared_static_execution_block_span_run(1, executed_instruction_count);

    Ok(GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep::new(
        prepared_run_step,
        trusted_static_exit,
    ))
}

pub(super) fn record_prepared_static_execution_block_entry_run_facts(
    machine: &mut GbaMachine,
    run_facts: &mut GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    op_count: u16,
) -> Result<bool, DolrusError> {
    let run_cycle_count = run_facts.record_executed_step(prepared_run_step)?;
    run_facts.record_trusted_static_exit_after_step(prepared_run_step, trusted_static_exit, op_count);
    if prepared_run_step.suppresses_prepared_static_entry_after_run() {
        machine.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
            &entry_contract,
            RUNTIME_BOUNDARY_FLUSH_SUPPRESSION_SOURCE,
        );
    } else {
        machine.record_prepared_static_entry_runtime_success_for_entry_contract(&entry_contract, run_cycle_count);
    }
    Ok(run_facts.should_stop_after_step(prepared_run_step, op_count))
}
