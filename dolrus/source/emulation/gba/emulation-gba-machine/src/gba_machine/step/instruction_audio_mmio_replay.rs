use super::*;

pub(super) fn replay_instruction_audio_mmio_timed_step(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    audio_mmio_replay_plan: &GbaMachineInstructionAudioMmioReplayPlan,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    machine.audio_controller = audio_mmio_replay_plan.audio_controller_snapshot().clone();
    machine.invalidate_runtime_audio_deadline();
    let audio_mmio_snapshot_halfword_scratch = machine
        .runtime_scratch
        .instruction_audio_mmio_snapshot_halfwords();
    restore_audio_mmio_snapshot(
        machine.memory_map.io_register_bank_mut()?,
        audio_mmio_replay_plan.audio_mmio_snapshot(),
        audio_mmio_snapshot_halfword_scratch,
    )?;

    step_instruction_audio_mmio_replay_slice(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        audio_mmio_replay_plan,
        0,
        active_cycle_count,
        true,
        step_collection,
    )
}

pub(super) fn continue_instruction_audio_mmio_timed_step(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    audio_mmio_replay_plan: &GbaMachineInstructionAudioMmioReplayPlan,
    starting_cycle_offset: u32,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    step_instruction_audio_mmio_replay_slice(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        audio_mmio_replay_plan,
        starting_cycle_offset,
        active_cycle_count,
        false,
        step_collection,
    )
}

pub(super) fn step_instruction_audio_mmio_replay_slice(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    audio_mmio_replay_plan: &GbaMachineInstructionAudioMmioReplayPlan,
    starting_cycle_offset: u32,
    active_cycle_count: u32,
    apply_events_at_starting_cycle_offset: bool,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    let ending_cycle_offset = starting_cycle_offset
        .checked_add(active_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine audio MMIO replay slice ending cycle offset overflowed"))?;
    let mut elapsed_step_cycles = starting_cycle_offset;
    let mut write_event_index = first_audio_mmio_replay_write_event_index(
        audio_mmio_replay_plan,
        machine.runtime_scratch.instruction_audio_mmio_write_events(),
        starting_cycle_offset,
        apply_events_at_starting_cycle_offset,
    );

    while let Some(write_event) = audio_mmio_replay_plan.write_event(machine.runtime_scratch.instruction_audio_mmio_write_events(), write_event_index) {
        if write_event.cycle_offset() > ending_cycle_offset {
            break;
        }

        let pre_write_cycle_count = write_event
            .cycle_offset()
            .checked_sub(elapsed_step_cycles)
            .ok_or_else(|| DolrusError::new("gba machine audio MMIO replay cycle offset underflowed"))?;
        service_instruction_audio_mmio_replay_runtime_segment(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            pre_write_cycle_count,
            step_collection,
        )?;
        elapsed_step_cycles = write_event.cycle_offset();

        while let Some(grouped_write_event) =
            audio_mmio_replay_plan.write_event(machine.runtime_scratch.instruction_audio_mmio_write_events(), write_event_index)
        {
            if grouped_write_event.cycle_offset() != elapsed_step_cycles {
                break;
            }

            apply_audio_mmio_write_event(machine, grouped_write_event)?;
            write_event_index += 1;
        }
    }

    let post_write_cycle_count = ending_cycle_offset
        .checked_sub(elapsed_step_cycles)
        .ok_or_else(|| DolrusError::new("gba machine audio MMIO replay post-write cycle count underflowed"))?;
    service_instruction_audio_mmio_replay_runtime_segment(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        post_write_cycle_count,
        step_collection,
    )
}

pub(super) fn service_instruction_audio_mmio_replay_runtime_segment(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    if active_cycle_count == 0 {
        return Ok(());
    }

    let mut replay_segment_quiet_window = GbaMachineLocalQuietWindowProof::capped_by_request(active_cycle_count);
    service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        active_cycle_count,
        step_collection,
        Some(&mut replay_segment_quiet_window),
        None,
        Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::AudioMmioReplaySegment),
    )
}

pub(super) fn first_audio_mmio_replay_write_event_index(
    audio_mmio_replay_plan: &GbaMachineInstructionAudioMmioReplayPlan,
    write_event_scratch: &[GbaMachineInstructionAudioMmioWriteEvent],
    starting_cycle_offset: u32,
    apply_events_at_starting_cycle_offset: bool,
) -> usize {
    for write_event_index in 0..audio_mmio_replay_plan.write_event_count() {
        let Some(write_event) = audio_mmio_replay_plan.write_event(write_event_scratch, write_event_index) else {
            break;
        };

        if apply_events_at_starting_cycle_offset {
            if write_event.cycle_offset() >= starting_cycle_offset {
                return write_event_index;
            }
        } else if write_event.cycle_offset() > starting_cycle_offset {
            return write_event_index;
        }
    }

    audio_mmio_replay_plan.write_event_count()
}

pub(super) fn apply_audio_mmio_write_event(
    machine: &mut GbaMachine,
    write_event: GbaMachineInstructionAudioMmioWriteEvent,
) -> Result<(), DolrusError> {
    let register_bank = machine.memory_map.io_register_bank_mut()?;
    let result = match write_event.write_kind() {
        GbaMachineInstructionAudioMmioWriteKind::Byte { register_offset, value } => {
            machine
                .audio_controller
                .write_mmio_byte(register_bank, *register_offset, *value)
        }
        GbaMachineInstructionAudioMmioWriteKind::Halfword { register_offset, value } => {
            machine
                .audio_controller
                .write_mmio_halfword(register_bank, *register_offset, *value)
        }
        GbaMachineInstructionAudioMmioWriteKind::Word { register_offset, value } => {
            machine
                .audio_controller
                .write_mmio_word(register_bank, *register_offset, *value)
        }
    };
    machine.invalidate_runtime_audio_deadline();
    result
}
