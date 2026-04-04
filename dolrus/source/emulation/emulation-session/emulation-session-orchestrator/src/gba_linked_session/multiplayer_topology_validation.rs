use common_errors::DolrusError;
use emulation_gba_serial::GbaSerialPortState;

use super::{GBA_LINKED_MAX_MACHINE_COUNT, GbaLinkedSession};

impl GbaLinkedSession {
    pub(super) fn validate_multiplayer_topology(
        &self,
        serial_port_states: &[GbaSerialPortState],
        connected_device_count_context: &str,
        device_id_context: &str,
    ) -> Result<(), DolrusError> {
        let machine_count = self.machines.len();
        let expected_connected_device_count = (machine_count - 1) as u8;
        let mut seen_device_ids = [false; GBA_LINKED_MAX_MACHINE_COUNT];

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.connected_device_count() != expected_connected_device_count {
                return Err(DolrusError::new(format!(
                    "gba linked session expected connected device count {expected_connected_device_count} for {machine_count} attached machines {connected_device_count_context}, but machine {machine_index} reported {}",
                    serial_port_state.connected_device_count()
                )));
            }

            let device_id = serial_port_state.multiplayer_device_id();
            let device_index = usize::from(device_id);
            if device_index >= machine_count {
                return Err(DolrusError::new(format!(
                    "gba linked session observed multiplayer device id {device_id} outside the {machine_count} attached machines {device_id_context}"
                )));
            }
            if seen_device_ids[device_index] {
                return Err(DolrusError::new(format!(
                    "gba linked session observed duplicate multiplayer device id {device_id} {device_id_context}"
                )));
            }
            seen_device_ids[device_index] = true;
        }

        Ok(())
    }
}
