#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaCartridgeHardwareFeature {
    EReader,
    GyroSensor,
    LightSensor,
    RtcBackedGpio,
    Rumble,
    TiltSensor,
}

impl GbaCartridgeHardwareFeature {
    pub const fn is_supported_by_current_dolrus(self) -> bool {
        matches!(
            self,
            Self::EReader | Self::GyroSensor | Self::LightSensor | Self::RtcBackedGpio | Self::Rumble | Self::TiltSensor
        )
    }
}
