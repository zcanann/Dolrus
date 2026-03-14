use common_errors::DolrusError;
use emulation_gba_machine::GbaMachine;
use emulation_gba_serial::{GbaSerialTransferCompletion, GbaSerialTransferRequest};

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
