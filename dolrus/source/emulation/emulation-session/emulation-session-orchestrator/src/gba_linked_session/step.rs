use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialTransferRequest};

use crate::{GbaLinkedSessionStepOutcome, GbaMultiplayerLinkStepOutcome, GbaNormalLinkStepOutcome};

use super::{GBA_LINKED_MAX_MACHINE_COUNT, GbaLinkedSession};

#[derive(Clone, Debug, Eq, PartialEq)]
enum GbaLinkedSessionSerialStepPlan {
    None,
    Multiplayer {
        prepared_serial_port_states: Vec<GbaSerialPortState>,
    },
    Normal {
        prepared_serial_port_states: Vec<GbaSerialPortState>,
        transfer_mode: GbaSerialMode,
        propagated_primary_transfer_start: bool,
    },
}

impl GbaLinkedSession {
    pub fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaLinkedSessionStepOutcome, DolrusError> {
        let serial_port_states = self.collect_serial_port_states()?;
        self.validate_tracked_inflight_transfer_state(&serial_port_states)?;
        self.validate_unsupported_serial_activity(&serial_port_states)?;
        let pending_joybus_host_command_requests = self.collect_pending_joybus_host_command_requests(&serial_port_states);
        if !pending_joybus_host_command_requests.is_empty() {
            return Ok(GbaLinkedSessionStepOutcome::new(
                Vec::new(),
                GbaMultiplayerLinkStepOutcome::default(),
                GbaNormalLinkStepOutcome::default(),
                Vec::new(),
                Vec::new(),
                pending_joybus_host_command_requests,
            ));
        }
        self.synchronize_serial_mode_compatibility(&serial_port_states)?;
        let synchronized_serial_port_states = self.collect_serial_port_states()?;
        let serial_step_plan = self.prepare_serial_step(&synchronized_serial_port_states)?;
        let machine_step_outcomes = self
            .machines
            .iter_mut()
            .map(|machine| machine.step(elapsed_cycles))
            .collect::<Result<Vec<_>, _>>()?;
        let completed_frame_publications = self.collect_completed_frame_publications(&machine_step_outcomes)?;
        let completed_frame_events = Self::collect_completed_frame_events(&completed_frame_publications);

        let mut multiplayer_link_step_outcome = GbaMultiplayerLinkStepOutcome::default();
        let mut normal_link_step_outcome = GbaNormalLinkStepOutcome::default();

        match serial_step_plan {
            GbaLinkedSessionSerialStepPlan::None => {}
            GbaLinkedSessionSerialStepPlan::Multiplayer { prepared_serial_port_states } => {
                self.validate_prepared_multiplayer_transfer_state(&prepared_serial_port_states)?;
                multiplayer_link_step_outcome = self.step_multiplayer_link(elapsed_cycles)?;
            }
            GbaLinkedSessionSerialStepPlan::Normal {
                prepared_serial_port_states,
                transfer_mode,
                propagated_primary_transfer_start,
            } => {
                self.validate_prepared_normal_transfer_state(transfer_mode, &prepared_serial_port_states, &machine_step_outcomes)?;
                if propagated_primary_transfer_start {
                    normal_link_step_outcome.record_propagated_primary_transfer_start();
                }
                if let Some(remaining_cycles_after_completion) = self.complete_ready_normal_transfer(transfer_mode, &machine_step_outcomes)? {
                    normal_link_step_outcome.record_completed_transfer(transfer_mode, remaining_cycles_after_completion);
                }
            }
        }

        self.refresh_tracked_inflight_transfer_mode()?;

        Ok(GbaLinkedSessionStepOutcome::new(
            machine_step_outcomes,
            multiplayer_link_step_outcome,
            normal_link_step_outcome,
            completed_frame_events,
            completed_frame_publications,
            Vec::new(),
        ))
    }

    fn prepare_serial_step(
        &mut self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Result<GbaLinkedSessionSerialStepPlan, DolrusError> {
        let active_transfers = serial_port_states
            .iter()
            .enumerate()
            .filter_map(|(machine_index, serial_port_state)| {
                serial_port_state
                    .active_transfer()
                    .map(|active_transfer| (machine_index, active_transfer))
            })
            .collect::<Vec<_>>();
        if active_transfers.is_empty() {
            return Ok(GbaLinkedSessionSerialStepPlan::None);
        }

        let active_transfer_mode = active_transfers[0].1.mode();
        for (machine_index, active_transfer) in active_transfers.iter().copied() {
            if active_transfer.mode() != active_transfer_mode {
                return Err(DolrusError::new(format!(
                    "gba linked session observed mixed active serial modes while stepping: machine {machine_index} reported {:?}, but the active transfer mode is {:?}",
                    active_transfer.mode(),
                    active_transfer_mode
                )));
            }
        }

        match active_transfer_mode {
            GbaSerialMode::Multiplayer => self.prepare_multiplayer_step(serial_port_states),
            GbaSerialMode::Normal8 | GbaSerialMode::Normal32 => self.prepare_normal_transfer_step(active_transfer_mode, serial_port_states, &active_transfers),
            GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => Err(DolrusError::new(format!(
                "gba linked session cannot coordinate active serial mode {:?}",
                active_transfer_mode
            ))),
        }
    }

    fn prepare_multiplayer_step(
        &self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Result<GbaLinkedSessionSerialStepPlan, DolrusError> {
        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.transfer_in_progress() {
                continue;
            }
            if serial_port_state.mode() != GbaSerialMode::Multiplayer {
                return Err(DolrusError::new(format!(
                    "gba linked session cannot coordinate an active multiplayer transfer because machine {machine_index} is configured for {:?}",
                    serial_port_state.mode()
                )));
            }
        }
        if serial_port_states
            .iter()
            .all(|serial_port_state| serial_port_state.active_transfer().is_some())
        {
            self.validate_already_active_multiplayer_topology(serial_port_states)?;
        }

        Ok(GbaLinkedSessionSerialStepPlan::Multiplayer {
            prepared_serial_port_states: serial_port_states.to_vec(),
        })
    }

    fn validate_already_active_multiplayer_topology(
        &self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Result<(), DolrusError> {
        let machine_count = self.machines.len();
        let expected_connected_device_count = (machine_count - 1) as u8;
        let mut seen_device_ids = [false; GBA_LINKED_MAX_MACHINE_COUNT];

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.connected_device_count() != expected_connected_device_count {
                return Err(DolrusError::new(format!(
                    "gba linked session expected connected device count {expected_connected_device_count} for {machine_count} attached machines while coordinating already-active multiplayer transfers, but machine {machine_index} reported {}",
                    serial_port_state.connected_device_count()
                )));
            }

            let device_id = serial_port_state.multiplayer_device_id();
            let device_index = usize::from(device_id);
            if device_index >= machine_count {
                return Err(DolrusError::new(format!(
                    "gba linked session observed multiplayer device id {device_id} outside the {machine_count} attached machines while coordinating already-active multiplayer transfers"
                )));
            }
            if seen_device_ids[device_index] {
                return Err(DolrusError::new(format!(
                    "gba linked session observed duplicate multiplayer device id {device_id} while coordinating already-active multiplayer transfers"
                )));
            }
            seen_device_ids[device_index] = true;
        }

        if !seen_device_ids[..machine_count]
            .iter()
            .all(|device_seen| *device_seen)
        {
            return Err(DolrusError::new(format!(
                "gba linked session expected multiplayer device ids 0..={} across {machine_count} attached machines while coordinating already-active multiplayer transfers",
                machine_count - 1
            )));
        }

        Ok(())
    }

    fn prepare_normal_transfer_step(
        &mut self,
        active_transfer_mode: GbaSerialMode,
        serial_port_states: &[GbaSerialPortState],
        active_transfers: &[(usize, GbaSerialTransferRequest)],
    ) -> Result<GbaLinkedSessionSerialStepPlan, DolrusError> {
        let machine_count = self.machines.len();
        if machine_count < 2 {
            return Err(DolrusError::new(
                "gba linked session cannot coordinate a normal serial transfer with fewer than two attached machines",
            ));
        }

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.mode() != active_transfer_mode {
                return Err(DolrusError::new(format!(
                    "gba linked session cannot coordinate an active {:?} transfer because machine {machine_index} is configured for {:?}",
                    active_transfer_mode,
                    serial_port_state.mode()
                )));
            }
        }

        let Some((_, primary_transfer)) = active_transfers
            .iter()
            .find(|(machine_index, _)| *machine_index == 0)
            .copied()
        else {
            let secondary_machine_index = active_transfers[0].0;
            return Err(DolrusError::new(format!(
                "gba linked session cannot propagate a linked {:?} transfer because machine {secondary_machine_index} became active before machine 0",
                active_transfer_mode
            )));
        };

        if active_transfers.len() == 1 {
            if primary_transfer.remaining_cycle_count() != primary_transfer.total_cycle_count() {
                return Err(DolrusError::new(format!(
                    "gba linked session cannot propagate a linked {:?} transfer start after machine 0 has already advanced its countdown",
                    active_transfer_mode
                )));
            }

            for secondary_machine_index in 1..machine_count {
                self.machine_mut(secondary_machine_index)?
                    .activate_secondary_normal_transfer(primary_transfer.total_cycle_count())?;
            }

            let prepared_serial_port_states = self.collect_serial_port_states()?;
            return Ok(GbaLinkedSessionSerialStepPlan::Normal {
                prepared_serial_port_states,
                transfer_mode: active_transfer_mode,
                propagated_primary_transfer_start: true,
            });
        }

        if active_transfers.len() != machine_count {
            return Err(DolrusError::new(format!(
                "gba linked session observed {} active {:?} transfers across {machine_count} attached machines; expected either only machine 0 to be active before propagation or all machines to be active after propagation",
                active_transfers.len(),
                active_transfer_mode
            )));
        }

        for (machine_index, active_transfer) in active_transfers.iter().copied() {
            if active_transfer.total_cycle_count() != primary_transfer.total_cycle_count() {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose {:?} transfer cycle count {}, but found {}",
                    active_transfer_mode,
                    primary_transfer.total_cycle_count(),
                    active_transfer.total_cycle_count()
                )));
            }
            if active_transfer.remaining_cycle_count() != primary_transfer.remaining_cycle_count() {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose {:?} remaining cycle count {}, but found {}",
                    active_transfer_mode,
                    primary_transfer.remaining_cycle_count(),
                    active_transfer.remaining_cycle_count()
                )));
            }
        }

        Ok(GbaLinkedSessionSerialStepPlan::Normal {
            prepared_serial_port_states: serial_port_states.to_vec(),
            transfer_mode: active_transfer_mode,
            propagated_primary_transfer_start: false,
        })
    }
}
