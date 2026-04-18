use emulation_session_orchestrator::GbaLinkedSessionBlockedJoybusHostWorkBatch;

use super::{HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest, HeadlessGbaLinkedSessionServicedJoybusCommand};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
    blocked_joybus_host_work_batch: GbaLinkedSessionBlockedJoybusHostWorkBatch,
    session_step_index: usize,
}

impl HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
    pub(crate) fn new(
        session_step_index: usize,
        blocked_joybus_host_work_batch: GbaLinkedSessionBlockedJoybusHostWorkBatch,
    ) -> Self {
        Self {
            blocked_joybus_host_work_batch,
            session_step_index,
        }
    }

    pub(crate) fn pending_joybus_host_command_request_count(&self) -> usize {
        self.blocked_joybus_host_work_batch
            .pending_joybus_host_command_requests()
            .len()
    }

    pub(crate) fn pending_joybus_host_command_requests(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest] {
        self.blocked_joybus_host_work_batch
            .pending_joybus_host_command_requests()
    }

    pub(crate) fn serviced_joybus_commands(&self) -> &[HeadlessGbaLinkedSessionServicedJoybusCommand] {
        self.blocked_joybus_host_work_batch.serviced_joybus_commands()
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }
}
