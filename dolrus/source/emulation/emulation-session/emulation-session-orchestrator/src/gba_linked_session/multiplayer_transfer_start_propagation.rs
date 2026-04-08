use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialMode, GbaSerialTransferRequest};

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub(super) fn activate_secondary_multiplayer_transfers_with_elapsed(
        &mut self,
        transfer_cycle_count: u32,
        elapsed_transfer_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        for secondary_machine_index in 1..self.machines.len() {
            self.machine_mut(secondary_machine_index)?
                .activate_secondary_multiplayer_transfer_with_cycle_count(transfer_cycle_count)?;
            if elapsed_transfer_cycle_count != 0 {
                self.machine_mut(secondary_machine_index)?
                    .advance_serial_transfer_cycles(elapsed_transfer_cycle_count);
            }
        }

        Ok(())
    }

    pub(super) fn propagate_master_multiplayer_transfer_start(&mut self) -> Result<bool, DolrusError> {
        let serial_port_states = self.collect_serial_port_states()?;
        let active_machine_count = serial_port_states
            .iter()
            .filter(|serial_port_state| serial_port_state.active_transfer().is_some())
            .count();
        if active_machine_count == 0 {
            return Ok(false);
        }

        let machine_count = self.machines.len();
        let mut configured_cycle_counts = Vec::with_capacity(machine_count);
        let mut inactive_machine_indices = Vec::new();
        let mut expected_active_transfer_cycle_count = None;
        let mut active_master_cycle_counts = None;

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.mode() != GbaSerialMode::Multiplayer {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to be configured for multiplayer mode before propagating a transfer start, but found {:?}",
                    serial_port_state.mode()
                )));
            }

            let configured_cycle_count = serial_port_state.transfer_cycle_count().ok_or_else(|| {
                DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose multiplayer transfer timing before propagating a transfer start"
                ))
            })?;
            configured_cycle_counts.push(configured_cycle_count);

            match serial_port_state.active_transfer() {
                Some(GbaSerialTransferRequest::Multiplayer {
                    device_id,
                    remaining_cycle_count,
                    total_cycle_count,
                    ..
                }) => {
                    if let Some(expected_master_cycle_count) = expected_active_transfer_cycle_count {
                        if total_cycle_count != expected_master_cycle_count {
                            return Err(DolrusError::new(format!(
                                "gba linked session expected machine {machine_index} to expose multiplayer transfer cycle count {expected_master_cycle_count}, but found {total_cycle_count}"
                            )));
                        }
                    } else {
                        expected_active_transfer_cycle_count = Some(total_cycle_count);
                    }

                    if device_id == 0 {
                        active_master_cycle_counts = Some((remaining_cycle_count, total_cycle_count));
                    }
                }
                Some(GbaSerialTransferRequest::Normal8 { .. }) | Some(GbaSerialTransferRequest::Normal32 { .. }) => {
                    return Err(DolrusError::new(
                        "gba linked session cannot propagate a multiplayer transfer start for non-multiplayer serial modes",
                    ));
                }
                None => inactive_machine_indices.push(machine_index),
            }
        }
        self.validate_multiplayer_topology(
            &serial_port_states,
            "before propagating a multiplayer transfer start",
            "while propagating a transfer start",
        )?;

        if inactive_machine_indices.is_empty() {
            return Ok(false);
        }

        if active_machine_count != 1 {
            return Err(DolrusError::new(format!(
                "gba linked session observed {active_machine_count} active multiplayer transfers across {machine_count} attached machines before start propagation; expected only machine 0 to be active"
            )));
        }
        let Some((master_remaining_cycle_count, master_total_cycle_count)) = active_master_cycle_counts else {
            return Err(DolrusError::new(
                "gba linked session cannot propagate a multiplayer transfer start because no active machine 0 transfer was found",
            ));
        };
        for (machine_index, configured_cycle_count) in configured_cycle_counts.iter().enumerate() {
            if *configured_cycle_count != master_total_cycle_count {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose multiplayer transfer cycle count {master_total_cycle_count}, but found {configured_cycle_count}"
                )));
            }
        }
        if master_remaining_cycle_count != master_total_cycle_count {
            return Err(DolrusError::new(
                "gba linked session cannot propagate a multiplayer transfer start after machine 0 has already advanced its countdown",
            ));
        }

        self.activate_secondary_multiplayer_transfers_with_elapsed(master_total_cycle_count, 0)?;

        Ok(true)
    }
}
