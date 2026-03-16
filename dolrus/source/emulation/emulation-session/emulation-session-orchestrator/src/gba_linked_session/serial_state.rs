use common_errors::DolrusError;
use emulation_gba_machine::GbaMachine;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialUnsupportedActivity};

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
                serial_port_state
                    .pending_joybus_host_command()
                    .map(|command| GbaLinkedSessionJoybusHostCommandRequest::new(self.topology_summary.console_handles()[machine_index], command))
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
}
