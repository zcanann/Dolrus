pub(crate) const GBA_CARTRIDGE_TILT_SENSOR_WRITE_ENABLE_LOCAL_ADDRESS: u32 = 0x0000_8000;
pub(crate) const GBA_CARTRIDGE_TILT_SENSOR_SAMPLE_LOCAL_ADDRESS: u32 = 0x0000_8100;
pub(crate) const GBA_CARTRIDGE_TILT_SENSOR_X_LOW_LOCAL_ADDRESS: u32 = 0x0000_8200;
pub(crate) const GBA_CARTRIDGE_TILT_SENSOR_X_HIGH_LOCAL_ADDRESS: u32 = 0x0000_8300;
pub(crate) const GBA_CARTRIDGE_TILT_SENSOR_Y_LOW_LOCAL_ADDRESS: u32 = 0x0000_8400;
pub(crate) const GBA_CARTRIDGE_TILT_SENSOR_Y_HIGH_LOCAL_ADDRESS: u32 = 0x0000_8500;

const TILT_SENSOR_MAX_SAMPLE: u16 = 0x0FFF;
const TILT_SENSOR_DEFAULT_SAMPLE: u16 = TILT_SENSOR_MAX_SAMPLE;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeTiltSensor {
    configured_x_sample: u16,
    configured_y_sample: u16,
    sampled_x: u16,
    sampled_y: u16,
    sample_latch_armed: bool,
}

impl GbaCartridgeTiltSensor {
    pub(crate) fn new() -> Self {
        Self {
            configured_x_sample: TILT_SENSOR_DEFAULT_SAMPLE,
            configured_y_sample: TILT_SENSOR_DEFAULT_SAMPLE,
            sampled_x: TILT_SENSOR_DEFAULT_SAMPLE,
            sampled_y: TILT_SENSOR_DEFAULT_SAMPLE,
            sample_latch_armed: false,
        }
    }

    pub(crate) fn set_sample_levels(
        &mut self,
        x_sample: u16,
        y_sample: u16,
    ) {
        self.configured_x_sample = x_sample.min(TILT_SENSOR_MAX_SAMPLE);
        self.configured_y_sample = y_sample.min(TILT_SENSOR_MAX_SAMPLE);
    }

    pub(crate) const fn configured_sample_levels(&self) -> (u16, u16) {
        (self.configured_x_sample, self.configured_y_sample)
    }

    pub(crate) fn reset_volatile_state_preserving_configured_samples(&mut self) {
        let (configured_x_sample, configured_y_sample) = self.configured_sample_levels();

        *self = Self::new();
        self.configured_x_sample = configured_x_sample;
        self.configured_y_sample = configured_y_sample;
    }

    pub(crate) fn read_u8(
        &self,
        local_address: u32,
    ) -> Option<u8> {
        Some(match local_address {
            GBA_CARTRIDGE_TILT_SENSOR_X_LOW_LOCAL_ADDRESS => self.sampled_x as u8,
            GBA_CARTRIDGE_TILT_SENSOR_X_HIGH_LOCAL_ADDRESS => (((self.sampled_x >> 8) & 0xF) as u8) | 0x80,
            GBA_CARTRIDGE_TILT_SENSOR_Y_LOW_LOCAL_ADDRESS => self.sampled_y as u8,
            GBA_CARTRIDGE_TILT_SENSOR_Y_HIGH_LOCAL_ADDRESS => ((self.sampled_y >> 8) & 0xF) as u8,
            _ => return None,
        })
    }

    pub(crate) fn write_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) -> bool {
        match local_address {
            GBA_CARTRIDGE_TILT_SENSOR_WRITE_ENABLE_LOCAL_ADDRESS => {
                if value == 0x55 {
                    self.sample_latch_armed = true;
                }
                true
            }
            GBA_CARTRIDGE_TILT_SENSOR_SAMPLE_LOCAL_ADDRESS => {
                if value == 0xAA && self.sample_latch_armed {
                    self.sampled_x = self.configured_x_sample;
                    self.sampled_y = self.configured_y_sample;
                    self.sample_latch_armed = false;
                }
                true
            }
            _ => false,
        }
    }
}
