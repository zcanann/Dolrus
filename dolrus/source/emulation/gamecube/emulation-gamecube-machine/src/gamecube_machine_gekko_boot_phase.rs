#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GameCubeMachineGekkoBootPhase {
    NotStarted,
    BootDol,
    MainDolReady,
}

impl GameCubeMachineGekkoBootPhase {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::NotStarted => "not-started",
            Self::BootDol => "boot-dol",
            Self::MainDolReady => "main-dol-ready",
        }
    }
}
