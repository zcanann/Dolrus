use common_errors::DolrusError;

use crate::{
    GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionServicedJoybusHostCommand,
    GbaLinkedSessionSteppedJoybusHostWorkOutcome, GbaLinkedSessionWaitedJoybusHostWorkBatch,
};

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub fn step_and_service_blocked_joybus_host_command_batch(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaLinkedSessionSteppedJoybusHostWorkOutcome, DolrusError> {
        let step_outcome = self.step(elapsed_cycles)?;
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
        let serviced_joybus_commands = self.service_expected_pending_joybus_host_command_batch(blocked_requests)?;

        Ok(GbaLinkedSessionBlockedJoybusHostWorkBatch::new(
            blocked_requests.to_vec(),
            serviced_joybus_commands,
        ))
    }

    pub fn service_pending_joybus_host_command_batch(
        &mut self,
        target_request_count: usize,
    ) -> Result<Vec<GbaLinkedSessionServicedJoybusHostCommand>, DolrusError> {
        let current_pending_request_count = self.pending_joybus_host_command_requests()?.len();
        if current_pending_request_count < target_request_count {
            return Err(DolrusError::new(format!(
                "gba linked session expected to service {target_request_count} pending JoyBus host command request(s), but only {current_pending_request_count} remained"
            )));
        }

        let mut serviced_commands = Vec::new();

        while serviced_commands.len() < target_request_count {
            let Some(serviced_command) = self.service_next_pending_joybus_host_command()? else {
                break;
            };
            serviced_commands.push(serviced_command);
        }

        if serviced_commands.len() != target_request_count {
            return Err(DolrusError::new(format!(
                "gba linked session expected to service {target_request_count} pending JoyBus host command request(s), but only {} remained",
                serviced_commands.len()
            )));
        }

        Ok(serviced_commands)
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

    fn service_next_pending_joybus_host_command(&mut self) -> Result<Option<GbaLinkedSessionServicedJoybusHostCommand>, DolrusError> {
        let Some(request) = self.pending_joybus_host_command_requests()?.into_iter().next() else {
            return Ok(None);
        };

        Ok(Some(self.execute_pending_joybus_host_command(request)?))
    }

    fn service_expected_pending_joybus_host_command_batch(
        &mut self,
        blocked_requests: &[GbaLinkedSessionJoybusHostCommandRequest],
    ) -> Result<Vec<GbaLinkedSessionServicedJoybusHostCommand>, DolrusError> {
        let mut serviced_commands = Vec::with_capacity(blocked_requests.len());

        for (blocked_request_index, blocked_request) in blocked_requests.iter().copied().enumerate() {
            let current_pending_request = self
                .pending_joybus_host_command_requests()?
                .into_iter()
                .next()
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

            serviced_commands.push(self.execute_pending_joybus_host_command(current_pending_request)?);
        }

        Ok(serviced_commands)
    }
}
