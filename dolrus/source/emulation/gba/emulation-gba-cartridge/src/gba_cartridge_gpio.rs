use crate::gba_cartridge_gyro::GbaCartridgeGyro;
use crate::gba_cartridge_hardware_profile::GbaCartridgeHardwareProfile;
use crate::gba_cartridge_light_sensor::GbaCartridgeLightSensor;
use crate::gba_cartridge_rtc::GbaCartridgeRtc;
use crate::gba_cartridge_rumble::GbaCartridgeRumble;

pub(crate) const GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS: u32 = 0x0000_00C4;
pub(crate) const GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS: u32 = 0x0000_00C6;
pub(crate) const GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS: u32 = 0x0000_00C8;

const GPIO_PIN_MASK: u8 = 0xF;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeGpio {
    read_write_enabled: bool,
    write_latch: u8,
    pin_state: u8,
    direction: u8,
    gyro: Option<GbaCartridgeGyro>,
    light_sensor: Option<GbaCartridgeLightSensor>,
    rtc: Option<GbaCartridgeRtc>,
    rumble: Option<GbaCartridgeRumble>,
}

impl GbaCartridgeGpio {
    pub(crate) fn new(hardware_profile: GbaCartridgeHardwareProfile) -> Self {
        Self {
            read_write_enabled: false,
            write_latch: 0,
            pin_state: 0,
            direction: 0,
            gyro: hardware_profile.gyro_enabled().then(GbaCartridgeGyro::new),
            light_sensor: hardware_profile
                .light_sensor_enabled()
                .then(GbaCartridgeLightSensor::new),
            rtc: hardware_profile.rtc_enabled().then(GbaCartridgeRtc::new),
            rumble: hardware_profile.rumble_enabled().then(GbaCartridgeRumble::new),
        }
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

        if let Some(gyro) = self.gyro.as_mut() {
            let driven_pins = gyro.observe_pins(observed_pin_state);
            observed_pin_state = drive_output_pins(direction, observed_pin_state, driven_pins);
        }

        if let Some(rumble) = self.rumble.as_mut() {
            rumble.observe_pins(observed_pin_state);
        }

        if let Some(light_sensor) = self.light_sensor.as_mut() {
            let driven_pins = light_sensor.observe_pins(observed_pin_state);
            observed_pin_state = drive_output_pins(direction, observed_pin_state, driven_pins);
        }

        self.pin_state = observed_pin_state;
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

#[cfg(test)]
impl GbaCartridgeGpio {
    pub(crate) fn set_gyro_sample_for_testing(
        &mut self,
        configured_sample: u16,
    ) -> bool {
        let Some(gyro) = self.gyro.as_mut() else {
            return false;
        };

        gyro.set_sample_for_testing(configured_sample);
        true
    }

    pub(crate) fn set_light_sample_for_testing(
        &mut self,
        configured_sample: u8,
    ) -> bool {
        let Some(light_sensor) = self.light_sensor.as_mut() else {
            return false;
        };

        light_sensor.set_sample_for_testing(configured_sample);
        true
    }

    pub(crate) fn rumble_motor_enabled_for_testing(&self) -> bool {
        let Some(rumble) = self.rumble.as_ref() else {
            return false;
        };

        rumble.motor_enabled_for_testing()
    }
}
