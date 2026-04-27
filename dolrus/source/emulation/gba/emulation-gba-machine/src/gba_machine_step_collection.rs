#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GbaMachineStepCollection {
    RuntimeEssentials,
    #[default]
    Full,
}

impl GbaMachineStepCollection {
    pub const fn collect_public_timer_step_outcome(self) -> bool {
        matches!(self, Self::Full)
    }

    pub const fn collect_public_ppu_step_outcome(self) -> bool {
        matches!(self, Self::Full)
    }

    pub const fn collect_public_step_diagnostics(self) -> bool {
        matches!(self, Self::Full)
    }
}
