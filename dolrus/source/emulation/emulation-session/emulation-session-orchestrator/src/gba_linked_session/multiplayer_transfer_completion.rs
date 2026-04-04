use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialTransferCompletion, GbaSerialTransferRequest};

use super::{GBA_LINKED_MAX_MACHINE_COUNT, GBA_MULTIPLAYER_EMPTY_SLOT_VALUE, GbaLinkedSession};

impl GbaLinkedSession {
    pub(super) fn complete_ready_multiplayer_transfer(
        &mut self,
        remaining_cycles_after_completion: u32,
    ) -> Result<bool, DolrusError> {
        let machine_count = self.machines.len();
        let mut all_transfers_active = true;
        let mut all_transfers_ready = true;
        let mut received_data = [GBA_MULTIPLAYER_EMPTY_SLOT_VALUE; GBA_LINKED_MAX_MACHINE_COUNT];

        for machine in &self.machines {
            let Some(active_transfer) = machine.active_serial_transfer()? else {
                all_transfers_active = false;
                all_transfers_ready = false;
                continue;
            };

            match active_transfer {
                GbaSerialTransferRequest::Multiplayer {
                    device_id,
                    send_data,
                    remaining_cycle_count,
                    ..
                } => {
                    let device_index = usize::from(device_id);
                    if device_index >= machine_count {
                        return Err(DolrusError::new(format!(
                            "gba linked session observed multiplayer device id {device_id} outside the {machine_count} attached machines while completing a transfer"
                        )));
                    }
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

        if !all_transfers_active || !all_transfers_ready {
            return Ok(false);
        }

        for machine in &mut self.machines {
            machine.finish_serial_transfer(
                GbaSerialTransferCompletion::Multiplayer { received_data },
                Some(remaining_cycles_after_completion),
            )?;
        }

        Ok(true)
    }
}
