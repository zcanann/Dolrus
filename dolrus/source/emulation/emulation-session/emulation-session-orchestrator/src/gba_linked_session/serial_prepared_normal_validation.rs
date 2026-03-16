use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineStepOutcome;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialTransferRequest};

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub(super) fn validate_prepared_normal_transfer_state(
        &self,
        transfer_mode: GbaSerialMode,
        prepared_serial_port_states: &[GbaSerialPortState],
        machine_step_outcomes: &[GbaMachineStepOutcome],
    ) -> Result<(), DolrusError> {
        let current_serial_port_states = self.collect_serial_port_states()?;
        if prepared_serial_port_states.len() != current_serial_port_states.len() {
            return Err(DolrusError::new(format!(
                "gba linked session prepared {} {:?} serial states but found {} while validating pre-completion ownership",
                prepared_serial_port_states.len(),
                transfer_mode,
                current_serial_port_states.len()
            )));
        }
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
            if current_serial_port_state.mode() != prepared_serial_port_state.mode() {
                return Err(DolrusError::new(format!(
                    "gba linked session observed machine {machine_index} switch serial mode from {:?} to {:?} after {:?} coordination was prepared but before the session owner completed it",
                    prepared_serial_port_state.mode(),
                    current_serial_port_state.mode(),
                    transfer_mode
                )));
            }

            match (prepared_serial_port_state.active_transfer(), current_serial_port_state.active_transfer()) {
                (Some(prepared_active_transfer), Some(current_active_transfer)) => {
                    self.validate_prepared_normal_transfer_request(
                        machine_index,
                        transfer_mode,
                        prepared_active_transfer,
                        current_active_transfer,
                        prepared_serial_port_state,
                        current_serial_port_state,
                        machine_step_outcome,
                    )?;
                }
                (Some(_), None) => {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} clear its prepared {:?} transfer before the session owner completed it",
                        transfer_mode
                    )));
                }
                (None, Some(current_active_transfer)) => {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} locally start a {:?} transfer before the session owner propagated it",
                        current_active_transfer.mode()
                    )));
                }
                (None, None) => {
                    return Err(DolrusError::new(format!(
                        "gba linked session expected machine {machine_index} to expose a prepared {:?} transfer while validating pre-completion ownership",
                        transfer_mode
                    )));
                }
            }
        }

        Ok(())
    }

    fn validate_prepared_normal_transfer_request(
        &self,
        machine_index: usize,
        transfer_mode: GbaSerialMode,
        prepared_active_transfer: GbaSerialTransferRequest,
        current_active_transfer: GbaSerialTransferRequest,
        prepared_serial_port_state: &GbaSerialPortState,
        current_serial_port_state: &GbaSerialPortState,
        machine_step_outcome: &GbaMachineStepOutcome,
    ) -> Result<(), DolrusError> {
        let prepared_transfer_generation = prepared_serial_port_state
            .active_transfer_generation()
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose a transfer generation while preparing {:?} coordination state",
                    transfer_mode
                ))
            })?;
        let current_transfer_generation = current_serial_port_state
            .active_transfer_generation()
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose a transfer generation while validating prepared {:?} coordination state",
                    transfer_mode
                ))
            })?;
        if current_transfer_generation != prepared_transfer_generation {
            return Err(DolrusError::new(format!(
                "gba linked session observed machine {machine_index} locally restart its prepared {:?} transfer before the session owner completed it",
                transfer_mode
            )));
        }

        let prepared_transfer_cycle_count = prepared_serial_port_state
            .configured_transfer_cycle_count()
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose {:?} transfer timing while preparing coordination state",
                    transfer_mode
                ))
            })?;
        let current_transfer_cycle_count = current_serial_port_state
            .configured_transfer_cycle_count()
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose {:?} transfer timing while validating prepared coordination state",
                    transfer_mode
                ))
            })?;
        if current_transfer_cycle_count != prepared_transfer_cycle_count {
            return Err(DolrusError::new(format!(
                "gba linked session observed machine {machine_index} mutate its prepared {:?} transfer cycle count from {prepared_transfer_cycle_count} to {current_transfer_cycle_count} before the session owner completed it",
                transfer_mode
            )));
        }

        match (prepared_active_transfer, current_active_transfer) {
            (
                GbaSerialTransferRequest::Normal8 {
                    send_data: prepared_send_data,
                    remaining_cycle_count: prepared_remaining_cycle_count,
                    total_cycle_count: prepared_total_cycle_count,
                },
                GbaSerialTransferRequest::Normal8 {
                    send_data: current_send_data,
                    remaining_cycle_count: current_remaining_cycle_count,
                    total_cycle_count: current_total_cycle_count,
                },
            ) => {
                if current_send_data != prepared_send_data {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} mutate its prepared Normal8 send data from {prepared_send_data} to {current_send_data} before the session owner completed it"
                    )));
                }
                if current_total_cycle_count != prepared_total_cycle_count {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} mutate its prepared Normal8 active transfer cycle count from {prepared_total_cycle_count} to {current_total_cycle_count} before the session owner completed it"
                    )));
                }

                Self::validate_prepared_normal_transfer_progress(
                    machine_index,
                    GbaSerialMode::Normal8,
                    prepared_remaining_cycle_count,
                    current_remaining_cycle_count,
                    machine_step_outcome,
                )
            }
            (
                GbaSerialTransferRequest::Normal32 {
                    send_data: _,
                    remaining_cycle_count: prepared_remaining_cycle_count,
                    total_cycle_count: prepared_total_cycle_count,
                },
                GbaSerialTransferRequest::Normal32 {
                    send_data: _,
                    remaining_cycle_count: current_remaining_cycle_count,
                    total_cycle_count: current_total_cycle_count,
                },
            ) => {
                if current_serial_port_state.normal_32_data() != prepared_serial_port_state.normal_32_data() {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} mutate its prepared Normal32 send data from {} to {} before the session owner completed it",
                        prepared_serial_port_state.normal_32_data(),
                        current_serial_port_state.normal_32_data()
                    )));
                }
                if current_total_cycle_count != prepared_total_cycle_count {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} mutate its prepared Normal32 active transfer cycle count from {prepared_total_cycle_count} to {current_total_cycle_count} before the session owner completed it"
                    )));
                }

                Self::validate_prepared_normal_transfer_progress(
                    machine_index,
                    GbaSerialMode::Normal32,
                    prepared_remaining_cycle_count,
                    current_remaining_cycle_count,
                    machine_step_outcome,
                )
            }
            _ => Err(DolrusError::new(format!(
                "gba linked session observed machine {machine_index} change its prepared {:?} transfer shape before the session owner completed it",
                transfer_mode
            ))),
        }
    }

    fn validate_prepared_normal_transfer_progress(
        machine_index: usize,
        transfer_mode: GbaSerialMode,
        prepared_remaining_cycle_count: u32,
        current_remaining_cycle_count: u32,
        machine_step_outcome: &GbaMachineStepOutcome,
    ) -> Result<(), DolrusError> {
        let serial_step_outcome = machine_step_outcome.serial_step_outcome();

        if serial_step_outcome.transfer_ready_to_finish() {
            if !serial_step_outcome.advanced_transfer() || current_remaining_cycle_count != 0 {
                return Err(DolrusError::new(format!(
                    "gba linked session observed machine {machine_index} expose inconsistent prepared {:?} completion progress: remaining cycle count changed from {prepared_remaining_cycle_count} to {current_remaining_cycle_count} while the local serial step reported {:?}",
                    transfer_mode, serial_step_outcome
                )));
            }

            return Ok(());
        }

        if serial_step_outcome.advanced_transfer() {
            if current_remaining_cycle_count == 0 || current_remaining_cycle_count >= prepared_remaining_cycle_count {
                return Err(DolrusError::new(format!(
                    "gba linked session observed machine {machine_index} expose inconsistent prepared {:?} countdown progress: remaining cycle count changed from {prepared_remaining_cycle_count} to {current_remaining_cycle_count} while the local serial step reported {:?}",
                    transfer_mode, serial_step_outcome
                )));
            }

            return Ok(());
        }

        if current_remaining_cycle_count != prepared_remaining_cycle_count {
            return Err(DolrusError::new(format!(
                "gba linked session observed machine {machine_index} mutate its prepared {:?} remaining cycle count from {prepared_remaining_cycle_count} to {current_remaining_cycle_count} without the local serial step advancing it",
                transfer_mode
            )));
        }

        Ok(())
    }
}
