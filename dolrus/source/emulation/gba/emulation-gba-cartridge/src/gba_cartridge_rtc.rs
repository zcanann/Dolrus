use crate::gba_cartridge_persistent_save::GbaCartridgeRtcPersistentState;

const GPIO_PIN_SCK: u8 = 0x1;
const GPIO_PIN_SIO: u8 = 0x2;
const GPIO_PIN_CS: u8 = 0x4;

const RTC_COMMAND_RESET: u8 = 0;
const RTC_COMMAND_DATETIME: u8 = 2;
const RTC_COMMAND_FORCE_IRQ: u8 = 3;
const RTC_COMMAND_CONTROL: u8 = 4;
const RTC_COMMAND_TIME: u8 = 6;
const RTC_CONTROL_HOUR24_BIT: u8 = 0x40;
const RTC_HOUR_PM_BIT: u8 = 0x80;
const GBA_RTC_SECOND_CYCLE_COUNT: u64 = 16_777_216;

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
    subsecond_cycle_remainder: u32,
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
            subsecond_cycle_remainder: 0,
        }
    }

    pub(crate) fn advance_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) {
        let accumulated_cycles = u64::from(self.subsecond_cycle_remainder) + u64::from(elapsed_cycles);
        let elapsed_seconds = accumulated_cycles / GBA_RTC_SECOND_CYCLE_COUNT;
        self.subsecond_cycle_remainder = (accumulated_cycles % GBA_RTC_SECOND_CYCLE_COUNT) as u32;

        if elapsed_seconds != 0 {
            self.advance_seconds(elapsed_seconds);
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

    pub(crate) const fn persistent_state(&self) -> GbaCartridgeRtcPersistentState {
        GbaCartridgeRtcPersistentState::new(Some(self.control), self.time, self.subsecond_cycle_remainder)
    }

    pub(crate) fn load_persistent_state(
        &mut self,
        persistent_state: GbaCartridgeRtcPersistentState,
    ) {
        if let Some(restored_control) = persistent_state.restored_control() {
            self.control = restored_control;
        }
        self.time = persistent_state.time_bytes();
        self.subsecond_cycle_remainder = persistent_state.subsecond_cycle_remainder();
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
                    self.refresh_time_bytes(self.control);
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
                let previous_control = self.control;
                self.control = self.bits;
                self.refresh_time_bytes(previous_control);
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

    fn advance_seconds(
        &mut self,
        elapsed_seconds: u64,
    ) {
        let current_second = u64::from(unpack_bcd(self.time[6]));
        let current_minute = u64::from(unpack_bcd(self.time[5]));
        let current_hour = u64::from(unpack_hour(self.time[4], self.control));
        let current_year = 2000u16 + u16::from(unpack_bcd(self.time[0]));
        let current_month = unpack_bcd(self.time[1]);
        let current_day = unpack_bcd(self.time[2]);
        let current_weekday = unpack_bcd(self.time[3]) % 7;

        let day_second_count = current_hour * 3_600 + current_minute * 60 + current_second + elapsed_seconds;
        let elapsed_days = (day_second_count / 86_400) as u32;
        let remaining_day_seconds = (day_second_count % 86_400) as u32;

        let (advanced_year, advanced_month, advanced_day) = advance_calendar_date(current_year, current_month, current_day, elapsed_days);
        let advanced_weekday = ((u32::from(current_weekday) + elapsed_days) % 7) as u8;
        let advanced_hour = (remaining_day_seconds / 3_600) as u8;
        let advanced_minute = ((remaining_day_seconds / 60) % 60) as u8;
        let advanced_second = (remaining_day_seconds % 60) as u8;

        self.time[0] = binary_coded_decimal((advanced_year % 100) as u8);
        self.time[1] = binary_coded_decimal(advanced_month);
        self.time[2] = binary_coded_decimal(advanced_day);
        self.time[3] = binary_coded_decimal(advanced_weekday);
        self.time[4] = pack_hour(advanced_hour, self.control);
        self.time[5] = binary_coded_decimal(advanced_minute);
        self.time[6] = binary_coded_decimal(advanced_second);
    }

    fn refresh_time_bytes(
        &mut self,
        previous_control: u8,
    ) {
        let current_hour = unpack_hour(self.time[4], previous_control);
        self.time[4] = pack_hour(current_hour, self.control);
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

fn unpack_bcd(value: u8) -> u8 {
    ((value >> 4) * 10) + (value & 0x0F)
}

fn pack_hour(
    hour: u8,
    control: u8,
) -> u8 {
    if (control & RTC_CONTROL_HOUR24_BIT) != 0 {
        return binary_coded_decimal(hour);
    }

    let twelve_hour = hour % 12;
    let pm_bit = if hour >= 12 { RTC_HOUR_PM_BIT } else { 0 };
    binary_coded_decimal(twelve_hour) | pm_bit
}

fn unpack_hour(
    packed_hour: u8,
    control: u8,
) -> u8 {
    if (control & RTC_CONTROL_HOUR24_BIT) != 0 {
        return unpack_bcd(packed_hour);
    }

    let unpacked_twelve_hour = unpack_bcd(packed_hour & !RTC_HOUR_PM_BIT) % 12;
    if (packed_hour & RTC_HOUR_PM_BIT) != 0 {
        unpacked_twelve_hour + 12
    } else {
        unpacked_twelve_hour
    }
}

fn advance_calendar_date(
    mut year: u16,
    mut month: u8,
    mut day: u8,
    elapsed_days: u32,
) -> (u16, u8, u8) {
    for _day_index in 0..elapsed_days {
        day += 1;
        if day <= days_in_month(year, month) {
            continue;
        }

        day = 1;
        month += 1;
        if month <= 12 {
            continue;
        }

        month = 1;
        year += 1;
    }

    (year, month, day)
}

fn days_in_month(
    year: u16,
    month: u8,
) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 31,
    }
}

fn is_leap_year(year: u16) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}
