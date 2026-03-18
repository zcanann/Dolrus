#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaCartridgeHardwareProfile {
    rtc_enabled: bool,
}

impl GbaCartridgeHardwareProfile {
    pub(crate) const fn rtc_enabled(self) -> bool {
        self.rtc_enabled
    }

    pub(crate) const fn with_rtc_enabled(self) -> Self {
        Self { rtc_enabled: true }
    }

    pub(crate) const fn has_gpio(self) -> bool {
        self.rtc_enabled
    }
}
