use common_errors::DolrusError;
use common_types::ArenaHandle;
use emulation_common_effect_graph_representations::EffectGraphPreparedExitContract;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute;
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticEntryContract,
};
use crate::gba_machine::arm7tdmi_prepared_static_execution_block_trusted_exit::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit, trusted_static_exit_for_execution_block_member,
};

use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts, record_prepared_static_execution_block_entry_run_facts,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticControlExecutionBlockRunContract {
    uncached_payload: GbaMachineArm7tdmiPreparedStaticControlExecutionBlockPayload,
    payload_handle: ArenaHandle,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticControlExecutionBlockPayload {
    entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    exit_contract: EffectGraphPreparedExitContract,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    op_count: u16,
}

impl Default for GbaMachineArm7tdmiPreparedStaticControlExecutionBlockPayload {
    fn default() -> Self {
        Self {
            entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource::default(),
            entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract::DUMMY,
            exit_contract: EffectGraphPreparedExitContract::none(),
            trusted_static_exit: None,
            op_count: 0,
        }
    }
}

impl GbaMachineArm7tdmiPreparedStaticControlExecutionBlockPayload {
    pub(in crate::gba_machine) const fn is_dummy(&self) -> bool {
        self.op_count == 0
    }

    fn from_entry_source_after_entry_source_guard(entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource) -> Option<Self> {
        let entry_member = entry_source.entry_member();
        if entry_member.is_dummy()
            || entry_member.block_op_offset() != 0
            || entry_member.foreground_entry_route() != GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::ControlEntry
        {
            return None;
        }

        let op_count = entry_member.op_count();
        if op_count == 0 {
            return None;
        }

        Some(Self {
            entry_source,
            entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract::trusted_execution_block_member_after_entry_guard_with_cycle_budget(entry_member, 0),
            exit_contract: entry_member.exit_contract(),
            trusted_static_exit: trusted_static_exit_for_execution_block_member(entry_member),
            op_count,
        })
    }

    fn entry_contract(
        &self,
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

impl GbaMachineArm7tdmiPreparedStaticControlExecutionBlockRunContract {
    pub(super) fn from_entry_source_after_entry_source_guard(
        machine: &GbaMachine,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        if !runtime_window_lease.has_cycle_budget() {
            return None;
        }
        let payload_handle = machine.prepared_static_control_execution_block_payload_handle_for_source(entry_source);
        let payload = machine.prepared_static_control_execution_block_payload_ref_for_handle(payload_handle);
        let (uncached_payload, payload_handle) = if payload.is_dummy() {
            (
                GbaMachineArm7tdmiPreparedStaticControlExecutionBlockPayload::from_entry_source_after_entry_source_guard(entry_source)?,
                ArenaHandle::dummy(),
            )
        } else {
            (GbaMachineArm7tdmiPreparedStaticControlExecutionBlockPayload::default(), payload_handle)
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
    ) -> &'a GbaMachineArm7tdmiPreparedStaticControlExecutionBlockPayload {
        if !self.payload_handle.is_dummy() {
            let payload = machine.prepared_static_control_execution_block_payload_ref_for_handle(self.payload_handle);
            if !payload.is_dummy() {
                return payload;
            }
        }
        &self.uncached_payload
    }
}

impl GbaMachine {
    pub(in crate::gba_machine) fn reset_prepared_static_control_execution_block_payloads(&mut self) {
        self.arm7tdmi_prepared_static_control_execution_block_payload_arena
            .reset();
    }

    pub(in crate::gba_machine) fn prepared_static_control_execution_block_payload_handle_for_source(
        &self,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    ) -> ArenaHandle {
        self.prepared_static_control_execution_block_payload_handle_for_execution_block_handle(entry_source.execution_block_handle())
    }

    pub(in crate::gba_machine) fn prepared_static_control_execution_block_payload_ref_for_handle(
        &self,
        payload_handle: ArenaHandle,
    ) -> &GbaMachineArm7tdmiPreparedStaticControlExecutionBlockPayload {
        self.arm7tdmi_prepared_static_control_execution_block_payload_arena
            .get(payload_handle)
    }

    pub(in crate::gba_machine) fn record_prepared_static_control_execution_block_payload_for_source(
        &mut self,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    ) -> ArenaHandle {
        let Some(payload) = GbaMachineArm7tdmiPreparedStaticControlExecutionBlockPayload::from_entry_source_after_entry_source_guard(entry_source) else {
            return ArenaHandle::dummy();
        };
        if payload.is_dummy() {
            return ArenaHandle::dummy();
        }
        self.arm7tdmi_prepared_static_control_execution_block_payload_arena
            .insert(payload)
    }

    pub(in crate::gba_machine) fn reserve_prepared_static_control_execution_block_payload_capacity(
        &mut self,
        additional_payload_count: usize,
    ) {
        self.arm7tdmi_prepared_static_control_execution_block_payload_arena
            .ensure_min_capacity(
                self.arm7tdmi_prepared_static_control_execution_block_payload_arena
                    .len()
                    .saturating_add(additional_payload_count),
            );
    }
}

pub(super) fn execute_prepared_static_control_execution_block_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticControlExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let payload = *run_contract.payload(machine);
    let entry_contract = payload.entry_contract(run_contract.runtime_window_lease);
    let Some(prepared_run_step) = machine.execute_prepared_static_control_entry_run(entry_contract, payload.exit_contract)? else {
        return Ok(None);
    };
    let (trusted_static_exit, member_op_count) = payload.trusted_static_exit_for_run(machine, &prepared_run_step)?;
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    record_prepared_static_execution_block_entry_run_facts(
        machine,
        &mut run_facts,
        entry_contract,
        &prepared_run_step,
        trusted_static_exit,
        member_op_count,
    )?;
    if !run_facts.has_executed() {
        return Ok(None);
    }
    run_facts.record_performance_counters(machine);
    Ok(Some(run_facts.into_run_step()))
}
