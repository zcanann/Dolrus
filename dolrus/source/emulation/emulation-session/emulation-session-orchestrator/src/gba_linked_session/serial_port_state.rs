use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialTransferRequest, GbaSerialUnsupportedActivity};

use crate::{GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest, GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionMachineVec};

use super::GbaLinkedSession;

pub(super) struct GbaActiveSerialTransferScan {
    pub(super) active_transfers: GbaLinkedSessionMachineVec<(usize, GbaSerialTransferRequest)>,
    pub(super) transfer_mode: GbaSerialMode,
}

impl GbaLinkedSession {
    pub fn pending_joybus_host_command_requests(&self) -> Result<GbaLinkedSessionMachineVec<GbaLinkedSessionJoybusHostCommandRequest>, DolrusError> {
        let serial_port_states = self.collect_serial_port_states()?;
        Ok(self.collect_pending_joybus_host_command_requests(&serial_port_states))
    }

    pub(super) fn collect_serial_port_states(&self) -> Result<GbaLinkedSessionMachineVec<GbaSerialPortState>, DolrusError> {
        let mut serial_port_states = GbaLinkedSessionMachineVec::with_capacity(self.machines.len());
        for machine in self.machines.iter() {
            serial_port_states.push(machine.serial_port_state()?);
        }
        Ok(serial_port_states)
    }

    pub(super) fn collect_active_serial_transfers(
        &self,
        serial_port_states: &[GbaSerialPortState],
        mixed_mode_context: &str,
        expected_mode_label: &str,
    ) -> Result<Option<GbaActiveSerialTransferScan>, DolrusError> {
        let mut active_transfers = GbaLinkedSessionMachineVec::new();
        let mut transfer_mode = None;

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            let Some(active_transfer) = serial_port_state.active_transfer() else {
                continue;
            };

            if let Some(expected_transfer_mode) = transfer_mode {
                if active_transfer.mode() != expected_transfer_mode {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed mixed active serial modes {mixed_mode_context}: machine {machine_index} reported {:?}, but the {expected_mode_label} is {:?}",
                        active_transfer.mode(),
                        expected_transfer_mode
                    )));
                }
            } else {
                transfer_mode = Some(active_transfer.mode());
            }

            active_transfers.push((machine_index, active_transfer));
        }

        Ok(transfer_mode.map(|transfer_mode| GbaActiveSerialTransferScan {
            active_transfers,
            transfer_mode,
        }))
    }

    pub(super) fn validate_unsupported_serial_activity(
        &self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Result<(), DolrusError> {
        let single_machine_session = self.machines.len() == 1;

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            let Some(unsupported_activity) = serial_port_state.unsupported_activity() else {
                continue;
            };
            if unsupported_activity == GbaSerialUnsupportedActivity::JoyBus {
                continue;
            }
            if single_machine_session && matches!(unsupported_activity, GbaSerialUnsupportedActivity::Uart | GbaSerialUnsupportedActivity::Gpio) {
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
    ) -> GbaLinkedSessionMachineVec<GbaLinkedSessionJoybusHostCommandRequest> {
        let mut pending_requests = GbaLinkedSessionMachineVec::new();
        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if let Some(request) = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_serial_port_state(
                self.topology_summary.console_handles()[machine_index],
                serial_port_state,
            ) {
                pending_requests.push(request.into());
            }
        }

        pending_requests
    }

    pub(super) fn has_pending_joybus_host_command_request(
        &self,
        serial_port_states: &[GbaSerialPortState],
    ) -> bool {
        serial_port_states
            .iter()
            .enumerate()
            .any(|(machine_index, serial_port_state)| {
                GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_serial_port_state(
                    self.topology_summary.console_handles()[machine_index],
                    serial_port_state,
                )
                .is_some()
            })
    }

    pub(super) fn synchronize_serial_mode_compatibility(
        &mut self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Result<(), DolrusError> {
        let multiplayer_ready = serial_port_states
            .iter()
            .all(|serial_port_state| serial_port_state.mode() == GbaSerialMode::Multiplayer);

        for machine in self.machines.iter_mut() {
            machine.set_serial_multiplayer_ready(multiplayer_ready)?;
        }

        Ok(())
    }
}
