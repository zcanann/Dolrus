use common_errors::DolrusError;

#[derive(Debug)]
pub(super) struct GbaSerialTransferStabilityContext {
    pub(super) generation_validation_phase: Option<String>,
    pub(super) owner_completion_verb: &'static str,
    pub(super) timing_validation_phase: Option<String>,
    pub(super) transfer_label: String,
    pub(super) transfer_timing_label: String,
}

pub(super) fn validate_transfer_generation_stability(
    machine_index: usize,
    expected_transfer_generation: u64,
    current_transfer_generation: Option<u64>,
    context: &GbaSerialTransferStabilityContext,
) -> Result<(), DolrusError> {
    let current_transfer_generation = match current_transfer_generation {
        Some(current_transfer_generation) => current_transfer_generation,
        None => {
            if let Some(generation_validation_phase) = context.generation_validation_phase.as_deref() {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose a transfer generation while {generation_validation_phase}"
                )));
            }

            return Err(DolrusError::new(format!(
                "gba linked session observed machine {machine_index} locally restart its {} transfer before the session owner {}",
                context.transfer_label, context.owner_completion_verb
            )));
        }
    };
    if current_transfer_generation != expected_transfer_generation {
        return Err(DolrusError::new(format!(
            "gba linked session observed machine {machine_index} locally restart its {} transfer before the session owner {}",
            context.transfer_label, context.owner_completion_verb
        )));
    }

    Ok(())
}

pub(super) fn validate_transfer_timing_stability(
    machine_index: usize,
    expected_transfer_cycle_count: u32,
    current_transfer_cycle_count: Option<u32>,
    context: &GbaSerialTransferStabilityContext,
) -> Result<(), DolrusError> {
    let current_transfer_cycle_count = match current_transfer_cycle_count {
        Some(current_transfer_cycle_count) => current_transfer_cycle_count,
        None => {
            let timing_validation_phase = context
                .timing_validation_phase
                .as_deref()
                .unwrap_or("validating transfer stability");
            return Err(DolrusError::new(format!(
                "gba linked session expected machine {machine_index} to expose {} transfer timing while {timing_validation_phase}",
                context.transfer_timing_label
            )));
        }
    };
    if current_transfer_cycle_count != expected_transfer_cycle_count {
        return Err(DolrusError::new(format!(
            "gba linked session observed machine {machine_index} mutate its {} transfer cycle count from {expected_transfer_cycle_count} to {current_transfer_cycle_count} before the session owner {}",
            context.transfer_label, context.owner_completion_verb
        )));
    }

    Ok(())
}

pub(super) fn validate_transfer_identity_stability(
    machine_index: usize,
    expected_transfer_generation: u64,
    current_transfer_generation: Option<u64>,
    expected_transfer_cycle_count: u32,
    current_transfer_cycle_count: Option<u32>,
    context: &GbaSerialTransferStabilityContext,
) -> Result<(), DolrusError> {
    validate_transfer_generation_stability(machine_index, expected_transfer_generation, current_transfer_generation, context)?;
    validate_transfer_timing_stability(machine_index, expected_transfer_cycle_count, current_transfer_cycle_count, context)
}
