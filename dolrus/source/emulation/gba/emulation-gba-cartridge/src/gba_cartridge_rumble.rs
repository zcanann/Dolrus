const GPIO_PIN_RUMBLE_ENABLE: u8 = 0x8;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaCartridgeRumble {
    motor_enabled: bool,
}

impl GbaCartridgeRumble {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn observe_pins(
        &mut self,
        pin_state: u8,
    ) {
        self.motor_enabled = (pin_state & GPIO_PIN_RUMBLE_ENABLE) != 0;
    }

    #[cfg(test)]
    pub(crate) const fn motor_enabled_for_testing(&self) -> bool {
        self.motor_enabled
    }
}
