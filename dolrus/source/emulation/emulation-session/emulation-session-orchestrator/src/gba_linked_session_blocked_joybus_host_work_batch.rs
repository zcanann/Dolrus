use crate::{GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionServicedJoybusHostCommand};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionBlockedJoybusHostWorkBatch {
    pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
    serviced_joybus_commands: Vec<GbaLinkedSessionServicedJoybusHostCommand>,
}

impl GbaLinkedSessionBlockedJoybusHostWorkBatch {
    pub fn new(
        pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
        serviced_joybus_commands: Vec<GbaLinkedSessionServicedJoybusHostCommand>,
    ) -> Self {
        Self {
            pending_joybus_host_command_requests,
            serviced_joybus_commands,
        }
    }

    pub fn pending_joybus_host_command_requests(&self) -> &[GbaLinkedSessionJoybusHostCommandRequest] {
        &self.pending_joybus_host_command_requests
    }

    pub fn serviced_joybus_commands(&self) -> &[GbaLinkedSessionServicedJoybusHostCommand] {
        &self.serviced_joybus_commands
    }

    pub fn into_parts(self) -> (Vec<GbaLinkedSessionJoybusHostCommandRequest>, Vec<GbaLinkedSessionServicedJoybusHostCommand>) {
        (self.pending_joybus_host_command_requests, self.serviced_joybus_commands)
    }
}
