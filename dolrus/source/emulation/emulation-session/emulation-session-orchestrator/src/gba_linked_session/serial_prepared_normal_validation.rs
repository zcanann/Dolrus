use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineStepOutcome;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState};

use super::{
    GbaLinkedSession,
    serial_prepared_normal_request_validation::validate_prepared_normal_transfer_request,
    serial_prepared_transfer_ownership::{
        GbaPreparedTransferOwnershipContext, GbaPreparedTransferOwnershipState, validate_prepared_transfer_ownership_state,
        validate_prepared_transfer_state_lengths,
    },
};

impl GbaLinkedSession {
    pub(super) fn validate_prepared_normal_transfer_state(
        &self,
        transfer_mode: GbaSerialMode,
        prepared_serial_port_states: &[GbaSerialPortState],
        machine_step_outcomes: &[GbaMachineStepOutcome],
    ) -> Result<(), DolrusError> {
        let ownership_context = GbaPreparedTransferOwnershipContext::normal(transfer_mode);
        let current_serial_port_states = self.collect_serial_port_states()?;
        validate_prepared_transfer_state_lengths(prepared_serial_port_states.len(), current_serial_port_states.len(), &ownership_context)?;
        if machine_step_outcomes.len() != current_serial_port_states.len() {
            return Err(DolrusError::new(format!(
                "gba linked session expected {} machine step outcomes while validating prepared {:?} coordination, but found {}",
                current_serial_port_states.len(),
                transfer_mode,
                machine_step_outcomes.len()
            )));
        }

        for (machine_index, ((prepared_serial_port_state, current_serial_port_state), machine_step_outcome)) in prepared_serial_port_states
            .iter()
            .zip(current_serial_port_states.iter())
            .zip(machine_step_outcomes.iter())
            .enumerate()
        {
            match validate_prepared_transfer_ownership_state(machine_index, prepared_serial_port_state, current_serial_port_state, &ownership_context)? {
                GbaPreparedTransferOwnershipState::Matched {
                    prepared_active_transfer,
                    current_active_transfer,
                } => {
                    validate_prepared_normal_transfer_request(
                        machine_index,
                        transfer_mode,
                        prepared_active_transfer,
                        current_active_transfer,
                        machine_step_outcome,
                    )?;
                }
                GbaPreparedTransferOwnershipState::Cleared => {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} clear its prepared {:?} transfer before the session owner completed it",
                        transfer_mode
                    )));
                }
                GbaPreparedTransferOwnershipState::UnexpectedlyStarted { current_active_transfer } => {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} locally start a {:?} transfer before the session owner propagated it",
                        current_active_transfer.mode()
                    )));
                }
                GbaPreparedTransferOwnershipState::Missing => {
                    return Err(DolrusError::new(format!(
                        "gba linked session expected machine {machine_index} to expose a prepared {:?} transfer while validating pre-completion ownership",
                        transfer_mode
                    )));
                }
            }
        }

        Ok(())
    }
}
