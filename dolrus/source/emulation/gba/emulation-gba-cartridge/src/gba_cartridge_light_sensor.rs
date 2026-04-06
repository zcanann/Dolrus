const GPIO_PIN_CLOCK: u8 = 0x1;
const GPIO_PIN_RESET: u8 = 0x2;
const GPIO_PIN_CHIP_SELECT: u8 = 0x4;
const LIGHT_SENSOR_MAX_COUNTER: u16 = 0x0FFF;
const LIGHT_SENSOR_DEFAULT_LUMINANCE: u8 = 0xFF;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeLightSensor {
    sampled_luminance: u8,
    configured_luminance: u8,
    pulse_counter: u16,
    clock_low_armed: bool,
    output_high: bool,
}

impl GbaCartridgeLightSensor {
    pub(crate) fn new() -> Self {
        Self {
            sampled_luminance: LIGHT_SENSOR_DEFAULT_LUMINANCE,
            configured_luminance: LIGHT_SENSOR_DEFAULT_LUMINANCE,
            pulse_counter: 0,
            clock_low_armed: false,
            output_high: false,
        }
    }

    pub(crate) fn set_luminance_level(
        &mut self,
        luminance_level: u8,
    ) {
        self.configured_luminance = luminance_level;
    }

    pub(crate) const fn configured_luminance(&self) -> u8 {
        self.configured_luminance
    }

    pub(crate) fn observe_pins(
        &mut self,
        pin_state: u8,
    ) -> u8 {
        if (pin_state & GPIO_PIN_CHIP_SELECT) != 0 {
            return self.output_pins();
        }

        if (pin_state & GPIO_PIN_RESET) != 0 {
            self.pulse_counter = 0;
            self.clock_low_armed = true;
            self.sampled_luminance = self.configured_luminance;
        }

        if (pin_state & GPIO_PIN_CLOCK) != 0 && self.clock_low_armed {
            self.pulse_counter = self
                .pulse_counter
                .saturating_add(1)
                .min(LIGHT_SENSOR_MAX_COUNTER);
        }

        self.clock_low_armed = (pin_state & GPIO_PIN_CLOCK) == 0;
        self.output_high = self.pulse_counter >= u16::from(self.sampled_luminance);
        self.output_pins()
    }

    fn output_pins(&self) -> u8 {
        u8::from(self.output_high) << 3
    }
}
