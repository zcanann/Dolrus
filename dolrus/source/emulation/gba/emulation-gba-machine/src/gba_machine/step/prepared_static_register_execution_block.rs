use common_errors::DolrusError;
use common_types::ArenaHandle;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute;
use crate::gba_machine::arm7tdmi_instruction_addressing::instruction_address_for_execution;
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
    #[cfg(test)]
    payload_handle: ArenaHandle,
    payload: GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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
    ) -> Option<Self> {
        let entry_member = entry_source.entry_member();
        if entry_member.is_dummy()
            || entry_member.block_op_offset() != 0
            || entry_member.foreground_entry_route() != GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::RegisterOrSpan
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

    fn matches_current_execution_source(
        &self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        let execution_mode = machine
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        if execution_mode != self.entry_source.execution_mode() {
            return Ok(false);
        }
        Ok(instruction_address_for_execution(&machine.arm7tdmi_register_file, execution_mode)? == self.entry_source.instruction_address())
    }

    fn trusted_static_exit_for_run(
        &self,
        machine: &GbaMachine,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> Result<(Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>, u16), DolrusError> {
        if prepared_run_step.executed_instruction_count() == u32::from(self.op_count) {
            return Ok((self.trusted_static_exit, self.op_count));
        }
        let execution_mode = machine
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        if execution_mode != self.entry_source.execution_mode()
            || instruction_address_for_execution(&machine.arm7tdmi_register_file, execution_mode)? != self.entry_source.instruction_address()
        {
            return Ok((None, self.op_count));
        }
        let Ok(executed_instruction_count) = u16::try_from(prepared_run_step.executed_instruction_count()) else {
            return Ok((None, self.op_count));
        };
        let static_exit_program_counter = self.entry_source.instruction_address().wrapping_add(
            self.entry_source
                .execution_mode()
                .instruction_width_bytes()
                .wrapping_mul(2),
        );
        let trusted_static_exit =
            GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit::new(static_exit_program_counter, self.entry_source.execution_mode())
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
    ) -> Option<Self> {
        let mut entry_runs = [GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockEntryRunContract::default();
            GBA_ARM7TDMI_PREPARED_STATIC_REGISTER_EXECUTION_BLOCK_MAX_ENTRY_COUNT];
        let mut entry_count = 0_u16;
        let mut next_entry_source = Some(entry_source);
        while usize::from(entry_count) < GBA_ARM7TDMI_PREPARED_STATIC_REGISTER_EXECUTION_BLOCK_MAX_ENTRY_COUNT {
            let Some(entry_source) = next_entry_source else {
                break;
            };
            let Some(entry_run) =
                GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockEntryRunContract::from_entry_source_after_entry_source_guard(machine, entry_source)
            else {
                break;
            };
            entry_runs[usize::from(entry_count)] = entry_run;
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
    pub(super) fn from_payload_handle(
        machine: &GbaMachine,
        payload_handle: ArenaHandle,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        if !runtime_window_lease.has_cycle_budget() {
            return None;
        }
        let payload = machine.prepared_static_register_execution_block_payload_ref_for_handle(payload_handle);
        if payload.is_dummy() {
            return None;
        }
        Some(Self {
            #[cfg(test)]
            payload_handle,
            payload: *payload,
            runtime_window_lease,
        })
    }

    #[cfg(test)]
    pub(super) const fn has_cached_payload_handle(&self) -> bool {
        !self.payload_handle.is_dummy()
    }

    #[cfg(test)]
    pub(super) const fn has_uncached_inline_payload(&self) -> bool {
        false
    }

    fn entry_run(
        &self,
        entry_index: u16,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockEntryRunContract> {
        self.payload.entry_run(entry_index)
    }

    const fn entry_count(&self) -> u16 {
        self.payload.entry_count
    }
}

impl GbaMachine {
    pub(in crate::gba_machine) fn reset_prepared_static_register_execution_block_payloads(&mut self) {
        self.arm7tdmi_prepared_static_register_execution_block_payload_arena
            .reset();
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
    ) -> ArenaHandle {
        let Some(payload) = GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload::from_entry_source_after_entry_source_guard(self, entry_source)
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

#[cfg(test)]
pub(super) fn execute_prepared_static_register_execution_block_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    execute_prepared_static_register_execution_block_run(machine, run_contract, false)
}

pub(super) fn execute_prepared_static_register_execution_block_run_after_trusted_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    execute_prepared_static_register_execution_block_run(machine, run_contract, true)
}

fn execute_prepared_static_register_execution_block_run(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockRunContract,
    trust_first_entry_source: bool,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    let mut entry_index = 0_u16;
    while entry_index < run_contract.entry_count() {
        let Some(entry_run) = run_contract.entry_run(entry_index) else {
            break;
        };
        if !(trust_first_entry_source && entry_index == 0) && !entry_run.matches_current_execution_source(machine)? {
            if !run_facts.has_executed() {
                return Ok(None);
            }
            run_facts.record_explicit_trusted_successor_source(entry_run.entry_source);
            break;
        }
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
