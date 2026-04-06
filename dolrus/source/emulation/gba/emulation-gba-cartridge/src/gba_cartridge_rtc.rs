const GPIO_PIN_SCK: u8 = 0x1;
const GPIO_PIN_SIO: u8 = 0x2;
const GPIO_PIN_CS: u8 = 0x4;

const RTC_COMMAND_RESET: u8 = 0;
const RTC_COMMAND_DATETIME: u8 = 2;
const RTC_COMMAND_FORCE_IRQ: u8 = 3;
const RTC_COMMAND_CONTROL: u8 = 4;
const RTC_COMMAND_TIME: u8 = 6;
const RTC_CONTROL_HOUR24_BIT: u8 = 0x40;

const RTC_COMMAND_BYTE_COUNTS: [u8; 8] = [0, 0, 7, 0, 1, 0, 3, 0];
const RTC_DEFAULT_WEEKDAY: u8 = 6;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeRtc {
    bytes_remaining: u8,
    bits_read: u8,
    bits: u8,
    command_active: bool,
    sck_high: bool,
    sio_output_high: bool,
    command: u8,
    control: u8,
    time: [u8; 7],
}

impl GbaCartridgeRtc {
    pub(crate) fn new() -> Self {
        let control = RTC_CONTROL_HOUR24_BIT;
        Self {
            bytes_remaining: 0,
            bits_read: 0,
            bits: 0,
            command_active: false,
            sck_high: true,
            sio_output_high: true,
            command: 0,
            control,
            time: build_default_time_bytes(control),
        }
    }

    pub(crate) fn observe_pins(
        &mut self,
        pin_state: u8,
    ) -> u8 {
        if (pin_state & GPIO_PIN_CS) == 0 {
            self.reset_transfer_state();
            return GPIO_PIN_SIO;
        }

        if !self.command_active {
            if (pin_state & GPIO_PIN_SCK) == 0 {
                self.capture_current_input_bit(pin_state);
            }
            if !self.sck_high && (pin_state & GPIO_PIN_SCK) != 0 {
                self.bits_read += 1;
                if self.bits_read == 8 {
                    self.begin_command();
                }
            }
        } else if !rtc_command_is_reading(self.command) {
            if (pin_state & GPIO_PIN_SCK) == 0 {
                self.capture_current_input_bit(pin_state);
            }
            if !self.sck_high && (pin_state & GPIO_PIN_SCK) != 0 {
                let input_bit = u8::from((pin_state & GPIO_PIN_SIO) != 0);
                if (((self.bits >> self.bits_read) & 0x1) ^ input_bit) != 0 {
                    self.bits &= !(1 << self.bits_read);
                }

                self.bits_read += 1;
                if self.bits_read == 8 {
                    self.process_byte();
                }
            }
        } else if self.sck_high && (pin_state & GPIO_PIN_SCK) == 0 {
            self.sio_output_high = self.output_current_bit();
            self.bits_read += 1;
            if self.bits_read == 8 {
                self.bits_read = 0;
                if self.bytes_remaining == 0 {
                    self.bytes_remaining = rtc_command_byte_count(self.command);
                }
                if self.bytes_remaining > 0 {
                    self.bytes_remaining -= 1;
                }
                if self.bytes_remaining == 0 {
                    self.bytes_remaining = rtc_command_byte_count(self.command);
                }
            }
        }

        self.sck_high = (pin_state & GPIO_PIN_SCK) != 0;
        u8::from(self.sio_output_high) << 1
    }

    pub(crate) const fn control(&self) -> u8 {
        self.control
    }

    pub(crate) const fn time_bytes(&self) -> [u8; 7] {
        self.time
    }

    fn reset_transfer_state(&mut self) {
        self.bytes_remaining = 0;
        self.bits_read = 0;
        self.bits = 0;
        self.command_active = false;
        self.command = 0;
        self.sck_high = true;
        self.sio_output_high = true;
    }

    fn capture_current_input_bit(
        &mut self,
        pin_state: u8,
    ) {
        self.bits &= !(1 << self.bits_read);
        self.bits |= u8::from((pin_state & GPIO_PIN_SIO) != 0) << self.bits_read;
    }

    fn begin_command(&mut self) {
        if rtc_command_magic(self.bits) == 0x06 {
            self.command = self.bits;
            self.bytes_remaining = rtc_command_byte_count(self.command);
            self.command_active = true;

            match rtc_command_kind(self.command) {
                RTC_COMMAND_RESET => {
                    self.control = 0;
                }
                RTC_COMMAND_DATETIME | RTC_COMMAND_TIME => {
                    self.time = build_default_time_bytes(self.control);
                }
                RTC_COMMAND_FORCE_IRQ | RTC_COMMAND_CONTROL => {}
                _ => {}
            }
        }

        self.bits = 0;
        self.bits_read = 0;
    }

    fn process_byte(&mut self) {
        match rtc_command_kind(self.command) {
            RTC_COMMAND_CONTROL => {
                self.control = self.bits;
            }
            RTC_COMMAND_FORCE_IRQ | RTC_COMMAND_RESET | RTC_COMMAND_DATETIME | RTC_COMMAND_TIME => {}
            _ => {}
        }

        self.bits = 0;
        self.bits_read = 0;
        if self.bytes_remaining > 0 {
            self.bytes_remaining -= 1;
        }
        if self.bytes_remaining == 0 {
            self.bytes_remaining = rtc_command_byte_count(self.command);
        }
    }

    fn output_current_bit(&self) -> bool {
        let output_byte = match rtc_command_kind(self.command) {
            RTC_COMMAND_CONTROL => self.control,
            RTC_COMMAND_DATETIME | RTC_COMMAND_TIME => {
                let time_index = 7usize.saturating_sub(self.bytes_remaining as usize);
                self.time.get(time_index).copied().unwrap_or(0xFF)
            }
            RTC_COMMAND_FORCE_IRQ | RTC_COMMAND_RESET => 0xFF,
            _ => 0xFF,
        };

        ((output_byte >> self.bits_read) & 0x1) != 0
    }
}

fn rtc_command_byte_count(command: u8) -> u8 {
    RTC_COMMAND_BYTE_COUNTS
        .get(rtc_command_kind(command) as usize)
        .copied()
        .unwrap_or(0)
}

fn rtc_command_kind(command: u8) -> u8 {
    (command >> 4) & 0x7
}

fn rtc_command_magic(command: u8) -> u8 {
    command & 0x0F
}

fn rtc_command_is_reading(command: u8) -> bool {
    (command & 0x80) != 0
}

fn build_default_time_bytes(control: u8) -> [u8; 7] {
    let hour = if (control & RTC_CONTROL_HOUR24_BIT) != 0 { 0 } else { 0 };

    [
        binary_coded_decimal(0),
        binary_coded_decimal(1),
        binary_coded_decimal(1),
        binary_coded_decimal(RTC_DEFAULT_WEEKDAY),
        binary_coded_decimal(hour),
        binary_coded_decimal(0),
        binary_coded_decimal(0),
    ]
}

fn binary_coded_decimal(value: u8) -> u8 {
    (value % 10) | ((value / 10) << 4)
}
