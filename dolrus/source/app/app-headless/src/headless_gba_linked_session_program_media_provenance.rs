#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionProgramMediaProvenance {
    OwnerProvided,
    SynthesizedGameBoyPlayerJoybusBootstrap,
    #[cfg(test)]
    DriverProvided,
}

impl HeadlessGbaLinkedSessionProgramMediaProvenance {
    pub const fn output_label(self) -> &'static str {
        match self {
            Self::OwnerProvided => "owner-provided",
            Self::SynthesizedGameBoyPlayerJoybusBootstrap => "synthesized-game-boy-player-joybus-bootstrap",
            #[cfg(test)]
            Self::DriverProvided => "driver-provided",
        }
    }
}
