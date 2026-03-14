use common_errors::DolrusError;
use emulation_gba_machine::GbaMachine;
use emulation_gba_serial::{GbaSerialMode, GbaSerialTransferCompletion, GbaSerialTransferRequest};

use crate::GbaMultiplayerLinkStepOutcome;

const GBA_MULTIPLAYER_MAX_MACHINE_COUNT: usize = 4;
const GBA_MULTIPLAYER_EMPTY_SLOT_VALUE: u16 = 0xFFFF;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMultiplayerLink;

impl GbaMultiplayerLink {
    pub const fn new() -> Self {
        Self
    }

    pub fn synchronize_attached_machines(
        &self,
        machines: &mut [&mut GbaMachine],
    ) -> Result<(), DolrusError> {
        validate_machine_count(machines.len())?;
        let connected_device_count = (machines.len() - 1) as u8;

        for (device_index, machine) in machines.iter_mut().enumerate() {
            machine.set_serial_connected_device_count(connected_device_count)?;
            machine.set_serial_multiplayer_device_id(device_index as u8)?;
        }

        Ok(())
    }

    pub fn complete_ready_transfer(
        &self,
        machines: &mut [&mut GbaMachine],
    ) -> Result<bool, DolrusError> {
        validate_machine_count(machines.len())?;
        let Some(received_data) = collect_completed_multiplayer_data(machines)? else {
            return Ok(false);
        };

        for machine in machines.iter_mut() {
            machine.finish_serial_transfer(GbaSerialTransferCompletion::Multiplayer { received_data })?;
        }

        Ok(true)
    }

    pub fn step_transfer_cycles(
        &self,
        machines: &mut [&mut GbaMachine],
        elapsed_cycles: u32,
    ) -> Result<GbaMultiplayerLinkStepOutcome, DolrusError> {
        validate_machine_count(machines.len())?;

        let mut step_outcome = GbaMultiplayerLinkStepOutcome::default();
        if self.propagate_master_transfer_start(machines)? {
            step_outcome.record_propagated_master_transfer_start();
        }

        if elapsed_cycles != 0 {
            for machine in machines.iter_mut() {
                machine.advance_serial_transfer_cycles(elapsed_cycles);
            }
        }

        if self.complete_ready_transfer(machines)? {
            step_outcome.record_completed_transfer();
        }

        Ok(step_outcome)
    }

    pub fn propagate_master_transfer_start(
        &self,
        machines: &mut [&mut GbaMachine],
    ) -> Result<bool, DolrusError> {
        validate_machine_count(machines.len())?;

        let serial_port_states = machines
            .iter_mut()
            .map(|machine| machine.serial_port_state())
            .collect::<Result<Vec<_>, _>>()?;
        let active_machine_count = serial_port_states
            .iter()
            .filter(|serial_port_state| serial_port_state.active_transfer().is_some())
            .count();
        if active_machine_count == 0 {
            return Ok(false);
        }

        let machine_count = machines.len();
        let expected_connected_device_count = (machine_count - 1) as u8;
        let mut active_master_machine_index = None;
        let mut configured_cycle_counts = Vec::with_capacity(machine_count);
        let mut inactive_machine_indices = Vec::new();
        let mut master_remaining_cycle_count = None;
        let mut master_total_cycle_count = None;
        let mut seen_device_ids = [false; GBA_MULTIPLAYER_MAX_MACHINE_COUNT];

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.mode() != GbaSerialMode::Multiplayer {
                return Err(DolrusError::new(format!(
                    "gba multiplayer link expected machine {machine_index} to be configured for multiplayer mode before propagating a transfer start, but found {:?}",
                    serial_port_state.mode()
                )));
            }
            if serial_port_state.connected_device_count() != expected_connected_device_count {
                return Err(DolrusError::new(format!(
                    "gba multiplayer link transfer expects connected device count {expected_connected_device_count} for {} attached machines, but machine reported {}",
                    machine_count,
                    serial_port_state.connected_device_count()
                )));
            }

            let device_id = serial_port_state.multiplayer_device_id();
            let device_index = usize::from(device_id);
            if device_index >= machine_count {
                return Err(DolrusError::new(format!(
                    "gba multiplayer link device id {device_id} exceeds the {} attached machines",
                    machine_count
                )));
            }
            if seen_device_ids[device_index] {
                return Err(DolrusError::new(format!(
                    "gba multiplayer link received duplicate device id {device_id} while propagating a transfer start"
                )));
            }
            seen_device_ids[device_index] = true;

            let configured_cycle_count = serial_port_state.transfer_cycle_count().ok_or_else(|| {
                DolrusError::new(format!(
                    "gba multiplayer link expected machine {machine_index} to expose multiplayer transfer timing before propagating a transfer start"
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
                                "gba multiplayer link expected machine {machine_index} to expose multiplayer transfer cycle count {expected_master_cycle_count}, but found {total_cycle_count}"
                            )));
                        }
                    } else {
                        master_total_cycle_count = Some(total_cycle_count);
                    }

                    if device_id == 0 {
                        if active_master_machine_index.is_some() {
                            return Err(DolrusError::new(
                                "gba multiplayer link observed more than one active master transfer while propagating a transfer start",
                            ));
                        }

                        active_master_machine_index = Some(machine_index);
                        master_remaining_cycle_count = Some(remaining_cycle_count);
                        master_total_cycle_count = Some(total_cycle_count);
                    }
                }
                Some(GbaSerialTransferRequest::Normal8 { .. }) | Some(GbaSerialTransferRequest::Normal32 { .. }) => {
                    return Err(DolrusError::new(
                        "gba multiplayer link cannot propagate a multiplayer transfer start for non-multiplayer serial modes",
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
                "gba multiplayer link expected device ids 0..={} across {} attached machines",
                machine_count - 1,
                machine_count
            )));
        }

        if inactive_machine_indices.is_empty() {
            return Ok(false);
        }

        if active_machine_count != 1 {
            return Err(DolrusError::new(format!(
                "gba multiplayer link observed {active_machine_count} active transfers across {machine_count} attached machines before start propagation; expected only the master to be active"
            )));
        }
        if active_master_machine_index.is_none() {
            return Err(DolrusError::new(
                "gba multiplayer link cannot propagate transfer start because no active master transfer was found",
            ));
        }

        let Some(master_remaining_cycle_count) = master_remaining_cycle_count else {
            return Err(DolrusError::new(
                "gba multiplayer link cannot propagate transfer start because the active master transfer did not report remaining cycle count",
            ));
        };
        let Some(master_total_cycle_count) = master_total_cycle_count else {
            return Err(DolrusError::new(
                "gba multiplayer link cannot propagate transfer start because the active master transfer did not report total cycle count",
            ));
        };
        for (machine_index, configured_cycle_count) in configured_cycle_counts.iter().enumerate() {
            if *configured_cycle_count != master_total_cycle_count {
                return Err(DolrusError::new(format!(
                    "gba multiplayer link expected machine {machine_index} to expose multiplayer transfer cycle count {master_total_cycle_count}, but found {configured_cycle_count}"
                )));
            }
        }
        if master_remaining_cycle_count != master_total_cycle_count {
            return Err(DolrusError::new(
                "gba multiplayer link cannot propagate transfer start after the master transfer countdown has advanced",
            ));
        }

        for inactive_machine_index in inactive_machine_indices {
            machines[inactive_machine_index].activate_secondary_multiplayer_transfer()?;
        }

        Ok(true)
    }
}

fn collect_completed_multiplayer_data(machines: &mut [&mut GbaMachine]) -> Result<Option<[u16; GBA_MULTIPLAYER_MAX_MACHINE_COUNT]>, DolrusError> {
    let machine_count = machines.len();
    let expected_connected_device_count = (machine_count - 1) as u8;
    let mut any_transfer_active = false;
    let mut all_transfers_active = true;
    let mut all_transfers_ready = true;
    let mut received_data = [GBA_MULTIPLAYER_EMPTY_SLOT_VALUE; GBA_MULTIPLAYER_MAX_MACHINE_COUNT];
    let mut seen_device_ids = [false; GBA_MULTIPLAYER_MAX_MACHINE_COUNT];

    for machine in machines.iter_mut() {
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
                        "gba multiplayer link transfer expects connected device count {expected_connected_device_count} for {} attached machines, but machine reported {connected_device_count}",
                        machine_count
                    )));
                }

                let device_index = usize::from(device_id);
                if device_index >= machine_count {
                    return Err(DolrusError::new(format!(
                        "gba multiplayer link device id {device_id} exceeds the {} attached machines",
                        machine_count
                    )));
                }
                if seen_device_ids[device_index] {
                    return Err(DolrusError::new(format!(
                        "gba multiplayer link received duplicate device id {device_id} for one transfer"
                    )));
                }

                seen_device_ids[device_index] = true;
                received_data[device_index] = send_data;
                all_transfers_ready &= remaining_cycle_count == 0;
            }
            GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
                return Err(DolrusError::new(format!(
                    "gba multiplayer link cannot coordinate {:?} serial transfers",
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
            "gba multiplayer link expected device ids 0..={} across {} attached machines",
            machine_count - 1,
            machine_count
        )));
    }

    Ok(Some(received_data))
}

fn validate_machine_count(machine_count: usize) -> Result<(), DolrusError> {
    if machine_count == 0 {
        return Err(DolrusError::new("gba multiplayer link requires at least one attached machine"));
    }
    if machine_count > GBA_MULTIPLAYER_MAX_MACHINE_COUNT {
        return Err(DolrusError::new(format!(
            "gba multiplayer link supports at most {GBA_MULTIPLAYER_MAX_MACHINE_COUNT} attached machines, but {machine_count} were provided"
        )));
    }

    Ok(())
}
