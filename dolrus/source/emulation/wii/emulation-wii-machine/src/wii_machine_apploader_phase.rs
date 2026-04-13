#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WiiMachineApploaderPhase {
    NotStarted,
    Entry,
    Init,
    Main,
    Close,
    BootDol,
    MainDolReady,
}

impl WiiMachineApploaderPhase {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::NotStarted => "not-started",
            Self::Entry => "entry",
            Self::Init => "init",
            Self::Main => "main",
            Self::Close => "close",
            Self::BootDol => "boot-dol",
            Self::MainDolReady => "main-dol-ready",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WiiMachineApploaderPhase;

    #[test]
    fn reports_each_phase_name() {
        assert_eq!(WiiMachineApploaderPhase::NotStarted.as_str(), "not-started");
        assert_eq!(WiiMachineApploaderPhase::Entry.as_str(), "entry");
        assert_eq!(WiiMachineApploaderPhase::Init.as_str(), "init");
        assert_eq!(WiiMachineApploaderPhase::Main.as_str(), "main");
        assert_eq!(WiiMachineApploaderPhase::Close.as_str(), "close");
        assert_eq!(WiiMachineApploaderPhase::BootDol.as_str(), "boot-dol");
        assert_eq!(WiiMachineApploaderPhase::MainDolReady.as_str(), "main-dol-ready");
    }
}
