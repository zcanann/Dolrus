use common_errors::DolrusError;
use emulation_gba_link::{GbaMultiplayerLink, GbaMultiplayerLinkStepOutcome};
use emulation_gba_machine::GbaMachine;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialTransferCompletion, GbaSerialTransferRequest};
use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId, SessionTopologySummary};

use crate::{GbaLinkedSessionStepOutcome, GbaNormalLinkStepOutcome};

const GBA_LINKED_MAX_MACHINE_COUNT: usize = 4;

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
    multiplayer_link: GbaMultiplayerLink,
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
            multiplayer_link: GbaMultiplayerLink::new(),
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

    pub fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaLinkedSessionStepOutcome, DolrusError> {
        self.synchronize_serial_mode_compatibility()?;
        let serial_step_plan = self.prepare_serial_step()?;
        let machine_step_outcomes = self
            .machines
            .iter_mut()
            .map(|machine| machine.step(elapsed_cycles))
            .collect::<Result<Vec<_>, _>>()?;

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

        Ok(GbaLinkedSessionStepOutcome::new(
            machine_step_outcomes,
            multiplayer_link_step_outcome,
            normal_link_step_outcome,
        ))
    }

    fn synchronize_serial_mode_compatibility(&mut self) -> Result<(), DolrusError> {
        let serial_port_states = self
            .machines
            .iter()
            .map(GbaMachine::serial_port_state)
            .collect::<Result<Vec<_>, _>>()?;
        let multiplayer_ready = serial_port_states
            .iter()
            .all(|serial_port_state| serial_port_state.mode() == GbaSerialMode::Multiplayer);

        for machine in &mut self.machines {
            machine.set_serial_multiplayer_ready(multiplayer_ready)?;
        }

        Ok(())
    }

    fn prepare_serial_step(&mut self) -> Result<GbaLinkedSessionSerialStepPlan, DolrusError> {
        let serial_port_states = self
            .machines
            .iter()
            .map(GbaMachine::serial_port_state)
            .collect::<Result<Vec<_>, _>>()?;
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
        let multiplayer_link = self.multiplayer_link;
        let mut attached_machines = self.machines.iter_mut().collect::<Vec<_>>();

        multiplayer_link.step_transfer_cycles(attached_machines.as_mut_slice(), elapsed_cycles)
    }

    fn synchronize_topology(&mut self) -> Result<(), DolrusError> {
        let multiplayer_link = self.multiplayer_link;
        let mut attached_machines = self.machines.iter_mut().collect::<Vec<_>>();

        multiplayer_link.synchronize_attached_machines(attached_machines.as_mut_slice())
    }
}
