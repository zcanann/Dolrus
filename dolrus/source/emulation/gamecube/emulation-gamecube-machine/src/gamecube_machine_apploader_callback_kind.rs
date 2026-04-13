#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GameCubeMachineApploaderCallbackKind {
    Entry,
    Init,
    Main,
    Close,
}

impl GameCubeMachineApploaderCallbackKind {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Entry => "entry",
            Self::Init => "init",
            Self::Main => "main",
            Self::Close => "close",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GameCubeMachineApploaderCallbackKind;

    #[test]
    fn reports_each_callback_kind_label() {
        assert_eq!(GameCubeMachineApploaderCallbackKind::Entry.as_str(), "entry");
        assert_eq!(GameCubeMachineApploaderCallbackKind::Init.as_str(), "init");
        assert_eq!(GameCubeMachineApploaderCallbackKind::Main.as_str(), "main");
        assert_eq!(GameCubeMachineApploaderCallbackKind::Close.as_str(), "close");
    }
}
