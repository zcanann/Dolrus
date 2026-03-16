#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaCartridgeHardwareProfile {
    gyro_enabled: bool,
    light_sensor_enabled: bool,
    rtc_enabled: bool,
    rumble_enabled: bool,
    tilt_enabled: bool,
}

impl GbaCartridgeHardwareProfile {
    pub(crate) const fn new(
        gyro_enabled: bool,
        light_sensor_enabled: bool,
        rtc_enabled: bool,
        rumble_enabled: bool,
        tilt_enabled: bool,
    ) -> Self {
        Self {
            gyro_enabled,
            light_sensor_enabled,
            rtc_enabled,
            rumble_enabled,
            tilt_enabled,
        }
    }

    pub(crate) const fn gyro_enabled(self) -> bool {
        self.gyro_enabled
    }

    pub(crate) const fn light_sensor_enabled(self) -> bool {
        self.light_sensor_enabled
    }

    pub(crate) const fn rtc_enabled(self) -> bool {
        self.rtc_enabled
    }

    pub(crate) const fn rumble_enabled(self) -> bool {
        self.rumble_enabled
    }

    pub(crate) const fn tilt_enabled(self) -> bool {
        self.tilt_enabled
    }

    pub(crate) const fn with_rtc_enabled(self) -> Self {
        Self {
            gyro_enabled: self.gyro_enabled,
            light_sensor_enabled: self.light_sensor_enabled,
            rtc_enabled: true,
            rumble_enabled: self.rumble_enabled,
            tilt_enabled: self.tilt_enabled,
        }
    }

    pub(crate) const fn has_gpio(self) -> bool {
        self.gyro_enabled || self.light_sensor_enabled || self.rtc_enabled || self.rumble_enabled
    }
}
