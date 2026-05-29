use common_errors::DolrusError;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedExecutionBlockSpanMember;
#[cfg(test)]
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;

#[cfg(test)]
pub(super) fn prepared_static_min_cycle_budget(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> u32 {
    prepared_static_min_cycle_budget_for_span_member(machine, prepared_static_source.entry_member())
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
    let mut min_cycle_budget = prepared_static_base_min_cycle_budget_for_span_member_within_cycle_budget(machine, span_member, cycle_budget)?;

    let direct_memory_first_op_cycle_floor_descriptor = span_member.direct_memory_first_op_cycle_floor();
    if !direct_memory_first_op_cycle_floor_descriptor.has_runtime_floor() {
        return Some(min_cycle_budget);
    }

    let instruction_address = span_member.instruction_address();
    let direct_memory_first_op_cycle_floor = machine
        .prepared_static_direct_memory_first_op_cycle_floor_for_span_member(
            instruction_address,
            span_member.instruction_fetch_timing_plan(),
            direct_memory_first_op_cycle_floor_descriptor,
        )
        .unwrap_or(0);
    min_cycle_budget = min_cycle_budget.max(direct_memory_first_op_cycle_floor);
    if cycle_budget < min_cycle_budget {
        return None;
    }

    Some(min_cycle_budget)
}

pub(super) fn prepared_static_refreshed_min_cycle_budget_for_span_member_within_cycle_budget(
    machine: &mut GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    cycle_budget: u32,
) -> Result<Option<u32>, DolrusError> {
    machine.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
    Ok(prepared_static_min_cycle_budget_for_span_member_within_cycle_budget(
        machine,
        span_member,
        cycle_budget,
    ))
}

pub(super) fn prepared_static_base_min_cycle_budget_for_span_member_within_cycle_budget(
    machine: &GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    cycle_budget: u32,
) -> Option<u32> {
    let static_min_cycle_budget_floor = span_member.static_min_cycle_budget_floor();
    if cycle_budget < static_min_cycle_budget_floor {
        return None;
    }

    let runtime_min_cycle_count =
        machine.prepared_static_runtime_min_cycle_count_for_execution_address(span_member.instruction_address(), span_member.execution_mode());
    let min_cycle_budget = static_min_cycle_budget_floor.max(runtime_min_cycle_count);
    if cycle_budget < min_cycle_budget {
        return None;
    }

    Some(min_cycle_budget)
}
