pub(crate) const GBA_CARTRIDGE_TILT_ARM_LOCAL_ADDRESS: u32 = 0x0000_8000;
pub(crate) const GBA_CARTRIDGE_TILT_LATCH_LOCAL_ADDRESS: u32 = 0x0000_8100;
pub(crate) const GBA_CARTRIDGE_TILT_X_LOW_LOCAL_ADDRESS: u32 = 0x0000_8200;
pub(crate) const GBA_CARTRIDGE_TILT_X_HIGH_LOCAL_ADDRESS: u32 = 0x0000_8300;
pub(crate) const GBA_CARTRIDGE_TILT_Y_LOW_LOCAL_ADDRESS: u32 = 0x0000_8400;
pub(crate) const GBA_CARTRIDGE_TILT_Y_HIGH_LOCAL_ADDRESS: u32 = 0x0000_8500;

const GBA_CARTRIDGE_TILT_ARM_COMMAND: u8 = 0x55;
const GBA_CARTRIDGE_TILT_LATCH_COMMAND: u8 = 0xAA;
const GBA_CARTRIDGE_TILT_HIGH_BYTE_READY_MASK: u8 = 0x80;
const GBA_CARTRIDGE_TILT_SAMPLE_MASK: u16 = 0x0FFF;
const GBA_CARTRIDGE_TILT_NEUTRAL_SAMPLE: u16 = 0x03A0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaCartridgeTiltState {
    Idle,
    Armed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeTilt {
    configured_sample_x: u16,
    configured_sample_y: u16,
    latched_sample_x: u16,
    latched_sample_y: u16,
    state: GbaCartridgeTiltState,
}

impl GbaCartridgeTilt {
    pub(crate) fn new() -> Self {
        let neutral_sample = normalize_sample(GBA_CARTRIDGE_TILT_NEUTRAL_SAMPLE);

        Self {
            configured_sample_x: neutral_sample,
            configured_sample_y: neutral_sample,
            latched_sample_x: neutral_sample,
            latched_sample_y: neutral_sample,
            state: GbaCartridgeTiltState::Idle,
        }
    }

    pub(crate) fn read_u8(
        &self,
        local_address: u32,
    ) -> Option<u8> {
        match local_address {
            GBA_CARTRIDGE_TILT_X_LOW_LOCAL_ADDRESS => Some((self.latched_sample_x & 0x00FF) as u8),
            GBA_CARTRIDGE_TILT_X_HIGH_LOCAL_ADDRESS => Some(((self.latched_sample_x >> 8) as u8 & 0x0F) | GBA_CARTRIDGE_TILT_HIGH_BYTE_READY_MASK),
            GBA_CARTRIDGE_TILT_Y_LOW_LOCAL_ADDRESS => Some((self.latched_sample_y & 0x00FF) as u8),
            GBA_CARTRIDGE_TILT_Y_HIGH_LOCAL_ADDRESS => Some((self.latched_sample_y >> 8) as u8 & 0x0F),
            _ => None,
        }
    }

    pub(crate) fn write_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) -> bool {
        match local_address {
            GBA_CARTRIDGE_TILT_ARM_LOCAL_ADDRESS => {
                self.state = if value == GBA_CARTRIDGE_TILT_ARM_COMMAND {
                    GbaCartridgeTiltState::Armed
                } else {
                    GbaCartridgeTiltState::Idle
                };
                true
            }
            GBA_CARTRIDGE_TILT_LATCH_LOCAL_ADDRESS => {
                if value == GBA_CARTRIDGE_TILT_LATCH_COMMAND && self.state == GbaCartridgeTiltState::Armed {
                    self.latched_sample_x = self.configured_sample_x;
                    self.latched_sample_y = self.configured_sample_y;
                }

                self.state = GbaCartridgeTiltState::Idle;
                true
            }
            _ => false,
        }
    }

    #[cfg(test)]
    pub(crate) fn set_samples_for_testing(
        &mut self,
        configured_sample_x: u16,
        configured_sample_y: u16,
    ) {
        self.configured_sample_x = normalize_sample(configured_sample_x);
        self.configured_sample_y = normalize_sample(configured_sample_y);
    }
}

fn normalize_sample(configured_sample: u16) -> u16 {
    configured_sample & GBA_CARTRIDGE_TILT_SAMPLE_MASK
}
