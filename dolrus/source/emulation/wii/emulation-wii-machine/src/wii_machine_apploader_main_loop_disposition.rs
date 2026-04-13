#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WiiMachineApploaderMainLoopDisposition {
    Continue,
    AdvanceToClose,
}

impl WiiMachineApploaderMainLoopDisposition {
    #[cfg_attr(not(test), allow(dead_code))]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Continue => "continue",
            Self::AdvanceToClose => "advance-to-close",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WiiMachineApploaderMainLoopDisposition;

    #[test]
    fn reports_each_main_loop_disposition_name() {
        assert_eq!(WiiMachineApploaderMainLoopDisposition::Continue.as_str(), "continue");
        assert_eq!(WiiMachineApploaderMainLoopDisposition::AdvanceToClose.as_str(), "advance-to-close");
    }
}
