use common_errors::DolrusError;
use common_types::ArenaHandle;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use crate::gba_machine::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionBackendKind;
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticEntryContract,
};
use crate::gba_machine::arm7tdmi_prepared_static_execution_block_trusted_exit::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit, trusted_static_exit_for_execution_block_member,
};

use super::GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT;
use super::prepared_static_cycle_budget::prepared_static_min_cycle_budget_for_span_member_within_cycle_budget;
use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts, record_prepared_static_execution_block_entry_run_facts,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;

const GBA_ARM7TDMI_PREPARED_STATIC_REGISTER_EXECUTION_BLOCK_MAX_ENTRY_COUNT: usize = GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT as usize;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockRunContract {
    uncached_payload: GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload,
    payload_handle: ArenaHandle,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload {
    entry_runs: [GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockEntryRunContract; GBA_ARM7TDMI_PREPARED_STATIC_REGISTER_EXECUTION_BLOCK_MAX_ENTRY_COUNT],
    entry_count: u16,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockEntryRunContract {
    entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    span_member: crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    prepared_register_payload_handle: ArenaHandle,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    op_count: u16,
}

impl GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockEntryRunContract {
    fn from_entry_source_after_entry_source_guard(
        machine: &GbaMachine,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        let entry_member = entry_source.entry_member();
        if entry_member.is_dummy()
            || entry_member.block_op_offset() != 0
            || entry_member.backend_kind() != GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly
            || !runtime_window_lease.has_cycle_budget()
        {
            return None;
        }

        let op_count = entry_member.op_count();
        let prepared_register_payload_handle = entry_member.prepared_register_payload_handle();
        if op_count == 0 || prepared_register_payload_handle.is_dummy() {
            return None;
        }
        let trusted_static_exit = trusted_static_exit_for_execution_block_member(entry_member);
        let successor_source_after_entry_completion = if entry_source.can_extend_span() {
            machine.static_prepared_execution_block_successor_source_for_member(entry_member)
        } else {
            None
        };

        Some(Self {
            entry_source,
            span_member: entry_member,
            entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract::trusted_execution_block_member_after_entry_guard_with_cycle_budget(entry_member, 0),
            prepared_register_payload_handle,
            trusted_static_exit: trusted_static_exit.map(|trusted_static_exit| {
                successor_source_after_entry_completion
                    .filter(|successor_source| {
                        successor_source.instruction_address() == trusted_static_exit.instruction_address()
                            && successor_source.execution_mode() == trusted_static_exit.execution_mode()
                    })
                    .map_or(trusted_static_exit, |successor_source| {
                        trusted_static_exit.with_successor_source(successor_source)
                    })
            }),
            op_count,
        })
    }

    fn entry_contract(
        self,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        self.entry_contract
            .with_max_cycle_count(runtime_window_lease.cycle_budget())
    }

    fn trusted_static_exit_for_run(
        &self,
        machine: &GbaMachine,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> Result<(Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>, u16), DolrusError> {
        if prepared_run_step.executed_instruction_count() == u32::from(self.op_count) {
            return Ok((self.trusted_static_exit, self.op_count));
        }
        let current_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
        if current_execution_source.instruction_address() != self.entry_source.instruction_address()
            || current_execution_source.execution_mode() != self.entry_source.execution_mode()
        {
            return Ok((None, self.op_count));
        }
        let Ok(executed_instruction_count) = u16::try_from(prepared_run_step.executed_instruction_count()) else {
            return Ok((None, self.op_count));
        };
        let static_exit_program_counter = current_execution_source.instruction_address().wrapping_add(
            current_execution_source
                .execution_mode()
                .instruction_width_bytes()
                .wrapping_mul(2),
        );
        let trusted_static_exit =
            GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit::new(static_exit_program_counter, current_execution_source.execution_mode())
                .with_successor_source(self.entry_source);
        Ok((Some(trusted_static_exit), executed_instruction_count))
    }
}

impl Default for GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload {
    fn default() -> Self {
        Self {
            entry_runs: [GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockEntryRunContract::default();
                GBA_ARM7TDMI_PREPARED_STATIC_REGISTER_EXECUTION_BLOCK_MAX_ENTRY_COUNT],
            entry_count: 0,
        }
    }
}

impl GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload {
    pub(in crate::gba_machine) const fn is_dummy(&self) -> bool {
        self.entry_count == 0
    }

    fn from_entry_source_after_entry_source_guard(
        machine: &GbaMachine,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        if !runtime_window_lease.has_cycle_budget() {
            return None;
        }
        let mut entry_runs = [GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockEntryRunContract::default();
            GBA_ARM7TDMI_PREPARED_STATIC_REGISTER_EXECUTION_BLOCK_MAX_ENTRY_COUNT];
        let mut entry_count = 0_u16;
        let mut next_entry_source = Some(entry_source);
        while usize::from(entry_count) < entry_runs.len() {
            let Some(entry_source) = next_entry_source else {
                break;
            };
            let Some(entry_run) = GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockEntryRunContract::from_entry_source_after_entry_source_guard(
                machine,
                entry_source,
                runtime_window_lease,
            ) else {
                break;
            };
            let entry_index = usize::from(entry_count);
            entry_runs[entry_index] = entry_run;
            entry_count = entry_count.checked_add(1)?;

            let Some(trusted_static_exit) = entry_run.trusted_static_exit else {
                break;
            };
            let Some(successor_source) = trusted_static_exit.successor_source() else {
                break;
            };
            if machine.prepared_static_runtime_is_suppressed_for_execution_address(successor_source.instruction_address(), successor_source.execution_mode()) {
                break;
            }
            next_entry_source = Some(successor_source);
        }
        (entry_count != 0).then_some(Self { entry_runs, entry_count })
    }

    fn entry_run(
        &self,
        entry_index: u16,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockEntryRunContract> {
        if entry_index >= self.entry_count {
            return None;
        }
        self.entry_runs.get(usize::from(entry_index)).copied()
    }
}

impl GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockRunContract {
    pub(super) fn from_entry_source_after_entry_source_guard(
        machine: &GbaMachine,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        if !runtime_window_lease.has_cycle_budget() {
            return None;
        }
        let payload_handle = machine.prepared_static_register_execution_block_payload_handle_for_source(entry_source);
        let payload = machine.prepared_static_register_execution_block_payload_ref_for_handle(payload_handle);
        let (uncached_payload, payload_handle) = if payload.is_dummy() {
            (
                GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload::from_entry_source_after_entry_source_guard(
                    machine,
                    entry_source,
                    runtime_window_lease,
                )?,
                ArenaHandle::dummy(),
            )
        } else {
            (GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload::default(), payload_handle)
        };
        Some(Self {
            uncached_payload,
            payload_handle,
            runtime_window_lease,
        })
    }

    #[cfg(test)]
    pub(super) const fn has_cached_payload_handle(&self) -> bool {
        !self.payload_handle.is_dummy()
    }

    #[cfg(test)]
    pub(super) const fn has_uncached_inline_payload(&self) -> bool {
        !self.uncached_payload.is_dummy()
    }

    fn payload<'a>(
        &'a self,
        machine: &'a GbaMachine,
    ) -> &'a GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload {
        if !self.payload_handle.is_dummy() {
            let payload = machine.prepared_static_register_execution_block_payload_ref_for_handle(self.payload_handle);
            if !payload.is_dummy() {
                return payload;
            }
        }
        &self.uncached_payload
    }

    fn entry_run(
        &self,
        machine: &GbaMachine,
        entry_index: u16,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockEntryRunContract> {
        self.payload(machine).entry_run(entry_index)
    }
}

impl GbaMachine {
    pub(in crate::gba_machine) fn reset_prepared_static_register_execution_block_payloads(&mut self) {
        self.arm7tdmi_prepared_static_register_execution_block_payload_arena
            .reset();
    }

    pub(in crate::gba_machine) fn prepared_static_register_execution_block_payload_handle_for_source(
        &self,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    ) -> ArenaHandle {
        self.prepared_static_register_execution_block_payload_handle_for_execution_block_handle(entry_source.execution_block_handle())
    }

    pub(in crate::gba_machine) fn prepared_static_register_execution_block_payload_ref_for_handle(
        &self,
        payload_handle: ArenaHandle,
    ) -> &GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload {
        self.arm7tdmi_prepared_static_register_execution_block_payload_arena
            .get(payload_handle)
    }

    pub(in crate::gba_machine) fn record_prepared_static_register_execution_block_payload_for_source(
        &mut self,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> ArenaHandle {
        let Some(payload) =
            GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload::from_entry_source_after_entry_source_guard(self, entry_source, runtime_window_lease)
        else {
            return ArenaHandle::dummy();
        };
        if payload.is_dummy() {
            return ArenaHandle::dummy();
        }
        self.arm7tdmi_prepared_static_register_execution_block_payload_arena
            .insert(payload)
    }

    pub(in crate::gba_machine) fn reserve_prepared_static_register_execution_block_payload_capacity(
        &mut self,
        additional_payload_count: usize,
    ) {
        self.arm7tdmi_prepared_static_register_execution_block_payload_arena
            .ensure_min_capacity(
                self.arm7tdmi_prepared_static_register_execution_block_payload_arena
                    .len()
                    .saturating_add(additional_payload_count),
            );
    }
}

pub(super) fn execute_prepared_static_register_execution_block_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    let mut entry_index = 0_u16;
    while let Some(entry_run) = run_contract.entry_run(machine, entry_index) {
        let Some(remaining_cycle_budget) = run_facts.remaining_cycle_budget(run_contract.runtime_window_lease) else {
            if run_facts.has_executed() {
                run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            }
            break;
        };
        if run_facts.has_executed()
            && prepared_static_min_cycle_budget_for_span_member_within_cycle_budget(machine, entry_run.span_member, remaining_cycle_budget).is_none()
        {
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }

        let entry_runtime_window_lease = run_contract
            .runtime_window_lease
            .with_cycle_budget(remaining_cycle_budget);
        let entry_contract = entry_run.entry_contract(entry_runtime_window_lease);
        let Some(prepared_run_step) = machine.execute_prepared_static_register_only_entry_run(entry_contract, entry_run.prepared_register_payload_handle)?
        else {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            break;
        };
        let (trusted_static_exit, member_op_count) = entry_run.trusted_static_exit_for_run(machine, &prepared_run_step)?;
        if record_prepared_static_execution_block_entry_run_facts(
            machine,
            &mut run_facts,
            entry_contract,
            &prepared_run_step,
            trusted_static_exit,
            member_op_count,
        )? {
            break;
        }
        entry_index = entry_index
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine prepared static register execution-block entry index overflowed"))?;
    }
    if !run_facts.has_executed() {
        return Ok(None);
    }
    run_facts.record_performance_counters(machine);
    Ok(Some(run_facts.into_run_step()))
}
