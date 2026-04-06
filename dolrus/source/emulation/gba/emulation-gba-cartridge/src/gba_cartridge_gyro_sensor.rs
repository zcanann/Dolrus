const GBA_CARTRIDGE_GYRO_SAMPLE_PIN_MASK: u8 = 0x1;
const GBA_CARTRIDGE_GYRO_CLOCK_PIN_MASK: u8 = 0x2;
const GBA_CARTRIDGE_GYRO_OUTPUT_PIN_MASK: u8 = 0x4;
const GBA_CARTRIDGE_GYRO_MAX_SAMPLE: u16 = 0x0FFF;
const GBA_CARTRIDGE_GYRO_DEFAULT_SAMPLE: u16 = 0x0700;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeGyroSensor {
    configured_sample: u16,
    shift_register: u16,
    clock_high: bool,
}

impl GbaCartridgeGyroSensor {
    pub(crate) fn new() -> Self {
        Self {
            configured_sample: GBA_CARTRIDGE_GYRO_DEFAULT_SAMPLE,
            shift_register: 0,
            clock_high: false,
        }
    }

    pub(crate) fn set_sample(
        &mut self,
        sample: u16,
    ) {
        self.configured_sample = sample.min(GBA_CARTRIDGE_GYRO_MAX_SAMPLE);
    }

    pub(crate) const fn configured_sample(&self) -> u16 {
        self.configured_sample
    }

    pub(crate) fn observe_pins(
        &mut self,
        pin_state: u8,
    ) -> u8 {
        let clock_high = (pin_state & GBA_CARTRIDGE_GYRO_CLOCK_PIN_MASK) != 0;
        let mut should_output = self.clock_high && !clock_high;

        if (pin_state & GBA_CARTRIDGE_GYRO_SAMPLE_PIN_MASK) != 0 {
            self.shift_register = self.configured_sample;
            should_output = true;
        }

        let mut output_pins = 0;
        if should_output {
            let output_bit = ((self.shift_register >> 15) & 0x1) as u8;
            self.shift_register <<= 1;
            output_pins = output_bit << 2;
        }

        self.clock_high = clock_high;
        output_pins & GBA_CARTRIDGE_GYRO_OUTPUT_PIN_MASK
    }
}
