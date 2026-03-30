use common_errors::DolrusError;

use crate::{GbaLinkedSessionServicedJoybusHostCommand, GbaLinkedSessionWaitedJoybusHostWorkBatch};

use super::GbaLinkedSession;

impl GbaLinkedSession {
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
        let (completed_frame_publications, pending_joybus_host_command_requests) = wait_outcome.into_parts();
        let serviced_joybus_commands = self.service_pending_joybus_host_command_batch(pending_joybus_host_command_requests.len())?;

        Ok(GbaLinkedSessionWaitedJoybusHostWorkBatch::new(
            completed_frame_publications,
            pending_joybus_host_command_requests,
            serviced_joybus_commands,
        ))
    }

    fn service_next_pending_joybus_host_command(&mut self) -> Result<Option<GbaLinkedSessionServicedJoybusHostCommand>, DolrusError> {
        let Some(request) = self.pending_joybus_host_command_requests()?.into_iter().next() else {
            return Ok(None);
        };

        Ok(Some(self.execute_pending_joybus_host_command(request)?))
    }
}
