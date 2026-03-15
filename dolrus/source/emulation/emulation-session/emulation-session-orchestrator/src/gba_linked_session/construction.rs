use common_errors::DolrusError;
use emulation_gba_machine::GbaMachine;
use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId, SessionTopologySummary};

use super::{GBA_LINKED_MAX_MACHINE_COUNT, GbaLinkedSession};

impl GbaLinkedSession {
    pub fn new(
        session_id: SessionId,
        machine_count: usize,
    ) -> Result<Self, DolrusError> {
        let mut machines = Vec::with_capacity(machine_count);
        for _machine_index in 0..machine_count {
            machines.push(GbaMachine::new()?);
        }

        Self::from_machines(session_id, machines)
    }

    pub fn from_machines(
        session_id: SessionId,
        machines: Vec<GbaMachine>,
    ) -> Result<Self, DolrusError> {
        let machine_count = machines.len();
        if machine_count == 0 || machine_count > GBA_LINKED_MAX_MACHINE_COUNT {
            return Err(invalid_machine_count_error(machine_count));
        }

        let mut session = Self {
            machines,
            tracked_inflight_transfer_mode: None,
            topology_summary: build_topology_summary(session_id, machine_count),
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

    fn synchronize_topology(&mut self) -> Result<(), DolrusError> {
        let connected_device_count = (self.machines.len() - 1) as u8;
        for (device_index, machine) in self.machines.iter_mut().enumerate() {
            machine.set_serial_connected_device_count(connected_device_count)?;
            machine.set_serial_multiplayer_device_id(device_index as u8)?;
        }

        Ok(())
    }
}

fn build_topology_summary(
    session_id: SessionId,
    machine_count: usize,
) -> SessionTopologySummary {
    let mut topology_summary = SessionTopologySummary::new(session_id);
    for machine_index in 0..machine_count {
        topology_summary.attach_console(ConsoleHandle::new(session_id, machine_index as u8, ConsoleKind::GameBoyAdvance));
    }

    topology_summary
}

fn invalid_machine_count_error(machine_count: usize) -> DolrusError {
    DolrusError::new(format!(
        "gba linked session supports 1..={GBA_LINKED_MAX_MACHINE_COUNT} attached machines, but {machine_count} were requested"
    ))
}
