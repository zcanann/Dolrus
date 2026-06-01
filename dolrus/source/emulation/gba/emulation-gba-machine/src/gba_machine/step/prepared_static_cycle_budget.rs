use common_errors::DolrusError;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::{GbaMachineArm7tdmiPreparedExecutionBlockSpanMember, GbaMachineArm7tdmiPreparedMemoryEntryKind};
use crate::gba_machine::arm7tdmi_prepared_direct_memory_backend::{
    prepared_static_thumb_direct_memory_poll_loop_entry_is_supported, prepared_static_thumb_direct_memory_poll_loop_min_cycle_budget,
};
#[cfg(test)]
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;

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
    prepared_static_min_cycle_budget_for_span_member_with_poll_loop_floor(
        machine,
        span_member,
        cycle_budget,
        prepared_static_direct_memory_poll_loop_min_cycle_budget_for_span_member(machine, span_member),
    )
}

pub(super) fn prepared_static_min_cycle_budget_for_known_poll_loop_span_member_within_cycle_budget(
    machine: &GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    cycle_budget: u32,
) -> Option<u32> {
    prepared_static_min_cycle_budget_for_span_member_with_poll_loop_floor(
        machine,
        span_member,
        cycle_budget,
        prepared_static_thumb_direct_memory_poll_loop_min_cycle_budget(),
    )
}

fn prepared_static_min_cycle_budget_for_span_member_with_poll_loop_floor(
    machine: &GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    cycle_budget: u32,
    poll_loop_min_cycle_budget: u32,
) -> Option<u32> {
    let mut min_cycle_budget = prepared_static_base_min_cycle_budget_for_span_member_within_cycle_budget(machine, span_member, cycle_budget)?;

    let direct_memory_first_op_cycle_floor_descriptor = span_member.direct_memory_first_op_cycle_floor();
    if direct_memory_first_op_cycle_floor_descriptor.has_runtime_floor() {
        let instruction_address = span_member.instruction_address();
        let direct_memory_first_op_cycle_floor = machine
            .prepared_static_direct_memory_first_op_cycle_floor_for_span_member(
                instruction_address,
                span_member.instruction_fetch_timing_plan(),
                direct_memory_first_op_cycle_floor_descriptor,
            )
            .unwrap_or(0);
        min_cycle_budget = min_cycle_budget.max(direct_memory_first_op_cycle_floor);
    }

    min_cycle_budget = min_cycle_budget.max(poll_loop_min_cycle_budget);
    if cycle_budget < min_cycle_budget {
        return None;
    }

    Some(min_cycle_budget)
}

fn prepared_static_direct_memory_poll_loop_min_cycle_budget_for_span_member(
    machine: &GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
) -> u32 {
    if span_member.memory_entry_kind() != GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory {
        return 0;
    }

    let direct_memory_payload = machine.prepared_direct_memory_effect_payload_for_payload_handle(span_member.prepared_direct_memory_payload_handle());
    let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::trusted_execution_block_member_after_entry_guard_with_cycle_budget(span_member, 1);
    if prepared_static_thumb_direct_memory_poll_loop_entry_is_supported(
        entry_contract,
        span_member.memory_effect_layout(),
        direct_memory_payload,
        span_member.exit_contract(),
    ) {
        return prepared_static_thumb_direct_memory_poll_loop_min_cycle_budget();
    }
    0
}

pub(super) fn prepared_static_refreshed_min_cycle_budget_for_span_member_within_cycle_budget(
    machine: &mut GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    cycle_budget: u32,
) -> Result<Option<u32>, DolrusError> {
    if prepared_static_min_cycle_budget_requires_timing_surface_refresh(span_member) {
        machine.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
    }
    Ok(prepared_static_min_cycle_budget_for_span_member_within_cycle_budget(
        machine,
        span_member,
        cycle_budget,
    ))
}

pub(super) fn prepared_static_refreshed_min_cycle_budget_for_known_poll_loop_span_member_within_cycle_budget(
    machine: &mut GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    cycle_budget: u32,
) -> Result<Option<u32>, DolrusError> {
    if prepared_static_min_cycle_budget_requires_timing_surface_refresh(span_member) {
        machine.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
    }
    Ok(prepared_static_min_cycle_budget_for_known_poll_loop_span_member_within_cycle_budget(
        machine,
        span_member,
        cycle_budget,
    ))
}

pub(super) fn prepared_static_min_cycle_budget_needs_refreshed_check(span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember) -> bool {
    span_member.memory_entry_kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
        || prepared_static_min_cycle_budget_requires_timing_surface_refresh(span_member)
}

fn prepared_static_min_cycle_budget_requires_timing_surface_refresh(span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember) -> bool {
    span_member
        .direct_memory_first_op_cycle_floor()
        .has_runtime_floor()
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
