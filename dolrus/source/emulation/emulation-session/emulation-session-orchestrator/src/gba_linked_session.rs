use common_errors::DolrusError;
use emulation_gba_machine::GbaMachine;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialTransferCompletion, GbaSerialTransferRequest, GbaSerialUnsupportedActivity};
use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId, SessionTopologySummary};

use crate::{
    GbaLinkedSessionCompletedFrameEvent, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionStepOutcome,
    GbaMultiplayerLinkStepOutcome, GbaNormalLinkStepOutcome,
};

const GBA_LINKED_MAX_MACHINE_COUNT: usize = 4;
const GBA_MULTIPLAYER_EMPTY_SLOT_VALUE: u16 = 0xFFFF;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaLinkedSessionSerialStepPlan {
    None,
    Multiplayer,
    Normal {
        transfer_mode: GbaSerialMode,
        propagated_primary_transfer_start: bool,
    },
}

#[derive(Debug)]
pub struct GbaLinkedSession {
    machines: Vec<GbaMachine>,
    tracked_inflight_transfer_mode: Option<GbaSerialMode>,
    topology_summary: SessionTopologySummary,
}

impl GbaLinkedSession {
    pub fn new(
        session_id: SessionId,
        machine_count: usize,
    ) -> Result<Self, DolrusError> {
        if machine_count == 0 || machine_count > GBA_LINKED_MAX_MACHINE_COUNT {
            return Err(DolrusError::new(format!(
                "gba linked session supports 1..={GBA_LINKED_MAX_MACHINE_COUNT} attached machines, but {machine_count} were requested"
            )));
        }

        let mut machines = Vec::with_capacity(machine_count);
        let mut topology_summary = SessionTopologySummary::new(session_id);
        for machine_index in 0..machine_count {
            machines.push(GbaMachine::new()?);
            topology_summary.attach_console(ConsoleHandle::new(session_id, machine_index as u8, ConsoleKind::GameBoyAdvance));
        }

        let mut session = Self {
            machines,
            tracked_inflight_transfer_mode: None,
            topology_summary,
        };
        session.synchronize_topology()?;

        Ok(session)
    }

    pub fn machine(
        &self,
        console_index: usize,
    ) -> Result<&GbaMachine, DolrusError> {
        let machine_count = self.machines.len();
        self.machines.get(console_index).ok_or_else(|| {
            DolrusError::new(format!(
                "gba linked session console index {console_index} is out of range for {machine_count} attached machines"
            ))
        })
    }

    pub fn machine_mut(
        &mut self,
        console_index: usize,
    ) -> Result<&mut GbaMachine, DolrusError> {
        let machine_count = self.machines.len();
        self.machines.get_mut(console_index).ok_or_else(|| {
            DolrusError::new(format!(
                "gba linked session console index {console_index} is out of range for {machine_count} attached machines"
            ))
        })
    }

    pub const fn topology_summary(&self) -> &SessionTopologySummary {
        &self.topology_summary
    }

    pub fn pending_joybus_host_command_requests(&self) -> Result<Vec<GbaLinkedSessionJoybusHostCommandRequest>, DolrusError> {
        let serial_port_states = self.collect_serial_port_states()?;
        Ok(self.collect_pending_joybus_host_command_requests(&serial_port_states))
    }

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
        let serial_step_plan = self.prepare_serial_step(&serial_port_states)?;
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
            GbaLinkedSessionSerialStepPlan::Multiplayer => {
                multiplayer_link_step_outcome = self.step_multiplayer_link(elapsed_cycles)?;
            }
            GbaLinkedSessionSerialStepPlan::Normal {
                transfer_mode,
                propagated_primary_transfer_start,
            } => {
                if propagated_primary_transfer_start {
                    normal_link_step_outcome.record_propagated_primary_transfer_start();
                }
                if self.complete_ready_normal_transfer(transfer_mode)? {
                    normal_link_step_outcome.record_completed_transfer(transfer_mode);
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

    fn collect_serial_port_states(&self) -> Result<Vec<GbaSerialPortState>, DolrusError> {
        self.machines
            .iter()
            .map(GbaMachine::serial_port_state)
            .collect::<Result<Vec<_>, _>>()
    }

    fn collect_completed_frame_events(completed_frame_publications: &[GbaLinkedSessionCompletedFramePublication]) -> Vec<GbaLinkedSessionCompletedFrameEvent> {
        completed_frame_publications
            .iter()
            .map(|completed_frame_publication| {
                GbaLinkedSessionCompletedFrameEvent::new(
                    completed_frame_publication.console_handle(),
                    completed_frame_publication.completed_frame_handoff_count(),
                    completed_frame_publication.completed_frame().frame_index(),
                )
            })
            .collect()
    }

    fn collect_completed_frame_publications(
        &self,
        machine_step_outcomes: &[emulation_gba_machine::GbaMachineStepOutcome],
    ) -> Result<Vec<GbaLinkedSessionCompletedFramePublication>, DolrusError> {
        machine_step_outcomes
            .iter()
            .enumerate()
            .filter(|(_, machine_step_outcome)| machine_step_outcome.completed_frame_handoff_count() != 0)
            .map(|(machine_index, machine_step_outcome)| {
                let latest_completed_frame_index = machine_step_outcome.latest_completed_frame_index().ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba linked session machine {machine_index} reported completed frame handoffs without exposing the latest completed frame index"
                    ))
                })?;
                let completed_frame = self.machines[machine_index]
                    .completed_frame()
                    .cloned()
                    .ok_or_else(|| {
                        DolrusError::new(format!(
                            "gba linked session machine {machine_index} reported completed frame handoffs without publishing a retained completed frame snapshot"
                        ))
                    })?;
                if completed_frame.frame_index() != latest_completed_frame_index {
                    return Err(DolrusError::new(format!(
                        "gba linked session machine {machine_index} retained completed frame index {:?}, but the machine step outcome reported {:?}",
                        completed_frame.frame_index(),
                        latest_completed_frame_index
                    )));
                }

                Ok(GbaLinkedSessionCompletedFramePublication::new(
                    self.topology_summary.console_handles()[machine_index],
                    machine_step_outcome.completed_frame_handoff_count(),
                    completed_frame,
                ))
            })
            .collect()
    }

    fn validate_tracked_inflight_transfer_state(
        &mut self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Result<(), DolrusError> {
        let Some(tracked_inflight_transfer_mode) = self.tracked_inflight_transfer_mode else {
            return Ok(());
        };

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.mode() != tracked_inflight_transfer_mode {
                self.tracked_inflight_transfer_mode = None;
                return Err(DolrusError::new(format!(
                    "gba linked session observed machine {machine_index} switch serial mode from {:?} to {:?} while a linked {:?} transfer was in progress",
                    tracked_inflight_transfer_mode,
                    serial_port_state.mode(),
                    tracked_inflight_transfer_mode
                )));
            }
        }

        let active_transfer_count = serial_port_states
            .iter()
            .filter(|serial_port_state| serial_port_state.active_transfer().is_some())
            .count();
        if active_transfer_count == serial_port_states.len() {
            return Ok(());
        }

        self.tracked_inflight_transfer_mode = None;
        if active_transfer_count == 0 {
            return Err(DolrusError::new(format!(
                "gba linked session observed an in-flight {:?} transfer disappear before the session owner completed it",
                tracked_inflight_transfer_mode
            )));
        }

        Err(DolrusError::new(format!(
            "gba linked session observed only {active_transfer_count} of {} attached machines still reporting an in-flight {:?} transfer before the session owner completed it",
            serial_port_states.len(),
            tracked_inflight_transfer_mode
        )))
    }

    fn validate_unsupported_serial_activity(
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

    fn collect_pending_joybus_host_command_requests(
        &self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Vec<GbaLinkedSessionJoybusHostCommandRequest> {
        serial_port_states
            .iter()
            .enumerate()
            .filter_map(|(machine_index, serial_port_state)| {
                serial_port_state
                    .pending_joybus_host_command()
                    .map(|command| GbaLinkedSessionJoybusHostCommandRequest::new(self.topology_summary.console_handles()[machine_index], command))
            })
            .collect()
    }

    fn synchronize_serial_mode_compatibility(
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
            GbaSerialMode::Multiplayer => self.prepare_multiplayer_step(&serial_port_states),
            GbaSerialMode::Normal8 | GbaSerialMode::Normal32 => self.prepare_normal_transfer_step(active_transfer_mode, &serial_port_states, &active_transfers),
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

        Ok(GbaLinkedSessionSerialStepPlan::Multiplayer)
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

            return Ok(GbaLinkedSessionSerialStepPlan::Normal {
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
            transfer_mode: active_transfer_mode,
            propagated_primary_transfer_start: false,
        })
    }

    fn complete_ready_normal_transfer(
        &mut self,
        transfer_mode: GbaSerialMode,
    ) -> Result<bool, DolrusError> {
        let active_transfers = self.collect_active_normal_transfers(transfer_mode)?;
        if active_transfers
            .iter()
            .any(|(_, active_transfer)| !active_transfer.ready_to_finish())
        {
            return Ok(false);
        }

        match transfer_mode {
            GbaSerialMode::Normal8 => self.finish_ready_normal_8_transfer(active_transfers),
            GbaSerialMode::Normal32 => self.finish_ready_normal_32_transfer(active_transfers),
            GbaSerialMode::Multiplayer | GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => Err(DolrusError::new(
                "gba linked session attempted to finish a non-normal transfer through the normal coordination seam",
            )),
        }
    }

    fn collect_active_normal_transfers(
        &self,
        transfer_mode: GbaSerialMode,
    ) -> Result<Vec<(usize, GbaSerialTransferRequest)>, DolrusError> {
        let machine_count = self.machines.len();
        let mut active_transfers = Vec::with_capacity(machine_count);
        for (machine_index, machine) in self.machines.iter().enumerate() {
            let Some(active_transfer) = machine.active_serial_transfer()? else {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to have an active {:?} transfer while coordinating a linked normal transfer",
                    transfer_mode
                )));
            };
            if active_transfer.mode() != transfer_mode {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to have an active {:?} transfer, but found {:?}",
                    transfer_mode,
                    active_transfer.mode()
                )));
            }
            active_transfers.push((machine_index, active_transfer));
        }

        Ok(active_transfers)
    }

    fn finish_ready_normal_8_transfer(
        &mut self,
        active_transfers: Vec<(usize, GbaSerialTransferRequest)>,
    ) -> Result<bool, DolrusError> {
        for (machine_index, _) in &active_transfers {
            let received_value = if *machine_index == 0 {
                0xFF
            } else {
                match active_transfers[*machine_index - 1].1 {
                    GbaSerialTransferRequest::Normal8 { send_data, .. } => send_data,
                    GbaSerialTransferRequest::Multiplayer { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
                        return Err(DolrusError::new(
                            "gba linked session encountered a non-normal-8 transfer while finishing a linked normal 8-bit transfer",
                        ));
                    }
                }
            };
            self.machine_mut(*machine_index)?
                .finish_serial_transfer(GbaSerialTransferCompletion::Normal8 { received_value })?;
        }

        Ok(true)
    }

    fn finish_ready_normal_32_transfer(
        &mut self,
        active_transfers: Vec<(usize, GbaSerialTransferRequest)>,
    ) -> Result<bool, DolrusError> {
        for (machine_index, _) in &active_transfers {
            let received_value = if *machine_index == 0 {
                0xFFFF_FFFF
            } else {
                match active_transfers[*machine_index - 1].1 {
                    GbaSerialTransferRequest::Normal32 { send_data, .. } => send_data,
                    GbaSerialTransferRequest::Multiplayer { .. } | GbaSerialTransferRequest::Normal8 { .. } => {
                        return Err(DolrusError::new(
                            "gba linked session encountered a non-normal-32 transfer while finishing a linked normal 32-bit transfer",
                        ));
                    }
                }
            };
            self.machine_mut(*machine_index)?
                .finish_serial_transfer(GbaSerialTransferCompletion::Normal32 { received_value })?;
        }

        Ok(true)
    }

    fn step_multiplayer_link(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaMultiplayerLinkStepOutcome, DolrusError> {
        let mut step_outcome = GbaMultiplayerLinkStepOutcome::default();
        if self.propagate_master_multiplayer_transfer_start()? {
            step_outcome.record_propagated_master_transfer_start();
        }

        if elapsed_cycles != 0 {
            for machine in &mut self.machines {
                machine.advance_serial_transfer_cycles(elapsed_cycles);
            }
        }

        if self.complete_ready_multiplayer_transfer()? {
            step_outcome.record_completed_transfer();
        }

        Ok(step_outcome)
    }

    fn refresh_tracked_inflight_transfer_mode(&mut self) -> Result<(), DolrusError> {
        let serial_port_states = self.collect_serial_port_states()?;
        let mut active_transfer_count = 0;
        let mut active_transfer_mode = None;

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            let Some(active_transfer) = serial_port_state.active_transfer() else {
                continue;
            };

            active_transfer_count += 1;
            if let Some(expected_transfer_mode) = active_transfer_mode {
                if active_transfer.mode() != expected_transfer_mode {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed mixed active serial modes while refreshing transfer tracking: machine {machine_index} reported {:?}, but the tracked mode is {:?}",
                        active_transfer.mode(),
                        expected_transfer_mode
                    )));
                }
            } else {
                active_transfer_mode = Some(active_transfer.mode());
            }
        }

        if active_transfer_count != 0 && active_transfer_count != serial_port_states.len() {
            return Err(DolrusError::new(format!(
                "gba linked session observed only {active_transfer_count} of {} attached machines still reporting an active linked transfer while refreshing session-owned transfer tracking",
                serial_port_states.len()
            )));
        }

        self.tracked_inflight_transfer_mode = active_transfer_mode;
        Ok(())
    }

    fn propagate_master_multiplayer_transfer_start(&mut self) -> Result<bool, DolrusError> {
        let serial_port_states = self
            .machines
            .iter()
            .map(GbaMachine::serial_port_state)
            .collect::<Result<Vec<_>, _>>()?;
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

            let configured_cycle_count = serial_port_states[machine_index]
                .transfer_cycle_count()
                .ok_or_else(|| {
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

    fn complete_ready_multiplayer_transfer(&mut self) -> Result<bool, DolrusError> {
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
            return Ok(false);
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

        for machine in &mut self.machines {
            machine.finish_serial_transfer(GbaSerialTransferCompletion::Multiplayer { received_data })?;
        }

        Ok(true)
    }

    fn synchronize_topology(&mut self) -> Result<(), DolrusError> {
        let connected_device_count = (self.machines.len() - 1) as u8;
        for (device_index, machine) in self.machines.iter_mut().enumerate() {
            machine.set_serial_connected_device_count(connected_device_count)?;
            machine.set_serial_multiplayer_device_id(device_index as u8)?;
        }

        Ok(())
    }
}
