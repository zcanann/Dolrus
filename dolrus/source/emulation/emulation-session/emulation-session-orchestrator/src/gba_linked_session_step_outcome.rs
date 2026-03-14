use emulation_gba_link::GbaMultiplayerLinkStepOutcome;
use emulation_gba_machine::GbaMachineStepOutcome;

use crate::GbaNormalLinkStepOutcome;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionStepOutcome {
    machine_step_outcomes: Vec<GbaMachineStepOutcome>,
    multiplayer_link_step_outcome: GbaMultiplayerLinkStepOutcome,
    normal_link_step_outcome: GbaNormalLinkStepOutcome,
}

impl GbaLinkedSessionStepOutcome {
    pub fn new(
        machine_step_outcomes: Vec<GbaMachineStepOutcome>,
        multiplayer_link_step_outcome: GbaMultiplayerLinkStepOutcome,
        normal_link_step_outcome: GbaNormalLinkStepOutcome,
    ) -> Self {
        Self {
            machine_step_outcomes,
            multiplayer_link_step_outcome,
            normal_link_step_outcome,
        }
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

    pub const fn multiplayer_link_step_outcome(&self) -> &GbaMultiplayerLinkStepOutcome {
        &self.multiplayer_link_step_outcome
    }

    pub const fn normal_link_step_outcome(&self) -> &GbaNormalLinkStepOutcome {
        &self.normal_link_step_outcome
    }
}
