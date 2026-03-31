const GBA_CARTRIDGE_RUMBLE_PIN_MASK: u8 = 0x8;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeRumble {
    active: bool,
}

impl GbaCartridgeRumble {
    pub(crate) fn new() -> Self {
        Self { active: false }
    }

    pub(crate) fn observe_pins(
        &mut self,
        pin_state: u8,
    ) {
        self.active = (pin_state & GBA_CARTRIDGE_RUMBLE_PIN_MASK) != 0;
    }

    pub(crate) const fn active(&self) -> bool {
        self.active
    }
}
