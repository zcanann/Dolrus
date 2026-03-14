use crate::GbaSerialMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaSerialUnsupportedActivity {
    Uart,
    Gpio,
    JoyBus,
}

impl GbaSerialUnsupportedActivity {
    pub const fn mode(self) -> GbaSerialMode {
        match self {
            Self::Uart => GbaSerialMode::Uart,
            Self::Gpio => GbaSerialMode::Gpio,
            Self::JoyBus => GbaSerialMode::JoyBus,
        }
    }
}
