use common_errors::DolrusError;
use emulation_gba_machine::{GbaMachine, GbaMachineStepOutcome};
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialTransferRequest, GbaSerialUnsupportedActivity};

use crate::GbaLinkedSessionJoybusHostCommandRequest;

use super::{GbaLinkedSession, GbaTrackedInflightTransfer};

impl GbaLinkedSession {
    pub fn pending_joybus_host_command_requests(&self) -> Result<Vec<GbaLinkedSessionJoybusHostCommandRequest>, DolrusError> {
        let serial_port_states = self.collect_serial_port_states()?;
        Ok(self.collect_pending_joybus_host_command_requests(&serial_port_states))
    }

    pub(super) fn collect_serial_port_states(&self) -> Result<Vec<GbaSerialPortState>, DolrusError> {
        self.machines
            .iter()
            .map(GbaMachine::serial_port_state)
            .collect::<Result<Vec<_>, _>>()
    }

    pub(super) fn validate_tracked_inflight_transfer_state(
        &mut self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Result<(), DolrusError> {
        let Some(tracked_inflight_transfers) = self.tracked_inflight_transfers.clone() else {
            return Ok(());
        };
        let tracked_inflight_transfer_mode = tracked_inflight_transfers[0].request.mode();

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.mode() != tracked_inflight_transfer_mode {
                self.tracked_inflight_transfers = None;
                return Err(DolrusError::new(format!(
                    "gba linked session observed machine {machine_index} switch serial mode from {:?} to {:?} while a linked {:?} transfer was in progress",
                    tracked_inflight_transfer_mode,
                    serial_port_state.mode(),
                    tracked_inflight_transfer_mode
                )));
            }
        }

        let active_transfer_count = serial_port_states
            .iter()
            .filter(|serial_port_state| serial_port_state.active_transfer().is_some())
            .count();
        if active_transfer_count == serial_port_states.len() {
            for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
                let tracked_inflight_transfer = tracked_inflight_transfers[machine_index];
                let current_active_transfer = serial_port_state.active_transfer().ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba linked session expected machine {machine_index} to report an active {:?} transfer while validating session-owned transfer state",
                        tracked_inflight_transfer_mode
                    ))
                })?;

                if current_active_transfer != tracked_inflight_transfer.request {
                    self.tracked_inflight_transfers = None;
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} mutate its in-flight {:?} transfer from {:?} to {:?} before the session owner completed it",
                        tracked_inflight_transfer_mode, tracked_inflight_transfer.request, current_active_transfer
                    )));
                }

                if serial_port_state.active_transfer_generation() != Some(tracked_inflight_transfer.generation) {
                    self.tracked_inflight_transfers = None;
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} locally restart its in-flight {:?} transfer before the session owner completed it",
                        tracked_inflight_transfer_mode
                    )));
                }

                let current_configured_transfer_cycle_count = serial_port_state
                    .configured_transfer_cycle_count()
                    .ok_or_else(|| {
                        DolrusError::new(format!(
                            "gba linked session expected machine {machine_index} to expose {:?} transfer timing while validating session-owned transfer state",
                            tracked_inflight_transfer_mode
                        ))
                    })?;
                if current_configured_transfer_cycle_count != tracked_inflight_transfer.configured_transfer_cycle_count {
                    self.tracked_inflight_transfers = None;
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} mutate its in-flight {:?} transfer cycle count from {} to {} before the session owner completed it",
                        tracked_inflight_transfer_mode, tracked_inflight_transfer.configured_transfer_cycle_count, current_configured_transfer_cycle_count
                    )));
                }
            }

            return Ok(());
        }

        self.tracked_inflight_transfers = None;
        if active_transfer_count == 0 {
            return Err(DolrusError::new(format!(
                "gba linked session observed an in-flight {:?} transfer disappear before the session owner completed it",
                tracked_inflight_transfer_mode
            )));
        }

        Err(DolrusError::new(format!(
            "gba linked session observed only {active_transfer_count} of {} attached machines still reporting an in-flight {:?} transfer before the session owner completed it",
            serial_port_states.len(),
            tracked_inflight_transfer_mode
        )))
    }

    pub(super) fn validate_unsupported_serial_activity(
        &self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Result<(), DolrusError> {
        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            let Some(unsupported_activity) = serial_port_state.unsupported_activity() else {
                continue;
            };
            if unsupported_activity == GbaSerialUnsupportedActivity::JoyBus {
                continue;
            }

            return Err(DolrusError::new(format!(
                "gba linked session cannot coordinate unsupported {:?} serial activity on machine {machine_index}",
                unsupported_activity.mode()
            )));
        }

        Ok(())
    }

    pub(super) fn collect_pending_joybus_host_command_requests(
        &self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Vec<GbaLinkedSessionJoybusHostCommandRequest> {
        serial_port_states
            .iter()
            .enumerate()
            .filter_map(|(machine_index, serial_port_state)| {
                serial_port_state.pending_joybus_host_command().map(|command| {
                    GbaLinkedSessionJoybusHostCommandRequest::new(
                        self.topology_summary.console_handles()[machine_index],
                        command,
                        serial_port_state.joybus_control(),
                        serial_port_state.joybus_status(),
                        serial_port_state.joybus_transmit_data(),
                    )
                })
            })
            .collect()
    }

    pub(super) fn synchronize_serial_mode_compatibility(
        &mut self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Result<(), DolrusError> {
        let multiplayer_ready = serial_port_states
            .iter()
            .all(|serial_port_state| serial_port_state.mode() == GbaSerialMode::Multiplayer);

        for machine in &mut self.machines {
            machine.set_serial_multiplayer_ready(multiplayer_ready)?;
        }

        Ok(())
    }

    pub(super) fn validate_prepared_multiplayer_transfer_state(
        &self,
        prepared_serial_port_states: &[GbaSerialPortState],
    ) -> Result<(), DolrusError> {
        let current_serial_port_states = self.collect_serial_port_states()?;
        if prepared_serial_port_states.len() != current_serial_port_states.len() {
            return Err(DolrusError::new(format!(
                "gba linked session prepared {} multiplayer serial states but found {} while validating pre-coordination ownership",
                prepared_serial_port_states.len(),
                current_serial_port_states.len()
            )));
        }

        for (machine_index, (prepared_serial_port_state, current_serial_port_state)) in prepared_serial_port_states
            .iter()
            .zip(current_serial_port_states.iter())
            .enumerate()
        {
            if current_serial_port_state.mode() != prepared_serial_port_state.mode() {
                return Err(DolrusError::new(format!(
                    "gba linked session observed machine {machine_index} switch serial mode from {:?} to {:?} after multiplayer coordination was prepared but before the session owner advanced it",
                    prepared_serial_port_state.mode(),
                    current_serial_port_state.mode()
                )));
            }

            match (prepared_serial_port_state.active_transfer(), current_serial_port_state.active_transfer()) {
                (Some(prepared_active_transfer), Some(current_active_transfer)) => {
                    if current_active_transfer != prepared_active_transfer {
                        return Err(DolrusError::new(format!(
                            "gba linked session observed machine {machine_index} mutate its prepared Multiplayer transfer from {:?} to {:?} before the session owner coordinated it",
                            prepared_active_transfer, current_active_transfer
                        )));
                    }

                    let prepared_transfer_generation = prepared_serial_port_state.active_transfer_generation().ok_or_else(|| {
                        DolrusError::new(format!(
                            "gba linked session expected machine {machine_index} to expose a transfer generation while preparing multiplayer coordination state"
                        ))
                    })?;
                    let current_transfer_generation = current_serial_port_state.active_transfer_generation().ok_or_else(|| {
                        DolrusError::new(format!(
                            "gba linked session expected machine {machine_index} to expose a transfer generation while validating prepared multiplayer coordination state"
                        ))
                    })?;
                    if current_transfer_generation != prepared_transfer_generation {
                        return Err(DolrusError::new(format!(
                            "gba linked session observed machine {machine_index} locally restart its prepared Multiplayer transfer before the session owner coordinated it"
                        )));
                    }

                    let prepared_transfer_cycle_count = prepared_serial_port_state
                        .configured_transfer_cycle_count()
                        .ok_or_else(|| {
                            DolrusError::new(format!(
                                "gba linked session expected machine {machine_index} to expose multiplayer transfer timing while preparing coordination state"
                            ))
                        })?;
                    let current_transfer_cycle_count = current_serial_port_state
                        .configured_transfer_cycle_count()
                        .ok_or_else(|| {
                            DolrusError::new(format!(
                                "gba linked session expected machine {machine_index} to expose multiplayer transfer timing while validating prepared coordination state"
                            ))
                        })?;
                    if current_transfer_cycle_count != prepared_transfer_cycle_count {
                        return Err(DolrusError::new(format!(
                            "gba linked session observed machine {machine_index} mutate its prepared Multiplayer transfer cycle count from {prepared_transfer_cycle_count} to {current_transfer_cycle_count} before the session owner coordinated it"
                        )));
                    }
                }
                (Some(_), None) => {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} clear its prepared Multiplayer transfer before the session owner coordinated it"
                    )));
                }
                (None, Some(current_active_transfer)) => {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} locally start a {:?} transfer before the session owner propagated it",
                        current_active_transfer.mode()
                    )));
                }
                (None, None) => {}
            }
        }

        Ok(())
    }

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

    pub(super) fn refresh_tracked_inflight_transfer_mode(&mut self) -> Result<(), DolrusError> {
        let serial_port_states = self.collect_serial_port_states()?;
        let mut active_transfer_count = 0;
        let mut active_transfer_mode = None;
        let mut tracked_inflight_transfers = Vec::with_capacity(serial_port_states.len());

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            let Some(active_transfer) = serial_port_state.active_transfer() else {
                continue;
            };
            let active_transfer_generation = serial_port_state.active_transfer_generation().ok_or_else(|| {
                DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose a transfer generation while refreshing session-owned transfer tracking"
                ))
            })?;
            let configured_transfer_cycle_count = serial_port_state
                .configured_transfer_cycle_count()
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba linked session expected machine {machine_index} to expose {:?} transfer timing while refreshing session-owned transfer tracking",
                        active_transfer.mode()
                    ))
                })?;

            active_transfer_count += 1;
            if let Some(expected_transfer_mode) = active_transfer_mode {
                if active_transfer.mode() != expected_transfer_mode {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed mixed active serial modes while refreshing transfer tracking: machine {machine_index} reported {:?}, but the tracked mode is {:?}",
                        active_transfer.mode(),
                        expected_transfer_mode
                    )));
                }
            } else {
                active_transfer_mode = Some(active_transfer.mode());
            }
            tracked_inflight_transfers.push(GbaTrackedInflightTransfer {
                configured_transfer_cycle_count,
                generation: active_transfer_generation,
                request: active_transfer,
            });
        }

        if active_transfer_count != 0 && active_transfer_count != serial_port_states.len() {
            return Err(DolrusError::new(format!(
                "gba linked session observed only {active_transfer_count} of {} attached machines still reporting an active linked transfer while refreshing session-owned transfer tracking",
                serial_port_states.len()
            )));
        }

        self.tracked_inflight_transfers = if active_transfer_mode.is_some() {
            Some(tracked_inflight_transfers)
        } else {
            None
        };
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
