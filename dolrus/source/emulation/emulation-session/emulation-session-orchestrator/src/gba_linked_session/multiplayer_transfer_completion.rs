use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialTransferCompletion, GbaSerialTransferRequest};

use super::{GBA_LINKED_MAX_MACHINE_COUNT, GBA_MULTIPLAYER_EMPTY_SLOT_VALUE, GbaLinkedSession};

impl GbaLinkedSession {
    pub(super) fn complete_ready_multiplayer_transfer(
        &mut self,
        remaining_cycles_after_completion: u32,
    ) -> Result<bool, DolrusError> {
        let serial_port_states = self.collect_serial_port_states()?;
        let mut all_transfers_active = true;
        let mut all_transfers_ready = true;

        for serial_port_state in &serial_port_states {
            let Some(active_transfer) = serial_port_state.active_transfer() else {
                all_transfers_active = false;
                all_transfers_ready = false;
                continue;
            };

            match active_transfer {
                GbaSerialTransferRequest::Multiplayer { remaining_cycle_count, .. } => {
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

        self.validate_multiplayer_topology(
            &serial_port_states,
            "while completing a multiplayer transfer",
            "while completing a multiplayer transfer",
        )?;

        let mut received_data = [GBA_MULTIPLAYER_EMPTY_SLOT_VALUE; GBA_LINKED_MAX_MACHINE_COUNT];
        for serial_port_state in &serial_port_states {
            let Some(GbaSerialTransferRequest::Multiplayer { device_id, send_data, .. }) = serial_port_state.active_transfer() else {
                return Err(DolrusError::new(
                    "gba linked session expected an active multiplayer transfer while assembling completion receive data",
                ));
            };
            received_data[usize::from(device_id)] = send_data;
        }

        for machine in self.machines.iter_mut() {
            machine.finish_serial_transfer(
                GbaSerialTransferCompletion::Multiplayer { received_data },
                Some(remaining_cycles_after_completion),
            )?;
        }

        Ok(true)
    }
}
