use super::*;

pub(super) fn service_instruction_runtime_boundaries(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    instruction_step: &GbaMachineArm7tdmiInstructionStep,
    decoded_handler_kind: Option<DecodedHandlerKind>,
    thumb_load_store_runtime_flush_diagnostic: Option<GbaMachineArm7tdmiThumbLoadStoreRuntimeFlushDiagnostic>,
    active_cycle_count: u32,
    post_instruction_dma_service_summary: Option<GbaMachineDmaServiceSummary>,
    step_collection: GbaMachineStepCollection,
    proven_quiet_window: Option<&mut GbaMachineLocalQuietWindowProof>,
) -> Result<(), DolrusError> {
    if active_cycle_count == 0 {
        return Ok(());
    }
    let Some(audio_mmio_replay_plan) = instruction_step.audio_mmio_replay_plan() else {
        if post_instruction_dma_service_summary.is_some_and(|post_instruction_dma_service_summary| !post_instruction_dma_service_summary.matches_idle_summary())
        {
            let had_proven_quiet_window = proven_quiet_window.is_some();
            if let Some(proven_quiet_window) = proven_quiet_window {
                *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
            }
            machine
                .arm7tdmi_performance_counters
                .record_generic_runtime_flush_after_post_instruction_dma(had_proven_quiet_window);
            if had_proven_quiet_window {
                record_generic_runtime_flush_after_post_instruction_dma_diagnostics(machine, thumb_load_store_runtime_flush_diagnostic);
            } else {
                record_generic_runtime_flush_without_proof_diagnostics(
                    machine,
                    decoded_handler_kind,
                    instruction_step.instruction_address(),
                    thumb_load_store_runtime_flush_diagnostic,
                );
            }
            return service_runtime_step_cycles(
                machine,
                step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                active_cycle_count,
                step_collection,
            );
        }
        if proven_quiet_window.is_none() {
            record_generic_runtime_flush_without_proof_diagnostics(
                machine,
                decoded_handler_kind,
                instruction_step.instruction_address(),
                thumb_load_store_runtime_flush_diagnostic,
            );
        }
        return service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            active_cycle_count,
            step_collection,
            proven_quiet_window,
            decoded_handler_kind,
            Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::InstructionRuntime),
        );
    };
    if post_instruction_dma_service_summary
        .is_some_and(|post_instruction_dma_service_summary| !post_instruction_dma_service_summary.audio_mmio_timed_replay_safe())
        || !audio_mmio_replay_plan.replay_is_safe()
    {
        if let Some(proven_quiet_window) = proven_quiet_window {
            *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
        }
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_audio_replay_unsafe();
        record_generic_runtime_flush_without_proof_diagnostics(
            machine,
            decoded_handler_kind,
            instruction_step.instruction_address(),
            thumb_load_store_runtime_flush_diagnostic,
        );
        return service_runtime_step_cycles(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            active_cycle_count,
            step_collection,
        );
    }
    if let Some(proven_quiet_window) = proven_quiet_window {
        *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
    }

    replay_instruction_audio_mmio_timed_step(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        audio_mmio_replay_plan,
        active_cycle_count,
        step_collection,
    )?;
    if active_cycle_count == instruction_step.cycle_count() {
        return Ok(());
    }
    if machine.arm7tdmi_audio_mmio_replay_overrun.is_some() {
        return Err(DolrusError::new(
            "gba machine attempted to stage a second audio MMIO replay overrun before the prior replay overrun was consumed",
        ));
    }

    machine.arm7tdmi_audio_mmio_replay_overrun = Some(GbaMachinePendingInstructionAudioMmioReplay::new(
        audio_mmio_replay_plan.clone(),
        instruction_step.cycle_count(),
        active_cycle_count,
    )?);
    machine.invalidate_runtime_audio_mmio_replay_deadline();
    Ok(())
}

pub(super) fn service_prepared_run_audio_mmio_replay_runtime_boundaries(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    audio_mmio_replay_step: &GbaMachineArm7tdmiRunAudioMmioReplayStep,
    active_cycle_count: u32,
    post_instruction_dma_service_summary: Option<GbaMachineDmaServiceSummary>,
    step_collection: GbaMachineStepCollection,
    mut proven_quiet_window: Option<&mut GbaMachineLocalQuietWindowProof>,
) -> Result<(), DolrusError> {
    if active_cycle_count == 0 {
        return Ok(());
    }
    let replay_instruction_end_cycle_count = audio_mmio_replay_step
        .preceding_cycle_count()
        .checked_add(audio_mmio_replay_step.instruction_cycle_count())
        .ok_or_else(|| DolrusError::new("gba machine prepared audio MMIO replay cycle count overflowed"))?;
    if replay_instruction_end_cycle_count > active_cycle_count {
        return Err(DolrusError::new(
            "gba machine prepared audio MMIO replay exceeded the prepared run runtime boundary",
        ));
    }
    let trailing_cycle_count = active_cycle_count - replay_instruction_end_cycle_count;

    if post_instruction_dma_service_summary
        .is_some_and(|post_instruction_dma_service_summary| !post_instruction_dma_service_summary.audio_mmio_timed_replay_safe())
        || !audio_mmio_replay_step.replay_plan().replay_is_safe()
    {
        if let Some(proven_quiet_window) = proven_quiet_window {
            *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
        }
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_audio_replay_unsafe();
        return service_runtime_step_cycles(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            active_cycle_count,
            step_collection,
        );
    }

    let preceding_cycle_count = audio_mmio_replay_step.preceding_cycle_count();
    if preceding_cycle_count != 0 {
        service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            preceding_cycle_count,
            step_collection,
            proven_quiet_window.as_deref_mut(),
            None,
            Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::BatchedInstructionRuntime),
        )?;
    }
    if let Some(proven_quiet_window) = proven_quiet_window {
        *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
    }

    replay_instruction_audio_mmio_timed_step(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        audio_mmio_replay_step.replay_plan(),
        audio_mmio_replay_step.instruction_cycle_count(),
        step_collection,
    )?;
    service_runtime_step_cycles(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        trailing_cycle_count,
        step_collection,
    )
}

#[cfg(test)]
pub(super) fn instruction_audio_mmio_replay_is_allowed(
    instruction_step: &GbaMachineArm7tdmiInstructionStep,
    post_instruction_dma_service_summary: GbaMachineDmaServiceSummary,
) -> bool {
    post_instruction_dma_service_summary.audio_mmio_timed_replay_safe()
        && instruction_step
            .audio_mmio_replay_plan()
            .is_some_and(GbaMachineInstructionAudioMmioReplayPlan::replay_is_safe)
}
