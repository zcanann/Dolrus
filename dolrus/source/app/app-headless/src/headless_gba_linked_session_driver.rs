use std::mem;

use common_errors::DolrusError;
use emulation_session_orchestrator::{GbaLinkedSession, GbaLinkedSessionCompletedFramePublication};
use emulation_session_types::SessionId;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionStepReport {
    blocked_on_joybus_host_work: bool,
    completed_frame_publication_count: usize,
    machine_step_outcome_count: usize,
    pending_joybus_host_command_request_count: usize,
}

impl HeadlessGbaLinkedSessionStepReport {
    fn new(
        blocked_on_joybus_host_work: bool,
        completed_frame_publication_count: usize,
        machine_step_outcome_count: usize,
        pending_joybus_host_command_request_count: usize,
    ) -> Self {
        Self {
            blocked_on_joybus_host_work,
            completed_frame_publication_count,
            machine_step_outcome_count,
            pending_joybus_host_command_request_count,
        }
    }

    #[cfg(test)]
    pub const fn blocked_on_joybus_host_work(&self) -> bool {
        self.blocked_on_joybus_host_work
    }

    pub const fn completed_frame_publication_count(&self) -> usize {
        self.completed_frame_publication_count
    }

    #[cfg(test)]
    pub const fn machine_step_outcome_count(&self) -> usize {
        self.machine_step_outcome_count
    }

    #[cfg(test)]
    pub const fn pending_joybus_host_command_request_count(&self) -> usize {
        self.pending_joybus_host_command_request_count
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
        Ok(Self {
            linked_session: Box::new(GbaLinkedSession::new(session_id, machine_count)?),
            queued_completed_frame_publications: Vec::new(),
        })
    }

    pub fn linked_session(&self) -> &GbaLinkedSession {
        &self.linked_session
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

        self.queued_completed_frame_publications
            .extend(step_outcome.completed_frame_publications().iter().cloned());

        Ok(HeadlessGbaLinkedSessionStepReport::new(
            step_outcome.blocked_on_joybus_host_work(),
            completed_frame_publication_count,
            step_outcome.machine_step_outcomes().len(),
            step_outcome.pending_joybus_host_command_requests().len(),
        ))
    }

    pub fn drain_completed_frame_publications(&mut self) -> Vec<GbaLinkedSessionCompletedFramePublication> {
        mem::take(&mut self.queued_completed_frame_publications)
    }

    #[cfg(test)]
    pub fn queued_completed_frame_publication_count(&self) -> usize {
        self.queued_completed_frame_publications.len()
    }
}

#[cfg(test)]
mod tests {
    use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId};

    use super::HeadlessGbaLinkedSessionDriver;

    const GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * 160;
    const GBA_NEXT_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * (68 + 160);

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
        assert!(!second_step_report.blocked_on_joybus_host_work());
        assert_eq!(second_step_report.completed_frame_publication_count(), 2);
        assert_eq!(second_step_report.machine_step_outcome_count(), 2);
        assert_eq!(second_step_report.pending_joybus_host_command_request_count(), 0);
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
        assert_eq!(pending_requests.len(), 1);
        assert_eq!(
            pending_requests[0].console_handle(),
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
        );
        assert_eq!(pending_requests[0].console_index(), 0);
        assert!(driver.drain_completed_frame_publications().is_empty());
        assert_eq!(driver.queued_completed_frame_publication_count(), 0);
    }
}
