const GPIO_PIN_CLOCK: u8 = 0x1;
const GPIO_PIN_RESET: u8 = 0x2;
const GPIO_PIN_CHIP_SELECT: u8 = 0x4;
const GPIO_PIN_DATA_OUT: u8 = 0x8;
const GPIO_VISIBLE_PIN_MASK: u8 = 0xF;
const LIGHT_SENSOR_DEFAULT_SAMPLE: u8 = 0xFF;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeLightSensor {
    configured_sample: u8,
    clock_rising_edge_armed: bool,
    counter: u8,
    latched_sample: u8,
}

impl GbaCartridgeLightSensor {
    pub(crate) fn new() -> Self {
        Self {
            configured_sample: LIGHT_SENSOR_DEFAULT_SAMPLE,
            clock_rising_edge_armed: false,
            counter: 0,
            latched_sample: LIGHT_SENSOR_DEFAULT_SAMPLE,
        }
    }

    pub(crate) fn observe_pins(
        &mut self,
        pin_state: u8,
    ) -> u8 {
        if (pin_state & GPIO_PIN_CHIP_SELECT) != 0 {
            return pin_state & GPIO_VISIBLE_PIN_MASK;
        }

        if (pin_state & GPIO_PIN_RESET) != 0 {
            self.counter = 0;
            self.clock_rising_edge_armed = true;
            self.latched_sample = self.configured_sample;
        }

        if (pin_state & GPIO_PIN_CLOCK) != 0 && self.clock_rising_edge_armed {
            self.counter = self.counter.saturating_add(1);
        }

        self.clock_rising_edge_armed = (pin_state & GPIO_PIN_CLOCK) == 0;

        let send_bit = self.counter >= self.latched_sample;
        (pin_state & !GPIO_PIN_DATA_OUT) | (u8::from(send_bit) << 3)
    }

    #[cfg(test)]
    pub(crate) fn set_sample_for_testing(
        &mut self,
        configured_sample: u8,
    ) {
        self.configured_sample = configured_sample;
        self.latched_sample = configured_sample;
    }
}
