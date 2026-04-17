#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaCartridgeHardwareFeature {
    EReader,
    GyroSensor,
    LightSensor,
    RtcBackedGpio,
    Rumble,
    TiltSensor,
}
