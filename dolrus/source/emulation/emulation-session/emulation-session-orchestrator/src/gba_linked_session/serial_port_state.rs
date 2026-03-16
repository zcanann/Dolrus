use common_errors::DolrusError;
use emulation_gba_machine::GbaMachine;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialUnsupportedActivity};

use crate::GbaLinkedSessionJoybusHostCommandRequest;

use super::GbaLinkedSession;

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
}
