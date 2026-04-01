use common_errors::DolrusError;

use crate::GbaLinkedSession;

impl GbaLinkedSession {
    pub fn set_machine_cartridge_light_sensor_luminance_level(
        &mut self,
        console_index: usize,
        luminance_level: u8,
    ) -> Result<(), DolrusError> {
        self.machine_mut(console_index)?
            .set_cartridge_light_sensor_luminance_level(luminance_level)
    }

    pub fn set_machine_cartridge_gyro_sensor_sample(
        &mut self,
        console_index: usize,
        sample: u16,
    ) -> Result<(), DolrusError> {
        self.machine_mut(console_index)?
            .set_cartridge_gyro_sensor_sample(sample)
    }

    pub fn set_machine_cartridge_tilt_sensor_sample_levels(
        &mut self,
        console_index: usize,
        x_sample: u16,
        y_sample: u16,
    ) -> Result<(), DolrusError> {
        self.machine_mut(console_index)?
            .set_cartridge_tilt_sensor_sample_levels(x_sample, y_sample)
    }

    pub fn set_machine_cartridge_e_reader_scan_enabled(
        &mut self,
        console_index: usize,
        scan_enabled: bool,
    ) -> Result<(), DolrusError> {
        self.machine_mut(console_index)?
            .set_cartridge_e_reader_scan_enabled(scan_enabled)?;
        self.refresh_machine_load_report_for_current_media_state(console_index)?;
        Ok(())
    }

    pub fn set_machine_cartridge_e_reader_scan_height(
        &mut self,
        console_index: usize,
        configured_scan_height: u16,
    ) -> Result<(), DolrusError> {
        self.machine_mut(console_index)?
            .set_cartridge_e_reader_scan_height(configured_scan_height)
    }

    pub fn advance_machine_cartridge_e_reader_scanline(
        &mut self,
        console_index: usize,
    ) -> Result<(), DolrusError> {
        self.machine_mut(console_index)?
            .advance_cartridge_e_reader_scanline()
    }

    pub fn reset_machine_cartridge_e_reader(
        &mut self,
        console_index: usize,
    ) -> Result<(), DolrusError> {
        self.machine_mut(console_index)?.reset_cartridge_e_reader()
    }
}
