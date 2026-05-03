use common_errors::DolrusError;
use emulation_gba_loader::{GbaProgramLoadReport, GbaProgramLoadRequest, GbaProgramLoader};
use emulation_gba_machine::GbaMachine;
use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId, SessionTopologySummary};
use std::thread;

use super::{GBA_LINKED_MAX_MACHINE_COUNT, GbaLinkedSession};

const GBA_LINKED_MACHINE_LOAD_THREAD_STACK_SIZE: usize = 8 * 1024 * 1024;

struct LoadedMachineSlot {
    machine: GbaMachine,
    load_report: Option<GbaProgramLoadReport>,
}

impl GbaLinkedSession {
    pub fn new(
        session_id: SessionId,
        machine_count: usize,
    ) -> Result<Self, DolrusError> {
        let mut machines = super::super::GbaLinkedSessionMachineVec::new();
        for _machine_index in 0..machine_count {
            machines.push(GbaMachine::new()?);
        }

        let machine_load_reports = machines
            .iter()
            .map(|machine| {
                let Some(boot_path) = machine.loaded_program_boot_path()? else {
                    return Ok(None);
                };

                Ok(Some(GbaProgramLoader::build_machine_load_report(machine, boot_path)?))
            })
            .collect::<Result<super::super::GbaLinkedSessionMachineVec<_>, _>>()?;

        Self::from_machine_parts(session_id, machines, machine_load_reports)
    }

    pub fn from_machines(
        session_id: SessionId,
        machines: Vec<GbaMachine>,
    ) -> Result<Self, DolrusError> {
        let machine_load_reports = machines
            .iter()
            .map(|machine| {
                let Some(boot_path) = machine.loaded_program_boot_path()? else {
                    return Ok(None);
                };

                Ok(Some(GbaProgramLoader::build_machine_load_report(machine, boot_path)?))
            })
            .collect::<Result<super::super::GbaLinkedSessionMachineVec<_>, _>>()?;
        Self::from_machine_parts(session_id, machines.into_iter().collect(), machine_load_reports)
    }

    pub fn from_program_load_requests(
        session_id: SessionId,
        machine_load_requests: &[GbaProgramLoadRequest<'_>],
    ) -> Result<Self, DolrusError> {
        let optional_machine_load_requests = machine_load_requests
            .iter()
            .cloned()
            .map(Some)
            .collect::<super::super::GbaLinkedSessionMachineVec<_>>();
        Self::from_optional_program_load_requests(session_id, &optional_machine_load_requests)
    }

    pub fn from_optional_program_load_requests(
        session_id: SessionId,
        optional_machine_load_requests: &[Option<GbaProgramLoadRequest<'_>>],
    ) -> Result<Self, DolrusError> {
        let (machines, machine_load_reports) = load_optional_machine_slots(optional_machine_load_requests)?;
        Self::from_machine_parts(session_id, machines, machine_load_reports)
    }

    pub fn from_machine_count_and_optional_program_load_requests(
        session_id: SessionId,
        machine_count: usize,
        optional_machine_load_requests: &[Option<GbaProgramLoadRequest<'_>>],
    ) -> Result<Self, DolrusError> {
        if optional_machine_load_requests.len() > machine_count {
            return Err(DolrusError::new(format!(
                "gba linked session expected at most {machine_count} optional program load request slots, but received {}",
                optional_machine_load_requests.len()
            )));
        }

        let mut padded_machine_load_requests = optional_machine_load_requests.to_vec();
        padded_machine_load_requests.resize(machine_count, None);

        Self::from_optional_program_load_requests(session_id, &padded_machine_load_requests)
    }

    pub fn machine(
        &self,
        console_index: usize,
    ) -> Result<&GbaMachine, DolrusError> {
        self.machines
            .get(console_index)
            .ok_or_else(|| console_index_out_of_range_error(console_index, self.machines.len()))
    }

    pub(crate) fn machine_mut(
        &mut self,
        console_index: usize,
    ) -> Result<&mut GbaMachine, DolrusError> {
        let machine_count = self.machines.len();
        self.machines
            .get_mut(console_index)
            .ok_or_else(|| console_index_out_of_range_error(console_index, machine_count))
    }

    pub fn machine_load_report(
        &self,
        console_index: usize,
    ) -> Result<Option<&GbaProgramLoadReport>, DolrusError> {
        self.machine_load_reports
            .get(console_index)
            .map(Option::as_ref)
            .ok_or_else(|| console_index_out_of_range_error(console_index, self.machines.len()))
    }

    pub const fn topology_summary(&self) -> &SessionTopologySummary {
        &self.topology_summary
    }

    pub(super) fn synchronize_topology(&mut self) -> Result<(), DolrusError> {
        let connected_device_count = (self.machines.len() - 1) as u8;
        for (device_index, machine) in self.machines.iter_mut().enumerate() {
            machine.set_serial_connected_device_count(connected_device_count)?;
            machine.set_serial_multiplayer_device_id(device_index as u8)?;
        }

        Ok(())
    }

    fn from_machine_parts(
        session_id: SessionId,
        machines: super::super::GbaLinkedSessionMachineVec<GbaMachine>,
        machine_load_reports: super::super::GbaLinkedSessionMachineVec<Option<GbaProgramLoadReport>>,
    ) -> Result<Self, DolrusError> {
        let machine_count = machines.len();
        if machine_count == 0 || machine_count > GBA_LINKED_MAX_MACHINE_COUNT {
            return Err(invalid_machine_count_error(machine_count));
        }
        if machine_load_reports.len() != machine_count {
            return Err(DolrusError::new(format!(
                "gba linked session expected {machine_count} machine load reports for {machine_count} attached machines, but received {}",
                machine_load_reports.len()
            )));
        }

        let mut session = Self {
            machines: Box::new(machines),
            machine_load_reports: Box::new(machine_load_reports),
            tracked_inflight_transfers: None,
            topology_summary: build_topology_summary(session_id, machine_count),
        };
        session.synchronize_topology()?;

        Ok(session)
    }
}

fn load_optional_machine_slots(
    optional_machine_load_requests: &[Option<GbaProgramLoadRequest<'_>>]
) -> Result<
    (
        super::super::GbaLinkedSessionMachineVec<GbaMachine>,
        super::super::GbaLinkedSessionMachineVec<Option<GbaProgramLoadReport>>,
    ),
    DolrusError,
> {
    if optional_machine_load_requests.len() <= 1 {
        let mut machines = super::super::GbaLinkedSessionMachineVec::new();
        let mut machine_load_reports = super::super::GbaLinkedSessionMachineVec::new();
        for machine_load_request in optional_machine_load_requests {
            let loaded_slot = load_optional_machine_slot(machine_load_request.clone())?;
            machines.push(loaded_slot.machine);
            machine_load_reports.push(loaded_slot.load_report);
        }

        return Ok((machines, machine_load_reports));
    }

    let loaded_slots = thread::scope(|scope| -> Result<super::super::GbaLinkedSessionMachineVec<LoadedMachineSlot>, DolrusError> {
        let mut handles = super::super::GbaLinkedSessionMachineVec::with_capacity(optional_machine_load_requests.len());
        for (machine_index, machine_load_request) in optional_machine_load_requests.iter().cloned().enumerate() {
            let handle = thread::Builder::new()
                .name(format!("gba-linked-session-load-{machine_index}"))
                .stack_size(GBA_LINKED_MACHINE_LOAD_THREAD_STACK_SIZE)
                .spawn_scoped(scope, move || load_optional_machine_slot(machine_load_request))
                .map_err(|error| DolrusError::new(format!("failed to spawn GBA linked session machine load worker {machine_index}: {error}")))?;
            handles.push(handle);
        }

        let mut loaded_slots = super::super::GbaLinkedSessionMachineVec::with_capacity(handles.len());
        let mut first_error = None;
        for (machine_index, handle) in handles.into_iter().enumerate() {
            match handle.join() {
                Ok(Ok(loaded_slot)) => loaded_slots.push(loaded_slot),
                Ok(Err(error)) => {
                    if first_error.is_none() {
                        first_error = Some(error);
                    }
                }
                Err(_panic_payload) => {
                    if first_error.is_none() {
                        first_error = Some(DolrusError::new(format!("GBA linked session machine load worker {machine_index} panicked")));
                    }
                }
            }
        }

        if let Some(error) = first_error {
            return Err(error);
        }

        Ok(loaded_slots)
    })?;

    let mut machines = super::super::GbaLinkedSessionMachineVec::with_capacity(loaded_slots.len());
    let mut machine_load_reports = super::super::GbaLinkedSessionMachineVec::with_capacity(loaded_slots.len());
    for loaded_slot in loaded_slots {
        machines.push(loaded_slot.machine);
        machine_load_reports.push(loaded_slot.load_report);
    }

    Ok((machines, machine_load_reports))
}

fn load_optional_machine_slot(machine_load_request: Option<GbaProgramLoadRequest<'_>>) -> Result<LoadedMachineSlot, DolrusError> {
    match machine_load_request {
        Some(machine_load_request) => {
            let (machine, load_report) = GbaProgramLoader::load_machine(machine_load_request)?;
            Ok(LoadedMachineSlot {
                machine,
                load_report: Some(load_report),
            })
        }
        None => Ok(LoadedMachineSlot {
            machine: GbaMachine::new()?,
            load_report: None,
        }),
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

fn console_index_out_of_range_error(
    console_index: usize,
    machine_count: usize,
) -> DolrusError {
    DolrusError::new(format!(
        "gba linked session console index {console_index} is out of range for {machine_count} attached machines"
    ))
}
