use common_errors::DolrusError;
use emulation_gba_serial::GbaSerialPortState;

use super::{
    GbaLinkedSession,
    serial_prepared_transfer_ownership::{
        GbaPreparedTransferOwnershipContext, GbaPreparedTransferOwnershipState, validate_prepared_transfer_ownership_state,
        validate_prepared_transfer_state_lengths,
    },
};

impl GbaLinkedSession {
    pub(super) fn validate_prepared_multiplayer_transfer_state(
        &self,
        prepared_serial_port_states: &[GbaSerialPortState],
    ) -> Result<(), DolrusError> {
        let ownership_context = GbaPreparedTransferOwnershipContext::multiplayer();
        let current_serial_port_states = self.collect_serial_port_states()?;
        validate_prepared_transfer_state_lengths(prepared_serial_port_states.len(), current_serial_port_states.len(), &ownership_context)?;

        for (machine_index, (prepared_serial_port_state, current_serial_port_state)) in prepared_serial_port_states
            .iter()
            .zip(current_serial_port_states.iter())
            .enumerate()
        {
            match validate_prepared_transfer_ownership_state(machine_index, prepared_serial_port_state, current_serial_port_state, &ownership_context)? {
                GbaPreparedTransferOwnershipState::Matched {
                    prepared_active_transfer,
                    current_active_transfer,
                } => {
                    if current_active_transfer != prepared_active_transfer {
                        return Err(DolrusError::new(format!(
                            "gba linked session observed machine {machine_index} mutate its prepared Multiplayer transfer from {:?} to {:?} before the session owner coordinated it",
                            prepared_active_transfer, current_active_transfer
                        )));
                    }
                }
                GbaPreparedTransferOwnershipState::Cleared => {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} clear its prepared Multiplayer transfer before the session owner coordinated it"
                    )));
                }
                GbaPreparedTransferOwnershipState::UnexpectedlyStarted { current_active_transfer } => {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} locally start a {:?} transfer before the session owner propagated it",
                        current_active_transfer.mode()
                    )));
                }
                GbaPreparedTransferOwnershipState::Missing => {}
            }
        }

        Ok(())
    }
}
