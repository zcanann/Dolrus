use common_errors::DolrusError;
use common_types::ArenaHandle;
use emulation_common_effect_graph_representations::{EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract};

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use crate::gba_machine::arm7tdmi_effect_block::{GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute, GbaMachineArm7tdmiPreparedMemoryEntryKind};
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
pub(super) struct GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract {
    entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    exit_contract: EffectGraphPreparedExitContract,
    prepared_direct_memory_payload_handle: ArenaHandle,
    direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    op_count: u16,
}

impl GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract {
    pub(super) fn from_entry_source_after_entry_source_guard(
        machine: &GbaMachine,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        let entry_member = entry_source.entry_member();
        if entry_member.is_dummy()
            || entry_member.block_op_offset() != 0
            || entry_member.memory_entry_kind() != GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
            || !runtime_window_lease.has_cycle_budget()
        {
            return None;
        }

        let op_count = entry_member.op_count();
        if op_count == 0 {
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
            entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract::trusted_execution_block_member_after_entry_guard(entry_member, runtime_window_lease),
            memory_effect_layout: entry_member.memory_effect_layout(),
            exit_contract: entry_member.exit_contract(),
            prepared_direct_memory_payload_handle: entry_member.prepared_direct_memory_payload_handle(),
            direct_memory_payload_route: entry_member.direct_memory_payload_route(),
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

    fn trusted_static_exit_for_run(
        &self,
        machine: &GbaMachine,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> Result<(Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>, u16), DolrusError> {
        if prepared_run_step.executed_instruction_count() == u32::from(self.op_count) {
            if self.trusted_static_exit.is_some() {
                return Ok((self.trusted_static_exit, self.op_count));
            }
            let current_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
            return Ok((
                trusted_static_exit_for_direct_memory_current_successor(machine, current_execution_source),
                self.op_count,
            ));
        }
        let current_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
        let Ok(executed_instruction_count) = u16::try_from(prepared_run_step.executed_instruction_count()) else {
            return Ok((None, self.op_count));
        };
        if current_execution_source.instruction_address() != self.entry_source.instruction_address()
            || current_execution_source.execution_mode() != self.entry_source.execution_mode()
        {
            return Ok((
                trusted_static_exit_for_direct_memory_current_successor(machine, current_execution_source),
                executed_instruction_count,
            ));
        }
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

fn trusted_static_exit_for_direct_memory_current_successor(
    machine: &GbaMachine,
    current_execution_source: crate::gba_machine::arm7tdmi_standard_execution_source::GbaMachineArm7tdmiStandardExecutionSource,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit> {
    let instruction_address = current_execution_source.instruction_address();
    let execution_mode = current_execution_source.execution_mode();
    if machine.prepared_static_runtime_is_suppressed_for_execution_address(instruction_address, execution_mode) {
        return None;
    }
    let execution_block_handle = machine.execution_block_handle_for_execution_address(instruction_address, execution_mode);
    let successor_source =
        machine.static_prepared_execution_block_entry_source_for_execution_block_handle(instruction_address, execution_mode, execution_block_handle)?;
    let static_exit_program_counter = instruction_address.wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2));
    Some(GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit::new(static_exit_program_counter, execution_mode).with_successor_source(successor_source))
}

pub(super) fn execute_prepared_static_direct_memory_execution_block_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let Some(prepared_run_step) = machine.execute_prepared_static_direct_memory_entry_run(
        run_contract.entry_contract,
        run_contract.memory_effect_layout,
        run_contract.exit_contract,
        run_contract.prepared_direct_memory_payload_handle,
        run_contract.direct_memory_payload_route,
    )?
    else {
        return Ok(None);
    };
    let (trusted_static_exit, member_op_count) = run_contract.trusted_static_exit_for_run(machine, &prepared_run_step)?;
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    record_prepared_static_execution_block_entry_run_facts(
        machine,
        &mut run_facts,
        run_contract.entry_contract,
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
