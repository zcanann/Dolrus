#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionProgramMediaProvenance {
    OwnerProvided,
    SynthesizedGameBoyPlayerJoybusBootstrap,
    DriverProvided,
}

impl Default for HeadlessGbaLinkedSessionProgramMediaProvenance {
    fn default() -> Self {
        Self::OwnerProvided
    }
}

impl HeadlessGbaLinkedSessionProgramMediaProvenance {
    pub const fn output_label(self) -> &'static str {
        match self {
            Self::OwnerProvided => "owner-provided",
            Self::SynthesizedGameBoyPlayerJoybusBootstrap => "synthesized-game-boy-player-joybus-bootstrap",
            Self::DriverProvided => "driver-provided",
        }
    }
}
