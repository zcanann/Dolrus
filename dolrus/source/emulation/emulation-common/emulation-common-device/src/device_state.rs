#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DevicePresence {
    Detached,
    Attached,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DevicePowerState {
    PoweredOff,
    PoweredOn,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceState {
    pub presence: DevicePresence,
    pub power_state: DevicePowerState,
}

impl DeviceState {
    pub fn new(
        presence: DevicePresence,
        power_state: DevicePowerState,
    ) -> Self {
        Self { presence, power_state }
    }
}

#[cfg(test)]
mod tests {
    use super::{DevicePowerState, DevicePresence, DeviceState};

    #[test]
    fn stores_attachment_and_power_state() {
        let device_state = DeviceState::new(DevicePresence::Attached, DevicePowerState::PoweredOn);

        assert_eq!(device_state.presence, DevicePresence::Attached);
        assert_eq!(device_state.power_state, DevicePowerState::PoweredOn);
    }
}
