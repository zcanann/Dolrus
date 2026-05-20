use common_errors::DolrusError;
use emulation_gba_loader::{GbaProgramLoadReport, GbaProgramLoadRequest, GbaProgramLoader};
use emulation_gba_machine::GbaMachine;
use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId, SessionTopologySummary};
use rayon::prelude::*;
use std::panic::{self, AssertUnwindSafe};

use super::{GBA_LINKED_MAX_MACHINE_COUNT, GbaLinkedSession};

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

    pub fn from_repeated_program_load_request(
        session_id: SessionId,
        machine_count: usize,
        machine_load_request: GbaProgramLoadRequest<'_>,
    ) -> Result<Self, DolrusError> {
        if machine_count == 0 || machine_count > GBA_LINKED_MAX_MACHINE_COUNT {
            return Err(invalid_machine_count_error(machine_count));
        }

        let (machines, machine_load_reports) = load_repeated_machine_slots(machine_count, machine_load_request)?;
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

        let (machines, machine_load_reports) = load_padded_optional_machine_slots(machine_count, optional_machine_load_requests)?;
        Self::from_machine_parts(session_id, machines, machine_load_reports)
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
            machines,
            machine_load_reports,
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
    load_padded_optional_machine_slots(optional_machine_load_requests.len(), optional_machine_load_requests)
}

fn load_padded_optional_machine_slots(
    machine_count: usize,
    optional_machine_load_requests: &[Option<GbaProgramLoadRequest<'_>>],
) -> Result<
    (
        super::super::GbaLinkedSessionMachineVec<GbaMachine>,
        super::super::GbaLinkedSessionMachineVec<Option<GbaProgramLoadReport>>,
    ),
    DolrusError,
> {
    let loaded_slot_results: super::super::GbaLinkedSessionMachineVec<_> = (0..machine_count)
        .into_par_iter()
        .map(|machine_index| {
            let machine_load_request = optional_machine_load_requests
                .get(machine_index)
                .cloned()
                .unwrap_or(None);
            panic::catch_unwind(AssertUnwindSafe(|| load_optional_machine_slot(machine_load_request)))
                .unwrap_or_else(|_panic_payload| Err(DolrusError::new(format!("GBA linked session machine load worker {machine_index} panicked"))))
        })
        .collect();

    collect_loaded_machine_slot_results(loaded_slot_results)
}

fn load_repeated_machine_slots(
    machine_count: usize,
    machine_load_request: GbaProgramLoadRequest<'_>,
) -> Result<
    (
        super::super::GbaLinkedSessionMachineVec<GbaMachine>,
        super::super::GbaLinkedSessionMachineVec<Option<GbaProgramLoadReport>>,
    ),
    DolrusError,
> {
    let loaded_slot_results: super::super::GbaLinkedSessionMachineVec<_> = (0..machine_count)
        .into_par_iter()
        .map(|machine_index| {
            let machine_load_request = machine_load_request.clone();
            panic::catch_unwind(AssertUnwindSafe(|| load_optional_machine_slot(Some(machine_load_request))))
                .unwrap_or_else(|_panic_payload| Err(DolrusError::new(format!("GBA linked session machine load worker {machine_index} panicked"))))
        })
        .collect();

    collect_loaded_machine_slot_results(loaded_slot_results)
}

fn collect_loaded_machine_slot_results(
    loaded_slot_results: super::super::GbaLinkedSessionMachineVec<Result<LoadedMachineSlot, DolrusError>>
) -> Result<
    (
        super::super::GbaLinkedSessionMachineVec<GbaMachine>,
        super::super::GbaLinkedSessionMachineVec<Option<GbaProgramLoadReport>>,
    ),
    DolrusError,
> {
    let loaded_slot_count = loaded_slot_results.len();
    let mut machines = super::super::GbaLinkedSessionMachineVec::with_capacity(loaded_slot_count);
    let mut machine_load_reports = super::super::GbaLinkedSessionMachineVec::with_capacity(loaded_slot_count);
    for loaded_slot_result in loaded_slot_results {
        let loaded_slot = loaded_slot_result?;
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
