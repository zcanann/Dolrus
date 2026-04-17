use common_errors::DolrusError;

use super::GbaMachine;
use crate::GbaMachineCartridgeHardwareState;

impl GbaMachine {
    pub fn cartridge_hardware_state(&self) -> Result<Option<GbaMachineCartridgeHardwareState>, DolrusError> {
        if self.memory_map.cartridge_header()?.is_none() {
            return Ok(None);
        }

        let e_reader_scan_status = self.memory_map.cartridge_e_reader_scan_status()?;
        let cartridge_hardware_state = GbaMachineCartridgeHardwareState::new(
            self.memory_map.cartridge_provisioned_rtc_gpio()?,
            self.memory_map.cartridge_provisioned_e_reader()?,
            self.memory_map.cartridge_provisioned_light_sensor()?,
            self.memory_map.cartridge_provisioned_gyro_sensor()?,
            self.memory_map.cartridge_provisioned_rumble()?,
            self.memory_map.cartridge_provisioned_tilt_sensor()?,
            e_reader_scan_status.is_some_and(|scan_status| scan_status.scan_enabled()),
            e_reader_scan_status.map_or(0, |scan_status| scan_status.scan_x()),
            e_reader_scan_status.map_or(0, |scan_status| scan_status.scan_y()),
            e_reader_scan_status.map_or(0, |scan_status| scan_status.configured_scan_height()),
            e_reader_scan_status.is_some_and(|scan_status| scan_status.current_scanline_block_loaded()),
            e_reader_scan_status.map_or(0, |scan_status| scan_status.activated_scan_card_count()),
            e_reader_scan_status.map_or(0, |scan_status| scan_status.queued_scan_card_count()),
            e_reader_scan_status.map_or(0, |scan_status| scan_status.active_scan_card_scanline_block_count()),
            e_reader_scan_status.map_or(0, |scan_status| scan_status.remaining_scanline_block_count()),
            self.memory_map.cartridge_rumble_active()?,
        )
        .with_eeprom_state(self.memory_map.cartridge_eeprom_state()?)
        .with_rtc_state(self.memory_map.cartridge_rtc_control()?, self.memory_map.cartridge_rtc_time_bytes()?)
        .with_gpio_register_surface(
            self.memory_map.cartridge_gpio_control_register_value()?,
            self.memory_map.cartridge_gpio_direction_register_value()?,
            self.memory_map.cartridge_gpio_data_register_value()?,
        )
        .with_light_sensor_luminance_level(self.memory_map.cartridge_light_sensor_luminance_level()?)
        .with_gyro_sensor_sample(self.memory_map.cartridge_gyro_sensor_sample()?)
        .with_tilt_sensor_sample_levels(self.memory_map.cartridge_tilt_sensor_sample_levels()?);

        if !cartridge_hardware_state.is_meaningfully_present() {
            return Ok(None);
        }

        Ok(Some(cartridge_hardware_state))
    }
}
