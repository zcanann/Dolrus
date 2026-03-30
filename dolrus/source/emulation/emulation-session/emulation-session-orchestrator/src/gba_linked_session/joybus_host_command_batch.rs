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
        let serviced_joybus_commands = self.service_pending_joybus_host_command_batch(blocked_requests.len())?;

        Ok(GbaLinkedSessionBlockedJoybusHostWorkBatch::new(
            blocked_requests.to_vec(),
            serviced_joybus_commands,
        ))
    }

    pub fn service_pending_joybus_host_command_batch(
        &mut self,
        target_request_count: usize,
    ) -> Result<Vec<GbaLinkedSessionServicedJoybusHostCommand>, DolrusError> {
        let mut serviced_commands = Vec::new();

        while serviced_commands.len() < target_request_count {
            let Some(serviced_command) = self.service_next_pending_joybus_host_command()? else {
                break;
            };
            serviced_commands.push(serviced_command);
        }

        Ok(serviced_commands)
    }

    pub fn wait_for_and_service_pending_joybus_host_command_batch(&mut self) -> Result<GbaLinkedSessionWaitedJoybusHostWorkBatch, DolrusError> {
        let wait_outcome = self.wait_until_pending_joybus_host_command_requests()?;
        let (completed_frame_publications, blocked_joybus_host_work_batch) = wait_outcome.into_parts();
        let (pending_joybus_host_command_requests, _) = blocked_joybus_host_work_batch.into_parts();
        let serviced_joybus_commands = self.service_pending_joybus_host_command_batch(pending_joybus_host_command_requests.len())?;

        Ok(GbaLinkedSessionWaitedJoybusHostWorkBatch::new(
            completed_frame_publications,
            GbaLinkedSessionBlockedJoybusHostWorkBatch::new(pending_joybus_host_command_requests, serviced_joybus_commands),
        ))
    }

    fn service_next_pending_joybus_host_command(&mut self) -> Result<Option<GbaLinkedSessionServicedJoybusHostCommand>, DolrusError> {
        let Some(request) = self.pending_joybus_host_command_requests()?.into_iter().next() else {
            return Ok(None);
        };

        Ok(Some(self.execute_pending_joybus_host_command(request)?))
    }
}
