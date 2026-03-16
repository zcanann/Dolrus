use std::mem;

use common_errors::DolrusError;
use emulation_gba_link::GbaGameBoyPlayerJoybusResponse;
use emulation_gba_loader::{GbaLoadedMachine, GbaProgramLoadReport, GbaProgramLoadRequest, GbaProgramLoader};
use emulation_session_orchestrator::{GbaLinkedSession, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionJoybusHostCommandRequest};
use emulation_session_types::SessionId;

const GBA_ARM7TDMI_BOOTSTRAP_ZERO_PROGRESS_STEP_LIMIT: u32 = 1_000_000;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionStepReport {
    completed_frame_publication_count: usize,
    machine_step_outcome_count: usize,
    pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
}

impl HeadlessGbaLinkedSessionStepReport {
    fn new(
        completed_frame_publication_count: usize,
        machine_step_outcome_count: usize,
        pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
    ) -> Self {
        Self {
            completed_frame_publication_count,
            machine_step_outcome_count,
            pending_joybus_host_command_requests,
        }
    }

    pub fn blocked_on_joybus_host_work(&self) -> bool {
        !self.pending_joybus_host_command_requests.is_empty()
    }

    #[cfg(test)]
    pub const fn completed_frame_publication_count(&self) -> usize {
        self.completed_frame_publication_count
    }

    #[cfg(test)]
    pub const fn machine_step_outcome_count(&self) -> usize {
        self.machine_step_outcome_count
    }

    pub fn pending_joybus_host_command_request_count(&self) -> usize {
        self.pending_joybus_host_command_requests.len()
    }

    pub(crate) fn pending_joybus_host_command_requests(&self) -> &[GbaLinkedSessionJoybusHostCommandRequest] {
        &self.pending_joybus_host_command_requests
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionServicedJoybusCommand {
    request: GbaLinkedSessionJoybusHostCommandRequest,
    response: GbaGameBoyPlayerJoybusResponse,
}

impl HeadlessGbaLinkedSessionServicedJoybusCommand {
    pub(crate) fn new(
        request: GbaLinkedSessionJoybusHostCommandRequest,
        response: GbaGameBoyPlayerJoybusResponse,
    ) -> Self {
        Self { request, response }
    }

    pub const fn request(&self) -> &GbaLinkedSessionJoybusHostCommandRequest {
        &self.request
    }

    pub const fn response(&self) -> &GbaGameBoyPlayerJoybusResponse {
        &self.response
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
    pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
    serviced_joybus_commands: Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>,
    session_step_index: usize,
}

impl HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
    pub(crate) fn new(
        session_step_index: usize,
        pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
        serviced_joybus_commands: Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>,
    ) -> Self {
        Self {
            pending_joybus_host_command_requests,
            serviced_joybus_commands,
            session_step_index,
        }
    }

    pub fn pending_joybus_host_command_request_count(&self) -> usize {
        self.pending_joybus_host_command_requests.len()
    }

    pub fn pending_joybus_host_command_requests(&self) -> &[GbaLinkedSessionJoybusHostCommandRequest] {
        &self.pending_joybus_host_command_requests
    }

    pub fn serviced_joybus_commands(&self) -> &[HeadlessGbaLinkedSessionServicedJoybusCommand] {
        &self.serviced_joybus_commands
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport {
    completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
    session_step_index: Option<usize>,
}

impl HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport {
    pub(crate) fn new(
        session_step_index: Option<usize>,
        completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
    ) -> Self {
        Self {
            completed_frame_publications,
            session_step_index,
        }
    }

    pub fn completed_frame_publication_count(&self) -> usize {
        self.completed_frame_publications.len()
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        &self.completed_frame_publications
    }

    pub const fn session_step_index(&self) -> Option<usize> {
        self.session_step_index
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionRunReport {
    blocked_joybus_host_work_reports: Vec<HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport>,
    completed_frame_publication_batch_reports: Vec<HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport>,
    completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
    session_step_count: usize,
}

impl HeadlessGbaLinkedSessionRunReport {
    pub(crate) fn record_completed_frame_publication_batch(
        &mut self,
        session_step_index: Option<usize>,
        completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
    ) {
        if completed_frame_publications.is_empty() {
            return;
        }

        self.completed_frame_publication_batch_reports
            .push(HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport::new(
                session_step_index,
                completed_frame_publications.clone(),
            ));
        self.completed_frame_publications
            .extend(completed_frame_publications);
    }

    pub(crate) fn record_blocked_on_joybus_host_work(
        &mut self,
        session_step_index: usize,
        pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
        serviced_joybus_commands: Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>,
    ) {
        self.blocked_joybus_host_work_reports
            .push(HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport::new(
                session_step_index,
                pending_joybus_host_command_requests,
                serviced_joybus_commands,
            ));
    }

    pub(crate) fn record_session_step(&mut self) {
        self.session_step_count += 1;
    }

    pub fn blocked_joybus_host_work_reports(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport] {
        &self.blocked_joybus_host_work_reports
    }

    pub fn completed_frame_publication_batch_reports(&self) -> &[HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport] {
        &self.completed_frame_publication_batch_reports
    }

    pub fn completed_frame_publication_count(&self) -> usize {
        self.completed_frame_publications.len()
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        &self.completed_frame_publications
    }

    pub const fn session_step_count(&self) -> usize {
        self.session_step_count
    }
}

#[derive(Debug)]
pub struct HeadlessGbaLinkedSessionDriver {
    linked_session: Box<GbaLinkedSession>,
    queued_completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
}

impl HeadlessGbaLinkedSessionDriver {
    pub fn new(
        session_id: SessionId,
        machine_count: usize,
    ) -> Result<Self, DolrusError> {
        Ok(Self::from_linked_session(GbaLinkedSession::new(session_id, machine_count)?))
    }

    pub fn from_linked_session(linked_session: GbaLinkedSession) -> Self {
        Self {
            linked_session: Box::new(linked_session),
            queued_completed_frame_publications: Vec::new(),
        }
    }

    pub fn from_loaded_machines(
        session_id: SessionId,
        loaded_machines: Vec<GbaLoadedMachine>,
    ) -> Result<Self, DolrusError> {
        Ok(Self::from_linked_session(GbaLinkedSession::from_loaded_machines(session_id, loaded_machines)?))
    }

    pub fn from_optional_loaded_machines(
        session_id: SessionId,
        optional_loaded_machines: Vec<Option<GbaLoadedMachine>>,
    ) -> Result<Self, DolrusError> {
        Ok(Self::from_linked_session(GbaLinkedSession::from_optional_loaded_machines(
            session_id,
            optional_loaded_machines,
        )?))
    }

    pub fn from_program_load_requests(
        session_id: SessionId,
        machine_load_requests: &[GbaProgramLoadRequest<'_>],
    ) -> Result<Self, DolrusError> {
        let loaded_machines = machine_load_requests
            .iter()
            .map(|machine_load_request| GbaProgramLoader::load_machine(*machine_load_request))
            .collect::<Result<Vec<_>, DolrusError>>()?;

        Self::from_loaded_machines(session_id, loaded_machines)
    }

    pub fn from_optional_program_load_requests(
        session_id: SessionId,
        machine_load_requests: &[Option<GbaProgramLoadRequest<'_>>],
    ) -> Result<Self, DolrusError> {
        let optional_loaded_machines = machine_load_requests
            .iter()
            .map(|machine_load_request| {
                (*machine_load_request)
                    .map(GbaProgramLoader::load_machine)
                    .transpose()
            })
            .collect::<Result<Vec<_>, DolrusError>>()?;

        Self::from_optional_loaded_machines(session_id, optional_loaded_machines)
    }

    pub fn linked_session(&self) -> &GbaLinkedSession {
        &self.linked_session
    }

    pub fn machine_load_report(
        &self,
        console_index: usize,
    ) -> Result<Option<&GbaProgramLoadReport>, DolrusError> {
        self.linked_session.machine_load_report(console_index)
    }

    pub fn set_pressed_keys(
        &mut self,
        console_index: usize,
        pressed_keys_mask: u16,
    ) -> Result<bool, DolrusError> {
        self.linked_session
            .set_pressed_keys(console_index, pressed_keys_mask)
    }

    pub(crate) fn step_machine_until_executed_arm7tdmi_instruction_count(
        &mut self,
        console_index: usize,
        target_instruction_count: u32,
    ) -> Result<(), DolrusError> {
        let machine = self.linked_session.machine_mut(console_index)?;
        let mut executed_instruction_count = 0u32;
        let mut consecutive_zero_progress_step_count = 0u32;

        while executed_instruction_count < target_instruction_count {
            let step_outcome = machine.step(1)?;
            let executed_instruction_count_this_step = step_outcome.executed_arm7tdmi_instruction_count();
            if executed_instruction_count_this_step == 0 {
                consecutive_zero_progress_step_count = consecutive_zero_progress_step_count
                    .checked_add(1)
                    .ok_or_else(|| DolrusError::new("app-headless ARM7TDMI bootstrap zero-progress step count overflowed"))?;
                if consecutive_zero_progress_step_count > GBA_ARM7TDMI_BOOTSTRAP_ZERO_PROGRESS_STEP_LIMIT {
                    return Err(DolrusError::new(format!(
                        "app-headless could not bootstrap GBA console {console_index} because machine stepping made no ARM7TDMI progress for {} one-cycle steps",
                        GBA_ARM7TDMI_BOOTSTRAP_ZERO_PROGRESS_STEP_LIMIT
                    )));
                }
                continue;
            }
            consecutive_zero_progress_step_count = 0;
            executed_instruction_count = executed_instruction_count
                .checked_add(executed_instruction_count_this_step)
                .ok_or_else(|| DolrusError::new("app-headless ARM7TDMI bootstrap instruction count overflowed"))?;
            if executed_instruction_count > target_instruction_count {
                return Err(DolrusError::new(format!(
                    "app-headless expected exactly {target_instruction_count} ARM7TDMI bootstrap instructions for GBA console {console_index}, but machine stepping executed {executed_instruction_count}"
                )));
            }
        }

        Ok(())
    }

    pub fn execute_game_boy_player_joybus_command_packet(
        &mut self,
        console_index: usize,
        command_packet: &[u8],
    ) -> Result<([u8; 5], usize), DolrusError> {
        self.linked_session
            .execute_game_boy_player_joybus_command_packet(console_index, command_packet)
    }

    #[cfg(test)]
    pub fn linked_session_mut(&mut self) -> &mut GbaLinkedSession {
        &mut self.linked_session
    }

    pub fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<HeadlessGbaLinkedSessionStepReport, DolrusError> {
        let step_outcome = self.linked_session.step(elapsed_cycles)?;
        let completed_frame_publication_count = step_outcome.completed_frame_publications().len();
        let pending_joybus_host_command_requests = step_outcome.pending_joybus_host_command_requests().to_vec();

        self.queued_completed_frame_publications
            .extend(step_outcome.completed_frame_publications().iter().cloned());

        Ok(HeadlessGbaLinkedSessionStepReport::new(
            completed_frame_publication_count,
            step_outcome.machine_step_outcomes().len(),
            pending_joybus_host_command_requests,
        ))
    }

    pub fn drain_completed_frame_publications(&mut self) -> Vec<GbaLinkedSessionCompletedFramePublication> {
        mem::take(&mut self.queued_completed_frame_publications)
    }

    fn service_next_pending_game_boy_player_joybus_command(&mut self) -> Result<Option<HeadlessGbaLinkedSessionServicedJoybusCommand>, DolrusError> {
        let Some(request) = self
            .linked_session
            .pending_joybus_host_command_requests()?
            .into_iter()
            .next()
        else {
            return Ok(None);
        };

        let command = request.game_boy_player_joybus_command();
        let response = self
            .linked_session
            .execute_pending_game_boy_player_joybus_command(request, command)?;

        Ok(Some(HeadlessGbaLinkedSessionServicedJoybusCommand::new(request, response)))
    }

    pub fn service_pending_game_boy_player_joybus_command_batch(
        &mut self,
        target_request_count: usize,
    ) -> Result<Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>, DolrusError> {
        let mut serviced_commands = Vec::new();

        while serviced_commands.len() < target_request_count {
            let Some(serviced_command) = self.service_next_pending_game_boy_player_joybus_command()? else {
                break;
            };
            serviced_commands.push(serviced_command);
        }

        Ok(serviced_commands)
    }

    pub fn run_until_completed_frame_publication_count(
        &mut self,
        elapsed_cycles_per_step: u32,
        target_completed_frame_publication_count: usize,
    ) -> Result<HeadlessGbaLinkedSessionRunReport, DolrusError> {
        let mut run_report = HeadlessGbaLinkedSessionRunReport::default();
        run_report.record_completed_frame_publication_batch(None, self.drain_completed_frame_publications());

        if run_report.completed_frame_publication_count() >= target_completed_frame_publication_count {
            return Ok(run_report);
        }

        if elapsed_cycles_per_step == 0 {
            return Err(DolrusError::new(format!(
                "app-headless cannot reach {target_completed_frame_publication_count} completed frame publications with a zero-cycle step size"
            )));
        }

        while run_report.completed_frame_publication_count() < target_completed_frame_publication_count {
            let step_report = self.step(elapsed_cycles_per_step)?;
            if step_report.blocked_on_joybus_host_work() {
                let pending_joybus_host_command_requests = step_report.pending_joybus_host_command_requests().to_vec();
                let serviced_joybus_commands = self.service_pending_game_boy_player_joybus_command_batch(pending_joybus_host_command_requests.len())?;
                run_report.record_blocked_on_joybus_host_work(run_report.session_step_count(), pending_joybus_host_command_requests, serviced_joybus_commands);
                continue;
            }

            run_report.record_session_step();
            run_report.record_completed_frame_publication_batch(Some(run_report.session_step_count() - 1), self.drain_completed_frame_publications());
        }

        Ok(run_report)
    }

    pub fn run_for_session_step_count(
        &mut self,
        elapsed_cycles_per_step: u32,
        target_session_step_count: usize,
    ) -> Result<HeadlessGbaLinkedSessionRunReport, DolrusError> {
        let mut run_report = HeadlessGbaLinkedSessionRunReport::default();
        run_report.record_completed_frame_publication_batch(None, self.drain_completed_frame_publications());

        while run_report.session_step_count() < target_session_step_count {
            let step_report = self.step(elapsed_cycles_per_step)?;
            if step_report.blocked_on_joybus_host_work() {
                let pending_joybus_host_command_requests = step_report.pending_joybus_host_command_requests().to_vec();
                let serviced_joybus_commands = self.service_pending_game_boy_player_joybus_command_batch(pending_joybus_host_command_requests.len())?;
                run_report.record_blocked_on_joybus_host_work(run_report.session_step_count(), pending_joybus_host_command_requests, serviced_joybus_commands);
                continue;
            }

            run_report.record_session_step();
            run_report.record_completed_frame_publication_batch(Some(run_report.session_step_count() - 1), self.drain_completed_frame_publications());
        }

        Ok(run_report)
    }

    #[cfg(test)]
    pub fn queued_completed_frame_publication_count(&self) -> usize {
        self.queued_completed_frame_publications.len()
    }
}

#[cfg(test)]
mod tests {
    use emulation_gba_link::GbaGameBoyPlayerJoybusResponse;
    use emulation_gba_loader::GbaProgramLoadRequest;
    use emulation_gba_machine::GbaMachineBootPath;
    use emulation_session_orchestrator::GbaLinkedSessionJoybusHostCommandRequest;
    use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId};

    use super::{HeadlessGbaLinkedSessionDriver, HeadlessGbaLinkedSessionRunReport, HeadlessGbaLinkedSessionServicedJoybusCommand};

    const GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * 160;
    const GBA_NEXT_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * (68 + 160);

    #[test]
    fn from_program_load_requests_builds_a_driver_from_explicit_multiboot_media() {
        std::thread::Builder::new()
            .name("app-headless-gba-load-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(89);
                let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
                let mut driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(
                    session_id,
                    &[GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)],
                )
                .unwrap();

                assert_eq!(
                    driver
                        .linked_session()
                        .topology_summary()
                        .console_handles()
                        .len(),
                    1
                );
                assert_eq!(
                    driver.linked_session().topology_summary().console_handles()[0],
                    ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
                );
                assert_eq!(
                    driver
                        .linked_session()
                        .machine(0)
                        .unwrap()
                        .serial_port_state()
                        .unwrap()
                        .connected_device_count(),
                    0
                );
                assert_eq!(driver.machine_load_report(0).unwrap().unwrap().boot_path(), GbaMachineBootPath::Multiboot);
                assert!(
                    driver
                        .machine_load_report(0)
                        .unwrap()
                        .unwrap()
                        .cartridge_metadata()
                        .is_none()
                );

                let step_outcome = driver
                    .linked_session_mut()
                    .machine_mut(0)
                    .unwrap()
                    .step(1)
                    .unwrap();

                assert_eq!(step_outcome.executed_arm7tdmi_instruction_count(), 1);
                assert_eq!(
                    driver
                        .linked_session()
                        .machine(0)
                        .unwrap()
                        .arm7tdmi_register_file()
                        .read_register(0)
                        .unwrap(),
                    1
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn from_optional_program_load_requests_builds_a_mixed_driver_with_blank_consoles() {
        std::thread::Builder::new()
            .name("app-headless-gba-mixed-load-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(90);
                let bios_bytes = vec![0u8; 0x0000_4000];
                let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
                let driver = HeadlessGbaLinkedSessionDriver::from_optional_program_load_requests(
                    session_id,
                    &[
                        Some(GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes)),
                        None,
                        Some(GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)),
                    ],
                )
                .unwrap();

                assert_eq!(
                    driver
                        .linked_session()
                        .topology_summary()
                        .console_handles()
                        .len(),
                    3
                );
                assert_eq!(
                    driver
                        .linked_session()
                        .machine(0)
                        .unwrap()
                        .serial_port_state()
                        .unwrap()
                        .connected_device_count(),
                    2
                );
                assert_eq!(
                    driver
                        .linked_session()
                        .machine(1)
                        .unwrap()
                        .serial_port_state()
                        .unwrap()
                        .connected_device_count(),
                    2
                );
                assert_eq!(driver.machine_load_report(0).unwrap().unwrap().boot_path(), GbaMachineBootPath::Bios);
                assert!(driver.machine_load_report(1).unwrap().is_none());
                assert_eq!(driver.machine_load_report(2).unwrap().unwrap().boot_path(), GbaMachineBootPath::Multiboot);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn set_pressed_keys_routes_to_the_requested_console_only() {
        let session_id = SessionId(96);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_key_control(0x4000 | 0x0001)
            .unwrap();

        assert!(!driver.set_pressed_keys(0, 0x0001).unwrap());
        assert!(driver.set_pressed_keys(1, 0x0001).unwrap());
    }

    #[test]
    fn step_queues_completed_frame_publications_until_the_owner_drains_them() {
        let session_id = SessionId(81);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

        let first_step_report = driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();
        let second_step_report = driver.step(GBA_NEXT_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

        assert!(!first_step_report.blocked_on_joybus_host_work());
        assert_eq!(first_step_report.completed_frame_publication_count(), 2);
        assert_eq!(first_step_report.machine_step_outcome_count(), 2);
        assert_eq!(first_step_report.pending_joybus_host_command_request_count(), 0);
        assert!(
            first_step_report
                .pending_joybus_host_command_requests()
                .is_empty()
        );
        assert!(!second_step_report.blocked_on_joybus_host_work());
        assert_eq!(second_step_report.completed_frame_publication_count(), 2);
        assert_eq!(second_step_report.machine_step_outcome_count(), 2);
        assert_eq!(second_step_report.pending_joybus_host_command_request_count(), 0);
        assert!(
            second_step_report
                .pending_joybus_host_command_requests()
                .is_empty()
        );
        assert_eq!(driver.queued_completed_frame_publication_count(), 4);

        let publications = driver.drain_completed_frame_publications();

        assert_eq!(publications.len(), 4);
        assert_eq!(publications[0].console_handle(), ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance));
        assert_eq!(publications[1].console_handle(), ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance));
        assert_eq!(publications[0].completed_frame_handoff_count(), 1);
        assert_eq!(publications[1].completed_frame_handoff_count(), 1);
        assert_eq!(publications[0].completed_frame().frame_index().0, 0);
        assert_eq!(publications[1].completed_frame().frame_index().0, 0);
        assert_eq!(publications[2].completed_frame().frame_index().0, 1);
        assert_eq!(publications[3].completed_frame().frame_index().0, 1);
        assert_eq!(
            publications[0]
                .completed_frame()
                .visible_frame()
                .captured_scanline_count(),
            160
        );
        assert_eq!(
            publications[0]
                .completed_frame()
                .visible_frame()
                .color(0, 0)
                .unwrap()
                .raw_value(),
            0
        );
        assert!(driver.drain_completed_frame_publications().is_empty());
        assert_eq!(driver.queued_completed_frame_publication_count(), 0);
    }

    #[test]
    fn step_reports_pending_joybus_host_work_without_queuing_completed_frames() {
        let session_id = SessionId(82);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_transmit_data(0x1122_3344)
            .unwrap();

        let step_report = driver.step(0).unwrap();
        let pending_requests = driver
            .linked_session()
            .pending_joybus_host_command_requests()
            .unwrap();

        assert!(step_report.blocked_on_joybus_host_work());
        assert_eq!(step_report.completed_frame_publication_count(), 0);
        assert_eq!(step_report.machine_step_outcome_count(), 0);
        assert_eq!(step_report.pending_joybus_host_command_request_count(), 1);
        assert_eq!(step_report.pending_joybus_host_command_requests(), pending_requests.as_slice());
        assert_eq!(pending_requests.len(), 1);
        assert_eq!(
            pending_requests[0].console_handle(),
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(pending_requests[0].console_index(), 0);
        assert!(driver.drain_completed_frame_publications().is_empty());
        assert_eq!(driver.queued_completed_frame_publication_count(), 0);
    }

    #[test]
    fn service_pending_game_boy_player_joybus_command_batch_executes_host_work_through_the_session() {
        let session_id = SessionId(83);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_control(0x0040)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_status(0x0030)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_transmit_data(0x1122_3344)
            .unwrap();

        let serviced_commands = driver
            .service_pending_game_boy_player_joybus_command_batch(1)
            .unwrap();
        let follow_up_step_report = driver.step(0).unwrap();

        assert_eq!(serviced_commands.len(), 1);
        assert_eq!(
            serviced_commands[0].request().console_handle(),
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(
            serviced_commands[0].request().game_boy_player_joybus_command(),
            emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Transfer
        );
        assert_eq!(
            serviced_commands[0].response(),
            &GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x1122_3344,
                status: 0x38,
            }
        );
        assert!(!follow_up_step_report.blocked_on_joybus_host_work());
        assert_eq!(follow_up_step_report.machine_step_outcome_count(), 2);
        assert_eq!(
            driver
                .linked_session()
                .pending_joybus_host_command_requests()
                .unwrap(),
            Vec::new()
        );
    }

    #[test]
    fn service_pending_game_boy_player_joybus_command_batch_refreshes_request_snapshots_after_a_blocked_step() {
        let session_id = SessionId(101);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_control(0x0040)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_transmit_data(0x1122_3344)
            .unwrap();

        let step_report = driver.step(0).unwrap();
        let stale_request = step_report.pending_joybus_host_command_requests()[0];

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_status(0x0030)
            .unwrap();
        let refreshed_request = driver
            .linked_session()
            .pending_joybus_host_command_requests()
            .unwrap()[0];

        let serviced_commands = driver
            .service_pending_game_boy_player_joybus_command_batch(step_report.pending_joybus_host_command_request_count())
            .unwrap();
        let follow_up_step_report = driver.step(0).unwrap();

        assert!(step_report.blocked_on_joybus_host_work());
        assert_eq!(step_report.pending_joybus_host_command_request_count(), 1);
        assert_ne!(refreshed_request, stale_request);
        assert_eq!(serviced_commands.len(), 1);
        assert_ne!(*serviced_commands[0].request(), stale_request);
        assert_eq!(*serviced_commands[0].request(), refreshed_request);
        assert_eq!(
            serviced_commands[0].response(),
            &GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x1122_3344,
                status: 0x38,
            }
        );
        assert!(!follow_up_step_report.blocked_on_joybus_host_work());
        assert_eq!(follow_up_step_report.machine_step_outcome_count(), 2);
        assert!(
            driver
                .linked_session()
                .pending_joybus_host_command_requests()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn service_pending_game_boy_player_joybus_command_batch_executes_multiple_pending_host_commands_in_console_order() {
        let session_id = SessionId(102);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_control(0x0040)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_transmit_data(0x1122_3344)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_serial_joybus_control(0x0040)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_serial_joybus_status(0x0030)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_serial_joybus_transmit_data(0x5566_7788)
            .unwrap();

        let step_report = driver.step(0).unwrap();
        let serviced_commands = driver
            .service_pending_game_boy_player_joybus_command_batch(step_report.pending_joybus_host_command_request_count())
            .unwrap();
        let follow_up_step_report = driver.step(0).unwrap();

        assert!(step_report.blocked_on_joybus_host_work());
        assert_eq!(step_report.pending_joybus_host_command_request_count(), 2);
        assert_eq!(
            step_report
                .pending_joybus_host_command_requests()
                .iter()
                .map(|request| request.console_handle())
                .collect::<Vec<_>>(),
            vec![
                ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance),
                ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance),
            ]
        );
        assert_eq!(serviced_commands.len(), 2);
        assert_eq!(
            serviced_commands[0].request().console_handle(),
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(
            serviced_commands[0].response(),
            &GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x1122_3344,
                status: 0x08,
            }
        );
        assert_eq!(
            serviced_commands[1].request().console_handle(),
            ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(
            serviced_commands[1].response(),
            &GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x5566_7788,
                status: 0x38,
            }
        );
        assert!(!follow_up_step_report.blocked_on_joybus_host_work());
        assert_eq!(follow_up_step_report.machine_step_outcome_count(), 2);
        assert!(
            driver
                .linked_session()
                .pending_joybus_host_command_requests()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn service_pending_game_boy_player_joybus_command_batch_limits_work_to_the_requested_pending_batch() {
        let session_id = SessionId(107);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_control(0x0040)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_transmit_data(0x1122_3344)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_serial_joybus_control(0x0040)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_serial_joybus_status(0x0030)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_serial_joybus_transmit_data(0x5566_7788)
            .unwrap();

        let blocked_step_report = driver.step(0).unwrap();
        let first_service_batch = driver
            .service_pending_game_boy_player_joybus_command_batch(1)
            .unwrap();
        let partially_serviced_step_report = driver.step(0).unwrap();
        let second_service_batch = driver
            .service_pending_game_boy_player_joybus_command_batch(1)
            .unwrap();
        let fully_serviced_step_report = driver.step(0).unwrap();

        assert!(blocked_step_report.blocked_on_joybus_host_work());
        assert_eq!(blocked_step_report.pending_joybus_host_command_request_count(), 2);
        assert_eq!(first_service_batch.len(), 1);
        assert_eq!(
            first_service_batch[0].request().console_handle(),
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(
            first_service_batch[0].response(),
            &GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x1122_3344,
                status: 0x08,
            }
        );
        assert!(partially_serviced_step_report.blocked_on_joybus_host_work());
        assert_eq!(partially_serviced_step_report.pending_joybus_host_command_request_count(), 1);
        assert_eq!(
            partially_serviced_step_report.pending_joybus_host_command_requests()[0].console_handle(),
            ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(second_service_batch.len(), 1);
        assert_eq!(
            second_service_batch[0].request().console_handle(),
            ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(
            second_service_batch[0].response(),
            &GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x5566_7788,
                status: 0x38,
            }
        );
        assert!(!fully_serviced_step_report.blocked_on_joybus_host_work());
        assert!(
            driver
                .linked_session()
                .pending_joybus_host_command_requests()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn service_pending_game_boy_player_joybus_command_batch_refreshes_remaining_requests_after_partial_service() {
        let session_id = SessionId(103);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_control(0x0040)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_transmit_data(0x1122_3344)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_serial_joybus_control(0x0040)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_serial_joybus_transmit_data(0x5566_7788)
            .unwrap();

        let step_report = driver.step(0).unwrap();
        let stale_remaining_request = step_report.pending_joybus_host_command_requests()[1];

        let first_serviced_command = driver
            .service_next_pending_game_boy_player_joybus_command()
            .unwrap()
            .unwrap();

        driver
            .linked_session_mut()
            .machine_mut(1)
            .unwrap()
            .write_serial_joybus_status(0x0030)
            .unwrap();

        let remaining_serviced_commands = driver
            .service_pending_game_boy_player_joybus_command_batch(1)
            .unwrap();
        let follow_up_step_report = driver.step(0).unwrap();

        assert!(step_report.blocked_on_joybus_host_work());
        assert_eq!(step_report.pending_joybus_host_command_request_count(), 2);
        assert_eq!(
            step_report
                .pending_joybus_host_command_requests()
                .iter()
                .map(|request| request.console_handle())
                .collect::<Vec<_>>(),
            vec![
                ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance),
                ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance),
            ]
        );
        assert_eq!(
            first_serviced_command.request().console_handle(),
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(
            first_serviced_command.response(),
            &GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x1122_3344,
                status: 0x08,
            }
        );
        assert_eq!(remaining_serviced_commands.len(), 1);
        assert_ne!(*remaining_serviced_commands[0].request(), stale_remaining_request);
        assert_eq!(
            remaining_serviced_commands[0].request().console_handle(),
            ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(
            remaining_serviced_commands[0].response(),
            &GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x5566_7788,
                status: 0x38,
            }
        );
        assert!(!follow_up_step_report.blocked_on_joybus_host_work());
        assert_eq!(follow_up_step_report.machine_step_outcome_count(), 2);
        assert!(
            driver
                .linked_session()
                .pending_joybus_host_command_requests()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn blocked_joybus_host_work_reports_preserve_serviced_command_batches_by_session_step() {
        let session_id = SessionId(104);
        let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
        let transfer_request = GbaLinkedSessionJoybusHostCommandRequest::new(
            console_handle,
            emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Transfer.as_serial_joybus_command(),
            0x0000,
            0x0008,
            0x1122_3344,
        );
        let poll_request = GbaLinkedSessionJoybusHostCommandRequest::new(
            console_handle,
            emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Poll.as_serial_joybus_command(),
            0x0040,
            0x0002,
            0,
        );
        let mut run_report = HeadlessGbaLinkedSessionRunReport::default();

        run_report.record_blocked_on_joybus_host_work(
            0,
            vec![transfer_request],
            vec![HeadlessGbaLinkedSessionServicedJoybusCommand::new(
                transfer_request,
                GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: 0x1122_3344,
                    status: 0x08,
                },
            )],
        );
        run_report.record_blocked_on_joybus_host_work(
            1,
            vec![poll_request],
            vec![HeadlessGbaLinkedSessionServicedJoybusCommand::new(
                poll_request,
                GbaGameBoyPlayerJoybusResponse::Status { status: 0x02 },
            )],
        );

        assert_eq!(run_report.blocked_joybus_host_work_reports().len(), 2);
        assert_eq!(run_report.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
        assert_eq!(
            run_report.blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0]
                .request()
                .game_boy_player_joybus_command(),
            emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Transfer
        );
        assert_eq!(run_report.blocked_joybus_host_work_reports()[1].session_step_index(), 1);
        assert_eq!(
            run_report.blocked_joybus_host_work_reports()[1].serviced_joybus_commands()[0]
                .request()
                .game_boy_player_joybus_command(),
            emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Poll
        );
    }

    #[test]
    fn run_until_completed_frame_publication_count_services_joybus_host_work_and_retries_the_same_step_budget() {
        let session_id = SessionId(84);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_control(0x0040)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_status(0x0030)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_transmit_data(0x1122_3344)
            .unwrap();

        let run_report = driver
            .run_until_completed_frame_publication_count(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT, 1)
            .unwrap();

        assert_eq!(run_report.blocked_joybus_host_work_reports().len(), 1);
        assert_eq!(run_report.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
        assert_eq!(run_report.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_request_count(), 1);
        assert_eq!(
            run_report.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0].console_handle(),
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(
            run_report.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0].game_boy_player_joybus_command(),
            emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Transfer
        );
        assert_eq!(run_report.session_step_count(), 1);
        assert_eq!(
            run_report.blocked_joybus_host_work_reports()[0]
                .serviced_joybus_commands()
                .len(),
            1
        );
        assert_eq!(run_report.completed_frame_publication_count(), 1);
        assert_eq!(run_report.completed_frame_publication_batch_reports().len(), 1);
        assert_eq!(run_report.completed_frame_publication_batch_reports()[0].session_step_index(), Some(0));
        assert_eq!(run_report.completed_frame_publication_batch_reports()[0].completed_frame_publication_count(), 1);
        assert_eq!(
            run_report.blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0]
                .request()
                .console_handle(),
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(
            run_report.blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0].response(),
            &GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x1122_3344,
                status: 0x38,
            }
        );
        assert_eq!(
            run_report.completed_frame_publications()[0]
                .completed_frame()
                .frame_index()
                .0,
            0
        );
        assert_eq!(
            run_report.completed_frame_publications()[0]
                .completed_frame()
                .visible_frame()
                .captured_scanline_count(),
            160
        );
        assert_eq!(driver.queued_completed_frame_publication_count(), 0);
    }

    #[test]
    fn run_until_completed_frame_publication_count_rejects_zero_cycle_steps_when_more_publications_are_needed() {
        let session_id = SessionId(85);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

        let run_error = driver
            .run_until_completed_frame_publication_count(0, 1)
            .unwrap_err();

        assert_eq!(
            run_error.message(),
            "app-headless cannot reach 1 completed frame publications with a zero-cycle step size"
        );
    }

    #[test]
    fn run_for_session_step_count_advances_a_fixed_number_of_successful_steps_without_requiring_new_frames() {
        let session_id = SessionId(86);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

        let run_report = driver
            .run_for_session_step_count(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT, 2)
            .unwrap();

        assert_eq!(run_report.blocked_joybus_host_work_reports().len(), 0);
        assert_eq!(run_report.session_step_count(), 2);
        assert_eq!(run_report.completed_frame_publication_count(), 1);
        assert_eq!(run_report.completed_frame_publication_batch_reports().len(), 1);
        assert_eq!(run_report.completed_frame_publication_batch_reports()[0].session_step_index(), Some(0));
        assert_eq!(
            run_report.completed_frame_publications()[0]
                .completed_frame()
                .frame_index()
                .0,
            0
        );
        assert_eq!(driver.queued_completed_frame_publication_count(), 0);
    }

    #[test]
    fn run_for_session_step_count_allows_zero_cycle_batches() {
        let session_id = SessionId(87);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

        let run_report = driver.run_for_session_step_count(0, 3).unwrap();

        assert_eq!(run_report.blocked_joybus_host_work_reports().len(), 0);
        assert_eq!(run_report.session_step_count(), 3);
        assert_eq!(run_report.completed_frame_publication_count(), 0);
        assert!(
            run_report
                .completed_frame_publication_batch_reports()
                .is_empty()
        );
        assert!(run_report.completed_frame_publications().is_empty());
    }

    #[test]
    fn run_for_session_step_count_services_joybus_host_work_before_counting_a_successful_step() {
        let session_id = SessionId(88);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_control(0x0040)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_status(0x0030)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_transmit_data(0x1122_3344)
            .unwrap();

        let run_report = driver.run_for_session_step_count(0, 1).unwrap();

        assert_eq!(run_report.blocked_joybus_host_work_reports().len(), 1);
        assert_eq!(run_report.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
        assert_eq!(run_report.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_request_count(), 1);
        assert_eq!(
            run_report.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0].console_handle(),
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(run_report.session_step_count(), 1);
        assert_eq!(
            run_report.blocked_joybus_host_work_reports()[0]
                .serviced_joybus_commands()
                .len(),
            1
        );
        assert_eq!(
            run_report.blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0].response(),
            &GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x1122_3344,
                status: 0x38,
            }
        );
    }
}
