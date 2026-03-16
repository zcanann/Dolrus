use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialMode, GbaSerialTransferCompletion, GbaSerialTransferRequest};

use crate::GbaMultiplayerLinkStepOutcome;

use super::{GBA_LINKED_MAX_MACHINE_COUNT, GBA_MULTIPLAYER_EMPTY_SLOT_VALUE, GbaLinkedSession};

impl GbaLinkedSession {
    pub(super) fn step_multiplayer_link(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaMultiplayerLinkStepOutcome, DolrusError> {
        let mut step_outcome = GbaMultiplayerLinkStepOutcome::default();
        if self.propagate_master_multiplayer_transfer_start()? {
            step_outcome.record_propagated_master_transfer_start();
        }
        let completion_post_event_cycle_count = self.multiplayer_completion_post_event_cycle_count(elapsed_cycles)?;

        if elapsed_cycles != 0 {
            for machine in &mut self.machines {
                machine.advance_serial_transfer_cycles(elapsed_cycles);
            }
        }

        if let Some(remaining_cycles_after_completion) = self.complete_ready_multiplayer_transfer(completion_post_event_cycle_count)? {
            step_outcome.record_completed_transfer(remaining_cycles_after_completion);
        }

        Ok(step_outcome)
    }

    fn multiplayer_completion_post_event_cycle_count(
        &self,
        elapsed_cycles: u32,
    ) -> Result<Option<u32>, DolrusError> {
        let mut expected_remaining_cycle_count = None;
        let mut any_transfer_active = false;

        for (machine_index, machine) in self.machines.iter().enumerate() {
            let Some(active_transfer) = machine.active_serial_transfer()? else {
                continue;
            };

            any_transfer_active = true;
            match active_transfer {
                GbaSerialTransferRequest::Multiplayer { remaining_cycle_count, .. } => match expected_remaining_cycle_count {
                    Some(expected_remaining_cycle_count) if remaining_cycle_count != expected_remaining_cycle_count => {
                        return Err(DolrusError::new(format!(
                            "gba linked session expected machine {machine_index} to expose multiplayer remaining cycle count {expected_remaining_cycle_count}, but found {remaining_cycle_count}"
                        )));
                    }
                    Some(_) => {}
                    None => expected_remaining_cycle_count = Some(remaining_cycle_count),
                },
                GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
                    return Err(DolrusError::new(
                        "gba linked session cannot coordinate a non-multiplayer transfer through the multiplayer transfer seam",
                    ));
                }
            }
        }

        let Some(remaining_cycle_count) = expected_remaining_cycle_count else {
            return Ok(None);
        };
        if !any_transfer_active {
            return Ok(None);
        }
        if remaining_cycle_count == 0 {
            return Ok(Some(0));
        }
        if elapsed_cycles < remaining_cycle_count {
            return Ok(None);
        }

        Ok(Some(elapsed_cycles - remaining_cycle_count))
    }

    fn propagate_master_multiplayer_transfer_start(&mut self) -> Result<bool, DolrusError> {
        let serial_port_states = self.collect_serial_port_states()?;
        let active_machine_count = serial_port_states
            .iter()
            .filter(|serial_port_state| serial_port_state.active_transfer().is_some())
            .count();
        if active_machine_count == 0 {
            return Ok(false);
        }

        let machine_count = self.machines.len();
        let expected_connected_device_count = (machine_count - 1) as u8;
        let mut active_master_machine_index = None;
        let mut configured_cycle_counts = Vec::with_capacity(machine_count);
        let mut inactive_machine_indices = Vec::new();
        let mut master_remaining_cycle_count = None;
        let mut master_total_cycle_count = None;
        let mut seen_device_ids = [false; GBA_LINKED_MAX_MACHINE_COUNT];

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.mode() != GbaSerialMode::Multiplayer {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to be configured for multiplayer mode before propagating a transfer start, but found {:?}",
                    serial_port_state.mode()
                )));
            }
            if serial_port_state.connected_device_count() != expected_connected_device_count {
                return Err(DolrusError::new(format!(
                    "gba linked session expected connected device count {expected_connected_device_count} for {machine_count} attached machines before propagating a multiplayer transfer start, but machine {machine_index} reported {}",
                    serial_port_state.connected_device_count()
                )));
            }

            let device_id = serial_port_state.multiplayer_device_id();
            let device_index = usize::from(device_id);
            if device_index >= machine_count {
                return Err(DolrusError::new(format!(
                    "gba linked session observed multiplayer device id {device_id} outside the {machine_count} attached machines while propagating a transfer start"
                )));
            }
            if seen_device_ids[device_index] {
                return Err(DolrusError::new(format!(
                    "gba linked session observed duplicate multiplayer device id {device_id} while propagating a transfer start"
                )));
            }
            seen_device_ids[device_index] = true;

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
                    if let Some(expected_master_cycle_count) = master_total_cycle_count {
                        if total_cycle_count != expected_master_cycle_count {
                            return Err(DolrusError::new(format!(
                                "gba linked session expected machine {machine_index} to expose multiplayer transfer cycle count {expected_master_cycle_count}, but found {total_cycle_count}"
                            )));
                        }
                    } else {
                        master_total_cycle_count = Some(total_cycle_count);
                    }

                    if device_id == 0 {
                        if active_master_machine_index.is_some() {
                            return Err(DolrusError::new(
                                "gba linked session observed more than one active multiplayer master while propagating a transfer start",
                            ));
                        }

                        active_master_machine_index = Some(machine_index);
                        master_remaining_cycle_count = Some(remaining_cycle_count);
                        master_total_cycle_count = Some(total_cycle_count);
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

        if !seen_device_ids[..machine_count]
            .iter()
            .all(|device_seen| *device_seen)
        {
            return Err(DolrusError::new(format!(
                "gba linked session expected multiplayer device ids 0..={} across {machine_count} attached machines",
                machine_count - 1
            )));
        }

        if inactive_machine_indices.is_empty() {
            return Ok(false);
        }

        if active_machine_count != 1 {
            return Err(DolrusError::new(format!(
                "gba linked session observed {active_machine_count} active multiplayer transfers across {machine_count} attached machines before start propagation; expected only machine 0 to be active"
            )));
        }
        if active_master_machine_index.is_none() {
            return Err(DolrusError::new(
                "gba linked session cannot propagate a multiplayer transfer start because no active machine 0 transfer was found",
            ));
        }

        let Some(master_remaining_cycle_count) = master_remaining_cycle_count else {
            return Err(DolrusError::new(
                "gba linked session cannot propagate a multiplayer transfer start because machine 0 did not report remaining cycle count",
            ));
        };
        let Some(master_total_cycle_count) = master_total_cycle_count else {
            return Err(DolrusError::new(
                "gba linked session cannot propagate a multiplayer transfer start because machine 0 did not report total cycle count",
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

        for inactive_machine_index in inactive_machine_indices {
            self.machine_mut(inactive_machine_index)?
                .activate_secondary_multiplayer_transfer()?;
        }

        Ok(true)
    }

    fn complete_ready_multiplayer_transfer(
        &mut self,
        completion_post_event_cycle_count: Option<u32>,
    ) -> Result<Option<u32>, DolrusError> {
        let machine_count = self.machines.len();
        let expected_connected_device_count = (machine_count - 1) as u8;
        let mut any_transfer_active = false;
        let mut all_transfers_active = true;
        let mut all_transfers_ready = true;
        let mut received_data = [GBA_MULTIPLAYER_EMPTY_SLOT_VALUE; GBA_LINKED_MAX_MACHINE_COUNT];
        let mut seen_device_ids = [false; GBA_LINKED_MAX_MACHINE_COUNT];

        for (machine_index, machine) in self.machines.iter().enumerate() {
            let Some(active_transfer) = machine.active_serial_transfer()? else {
                all_transfers_active = false;
                all_transfers_ready = false;
                continue;
            };

            any_transfer_active = true;
            match active_transfer {
                GbaSerialTransferRequest::Multiplayer {
                    connected_device_count,
                    device_id,
                    send_data,
                    remaining_cycle_count,
                    total_cycle_count: _,
                } => {
                    if connected_device_count != expected_connected_device_count {
                        return Err(DolrusError::new(format!(
                            "gba linked session expected connected device count {expected_connected_device_count} for {machine_count} attached machines before completing a multiplayer transfer, but machine {machine_index} reported {connected_device_count}"
                        )));
                    }

                    let device_index = usize::from(device_id);
                    if device_index >= machine_count {
                        return Err(DolrusError::new(format!(
                            "gba linked session observed multiplayer device id {device_id} outside the {machine_count} attached machines while completing a transfer"
                        )));
                    }
                    if seen_device_ids[device_index] {
                        return Err(DolrusError::new(format!(
                            "gba linked session observed duplicate multiplayer device id {device_id} while completing a transfer"
                        )));
                    }

                    seen_device_ids[device_index] = true;
                    received_data[device_index] = send_data;
                    all_transfers_ready &= remaining_cycle_count == 0;
                }
                GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
                    return Err(DolrusError::new(format!(
                        "gba linked session cannot coordinate {:?} through the multiplayer transfer seam",
                        active_transfer.mode()
                    )));
                }
            }
        }

        if !any_transfer_active || !all_transfers_active || !all_transfers_ready {
            return Ok(None);
        }

        if !seen_device_ids[..machine_count]
            .iter()
            .all(|device_seen| *device_seen)
        {
            return Err(DolrusError::new(format!(
                "gba linked session expected multiplayer device ids 0..={} across {machine_count} attached machines",
                machine_count - 1
            )));
        }

        let remaining_cycles_after_completion = completion_post_event_cycle_count
            .ok_or_else(|| DolrusError::new("gba linked session expected multiplayer completion timing before finishing a ready transfer"))?;
        for machine in &mut self.machines {
            machine.finish_serial_transfer_with_completion_timing(
                GbaSerialTransferCompletion::Multiplayer { received_data },
                Some(remaining_cycles_after_completion),
            )?;
        }

        Ok(Some(remaining_cycles_after_completion))
    }
}
