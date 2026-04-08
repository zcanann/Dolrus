use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineStepOutcome;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState};

use super::{
    GbaLinkedSession,
    serial_prepared_normal_request_validation::validate_prepared_normal_transfer_request,
    serial_prepared_transfer_ownership::{GbaPreparedTransferOwnershipContext, GbaPreparedTransferOwnershipState, collect_prepared_transfer_ownership_states},
};

impl GbaLinkedSession {
    pub(super) fn validate_prepared_normal_transfer_state(
        &self,
        transfer_mode: GbaSerialMode,
        prepared_serial_port_states: &[GbaSerialPortState],
        machine_step_outcomes: &[GbaMachineStepOutcome],
    ) -> Result<(), DolrusError> {
        let ownership_context = GbaPreparedTransferOwnershipContext::normal(transfer_mode);
        let ownership_states = collect_prepared_transfer_ownership_states(self, prepared_serial_port_states, &ownership_context)?;
        if machine_step_outcomes.len() != ownership_states.len() {
            return Err(DolrusError::new(format!(
                "gba linked session expected {} machine step outcomes while validating prepared {:?} coordination, but found {}",
                ownership_states.len(),
                transfer_mode,
                machine_step_outcomes.len()
            )));
        }

        for (ownership_state, machine_step_outcome) in ownership_states.iter().zip(machine_step_outcomes.iter()) {
            match ownership_state.ownership_state {
                GbaPreparedTransferOwnershipState::Matched {
                    prepared_active_transfer,
                    current_active_transfer,
                } => {
                    validate_prepared_normal_transfer_request(
                        ownership_state.machine_index,
                        transfer_mode,
                        prepared_active_transfer,
                        current_active_transfer,
                        machine_step_outcome,
                    )?;
                }
                GbaPreparedTransferOwnershipState::Cleared => {
                    return Err(ownership_context.cleared_error(ownership_state.machine_index));
                }
                GbaPreparedTransferOwnershipState::UnexpectedlyStarted { current_active_transfer } => {
                    return Err(ownership_context.unexpectedly_started_error(ownership_state.machine_index, current_active_transfer));
                }
                GbaPreparedTransferOwnershipState::Missing => {
                    return Err(ownership_context.missing_error(ownership_state.machine_index));
                }
            }
        }

        Ok(())
    }
}
