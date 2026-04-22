use common_errors::DolrusError;

use crate::{
    GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionMachineVec,
    GbaLinkedSessionServicedJoybusHostCommand, GbaLinkedSessionSteppedJoybusHostWorkOutcome, GbaLinkedSessionWaitedJoybusHostWorkBatch,
};

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub fn step_and_service_blocked_joybus_host_command_batch(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaLinkedSessionSteppedJoybusHostWorkOutcome, DolrusError> {
        let mut step_outcome = crate::GbaLinkedSessionStepOutcome::default();
        self.step_into(elapsed_cycles, &mut step_outcome)?;
        let blocked_joybus_host_work_batch = if step_outcome.blocked_on_joybus_host_work() {
            Some(self.service_blocked_joybus_host_command_batch(step_outcome.pending_joybus_host_command_requests())?)
        } else {
            None
        };

        Ok(GbaLinkedSessionSteppedJoybusHostWorkOutcome::new(step_outcome, blocked_joybus_host_work_batch))
    }

    pub fn service_blocked_joybus_host_command_batch(
        &mut self,
        blocked_requests: &[GbaLinkedSessionJoybusHostCommandRequest],
    ) -> Result<GbaLinkedSessionBlockedJoybusHostWorkBatch, DolrusError> {
        let current_pending_requests = self.collect_expected_pending_joybus_host_command_batch(blocked_requests)?;
        let serviced_joybus_commands = self.service_snapshotted_pending_joybus_host_command_batch(&current_pending_requests)?;

        Ok(GbaLinkedSessionBlockedJoybusHostWorkBatch::new(
            blocked_requests.iter().copied().collect(),
            serviced_joybus_commands,
        ))
    }

    pub fn service_pending_joybus_host_command_batch(
        &mut self,
        target_request_count: usize,
    ) -> Result<GbaLinkedSessionMachineVec<GbaLinkedSessionServicedJoybusHostCommand>, DolrusError> {
        let pending_requests = self.pending_joybus_host_command_requests()?;
        let current_pending_request_count = pending_requests.len();
        if current_pending_request_count < target_request_count {
            return Err(DolrusError::new(format!(
                "gba linked session expected to service {target_request_count} pending JoyBus host command request(s), but only {current_pending_request_count} remained"
            )));
        }

        self.service_snapshotted_pending_joybus_host_command_batch(&pending_requests[..target_request_count])
    }

    pub fn wait_for_and_service_pending_joybus_host_command_batch(&mut self) -> Result<GbaLinkedSessionWaitedJoybusHostWorkBatch, DolrusError> {
        let wait_outcome = self.wait_until_pending_joybus_host_command_requests()?;
        let (completed_frame_publications, blocked_joybus_host_work_batch) = wait_outcome.into_parts();
        let (pending_joybus_host_command_requests, _) = blocked_joybus_host_work_batch.into_parts();
        let blocked_joybus_host_work_batch = self.service_blocked_joybus_host_command_batch(&pending_joybus_host_command_requests)?;

        Ok(GbaLinkedSessionWaitedJoybusHostWorkBatch::new(
            completed_frame_publications,
            blocked_joybus_host_work_batch,
        ))
    }

    fn collect_expected_pending_joybus_host_command_batch(
        &mut self,
        blocked_requests: &[GbaLinkedSessionJoybusHostCommandRequest],
    ) -> Result<GbaLinkedSessionMachineVec<GbaLinkedSessionJoybusHostCommandRequest>, DolrusError> {
        let current_pending_requests = self.pending_joybus_host_command_requests()?;
        let current_pending_request_count = current_pending_requests.len();
        let blocked_request_count = blocked_requests.len();
        if blocked_request_count != current_pending_request_count {
            return Err(DolrusError::new(format!(
                "gba linked session expected blocked JoyBus host command batch to contain {current_pending_request_count} pending request(s), but the blocked snapshot contained {blocked_request_count}"
            )));
        }

        let mut expected_pending_requests = GbaLinkedSessionMachineVec::new();

        for (blocked_request_index, blocked_request) in blocked_requests.iter().copied().enumerate() {
            let current_pending_request = current_pending_requests
                .get(blocked_request_index)
                .copied()
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba linked session expected blocked JoyBus host command batch entry {blocked_request_index} for session {} {:?} console {}, but no pending JoyBus host command requests remained",
                        blocked_request.console_handle().session_id.0,
                        blocked_request.console_handle().console_kind,
                        blocked_request.console_handle().console_index
                    ))
                })?;

            if current_pending_request.console_handle() != blocked_request.console_handle() {
                return Err(DolrusError::new(format!(
                    "gba linked session expected blocked JoyBus host command batch entry {blocked_request_index} for session {} {:?} console {}, but the next pending request is session {} {:?} console {}",
                    blocked_request.console_handle().session_id.0,
                    blocked_request.console_handle().console_kind,
                    blocked_request.console_handle().console_index,
                    current_pending_request.console_handle().session_id.0,
                    current_pending_request.console_handle().console_kind,
                    current_pending_request.console_handle().console_index
                )));
            }

            expected_pending_requests.push(current_pending_request);
        }

        Ok(expected_pending_requests)
    }

    fn service_snapshotted_pending_joybus_host_command_batch(
        &mut self,
        pending_requests: &[GbaLinkedSessionJoybusHostCommandRequest],
    ) -> Result<GbaLinkedSessionMachineVec<GbaLinkedSessionServicedJoybusHostCommand>, DolrusError> {
        let mut serviced_commands = GbaLinkedSessionMachineVec::new();
        for pending_request in pending_requests.iter().copied() {
            serviced_commands.push(self.execute_pending_joybus_host_command(pending_request)?);
        }

        Ok(serviced_commands)
    }
}
