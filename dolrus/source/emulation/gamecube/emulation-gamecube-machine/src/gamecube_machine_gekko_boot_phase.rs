#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GameCubeMachineGekkoBootPhase {
    NotStarted,
    Ipl,
    Entry,
    Init,
    Main,
    Close,
    BootDol,
    MainDolReady,
}

impl GameCubeMachineGekkoBootPhase {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::NotStarted => "not-started",
            Self::Ipl => "ipl",
            Self::Entry => "entry",
            Self::Init => "init",
            Self::Main => "main",
            Self::Close => "close",
            Self::BootDol => "boot-dol",
            Self::MainDolReady => "main-dol-ready",
        }
    }
}
