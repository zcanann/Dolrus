#[cfg(test)]
use common_types::ArenaHandle;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedExecutionBlockSpanMember;
#[cfg(test)]
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;

#[cfg(test)]
pub(super) fn prepared_static_min_cycle_budget(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> u32 {
    let execution_block_handle = if prepared_static_source.execution_block_handle().is_dummy() {
        machine.execution_block_handle_for_execution_address(prepared_static_source.instruction_address(), prepared_static_source.execution_mode())
    } else {
        prepared_static_source.execution_block_handle()
    };
    let span_head = machine.static_prepared_execution_block_span_head_for_execution_block_handle(
        prepared_static_source.instruction_address(),
        prepared_static_source.execution_mode(),
        execution_block_handle,
    );
    prepared_static_min_cycle_budget_for_span_member(machine, span_head.member())
}

#[cfg(test)]
pub(super) fn prepared_static_min_cycle_budget_for_span_member(
    machine: &GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
) -> u32 {
    prepared_static_min_cycle_budget_for_span_member_within_cycle_budget(machine, span_member, u32::MAX).unwrap_or(u32::MAX)
}

pub(super) fn prepared_static_min_cycle_budget_for_span_member_within_cycle_budget(
    machine: &GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    cycle_budget: u32,
) -> Option<u32> {
    let instruction_address = span_member.instruction_address();
    let execution_mode = span_member.execution_mode();
    let static_min_cycle_budget_floor = span_member.static_min_cycle_budget_floor();
    if cycle_budget < static_min_cycle_budget_floor {
        return None;
    }

    let runtime_min_cycle_count = machine.prepared_static_runtime_min_cycle_count_for_execution_address(instruction_address, execution_mode);
    let mut min_cycle_budget = static_min_cycle_budget_floor.max(runtime_min_cycle_count);
    if cycle_budget < min_cycle_budget {
        return None;
    }

    let direct_memory_first_op_cycle_floor_descriptor = span_member.direct_memory_first_op_cycle_floor();
    if !direct_memory_first_op_cycle_floor_descriptor.has_runtime_floor() {
        return Some(min_cycle_budget);
    }

    let direct_memory_first_op_cycle_floor = machine
        .prepared_static_direct_memory_first_op_cycle_floor_for_span_member(instruction_address, execution_mode, direct_memory_first_op_cycle_floor_descriptor)
        .unwrap_or(0);
    min_cycle_budget = min_cycle_budget.max(direct_memory_first_op_cycle_floor);
    if cycle_budget < min_cycle_budget {
        return None;
    }

    Some(min_cycle_budget)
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

    let instruction_address = span_member.instruction_address();
    let execution_mode = span_member.execution_mode();
    let runtime_min_cycle_count = machine.prepared_static_runtime_min_cycle_count_for_execution_address(instruction_address, execution_mode);
    if cycle_budget < runtime_min_cycle_count {
        return false;
    }

    let direct_memory_first_op_cycle_floor_descriptor = span_member.direct_memory_first_op_cycle_floor();
    if !direct_memory_first_op_cycle_floor_descriptor.has_runtime_floor() {
        return true;
    }

    let Some(direct_memory_first_op_cycle_floor) = machine.prepared_static_direct_memory_first_op_cycle_floor_for_span_member(
        instruction_address,
        execution_mode,
        direct_memory_first_op_cycle_floor_descriptor,
    ) else {
        return true;
    };

    cycle_budget >= direct_memory_first_op_cycle_floor
}

#[cfg(test)]
pub(super) fn prepared_static_entry_op_count_for_execution_block_handle(
    machine: &GbaMachine,
    execution_block_handle: ArenaHandle,
) -> u16 {
    machine
        .execution_block_for_execution_block_handle(execution_block_handle)
        .prepared_static_entry_op_count()
}
