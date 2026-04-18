use emulation_session_orchestrator::GbaLinkedSessionStepOutcome;

use crate::headless_gba_linked_session_completed_frame_counts::total_completed_frame_handoff_count;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct HeadlessGbaLinkedSessionStepReport {
    step_outcome: GbaLinkedSessionStepOutcome,
}

impl HeadlessGbaLinkedSessionStepReport {
    pub(crate) fn new(step_outcome: GbaLinkedSessionStepOutcome) -> Self {
        Self { step_outcome }
    }

    #[cfg(test)]
    pub(crate) fn blocked_on_joybus_host_work(&self) -> bool {
        self.step_outcome.blocked_on_joybus_host_work()
    }

    #[cfg(test)]
    pub(crate) fn completed_frame_publication_count(&self) -> usize {
        total_completed_frame_handoff_count(self.step_outcome.completed_frame_publications())
    }

    #[cfg(test)]
    pub(crate) fn machine_step_outcome_count(&self) -> usize {
        self.step_outcome.machine_step_outcomes().len()
    }

    #[cfg(test)]
    pub(crate) fn pending_joybus_host_command_request_count(&self) -> usize {
        self.step_outcome.pending_joybus_host_command_requests().len()
    }

    #[cfg(test)]
    pub(crate) fn pending_joybus_host_command_requests(&self) -> &[super::HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest] {
        self.step_outcome.pending_joybus_host_command_requests()
    }
}
