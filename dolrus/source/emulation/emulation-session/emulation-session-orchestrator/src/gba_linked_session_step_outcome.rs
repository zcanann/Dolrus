use emulation_gba_machine::GbaMachineStepOutcome;

use crate::{
    GbaLinkedSessionCompletedFrameEvent, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionMachineVec,
    GbaMultiplayerLinkStepOutcome, GbaNormalLinkStepOutcome,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionStepOutcome {
    completed_frame_events: GbaLinkedSessionMachineVec<GbaLinkedSessionCompletedFrameEvent>,
    completed_frame_publications: Box<GbaLinkedSessionMachineVec<GbaLinkedSessionCompletedFramePublication>>,
    machine_step_outcomes: Box<GbaLinkedSessionMachineVec<GbaMachineStepOutcome>>,
    multiplayer_link_step_outcome: GbaMultiplayerLinkStepOutcome,
    normal_link_step_outcome: GbaNormalLinkStepOutcome,
    pending_joybus_host_command_requests: GbaLinkedSessionMachineVec<GbaLinkedSessionJoybusHostCommandRequest>,
}

impl GbaLinkedSessionStepOutcome {
    pub fn new(
        machine_step_outcomes: GbaLinkedSessionMachineVec<GbaMachineStepOutcome>,
        multiplayer_link_step_outcome: GbaMultiplayerLinkStepOutcome,
        normal_link_step_outcome: GbaNormalLinkStepOutcome,
        completed_frame_events: GbaLinkedSessionMachineVec<GbaLinkedSessionCompletedFrameEvent>,
        completed_frame_publications: GbaLinkedSessionMachineVec<GbaLinkedSessionCompletedFramePublication>,
        pending_joybus_host_command_requests: GbaLinkedSessionMachineVec<GbaLinkedSessionJoybusHostCommandRequest>,
    ) -> Self {
        Self {
            completed_frame_events,
            completed_frame_publications: Box::new(completed_frame_publications),
            machine_step_outcomes: Box::new(machine_step_outcomes),
            multiplayer_link_step_outcome,
            normal_link_step_outcome,
            pending_joybus_host_command_requests,
        }
    }

    pub fn completed_frame_events(&self) -> &[GbaLinkedSessionCompletedFrameEvent] {
        self.completed_frame_events.as_slice()
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        self.completed_frame_publications.as_slice()
    }

    pub fn machine_step_outcome(
        &self,
        console_index: usize,
    ) -> Option<&GbaMachineStepOutcome> {
        self.machine_step_outcomes.get(console_index)
    }

    pub fn machine_step_outcomes(&self) -> &[GbaMachineStepOutcome] {
        self.machine_step_outcomes.as_slice()
    }

    pub fn pending_joybus_host_command_requests(&self) -> &[GbaLinkedSessionJoybusHostCommandRequest] {
        self.pending_joybus_host_command_requests.as_slice()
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

    pub(crate) fn reset(&mut self) {
        self.completed_frame_events.clear();
        self.completed_frame_publications.clear();
        self.multiplayer_link_step_outcome = GbaMultiplayerLinkStepOutcome::default();
        self.normal_link_step_outcome = GbaNormalLinkStepOutcome::default();
        self.pending_joybus_host_command_requests.clear();
        for machine_step_outcome in self.machine_step_outcomes.as_mut_slice() {
            machine_step_outcome.reset();
        }
    }

    pub(crate) fn clear_machine_step_outcomes(&mut self) {
        self.machine_step_outcomes.clear();
    }

    pub(crate) fn machine_step_outcomes_mut(&mut self) -> &mut GbaLinkedSessionMachineVec<GbaMachineStepOutcome> {
        self.machine_step_outcomes.as_mut()
    }

    pub(crate) fn machine_step_outcomes_and_completed_frame_publications_mut(
        &mut self
    ) -> (
        &[GbaMachineStepOutcome],
        &mut GbaLinkedSessionMachineVec<GbaLinkedSessionCompletedFramePublication>,
    ) {
        (self.machine_step_outcomes.as_slice(), self.completed_frame_publications.as_mut())
    }

    pub(crate) fn completed_frame_publications_and_events_mut(
        &mut self
    ) -> (
        &[GbaLinkedSessionCompletedFramePublication],
        &mut GbaLinkedSessionMachineVec<GbaLinkedSessionCompletedFrameEvent>,
    ) {
        (self.completed_frame_publications.as_slice(), &mut self.completed_frame_events)
    }

    pub(crate) fn pending_joybus_host_command_requests_mut(&mut self) -> &mut GbaLinkedSessionMachineVec<GbaLinkedSessionJoybusHostCommandRequest> {
        &mut self.pending_joybus_host_command_requests
    }

    pub(crate) fn set_multiplayer_link_step_outcome(
        &mut self,
        multiplayer_link_step_outcome: GbaMultiplayerLinkStepOutcome,
    ) {
        self.multiplayer_link_step_outcome = multiplayer_link_step_outcome;
    }

    pub(crate) fn set_normal_link_step_outcome(
        &mut self,
        normal_link_step_outcome: GbaNormalLinkStepOutcome,
    ) {
        self.normal_link_step_outcome = normal_link_step_outcome;
    }
}
