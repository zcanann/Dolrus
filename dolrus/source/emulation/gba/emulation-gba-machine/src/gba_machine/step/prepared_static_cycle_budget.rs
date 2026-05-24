use common_types::ArenaHandle;
#[cfg(test)]
use emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout;

use crate::gba_machine::GbaMachine;
#[cfg(test)]
use crate::gba_machine::arm7tdmi_effect_block::GBA_ARM7TDMI_PREPARED_STATIC_DYNAMIC_EXIT_MIN_CYCLE_BUDGET;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedExecutionBlockSpanMember;
#[cfg(test)]
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedMemoryEffectPayload;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;

#[cfg(test)]
pub(super) fn prepared_static_min_cycle_budget(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> u32 {
    let execution_block_handle = prepared_static_source.execution_block_handle();
    let runtime_min_cycle_count = machine.prepared_static_runtime_min_cycle_count_for_source(prepared_static_source);
    let execution_block = machine.execution_block_for_execution_block_handle(execution_block_handle);
    let prepared_memory_entry = execution_block.prepared_memory_entry();
    let exit_contract = execution_block.prepared_static_entry_exit_contract();
    let remaining_op_count = prepared_memory_entry.op_count();
    let min_cycle_budget = if remaining_op_count == 0 {
        u32::from(execution_block.prepared_static_entry_op_count()).max(runtime_min_cycle_count)
    } else {
        let memory_entry_kind = prepared_memory_entry.kind();
        let payload = prepared_static_memory_payload_for_execution_block(machine, execution_block_handle);
        let layout = payload.memory_effect_layout();
        let memory_cycle_floor = if payload.kind() == memory_entry_kind && layout.is_known() {
            prepared_static_memory_layout_cycle_floor(layout)
        } else {
            0
        };
        let direct_memory_first_op_cycle_floor = machine
            .prepared_static_direct_memory_first_op_cycle_floor_for_source(prepared_static_source, memory_entry_kind, payload)
            .unwrap_or(0);
        u32::from(remaining_op_count)
            .saturating_add(memory_cycle_floor)
            .max(direct_memory_first_op_cycle_floor)
            .max(runtime_min_cycle_count)
    };

    prepared_static_min_cycle_budget_with_exit_contract(min_cycle_budget, exit_contract)
}

pub(super) fn prepared_static_min_cycle_budget_for_span_member(
    machine: &GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
) -> u32 {
    let prepared_static_source = GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new(
        span_member.instruction_address(),
        span_member.execution_mode(),
        span_member.execution_block_handle(),
        span_member.op_count(),
    );
    let runtime_min_cycle_count = machine.prepared_static_runtime_min_cycle_count_for_source(prepared_static_source);
    let memory_entry_kind = span_member.memory_entry_kind();
    let static_min_cycle_budget_floor = span_member.static_min_cycle_budget_floor();
    if memory_entry_kind.is_noop() {
        return static_min_cycle_budget_floor.max(runtime_min_cycle_count);
    }

    let layout = span_member.memory_effect_layout();
    let direct_memory_first_op_cycle_floor = machine
        .prepared_static_direct_memory_first_op_cycle_floor_for_span_member(
            prepared_static_source,
            memory_entry_kind,
            layout,
            span_member.prepared_direct_memory_payload_handle(),
        )
        .unwrap_or(0);
    let min_cycle_budget = static_min_cycle_budget_floor
        .max(direct_memory_first_op_cycle_floor)
        .max(runtime_min_cycle_count);
    min_cycle_budget
}

pub(super) fn prepared_static_span_member_fits_cycle_budget(
    machine: &GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    cycle_budget: u32,
) -> bool {
    let static_min_cycle_budget_floor = span_member.static_min_cycle_budget_floor();
    if cycle_budget < static_min_cycle_budget_floor {
        return false;
    }

    let prepared_static_source = GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new(
        span_member.instruction_address(),
        span_member.execution_mode(),
        span_member.execution_block_handle(),
        span_member.op_count(),
    );
    let runtime_min_cycle_count = machine.prepared_static_runtime_min_cycle_count_for_source(prepared_static_source);
    if cycle_budget < runtime_min_cycle_count {
        return false;
    }

    let memory_entry_kind = span_member.memory_entry_kind();
    if memory_entry_kind.is_noop() {
        return true;
    }

    let Some(direct_memory_first_op_cycle_floor) = machine.prepared_static_direct_memory_first_op_cycle_floor_for_span_member(
        prepared_static_source,
        memory_entry_kind,
        span_member.memory_effect_layout(),
        span_member.prepared_direct_memory_payload_handle(),
    ) else {
        return true;
    };

    cycle_budget >= direct_memory_first_op_cycle_floor
}

pub(super) fn prepared_static_entry_op_count_for_execution_block_handle(
    machine: &GbaMachine,
    execution_block_handle: ArenaHandle,
) -> u16 {
    machine
        .execution_block_for_execution_block_handle(execution_block_handle)
        .prepared_static_entry_op_count()
}

#[cfg(test)]
fn prepared_static_memory_payload_for_execution_block(
    machine: &GbaMachine,
    execution_block_handle: ArenaHandle,
) -> GbaMachineArm7tdmiPreparedMemoryEffectPayload {
    let execution_block = machine.execution_block_for_execution_block_handle(execution_block_handle);
    machine.prepared_memory_effect_payload_for_payload_handle(execution_block.prepared_memory_payload_handle())
}

#[cfg(test)]
fn prepared_static_memory_layout_cycle_floor(layout: EffectGraphMemoryEffectLayout) -> u32 {
    if !layout.is_block_effect() && layout.is_read_effect() && layout.is_write_effect() {
        layout.transfer_count().saturating_mul(8)
    } else if layout.is_block_effect() || layout.is_read_effect() || layout.is_write_effect() {
        layout.transfer_count()
    } else {
        0
    }
}

#[cfg(test)]
fn prepared_static_min_cycle_budget_with_exit_contract(
    min_cycle_budget: u32,
    exit_contract: emulation_common_effect_graph_representations::EffectGraphPreparedExitContract,
) -> u32 {
    if exit_contract.has_dynamic_exit() {
        min_cycle_budget.max(GBA_ARM7TDMI_PREPARED_STATIC_DYNAMIC_EXIT_MIN_CYCLE_BUDGET)
    } else {
        min_cycle_budget
    }
}
