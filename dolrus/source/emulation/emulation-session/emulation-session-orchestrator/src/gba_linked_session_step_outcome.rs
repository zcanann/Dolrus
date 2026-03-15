use emulation_gba_machine::GbaMachineStepOutcome;

use crate::{
    GbaLinkedSessionCompletedFrameEvent, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionJoybusHostCommandRequest, GbaMultiplayerLinkStepOutcome,
    GbaNormalLinkStepOutcome,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionStepOutcome {
    completed_frame_events: Vec<GbaLinkedSessionCompletedFrameEvent>,
    completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
    machine_step_outcomes: Vec<GbaMachineStepOutcome>,
    multiplayer_link_step_outcome: GbaMultiplayerLinkStepOutcome,
    normal_link_step_outcome: GbaNormalLinkStepOutcome,
    pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
}

impl GbaLinkedSessionStepOutcome {
    pub fn new(
        machine_step_outcomes: Vec<GbaMachineStepOutcome>,
        multiplayer_link_step_outcome: GbaMultiplayerLinkStepOutcome,
        normal_link_step_outcome: GbaNormalLinkStepOutcome,
        completed_frame_events: Vec<GbaLinkedSessionCompletedFrameEvent>,
        completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
        pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
    ) -> Self {
        Self {
            completed_frame_events,
            completed_frame_publications,
            machine_step_outcomes,
            multiplayer_link_step_outcome,
            normal_link_step_outcome,
            pending_joybus_host_command_requests,
        }
    }

    pub fn completed_frame_events(&self) -> &[GbaLinkedSessionCompletedFrameEvent] {
        &self.completed_frame_events
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        &self.completed_frame_publications
    }

    pub fn machine_step_outcome(
        &self,
        console_index: usize,
    ) -> Option<&GbaMachineStepOutcome> {
        self.machine_step_outcomes.get(console_index)
    }

    pub fn machine_step_outcomes(&self) -> &[GbaMachineStepOutcome] {
        &self.machine_step_outcomes
    }

    pub fn pending_joybus_host_command_requests(&self) -> &[GbaLinkedSessionJoybusHostCommandRequest] {
        &self.pending_joybus_host_command_requests
    }

    pub fn blocked_on_joybus_host_work(&self) -> bool {
        !self.pending_joybus_host_command_requests.is_empty()
    }

    pub const fn multiplayer_link_step_outcome(&self) -> &GbaMultiplayerLinkStepOutcome {
        &self.multiplayer_link_step_outcome
    }

    pub const fn normal_link_step_outcome(&self) -> &GbaNormalLinkStepOutcome {
        &self.normal_link_step_outcome
    }
}
