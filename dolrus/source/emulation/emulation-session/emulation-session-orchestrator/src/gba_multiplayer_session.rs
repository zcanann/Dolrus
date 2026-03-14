use common_errors::DolrusError;
use emulation_gba_link::{GbaMultiplayerLink, GbaMultiplayerLinkStepOutcome};
use emulation_gba_machine::GbaMachine;
use emulation_gba_serial::GbaSerialMode;
use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId, SessionTopologySummary};

use crate::GbaMultiplayerSessionStepOutcome;

const GBA_MULTIPLAYER_MAX_MACHINE_COUNT: usize = 4;

#[derive(Debug)]
pub struct GbaMultiplayerSession {
    link: GbaMultiplayerLink,
    machines: Vec<GbaMachine>,
    topology_summary: SessionTopologySummary,
}

impl GbaMultiplayerSession {
    pub fn new(
        session_id: SessionId,
        machine_count: usize,
    ) -> Result<Self, DolrusError> {
        if machine_count == 0 || machine_count > GBA_MULTIPLAYER_MAX_MACHINE_COUNT {
            return Err(DolrusError::new(format!(
                "gba multiplayer session supports 1..={GBA_MULTIPLAYER_MAX_MACHINE_COUNT} attached machines, but {machine_count} were requested"
            )));
        }

        let mut machines = Vec::with_capacity(machine_count);
        let mut topology_summary = SessionTopologySummary::new(session_id);
        for machine_index in 0..machine_count {
            machines.push(GbaMachine::new()?);
            topology_summary.attach_console(ConsoleHandle::new(session_id, machine_index as u8, ConsoleKind::GameBoyAdvance));
        }

        let mut session = Self {
            link: GbaMultiplayerLink::new(),
            machines,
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
                "gba multiplayer session console index {console_index} is out of range for {machine_count} attached machines"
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
                "gba multiplayer session console index {console_index} is out of range for {machine_count} attached machines"
            ))
        })
    }

    pub const fn topology_summary(&self) -> &SessionTopologySummary {
        &self.topology_summary
    }

    pub fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaMultiplayerSessionStepOutcome, DolrusError> {
        let should_step_multiplayer_link = self.requires_multiplayer_link_step()?;
        let machine_step_outcomes = self
            .machines
            .iter_mut()
            .map(|machine| machine.step(elapsed_cycles))
            .collect::<Result<Vec<_>, _>>()?;
        let link_step_outcome = if should_step_multiplayer_link {
            self.step_multiplayer_link(elapsed_cycles)?
        } else {
            GbaMultiplayerLinkStepOutcome::default()
        };

        Ok(GbaMultiplayerSessionStepOutcome::new(machine_step_outcomes, link_step_outcome))
    }

    fn requires_multiplayer_link_step(&self) -> Result<bool, DolrusError> {
        let serial_port_states = self
            .machines
            .iter()
            .map(GbaMachine::serial_port_state)
            .collect::<Result<Vec<_>, _>>()?;
        let any_transfer_active = serial_port_states
            .iter()
            .any(|serial_port_state| serial_port_state.transfer_in_progress());
        if !any_transfer_active {
            return Ok(false);
        }

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.mode() != GbaSerialMode::Multiplayer {
                return Err(DolrusError::new(format!(
                    "gba multiplayer session cannot step an active linked transfer because machine {machine_index} is configured for {:?}; only multiplayer serial mode is supported here",
                    serial_port_state.mode()
                )));
            }
        }

        Ok(true)
    }

    fn step_multiplayer_link(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaMultiplayerLinkStepOutcome, DolrusError> {
        let link = self.link;
        let mut attached_machines = self.machines.iter_mut().collect::<Vec<_>>();

        link.step_transfer_cycles(attached_machines.as_mut_slice(), elapsed_cycles)
    }

    fn synchronize_topology(&mut self) -> Result<(), DolrusError> {
        let link = self.link;
        let mut attached_machines = self.machines.iter_mut().collect::<Vec<_>>();

        link.synchronize_attached_machines(attached_machines.as_mut_slice())
    }
}
