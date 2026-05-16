use common_errors::DolrusError;

use super::GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT;
use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::{GbaMachineArm7tdmiActiveBlockTailRunStep, GbaMachineArm7tdmiRunAudioMmioReplayStep};
use crate::gba_machine::arm7tdmi_effect_block::{GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember};
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticEntryContract,
    GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
};

fn prepared_static_execution_block_span_for_source(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
    machine.static_prepared_execution_block_span_for_source(prepared_static_source, GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT)
}

pub(super) fn prepared_static_execution_block_span_run_contract_for_source(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract> {
    let span = prepared_static_execution_block_span_for_source(machine, prepared_static_source);
    if span.first_handle().is_dummy() || span.is_empty() || !runtime_window_lease.has_cycle_budget() {
        return None;
    }
    let span_run_contract = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::new(span, runtime_window_lease);
    if span_run_contract.span_descriptor().is_empty() {
        return None;
    }
    Some(span_run_contract)
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts {
    total_cycle_count: u32,
    total_executed_instruction_count: u32,
    executed_block_count: u16,
    requires_runtime_flush_after_read: bool,
    requires_post_instruction_dma_service: bool,
    audio_mmio_replay_step: Option<GbaMachineArm7tdmiRunAudioMmioReplayStep>,
}

struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    prepared_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep,
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts {
    fn has_executed(&self) -> bool {
        self.total_executed_instruction_count != 0
    }

    fn remaining_cycle_budget(
        &self,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<u32> {
        runtime_window_lease
            .cycle_budget()
            .checked_sub(self.total_cycle_count)
            .filter(|remaining_cycle_budget| *remaining_cycle_budget != 0)
    }

    fn record_executed_member(
        &mut self,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> Result<u32, DolrusError> {
        let run_cycle_count = prepared_run_step.cycle_count();
        if run_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared static execution block span member",
            ));
        }

        let member_preceding_cycle_count = self.total_cycle_count;
        self.total_cycle_count = self
            .total_cycle_count
            .checked_add(run_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine prepared static execution block span cycle count overflowed"))?;
        self.total_executed_instruction_count = self
            .total_executed_instruction_count
            .checked_add(prepared_run_step.executed_instruction_count())
            .ok_or_else(|| DolrusError::new("gba machine prepared static execution block span instruction count overflowed"))?;
        self.executed_block_count = self
            .executed_block_count
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine prepared static execution block span block count overflowed"))?;
        self.requires_runtime_flush_after_read = prepared_run_step.requires_runtime_flush_after_read();
        self.requires_post_instruction_dma_service = prepared_run_step.requires_post_instruction_dma_service();
        if let Some(member_audio_mmio_replay_step) = prepared_run_step.audio_mmio_replay_step() {
            self.audio_mmio_replay_step = Some(
                member_audio_mmio_replay_step
                    .with_preceding_cycle_count_offset(member_preceding_cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared static execution block span audio MMIO replay cycle offset overflowed"))?,
            );
        }

        Ok(run_cycle_count)
    }

    fn should_stop_after_member(
        &self,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
        member_op_count: u16,
    ) -> bool {
        self.requires_runtime_flush_after_read
            || self.requires_post_instruction_dma_service
            || prepared_run_step.executed_instruction_count() != member_op_count as u32
    }

    fn record_performance_counters(
        &self,
        machine: &mut GbaMachine,
    ) {
        machine
            .arm7tdmi_performance_counters
            .record_prepared_static_execution_block_span_run(self.executed_block_count, self.total_executed_instruction_count);
    }

    fn into_run_step(self) -> GbaMachineArm7tdmiActiveBlockTailRunStep {
        if self.requires_runtime_flush_after_read {
            if let Some(audio_mmio_replay_step) = self.audio_mmio_replay_step {
                return GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_audio_mmio_replay_runtime_flush(
                    self.total_cycle_count,
                    self.total_executed_instruction_count,
                    None,
                    audio_mmio_replay_step,
                );
            }
            if self.requires_post_instruction_dma_service {
                return GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read_and_post_instruction_dma_service(
                    self.total_cycle_count,
                    self.total_executed_instruction_count,
                    None,
                );
            }
            return GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read(
                self.total_cycle_count,
                self.total_executed_instruction_count,
                None,
            );
        }
        if self.requires_post_instruction_dma_service {
            return GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_post_instruction_dma_service(
                self.total_cycle_count,
                self.total_executed_instruction_count,
                None,
            );
        }

        GbaMachineArm7tdmiActiveBlockTailRunStep::new(self.total_cycle_count, self.total_executed_instruction_count, None)
    }
}

pub(super) fn execute_prepared_static_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    let span = span_run_contract.span();
    let span_descriptor = span_run_contract.span_descriptor();
    let runtime_window_lease = span_run_contract.runtime_window_lease();
    if span.is_empty() || span_descriptor.is_empty() || !runtime_window_lease.has_cycle_budget() {
        return Ok(None);
    }
    if !span_run_contract.allows_span_entry(machine)? {
        return Ok(None);
    }

    let span_run_facts = match span_run_contract.backend_choice() {
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::Serial => {
            execute_prepared_static_serial_execution_block_span_run(machine, span_run_contract)?
        }
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::DenseMemorySerial => {
            execute_prepared_static_dense_memory_serial_execution_block_span_run(machine, span_run_contract)?
        }
    };
    let Some(span_run_facts) = span_run_facts else {
        return Ok(None);
    };
    span_run_facts.record_performance_counters(machine);
    Ok(Some(span_run_facts.into_run_step()))
}

fn execute_prepared_static_dense_memory_serial_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts>, DolrusError> {
    let span_descriptor = span_run_contract.span_descriptor();
    if !span_descriptor.is_uniform_dense_memory_candidate() {
        return execute_prepared_static_serial_execution_block_span_run(machine, span_run_contract);
    }

    if let Some(span_run_facts) = execute_prepared_static_dense_bulk_memory_execution_block_span_member_runs(machine, span_run_contract)? {
        return Ok(Some(span_run_facts));
    }

    execute_prepared_static_serial_execution_block_span_run(machine, span_run_contract)
}

fn execute_prepared_static_serial_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts>, DolrusError> {
    execute_prepared_static_execution_block_span_member_runs(machine, span_run_contract)
}

fn execute_prepared_static_dense_bulk_memory_execution_block_span_member_runs(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts>, DolrusError> {
    let span = span_run_contract.span();
    let span_descriptor = span_run_contract.span_descriptor();
    let runtime_window_lease = span_run_contract.runtime_window_lease();
    let mut span_run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts::default();
    let mut block_op_offset = 0_u16;
    for handle_offset in 0..span_descriptor.block_count() {
        let span_member = span.member_at_offset(handle_offset);
        if span_member.is_dummy() {
            break;
        }
        if span_member.block_op_offset() != block_op_offset {
            break;
        }
        let op_count = span_member.op_count();
        if op_count == 0 {
            break;
        }
        let Some(remaining_cycle_budget) = span_run_facts.remaining_cycle_budget(runtime_window_lease) else {
            break;
        };
        let Some(member_run) =
            execute_prepared_static_dense_bulk_memory_execution_block_span_member_run(machine, span_run_contract, span_member, remaining_cycle_budget)?
        else {
            if !span_run_facts.has_executed() {
                return Ok(None);
            }
            break;
        };
        let run_cycle_count = span_run_facts.record_executed_member(&member_run.prepared_run_step)?;
        machine.record_prepared_static_entry_runtime_success_for_entry_contract(member_run.entry_contract, run_cycle_count);
        if span_run_facts.should_stop_after_member(&member_run.prepared_run_step, op_count) {
            break;
        }
        let Some(next_block_op_offset) = block_op_offset.checked_add(op_count) else {
            break;
        };
        block_op_offset = next_block_op_offset;
    }

    if !span_run_facts.has_executed() {
        return Ok(None);
    }

    Ok(Some(span_run_facts))
}

fn execute_prepared_static_execution_block_span_member_runs(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts>, DolrusError> {
    let span = span_run_contract.span();
    let span_descriptor = span_run_contract.span_descriptor();
    let runtime_window_lease = span_run_contract.runtime_window_lease();
    let mut span_run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts::default();
    let mut block_op_offset = 0_u16;
    for handle_offset in 0..span_descriptor.block_count() {
        let span_member = span.member_at_offset(handle_offset);
        if span_member.is_dummy() {
            break;
        }
        if span_member.block_op_offset() != block_op_offset {
            break;
        }
        let op_count = span_member.op_count();
        if op_count == 0 {
            break;
        }
        let Some(remaining_cycle_budget) = span_run_facts.remaining_cycle_budget(runtime_window_lease) else {
            break;
        };
        let Some(member_run) = execute_prepared_static_execution_block_span_member_run(machine, span_run_contract, span_member, remaining_cycle_budget)? else {
            if !span_run_facts.has_executed() {
                return Ok(None);
            }
            break;
        };
        let run_cycle_count = span_run_facts.record_executed_member(&member_run.prepared_run_step)?;
        machine.record_prepared_static_entry_runtime_success_for_entry_contract(member_run.entry_contract, run_cycle_count);
        if span_run_facts.should_stop_after_member(&member_run.prepared_run_step, op_count) {
            break;
        }
        let Some(next_block_op_offset) = block_op_offset.checked_add(op_count) else {
            break;
        };
        block_op_offset = next_block_op_offset;
    }

    if !span_run_facts.has_executed() {
        return Ok(None);
    }

    Ok(Some(span_run_facts))
}

fn execute_prepared_static_dense_bulk_memory_execution_block_span_member_run(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    remaining_cycle_budget: u32,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun>, DolrusError> {
    let entry_contract = span_run_contract.entry_contract(span_member, remaining_cycle_budget);
    let Some(prepared_run_step) = machine.try_execute_prepared_static_bulk_memory_effect_block_entry_run_after_span_entry_guard(entry_contract)? else {
        return Ok(None);
    };
    if prepared_run_step.executed_instruction_count() != u32::from(span_member.op_count()) {
        return Err(DolrusError::new(
            "gba machine dense prepared static span bulk execution did not cover the descriptor member",
        ));
    }
    Ok(Some(GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
        entry_contract,
        prepared_run_step,
    }))
}

fn execute_prepared_static_execution_block_span_member_run(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    remaining_cycle_budget: u32,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun>, DolrusError> {
    let execution_block = machine.execution_block_for_execution_block_handle(span_member.execution_block_handle());
    let run_contract = span_run_contract.block_run_contract(span_member, execution_block, remaining_cycle_budget);
    Ok(machine
        .execute_prepared_static_execution_block_entry_run_after_span_entry_guard(run_contract)?
        .map(|prepared_run_step| GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
            entry_contract: run_contract.entry_contract(),
            prepared_run_step,
        }))
}
