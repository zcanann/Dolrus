use common_errors::DolrusError;
use emulation_gba_serial::GbaSerialPortState;

use super::{GbaLinkedSession, GbaTrackedInflightTransfer};

impl GbaLinkedSession {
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

                if let Some(expected_multiplayer_ready) = tracked_inflight_transfer.multiplayer_ready {
                    let current_multiplayer_ready = serial_port_state.multiplayer_ready();
                    if current_multiplayer_ready != expected_multiplayer_ready {
                        self.tracked_inflight_transfers = None;
                        return Err(DolrusError::new(format!(
                            "gba linked session observed machine {machine_index} mutate its in-flight Multiplayer ready state from {expected_multiplayer_ready} to {current_multiplayer_ready} before the session owner completed it"
                        )));
                    }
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
                multiplayer_ready: (active_transfer.mode() == emulation_gba_serial::GbaSerialMode::Multiplayer)
                    .then_some(serial_port_state.multiplayer_ready()),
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
