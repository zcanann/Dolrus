use super::*;

pub(super) fn record_machine_active_cycles(
    step_outcome: &mut GbaMachineArm7tdmiStepSummary,
    additional_active_cycle_count: u32,
) -> Result<(), DolrusError> {
    step_outcome.machine_active_cycle_count = step_outcome
        .machine_active_cycle_count
        .checked_add(additional_active_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI active cycle count overflowed during machine stepping"))?;

    Ok(())
}

pub(super) fn consume_machine_active_cycles(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineArm7tdmiStepSummary,
    additional_active_cycle_count: u32,
) -> Result<(), DolrusError> {
    record_machine_active_cycles(step_outcome, additional_active_cycle_count)?;
    advance_machine_elapsed_cycles(machine, additional_active_cycle_count)?;
    consume_arm7tdmi_irq_entry_delay_cycles(machine, additional_active_cycle_count);

    Ok(())
}

pub(super) fn elapsed_active_cycle_count_through_event(
    active_cycle_count_before_chunk: u32,
    chunk_active_cycle_count: u32,
    remaining_active_cycle_count_after_event: u32,
    overflow_message: &str,
) -> Result<u32, DolrusError> {
    let elapsed_active_cycle_count_within_chunk = chunk_active_cycle_count
        .checked_sub(remaining_active_cycle_count_after_event)
        .ok_or_else(|| DolrusError::new("gba machine event cycle count underflowed within a runtime chunk"))?;
    active_cycle_count_before_chunk
        .checked_add(elapsed_active_cycle_count_within_chunk)
        .ok_or_else(|| DolrusError::new(overflow_message))
}

pub(super) fn advance_machine_elapsed_cycles(
    machine: &mut GbaMachine,
    elapsed_cycles: u32,
) -> Result<(), DolrusError> {
    if machine.memory_map.advance_cartridge_cycles(elapsed_cycles)? {
        machine.clear_machine_owned_game_pak_runtime_fetch_state_preserving_static_imports();
    }

    Ok(())
}

pub(super) fn flush_runtime_safe_active_block_tail_active_cycles(
    machine: &mut GbaMachine,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    batched_active_cycle_count: &mut u32,
) -> Result<(), DolrusError> {
    if *batched_active_cycle_count == 0 {
        return Ok(());
    }

    consume_machine_active_cycles(machine, arm7tdmi_step_summary, *batched_active_cycle_count)?;
    #[cfg(test)]
    {
        machine.arm7tdmi_runtime_safe_active_block_active_cycle_flush_count = machine
            .arm7tdmi_runtime_safe_active_block_active_cycle_flush_count
            .saturating_add(1);
    }
    *batched_active_cycle_count = 0;
    Ok(())
}

pub(super) fn record_low_power_or_idle_machine_cycles(
    step_outcome: &mut GbaMachineArm7tdmiStepSummary,
    machine: &GbaMachine,
    remaining_available_cycles: u32,
) -> Result<(), DolrusError> {
    let active_cycle_count = active_cycle_count_for_low_power_or_idle_machine(machine, remaining_available_cycles);

    record_machine_active_cycles(step_outcome, active_cycle_count)
}

pub(super) fn active_cycle_count_for_low_power_or_idle_machine(
    machine: &GbaMachine,
    remaining_available_cycles: u32,
) -> u32 {
    match machine.arm7tdmi_low_power_state {
        Some(GbaMachineArm7tdmiLowPowerState::Stop) => 0,
        Some(GbaMachineArm7tdmiLowPowerState::Halt) | None => remaining_available_cycles,
    }
}

pub(super) fn consume_cycles_until_irq_entry_deadline_if_due(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    available_cycles: &mut u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    let Some(remaining_irq_entry_delay_cycle_count) = irq_entry_delay_cycles_until_next_runtime_boundary(machine)? else {
        return Ok(());
    };
    if remaining_irq_entry_delay_cycle_count == 0 || remaining_irq_entry_delay_cycle_count > *available_cycles {
        return Ok(());
    }

    consume_machine_active_cycles(machine, arm7tdmi_step_summary, remaining_irq_entry_delay_cycle_count)?;
    let mut irq_entry_deadline_quiet_window = GbaMachineLocalQuietWindowProof::stopped_by_boundary(GbaMachineRuntimeBoundary::new(
        remaining_irq_entry_delay_cycle_count,
        GbaMachineRuntimeBoundaryReason::IrqEntryDeadline,
    ));
    service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        remaining_irq_entry_delay_cycle_count,
        step_collection,
        Some(&mut irq_entry_deadline_quiet_window),
        None,
        Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::IrqEntryDeadline),
    )?;
    *available_cycles -= remaining_irq_entry_delay_cycle_count;
    Ok(())
}
