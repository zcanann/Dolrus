use crate::GbaSerialMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaSerialUnsupportedActivity {
    JoyBus,
}

impl GbaSerialUnsupportedActivity {
    pub const fn mode(self) -> GbaSerialMode {
        match self {
            Self::JoyBus => GbaSerialMode::JoyBus,
        }
    }
}
