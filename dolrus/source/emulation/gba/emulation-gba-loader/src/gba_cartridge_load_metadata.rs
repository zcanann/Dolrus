use emulation_gba_cartridge::{GbaCartridgeHeader, GbaCartridgeSaveType};

use crate::gba_cartridge_hardware_feature::GbaCartridgeHardwareFeature;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaCartridgeLoadMetadata {
    detected_rtc_backed_gpio: bool,
    detected_save_type: Option<GbaCartridgeSaveType>,
    queued_e_reader_scan_card_count: usize,
    provisioned_e_reader: bool,
    provisioned_gyro_sensor: bool,
    provisioned_light_sensor: bool,
    provisioned_rtc_backed_gpio: bool,
    provisioned_rumble: bool,
    provisioned_save_type: Option<GbaCartridgeSaveType>,
    provisioned_tilt_sensor: bool,
    required_hardware_features: Vec<GbaCartridgeHardwareFeature>,
    unhandled_required_hardware_features: Vec<GbaCartridgeHardwareFeature>,
    header: GbaCartridgeHeader,
    loaded_save_byte_count: Option<usize>,
    pristine_rom_byte_count: usize,
    visible_rom_byte_count: usize,
}

impl GbaCartridgeLoadMetadata {
    pub fn new(
        detected_save_type: Option<GbaCartridgeSaveType>,
        detected_rtc_backed_gpio: bool,
        header: GbaCartridgeHeader,
        pristine_rom_byte_count: usize,
        visible_rom_byte_count: usize,
    ) -> Self {
        Self {
            detected_rtc_backed_gpio,
            detected_save_type,
            queued_e_reader_scan_card_count: 0,
            provisioned_e_reader: false,
            provisioned_gyro_sensor: false,
            provisioned_light_sensor: false,
            provisioned_rtc_backed_gpio: detected_rtc_backed_gpio,
            provisioned_rumble: false,
            provisioned_save_type: detected_save_type,
            provisioned_tilt_sensor: false,
            required_hardware_features: Vec::new(),
            unhandled_required_hardware_features: Vec::new(),
            header,
            loaded_save_byte_count: None,
            pristine_rom_byte_count,
            visible_rom_byte_count,
        }
    }

    pub fn detected_save_type(&self) -> Option<GbaCartridgeSaveType> {
        self.detected_save_type
    }

    pub fn detected_rtc_backed_gpio(&self) -> bool {
        self.detected_rtc_backed_gpio
    }

    pub fn provisioned_save_type(&self) -> Option<GbaCartridgeSaveType> {
        self.provisioned_save_type
    }

    pub fn provisioned_rtc_backed_gpio(&self) -> bool {
        self.provisioned_rtc_backed_gpio
    }

    pub fn provisioned_light_sensor(&self) -> bool {
        self.provisioned_light_sensor
    }

    pub fn provisioned_e_reader(&self) -> bool {
        self.provisioned_e_reader
    }

    pub fn queued_e_reader_scan_card_count(&self) -> usize {
        self.queued_e_reader_scan_card_count
    }

    pub fn provisioned_gyro_sensor(&self) -> bool {
        self.provisioned_gyro_sensor
    }

    pub fn provisioned_rumble(&self) -> bool {
        self.provisioned_rumble
    }

    pub fn provisioned_tilt_sensor(&self) -> bool {
        self.provisioned_tilt_sensor
    }

    pub fn with_provisioned_save_type(
        mut self,
        provisioned_save_type: Option<GbaCartridgeSaveType>,
    ) -> Self {
        self.provisioned_save_type = provisioned_save_type;
        self
    }

    pub fn with_provisioned_rtc_backed_gpio(
        mut self,
        provisioned_rtc_backed_gpio: bool,
    ) -> Self {
        self.provisioned_rtc_backed_gpio = provisioned_rtc_backed_gpio;
        self
    }

    pub fn with_provisioned_light_sensor(
        mut self,
        provisioned_light_sensor: bool,
    ) -> Self {
        self.provisioned_light_sensor = provisioned_light_sensor;
        self
    }

    pub fn with_provisioned_e_reader(
        mut self,
        provisioned_e_reader: bool,
    ) -> Self {
        self.provisioned_e_reader = provisioned_e_reader;
        self
    }

    pub fn with_queued_e_reader_scan_card_count(
        mut self,
        queued_e_reader_scan_card_count: usize,
    ) -> Self {
        self.queued_e_reader_scan_card_count = queued_e_reader_scan_card_count;
        self
    }

    pub fn with_provisioned_gyro_sensor(
        mut self,
        provisioned_gyro_sensor: bool,
    ) -> Self {
        self.provisioned_gyro_sensor = provisioned_gyro_sensor;
        self
    }

    pub fn with_provisioned_rumble(
        mut self,
        provisioned_rumble: bool,
    ) -> Self {
        self.provisioned_rumble = provisioned_rumble;
        self
    }

    pub fn with_provisioned_tilt_sensor(
        mut self,
        provisioned_tilt_sensor: bool,
    ) -> Self {
        self.provisioned_tilt_sensor = provisioned_tilt_sensor;
        self
    }

    pub fn with_required_hardware_features(
        mut self,
        required_hardware_features: &[GbaCartridgeHardwareFeature],
    ) -> Self {
        self.required_hardware_features = required_hardware_features.to_vec();
        self.unhandled_required_hardware_features = required_hardware_features
            .iter()
            .copied()
            .filter(|hardware_feature| !hardware_feature.is_supported_by_current_dolrus())
            .collect();
        self
    }

    pub fn required_hardware_features(&self) -> &[GbaCartridgeHardwareFeature] {
        &self.required_hardware_features
    }

    pub fn unhandled_required_hardware_features(&self) -> &[GbaCartridgeHardwareFeature] {
        &self.unhandled_required_hardware_features
    }

    pub fn header(&self) -> &GbaCartridgeHeader {
        &self.header
    }

    pub fn loaded_save_byte_count(&self) -> Option<usize> {
        self.loaded_save_byte_count
    }

    pub fn with_loaded_save_byte_count(
        mut self,
        loaded_save_byte_count: Option<usize>,
    ) -> Self {
        self.loaded_save_byte_count = loaded_save_byte_count;
        self
    }

    pub fn pristine_rom_byte_count(&self) -> usize {
        self.pristine_rom_byte_count
    }

    pub fn visible_rom_byte_count(&self) -> usize {
        self.visible_rom_byte_count
    }
}
