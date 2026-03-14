use emulation_gba_link::GbaMultiplayerLinkStepOutcome;
use emulation_gba_machine::GbaMachineStepOutcome;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaMultiplayerSessionStepOutcome {
    link_step_outcome: GbaMultiplayerLinkStepOutcome,
    machine_step_outcomes: Vec<GbaMachineStepOutcome>,
}

impl GbaMultiplayerSessionStepOutcome {
    pub fn new(
        machine_step_outcomes: Vec<GbaMachineStepOutcome>,
        link_step_outcome: GbaMultiplayerLinkStepOutcome,
    ) -> Self {
        Self {
            link_step_outcome,
            machine_step_outcomes,
        }
    }

    pub const fn link_step_outcome(&self) -> &GbaMultiplayerLinkStepOutcome {
        &self.link_step_outcome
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
}
