use common_errors::DolrusError;

#[derive(Debug)]
pub(super) struct GbaSerialMultiplayerReadyStabilityContext {
    pub(super) owner_completion_verb: &'static str,
    pub(super) ready_state_label: String,
}

pub(super) fn validate_multiplayer_ready_stability(
    machine_index: usize,
    expected_multiplayer_ready: bool,
    current_multiplayer_ready: bool,
    context: &GbaSerialMultiplayerReadyStabilityContext,
) -> Result<(), DolrusError> {
    if current_multiplayer_ready == expected_multiplayer_ready {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "gba linked session observed machine {machine_index} mutate its {} ready state from {expected_multiplayer_ready} to {current_multiplayer_ready} before the session owner {}",
        context.ready_state_label, context.owner_completion_verb
    )))
}
