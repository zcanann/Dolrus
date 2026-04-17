use crate::gba_cartridge_gyro_sensor::GbaCartridgeGyroSensor;
use crate::gba_cartridge_light_sensor::GbaCartridgeLightSensor;
use crate::gba_cartridge_persistent_save::GbaCartridgeRtcPersistentState;
use crate::gba_cartridge_rtc::GbaCartridgeRtc;
use crate::gba_cartridge_rumble::GbaCartridgeRumble;

pub(crate) const GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS: u32 = 0x0000_00C4;
pub(crate) const GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS: u32 = 0x0000_00C6;
pub(crate) const GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS: u32 = 0x0000_00C8;

const GPIO_PIN_MASK: u8 = 0xF;
const GPIO_RTC_OUTPUT_PIN_MASK: u8 = 0x2;
const GPIO_GYRO_OUTPUT_PIN_MASK: u8 = 0x4;
const GPIO_LIGHT_SENSOR_OUTPUT_PIN_MASK: u8 = 0x8;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeGpio {
    read_write_enabled: bool,
    write_latch: u8,
    pin_state: u8,
    direction: u8,
    gyro_sensor: Option<GbaCartridgeGyroSensor>,
    light_sensor: Option<GbaCartridgeLightSensor>,
    rtc: Option<GbaCartridgeRtc>,
    rumble: Option<GbaCartridgeRumble>,
}

impl GbaCartridgeGpio {
    fn new() -> Self {
        Self {
            read_write_enabled: false,
            write_latch: 0,
            pin_state: 0,
            direction: 0,
            gyro_sensor: None,
            light_sensor: None,
            rtc: None,
            rumble: None,
        }
    }

    pub(crate) fn new_with_devices(
        rtc_enabled: bool,
        gyro_sensor_enabled: bool,
        light_sensor_enabled: bool,
        rumble_enabled: bool,
    ) -> Option<Self> {
        let mut gpio = Self::new();
        gpio.rtc = rtc_enabled.then(GbaCartridgeRtc::new);
        gpio.gyro_sensor = gyro_sensor_enabled.then(GbaCartridgeGyroSensor::new);
        gpio.light_sensor = light_sensor_enabled.then(GbaCartridgeLightSensor::new);
        gpio.rumble = rumble_enabled.then(GbaCartridgeRumble::new);

        (rtc_enabled || gyro_sensor_enabled || light_sensor_enabled || rumble_enabled).then_some(gpio)
    }

    pub(crate) fn reconfigure_devices_preserving_external_configuration(
        &self,
        rtc_enabled: bool,
        gyro_sensor_enabled: bool,
        light_sensor_enabled: bool,
        rumble_enabled: bool,
    ) -> Option<Self> {
        if !(rtc_enabled || gyro_sensor_enabled || light_sensor_enabled || rumble_enabled) {
            return None;
        }

        let mut reconfigured_gpio = Self {
            read_write_enabled: self.read_write_enabled,
            write_latch: self.write_latch,
            pin_state: self.pin_state,
            direction: self.direction,
            gyro_sensor: if gyro_sensor_enabled {
                self.gyro_sensor
                    .clone()
                    .or_else(|| Some(GbaCartridgeGyroSensor::new()))
            } else {
                None
            },
            light_sensor: if light_sensor_enabled {
                self.light_sensor
                    .clone()
                    .or_else(|| Some(GbaCartridgeLightSensor::new()))
            } else {
                None
            },
            rtc: if rtc_enabled {
                self.rtc.clone().or_else(|| Some(GbaCartridgeRtc::new()))
            } else {
                None
            },
            rumble: if rumble_enabled {
                self.rumble.clone().or_else(|| Some(GbaCartridgeRumble::new()))
            } else {
                None
            },
        };

        if self.rtc.is_some() && !rtc_enabled {
            reconfigured_gpio.clear_removed_device_output_pins(GPIO_RTC_OUTPUT_PIN_MASK);
        }
        if self.gyro_sensor.is_some() && !gyro_sensor_enabled {
            reconfigured_gpio.clear_removed_device_output_pins(GPIO_GYRO_OUTPUT_PIN_MASK);
        }
        if self.light_sensor.is_some() && !light_sensor_enabled {
            reconfigured_gpio.clear_removed_device_output_pins(GPIO_LIGHT_SENSOR_OUTPUT_PIN_MASK);
        }

        Some(reconfigured_gpio)
    }

    pub(crate) fn has_rtc(&self) -> bool {
        self.rtc.is_some()
    }

    pub(crate) fn has_light_sensor(&self) -> bool {
        self.light_sensor.is_some()
    }

    pub(crate) fn has_gyro_sensor(&self) -> bool {
        self.gyro_sensor.is_some()
    }

    pub(crate) fn has_rumble(&self) -> bool {
        self.rumble.is_some()
    }

    pub(crate) fn rumble_active(&self) -> bool {
        self.rumble.as_ref().is_some_and(GbaCartridgeRumble::active)
    }

    pub(crate) fn light_sensor_luminance_level(&self) -> Option<u8> {
        self.light_sensor
            .as_ref()
            .map(GbaCartridgeLightSensor::configured_luminance)
    }

    pub(crate) fn gyro_sensor_sample(&self) -> Option<u16> {
        self.gyro_sensor
            .as_ref()
            .map(GbaCartridgeGyroSensor::configured_sample)
    }

    pub(crate) fn rtc_control(&self) -> Option<u8> {
        self.rtc.as_ref().map(GbaCartridgeRtc::control)
    }

    pub(crate) fn rtc_time_bytes(&self) -> Option<[u8; 7]> {
        self.rtc.as_ref().map(GbaCartridgeRtc::time_bytes)
    }

    pub(crate) fn rtc_persistent_state(&self) -> Option<GbaCartridgeRtcPersistentState> {
        self.rtc.as_ref().map(GbaCartridgeRtc::persistent_state)
    }

    pub(crate) const fn visible_control_register_value(&self) -> u8 {
        if self.read_write_enabled { 1 } else { 0 }
    }

    pub(crate) fn visible_direction_register_value(&self) -> u8 {
        self.read_u8(GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS)
            .unwrap_or(0)
    }

    pub(crate) fn visible_data_register_value(&self) -> u8 {
        self.read_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS)
            .unwrap_or(0)
    }

    pub(crate) fn advance_rtc_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) {
        if let Some(rtc) = self.rtc.as_mut() {
            rtc.advance_cycles(elapsed_cycles);
        }
    }

    pub(crate) fn load_rtc_persistent_state(
        &mut self,
        persistent_state: GbaCartridgeRtcPersistentState,
    ) -> bool {
        let Some(rtc) = self.rtc.as_mut() else {
            return false;
        };

        rtc.load_persistent_state(persistent_state);
        true
    }

    pub(crate) fn reset_volatile_state_preserving_external_configuration(&mut self) {
        let rtc_enabled = self.has_rtc();
        let gyro_sensor_enabled = self.has_gyro_sensor();
        let light_sensor_enabled = self.has_light_sensor();
        let rumble_enabled = self.has_rumble();
        let light_sensor_luminance_level = self.light_sensor_luminance_level();
        let gyro_sensor_sample = self.gyro_sensor_sample();
        let rtc_persistent_state = self.rtc_persistent_state();

        let Some(reset_gpio) = Self::new_with_devices(rtc_enabled, gyro_sensor_enabled, light_sensor_enabled, rumble_enabled) else {
            return;
        };
        *self = reset_gpio;

        if let Some(rtc_persistent_state) = rtc_persistent_state {
            let _ = self.load_rtc_persistent_state(rtc_persistent_state);
        }
        if let Some(light_sensor_luminance_level) = light_sensor_luminance_level {
            let _ = self.set_light_sensor_luminance_level(light_sensor_luminance_level);
        }
        if let Some(gyro_sensor_sample) = gyro_sensor_sample {
            let _ = self.set_gyro_sensor_sample(gyro_sensor_sample);
        }
    }

    pub(crate) fn set_light_sensor_luminance_level(
        &mut self,
        luminance_level: u8,
    ) -> bool {
        let Some(light_sensor) = self.light_sensor.as_mut() else {
            return false;
        };

        light_sensor.set_luminance_level(luminance_level);
        true
    }

    pub(crate) fn set_gyro_sensor_sample(
        &mut self,
        sample: u16,
    ) -> bool {
        let Some(gyro_sensor) = self.gyro_sensor.as_mut() else {
            return false;
        };

        gyro_sensor.set_sample(sample);
        true
    }

    pub(crate) fn read_u8(
        &self,
        local_address: u32,
    ) -> Option<u8> {
        let register_value = self.register_value(register_local_address(local_address)?)?;
        let register_byte_shift = u32::from((local_address & 0x1) as u8) * 8;

        Some(((register_value >> register_byte_shift) & 0xFF) as u8)
    }

    pub(crate) fn write_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) -> bool {
        let Some(register_local_address) = register_local_address(local_address) else {
            return false;
        };

        if (local_address & 0x1) != 0 {
            return true;
        }

        self.write_halfword(register_local_address, u16::from(value))
    }

    fn write_halfword(
        &mut self,
        local_address: u32,
        value: u16,
    ) -> bool {
        match local_address {
            GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS => self.write_data(value),
            GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS => self.write_direction(value),
            GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS => self.write_control(value),
            _ => return false,
        }

        true
    }

    fn register_value(
        &self,
        local_address: u32,
    ) -> Option<u16> {
        let visible_value = if self.read_write_enabled {
            match local_address {
                GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS => u16::from(self.pin_state),
                GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS => u16::from(self.direction),
                GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS => 1,
                _ => return None,
            }
        } else {
            match local_address {
                GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS | GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS | GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS => 0,
                _ => return None,
            }
        };

        Some(visible_value)
    }

    fn write_data(
        &mut self,
        value: u16,
    ) {
        self.write_latch = (value as u8) & GPIO_PIN_MASK;
        self.pin_state &= !self.direction;
        self.pin_state |= self.write_latch & self.direction;
        self.read_pins();
    }

    fn write_direction(
        &mut self,
        value: u16,
    ) {
        self.direction = (value as u8) & GPIO_PIN_MASK;
        self.pin_state &= !self.direction;
        self.pin_state |= self.write_latch & self.direction;
        self.read_pins();
    }

    fn write_control(
        &mut self,
        value: u16,
    ) {
        self.read_write_enabled = (value & 0x1) != 0;
    }

    fn read_pins(&mut self) {
        let direction = self.direction;
        let mut observed_pin_state = self.pin_state;

        if let Some(rtc) = self.rtc.as_mut() {
            let driven_pins = rtc.observe_pins(observed_pin_state);
            observed_pin_state = drive_output_pins(direction, observed_pin_state, driven_pins);
        }
        if let Some(gyro_sensor) = self.gyro_sensor.as_mut() {
            let driven_pins = gyro_sensor.observe_pins(observed_pin_state);
            observed_pin_state = drive_output_pins(direction, observed_pin_state, driven_pins);
        }
        if let Some(light_sensor) = self.light_sensor.as_mut() {
            let driven_pins = light_sensor.observe_pins(observed_pin_state);
            observed_pin_state = drive_output_pins(direction, observed_pin_state, driven_pins);
        }
        if let Some(rumble) = self.rumble.as_mut() {
            rumble.observe_pins(observed_pin_state);
        }

        self.pin_state = observed_pin_state;
    }

    fn clear_removed_device_output_pins(
        &mut self,
        output_pin_mask: u8,
    ) {
        self.pin_state &= !(output_pin_mask & !self.direction & GPIO_PIN_MASK);
    }
}

fn drive_output_pins(
    direction: u8,
    pin_state: u8,
    pins: u8,
) -> u8 {
    let mut driven_pin_state = pin_state & direction;
    driven_pin_state |= pins & !direction & GPIO_PIN_MASK;
    driven_pin_state
}

fn register_local_address(local_address: u32) -> Option<u32> {
    match local_address & !0x1 {
        GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS => Some(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS),
        GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS => Some(GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS),
        GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS => Some(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) fn build_rtc_command_byte(
    command_index: u8,
    reading: bool,
) -> u8 {
    0x06 | ((command_index & 0x7) << 4) | (u8::from(reading) << 7)
}

#[cfg(test)]
pub(crate) fn write_gpio_command_byte(
    gpio: &mut GbaCartridgeGpio,
    command_byte: u8,
) {
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x0001);
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, 0x0007);

    for bit_index in 0..8 {
        let bit_value = (command_byte >> bit_index) & 0x1;
        write_gpio_data_pins(gpio, 0x0004 | (u16::from(bit_value) << 1));
        write_gpio_data_pins(gpio, 0x0005 | (u16::from(bit_value) << 1));
    }
}

#[cfg(test)]
pub(crate) fn write_gpio_data_byte(
    gpio: &mut GbaCartridgeGpio,
    data_byte: u8,
) {
    for bit_index in 0..8 {
        let bit_value = (data_byte >> bit_index) & 0x1;
        write_gpio_data_pins(gpio, 0x0004 | (u16::from(bit_value) << 1));
        write_gpio_data_pins(gpio, 0x0005 | (u16::from(bit_value) << 1));
    }
}

#[cfg(test)]
pub(crate) fn read_gpio_data_byte(gpio: &mut GbaCartridgeGpio) -> u8 {
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, 0x0005);

    let mut assembled_byte = 0u8;
    for bit_index in 0..8 {
        write_gpio_data_pins(gpio, 0x0004);
        let sio_value = (read_gpio_low_byte(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS) >> 1) & 0x1;
        assembled_byte |= sio_value << bit_index;
        write_gpio_data_pins(gpio, 0x0005);
    }

    assembled_byte
}

#[cfg(test)]
pub(crate) fn write_gpio_halfword(
    gpio: &mut GbaCartridgeGpio,
    local_address: u32,
    value: u16,
) {
    assert!(gpio.write_halfword(local_address, value));
}

#[cfg(test)]
pub(crate) fn read_gpio_low_byte(
    gpio: &GbaCartridgeGpio,
    local_address: u32,
) -> u8 {
    gpio.read_u8(local_address).unwrap()
}

#[cfg(test)]
fn write_gpio_data_pins(
    gpio: &mut GbaCartridgeGpio,
    value: u16,
) {
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, value);
}
