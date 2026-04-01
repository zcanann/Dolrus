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
}
