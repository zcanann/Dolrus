use common_errors::DolrusError;
use emulation_gba_serial::GbaSerialTransferRequest;

#[derive(Debug)]
pub(super) struct GbaSerialTransferRequestStabilityContext {
    pub(super) owner_completion_verb: &'static str,
    pub(super) transfer_label: String,
}

pub(super) fn validate_transfer_request_stability(
    machine_index: usize,
    expected_transfer_request: GbaSerialTransferRequest,
    current_transfer_request: GbaSerialTransferRequest,
    context: &GbaSerialTransferRequestStabilityContext,
) -> Result<(), DolrusError> {
    if current_transfer_request == expected_transfer_request {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "gba linked session observed machine {machine_index} mutate its {} transfer from {:?} to {:?} before the session owner {}",
        context.transfer_label, expected_transfer_request, current_transfer_request, context.owner_completion_verb
    )))
}
