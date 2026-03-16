const GPIO_PIN_SAMPLE_LATCH: u8 = 0x1;
const GPIO_PIN_CLOCK: u8 = 0x2;
const GPIO_PIN_DATA_OUT: u8 = 0x4;

const GYRO_DEFAULT_SAMPLE: u16 = 0x0700;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeGyro {
    clock_high: bool,
    configured_sample: u16,
    shift_register: u16,
}

impl GbaCartridgeGyro {
    pub(crate) fn new() -> Self {
        Self {
            clock_high: false,
            configured_sample: GYRO_DEFAULT_SAMPLE,
            shift_register: 0,
        }
    }

    pub(crate) fn observe_pins(
        &mut self,
        pin_state: u8,
    ) -> u8 {
        let mut updated_pin_state = pin_state;
        let mut should_output = self.clock_high && (pin_state & GPIO_PIN_CLOCK) == 0;

        if (pin_state & GPIO_PIN_SAMPLE_LATCH) != 0 {
            self.shift_register = self.configured_sample;
            should_output = true;
        }

        if should_output {
            let output_bit = ((self.shift_register >> 15) & 0x1) as u8;
            self.shift_register <<= 1;
            updated_pin_state = (updated_pin_state & !GPIO_PIN_DATA_OUT) | (output_bit << 2);
        }

        self.clock_high = (pin_state & GPIO_PIN_CLOCK) != 0;
        updated_pin_state
    }

    #[cfg(test)]
    pub(crate) fn set_sample_for_testing(
        &mut self,
        configured_sample: u16,
    ) {
        self.configured_sample = configured_sample;
    }
}
