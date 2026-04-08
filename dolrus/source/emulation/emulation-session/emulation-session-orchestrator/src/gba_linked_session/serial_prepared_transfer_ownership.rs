use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialTransferRequest};

use super::{
    GbaLinkedSession,
    serial_transfer_identity_stability::{GbaSerialTransferStabilityContext, validate_transfer_identity_stability},
};

#[derive(Debug)]
pub(super) struct GbaPreparedTransferOwnershipContext {
    prepared_states_label: String,
    length_validation_phase: &'static str,
    coordination_label: String,
    coordination_state_label: String,
    transfer_timing_label: String,
    owner_progress_verb: &'static str,
    owner_completion_verb: &'static str,
    transfer_title_label: String,
}

impl GbaPreparedTransferOwnershipContext {
    pub(super) fn multiplayer() -> Self {
        Self {
            prepared_states_label: "multiplayer".to_owned(),
            length_validation_phase: "pre-coordination ownership",
            coordination_label: "multiplayer".to_owned(),
            coordination_state_label: "multiplayer".to_owned(),
            transfer_timing_label: "multiplayer".to_owned(),
            owner_progress_verb: "advanced it",
            owner_completion_verb: "coordinated it",
            transfer_title_label: "Multiplayer".to_owned(),
        }
    }

    pub(super) fn normal(transfer_mode: GbaSerialMode) -> Self {
        let transfer_mode_label = format!("{transfer_mode:?}");
        Self {
            prepared_states_label: transfer_mode_label.clone(),
            length_validation_phase: "pre-completion ownership",
            coordination_label: transfer_mode_label.clone(),
            coordination_state_label: transfer_mode_label.clone(),
            transfer_timing_label: transfer_mode_label.clone(),
            owner_progress_verb: "completed it",
            owner_completion_verb: "completed it",
            transfer_title_label: transfer_mode_label,
        }
    }

    fn transfer_stability_context(&self) -> GbaSerialTransferStabilityContext {
        GbaSerialTransferStabilityContext {
            generation_validation_phase: Some(format!("validating prepared {} coordination state", self.coordination_state_label)),
            owner_completion_verb: self.owner_completion_verb,
            timing_validation_phase: Some("validating prepared coordination state".to_owned()),
            transfer_label: format!("prepared {}", self.transfer_title_label),
            transfer_timing_label: self.transfer_timing_label.clone(),
        }
    }

    pub(super) fn cleared_error(
        &self,
        machine_index: usize,
    ) -> DolrusError {
        DolrusError::new(format!(
            "gba linked session observed machine {machine_index} clear its prepared {} transfer before the session owner {}",
            self.transfer_title_label, self.owner_completion_verb
        ))
    }

    pub(super) fn unexpectedly_started_error(
        &self,
        machine_index: usize,
        current_active_transfer: GbaSerialTransferRequest,
    ) -> DolrusError {
        DolrusError::new(format!(
            "gba linked session observed machine {machine_index} locally start a {:?} transfer before the session owner propagated it",
            current_active_transfer.mode()
        ))
    }

    pub(super) fn missing_error(
        &self,
        machine_index: usize,
    ) -> DolrusError {
        DolrusError::new(format!(
            "gba linked session expected machine {machine_index} to expose a prepared {} transfer while validating {}",
            self.transfer_title_label, self.length_validation_phase
        ))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaPreparedTransferOwnershipState {
    Matched {
        prepared_active_transfer: GbaSerialTransferRequest,
        current_active_transfer: GbaSerialTransferRequest,
    },
    Cleared,
    UnexpectedlyStarted {
        current_active_transfer: GbaSerialTransferRequest,
    },
    Missing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaPreparedTransferOwnershipMachineState {
    pub(super) machine_index: usize,
    pub(super) ownership_state: GbaPreparedTransferOwnershipState,
}

pub(super) fn validate_prepared_transfer_state_lengths(
    prepared_serial_port_state_count: usize,
    current_serial_port_state_count: usize,
    context: &GbaPreparedTransferOwnershipContext,
) -> Result<(), DolrusError> {
    if prepared_serial_port_state_count == current_serial_port_state_count {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "gba linked session prepared {prepared_serial_port_state_count} {} serial states but found {current_serial_port_state_count} while validating {}",
        context.prepared_states_label, context.length_validation_phase
    )))
}

pub(super) fn validate_prepared_transfer_ownership_state(
    machine_index: usize,
    prepared_serial_port_state: &GbaSerialPortState,
    current_serial_port_state: &GbaSerialPortState,
    context: &GbaPreparedTransferOwnershipContext,
) -> Result<GbaPreparedTransferOwnershipState, DolrusError> {
    if current_serial_port_state.mode() != prepared_serial_port_state.mode() {
        return Err(DolrusError::new(format!(
            "gba linked session observed machine {machine_index} switch serial mode from {:?} to {:?} after {} coordination was prepared but before the session owner {}",
            prepared_serial_port_state.mode(),
            current_serial_port_state.mode(),
            context.coordination_label,
            context.owner_progress_verb
        )));
    }

    match (prepared_serial_port_state.active_transfer(), current_serial_port_state.active_transfer()) {
        (Some(prepared_active_transfer), Some(current_active_transfer)) => {
            let prepared_transfer_generation = prepared_serial_port_state
                .active_transfer_generation()
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba linked session expected machine {machine_index} to expose a transfer generation while preparing {} coordination state",
                        context.coordination_state_label
                    ))
                })?;
            let prepared_transfer_cycle_count = prepared_serial_port_state
                .configured_transfer_cycle_count()
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba linked session expected machine {machine_index} to expose {} transfer timing while preparing coordination state",
                        context.transfer_timing_label
                    ))
                })?;
            validate_transfer_identity_stability(
                machine_index,
                prepared_transfer_generation,
                current_serial_port_state.active_transfer_generation(),
                prepared_transfer_cycle_count,
                current_serial_port_state.configured_transfer_cycle_count(),
                &context.transfer_stability_context(),
            )?;

            Ok(GbaPreparedTransferOwnershipState::Matched {
                prepared_active_transfer,
                current_active_transfer,
            })
        }
        (Some(_), None) => Ok(GbaPreparedTransferOwnershipState::Cleared),
        (None, Some(current_active_transfer)) => Ok(GbaPreparedTransferOwnershipState::UnexpectedlyStarted { current_active_transfer }),
        (None, None) => Ok(GbaPreparedTransferOwnershipState::Missing),
    }
}

pub(super) fn collect_prepared_transfer_ownership_states(
    session: &GbaLinkedSession,
    prepared_serial_port_states: &[GbaSerialPortState],
    context: &GbaPreparedTransferOwnershipContext,
) -> Result<Vec<GbaPreparedTransferOwnershipMachineState>, DolrusError> {
    let current_serial_port_states = session.collect_serial_port_states()?;
    validate_prepared_transfer_state_lengths(prepared_serial_port_states.len(), current_serial_port_states.len(), context)?;

    prepared_serial_port_states
        .iter()
        .zip(current_serial_port_states.iter())
        .enumerate()
        .map(|(machine_index, (prepared_serial_port_state, current_serial_port_state))| {
            let ownership_state = validate_prepared_transfer_ownership_state(machine_index, prepared_serial_port_state, current_serial_port_state, context)?;
            Ok(GbaPreparedTransferOwnershipMachineState {
                machine_index,
                ownership_state,
            })
        })
        .collect()
}
