use common_errors::DolrusError;
use emulation_gba_serial::GbaSerialPortState;

use super::{
    GbaLinkedSession,
    serial_prepared_transfer_ownership::{GbaPreparedTransferOwnershipContext, GbaPreparedTransferOwnershipState, collect_prepared_transfer_ownership_states},
    serial_transfer_request_stability::{GbaSerialTransferRequestStabilityContext, validate_transfer_request_stability},
};

impl GbaLinkedSession {
    pub(super) fn validate_prepared_multiplayer_transfer_state(
        &self,
        prepared_serial_port_states: &[GbaSerialPortState],
    ) -> Result<(), DolrusError> {
        let ownership_context = GbaPreparedTransferOwnershipContext::multiplayer();
        let ownership_states = collect_prepared_transfer_ownership_states(self, prepared_serial_port_states, &ownership_context)?;
        let request_stability_context = GbaSerialTransferRequestStabilityContext {
            owner_completion_verb: "coordinated it",
            transfer_label: "prepared Multiplayer".to_owned(),
        };

        for ownership_state in &ownership_states {
            match ownership_state.ownership_state {
                GbaPreparedTransferOwnershipState::Matched {
                    prepared_active_transfer,
                    current_active_transfer,
                } => {
                    validate_transfer_request_stability(
                        ownership_state.machine_index,
                        prepared_active_transfer,
                        current_active_transfer,
                        &request_stability_context,
                    )?;
                }
                GbaPreparedTransferOwnershipState::Cleared => {
                    return Err(ownership_context.cleared_error(ownership_state.machine_index));
                }
                GbaPreparedTransferOwnershipState::UnexpectedlyStarted { current_active_transfer } => {
                    return Err(ownership_context.unexpectedly_started_error(ownership_state.machine_index, current_active_transfer));
                }
                GbaPreparedTransferOwnershipState::Missing => {}
            }
        }

        Ok(())
    }
}
