use emulation_gba_cartridge::GbaCartridgeEepromState;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineCartridgeHardwareState {
    provisioned_rtc_gpio: bool,
    provisioned_e_reader: bool,
    provisioned_light_sensor: bool,
    provisioned_gyro_sensor: bool,
    provisioned_rumble: bool,
    provisioned_tilt_sensor: bool,
    e_reader_scan_enabled: bool,
    e_reader_scan_x: u16,
    e_reader_scan_y: u16,
    e_reader_configured_scan_height: u16,
    e_reader_current_scanline_block_loaded: bool,
    e_reader_activated_scan_card_count: usize,
    e_reader_queued_scan_card_count: usize,
    e_reader_active_scan_card_scanline_block_count: usize,
    e_reader_remaining_scanline_block_count: usize,
    rumble_active: bool,
    eeprom_state: Option<GbaCartridgeEepromState>,
    rtc_control: Option<u8>,
    rtc_time_bytes: Option<[u8; 7]>,
    gpio_control: Option<u8>,
    gpio_direction: Option<u8>,
    gpio_data: Option<u8>,
    light_sensor_luminance_level: Option<u8>,
    gyro_sensor_sample: Option<u16>,
    tilt_sensor_sample_levels: Option<(u16, u16)>,
}

impl GbaMachineCartridgeHardwareState {
    pub const fn new(
        provisioned_rtc_gpio: bool,
        provisioned_e_reader: bool,
        provisioned_light_sensor: bool,
        provisioned_gyro_sensor: bool,
        provisioned_rumble: bool,
        provisioned_tilt_sensor: bool,
        e_reader_scan_enabled: bool,
        e_reader_scan_x: u16,
        e_reader_scan_y: u16,
        e_reader_configured_scan_height: u16,
        e_reader_current_scanline_block_loaded: bool,
        e_reader_activated_scan_card_count: usize,
        e_reader_queued_scan_card_count: usize,
        e_reader_active_scan_card_scanline_block_count: usize,
        e_reader_remaining_scanline_block_count: usize,
        rumble_active: bool,
    ) -> Self {
        Self {
            provisioned_rtc_gpio,
            provisioned_e_reader,
            provisioned_light_sensor,
            provisioned_gyro_sensor,
            provisioned_rumble,
            provisioned_tilt_sensor,
            e_reader_scan_enabled,
            e_reader_scan_x,
            e_reader_scan_y,
            e_reader_configured_scan_height,
            e_reader_current_scanline_block_loaded,
            e_reader_activated_scan_card_count,
            e_reader_queued_scan_card_count,
            e_reader_active_scan_card_scanline_block_count,
            e_reader_remaining_scanline_block_count,
            rumble_active,
            eeprom_state: None,
            rtc_control: None,
            rtc_time_bytes: None,
            gpio_control: None,
            gpio_direction: None,
            gpio_data: None,
            light_sensor_luminance_level: None,
            gyro_sensor_sample: None,
            tilt_sensor_sample_levels: None,
        }
    }

    pub const fn with_rtc_state(
        mut self,
        rtc_control: Option<u8>,
        rtc_time_bytes: Option<[u8; 7]>,
    ) -> Self {
        self.rtc_control = rtc_control;
        self.rtc_time_bytes = rtc_time_bytes;
        self
    }

    pub const fn with_light_sensor_luminance_level(
        mut self,
        light_sensor_luminance_level: Option<u8>,
    ) -> Self {
        self.light_sensor_luminance_level = light_sensor_luminance_level;
        self
    }

    pub const fn with_gpio_register_surface(
        mut self,
        gpio_control: Option<u8>,
        gpio_direction: Option<u8>,
        gpio_data: Option<u8>,
    ) -> Self {
        self.gpio_control = gpio_control;
        self.gpio_direction = gpio_direction;
        self.gpio_data = gpio_data;
        self
    }

    pub const fn with_gyro_sensor_sample(
        mut self,
        gyro_sensor_sample: Option<u16>,
    ) -> Self {
        self.gyro_sensor_sample = gyro_sensor_sample;
        self
    }

    pub const fn with_eeprom_state(
        mut self,
        eeprom_state: Option<GbaCartridgeEepromState>,
    ) -> Self {
        self.eeprom_state = eeprom_state;
        self
    }

    pub const fn with_tilt_sensor_sample_levels(
        mut self,
        tilt_sensor_sample_levels: Option<(u16, u16)>,
    ) -> Self {
        self.tilt_sensor_sample_levels = tilt_sensor_sample_levels;
        self
    }

    pub(crate) const fn is_meaningfully_present(&self) -> bool {
        self.provisioned_rtc_gpio
            || self.provisioned_e_reader
            || self.provisioned_light_sensor
            || self.provisioned_gyro_sensor
            || self.provisioned_rumble
            || self.provisioned_tilt_sensor
            || self.e_reader_scan_enabled
            || self.e_reader_scan_x != 0
            || self.e_reader_scan_y != 0
            || self.e_reader_configured_scan_height != 0
            || self.e_reader_current_scanline_block_loaded
            || self.e_reader_activated_scan_card_count != 0
            || self.e_reader_queued_scan_card_count != 0
            || self.e_reader_active_scan_card_scanline_block_count != 0
            || self.e_reader_remaining_scanline_block_count != 0
            || self.rumble_active
            || self.eeprom_state.is_some()
            || self.rtc_control.is_some()
            || self.rtc_time_bytes.is_some()
            || self.gpio_control.is_some()
            || self.gpio_direction.is_some()
            || self.gpio_data.is_some()
            || self.light_sensor_luminance_level.is_some()
            || self.gyro_sensor_sample.is_some()
            || self.tilt_sensor_sample_levels.is_some()
    }

    pub const fn provisioned_rtc_gpio(&self) -> bool {
        self.provisioned_rtc_gpio
    }

    pub const fn provisioned_e_reader(&self) -> bool {
        self.provisioned_e_reader
    }

    pub const fn provisioned_light_sensor(&self) -> bool {
        self.provisioned_light_sensor
    }

    pub const fn provisioned_gyro_sensor(&self) -> bool {
        self.provisioned_gyro_sensor
    }

    pub const fn provisioned_rumble(&self) -> bool {
        self.provisioned_rumble
    }

    pub const fn provisioned_tilt_sensor(&self) -> bool {
        self.provisioned_tilt_sensor
    }

    pub const fn e_reader_scan_enabled(&self) -> bool {
        self.e_reader_scan_enabled
    }

    pub const fn e_reader_scan_x(&self) -> u16 {
        self.e_reader_scan_x
    }

    pub const fn e_reader_scan_y(&self) -> u16 {
        self.e_reader_scan_y
    }

    pub const fn e_reader_configured_scan_height(&self) -> u16 {
        self.e_reader_configured_scan_height
    }

    pub const fn e_reader_current_scanline_block_loaded(&self) -> bool {
        self.e_reader_current_scanline_block_loaded
    }

    pub const fn e_reader_activated_scan_card_count(&self) -> usize {
        self.e_reader_activated_scan_card_count
    }

    pub const fn e_reader_queued_scan_card_count(&self) -> usize {
        self.e_reader_queued_scan_card_count
    }

    pub const fn e_reader_active_scan_card_scanline_block_count(&self) -> usize {
        self.e_reader_active_scan_card_scanline_block_count
    }

    pub const fn e_reader_remaining_scanline_block_count(&self) -> usize {
        self.e_reader_remaining_scanline_block_count
    }

    pub const fn rumble_active(&self) -> bool {
        self.rumble_active
    }

    pub const fn eeprom_state(&self) -> Option<GbaCartridgeEepromState> {
        self.eeprom_state
    }

    pub const fn rtc_control(&self) -> Option<u8> {
        self.rtc_control
    }

    pub const fn rtc_time_bytes(&self) -> Option<[u8; 7]> {
        self.rtc_time_bytes
    }

    pub const fn gpio_control(&self) -> Option<u8> {
        self.gpio_control
    }

    pub const fn gpio_direction(&self) -> Option<u8> {
        self.gpio_direction
    }

    pub const fn gpio_data(&self) -> Option<u8> {
        self.gpio_data
    }

    pub const fn light_sensor_luminance_level(&self) -> Option<u8> {
        self.light_sensor_luminance_level
    }

    pub const fn gyro_sensor_sample(&self) -> Option<u16> {
        self.gyro_sensor_sample
    }

    pub const fn tilt_sensor_sample_levels(&self) -> Option<(u16, u16)> {
        self.tilt_sensor_sample_levels
    }
}
