use common_errors::DolrusError;
use emulation_common_bus::BusDevice;
use std::sync::Arc;

use crate::gba_cartridge_detection::detect_rom_features;
use crate::gba_cartridge_e_reader::{
    EREADER_CALIBRATION_REGION_0_OFFSET, EREADER_CALIBRATION_REGION_1_OFFSET, GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT, GbaCartridgeEReader,
};
use crate::gba_cartridge_e_reader_scan_status::GbaCartridgeEReaderScanStatus;
use crate::gba_cartridge_eeprom_state::GbaCartridgeEepromState;
use crate::gba_cartridge_game_pak_interrupt_request::GbaCartridgeGamePakInterruptRequest;
use crate::gba_cartridge_gpio::{GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, GbaCartridgeGpio};
use crate::gba_cartridge_persistent_save::{build_persistent_save_bytes, split_persistent_save_bytes};
use crate::gba_cartridge_save_device::GbaCartridgeSaveDevice;
use crate::gba_cartridge_tilt_sensor::{
    GBA_CARTRIDGE_TILT_SENSOR_X_HIGH_LOCAL_ADDRESS, GBA_CARTRIDGE_TILT_SENSOR_X_LOW_LOCAL_ADDRESS, GBA_CARTRIDGE_TILT_SENSOR_Y_HIGH_LOCAL_ADDRESS,
    GBA_CARTRIDGE_TILT_SENSOR_Y_LOW_LOCAL_ADDRESS, GbaCartridgeTiltSensor,
};
use crate::{GbaCartridgeHeader, GbaCartridgeSaveType};

pub const GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT: usize = 0x0200_0000;

const GBA_CLASSIC_NES_ROM_BYTE_COUNT: usize = 0x0010_0000;
const GBA_CLASSIC_NES_VISIBLE_ROM_BYTE_COUNT: usize = 0x0040_0000;
const GBA_CARTRIDGE_SAVE_WINDOW_LOCAL_START_ADDRESS: u32 = GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32;
const GBA_CARTRIDGE_E_READER_CONTROL0_LOCAL_ADDRESS: u32 = GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0;
const GBA_CARTRIDGE_E_READER_RESET_LOCAL_ADDRESS: u32 = 0x00FA_0000;
const GBA_CARTRIDGE_E_READER_ROM_REGISTER_LOCAL_START_ADDRESS: u32 = 0x00F8_0000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaCartridgeRomLoadPlan {
    detected_rtc_gpio: bool,
    detected_save_type: Option<GbaCartridgeSaveType>,
    header: GbaCartridgeHeader,
    normalized_rom_bytes: Arc<Vec<u8>>,
    pristine_rom_byte_count: usize,
    visible_rom_byte_count: usize,
}

impl GbaCartridgeRomLoadPlan {
    pub fn from_rom_bytes(rom_bytes: &[u8]) -> Result<Self, DolrusError> {
        validate_rom_byte_count(rom_bytes.len())?;

        let header = GbaCartridgeHeader::from_rom_bytes(rom_bytes)?;
        let rom_detection = detect_rom_features(rom_bytes);
        let (normalized_rom_bytes, visible_rom_byte_count) = normalize_rom_bytes(rom_bytes);

        Ok(Self {
            detected_rtc_gpio: rom_detection.rtc_gpio(),
            detected_save_type: rom_detection.save_type(),
            header,
            normalized_rom_bytes,
            pristine_rom_byte_count: rom_bytes.len(),
            visible_rom_byte_count,
        })
    }

    pub fn from_rom_byte_vec(rom_bytes: Vec<u8>) -> Result<Self, DolrusError> {
        validate_rom_byte_count(rom_bytes.len())?;

        let header = GbaCartridgeHeader::from_rom_bytes(&rom_bytes)?;
        let rom_detection = detect_rom_features(&rom_bytes);
        let pristine_rom_byte_count = rom_bytes.len();
        let (normalized_rom_bytes, visible_rom_byte_count) = normalize_rom_byte_vec(rom_bytes);

        Ok(Self {
            detected_rtc_gpio: rom_detection.rtc_gpio(),
            detected_save_type: rom_detection.save_type(),
            header,
            normalized_rom_bytes,
            pristine_rom_byte_count,
            visible_rom_byte_count,
        })
    }

    pub fn detected_save_type(&self) -> Option<GbaCartridgeSaveType> {
        self.detected_save_type
    }

    pub fn detected_rtc_gpio(&self) -> bool {
        self.detected_rtc_gpio
    }

    pub fn header(&self) -> &GbaCartridgeHeader {
        &self.header
    }

    pub fn pristine_rom_byte_count(&self) -> usize {
        self.pristine_rom_byte_count
    }

    pub fn visible_rom_byte_count(&self) -> usize {
        self.visible_rom_byte_count
    }

    pub fn visible_rom_bytes(&self) -> &[u8] {
        &self.normalized_rom_bytes[..self.visible_rom_byte_count]
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaCartridge {
    detected_rtc_gpio: bool,
    detected_save_type: Option<GbaCartridgeSaveType>,
    e_reader: Option<GbaCartridgeEReader>,
    gpio: Option<GbaCartridgeGpio>,
    header: Option<GbaCartridgeHeader>,
    loaded_save_byte_count: Option<usize>,
    rom_bytes: Arc<Vec<u8>>,
    pristine_rom_byte_count: usize,
    save_device: GbaCartridgeSaveDevice,
    tilt_sensor: Option<GbaCartridgeTiltSensor>,
    visible_rom_byte_count: usize,
}

impl Default for GbaCartridge {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaCartridge {
    pub fn new() -> Self {
        Self {
            detected_rtc_gpio: false,
            detected_save_type: None,
            e_reader: None,
            gpio: None,
            header: None,
            loaded_save_byte_count: None,
            rom_bytes: Arc::new(Vec::new()),
            pristine_rom_byte_count: 0,
            save_device: GbaCartridgeSaveDevice::None,
            tilt_sensor: None,
            visible_rom_byte_count: 0,
        }
    }

    pub fn header(&self) -> Option<&GbaCartridgeHeader> {
        self.header.as_ref()
    }

    pub const fn detected_save_type(&self) -> Option<GbaCartridgeSaveType> {
        self.detected_save_type
    }

    pub const fn detected_rtc_gpio(&self) -> bool {
        self.detected_rtc_gpio
    }

    pub fn provisioned_save_type(&self) -> Option<GbaCartridgeSaveType> {
        self.save_device.save_type()
    }

    pub fn eeprom_state(&self) -> Option<GbaCartridgeEepromState> {
        self.save_device.eeprom_state()
    }

    pub fn provisioned_rtc_gpio(&self) -> bool {
        self.gpio.as_ref().is_some_and(GbaCartridgeGpio::has_rtc)
    }

    pub fn provisioned_e_reader(&self) -> bool {
        self.e_reader.is_some()
    }

    pub fn provisioned_light_sensor(&self) -> bool {
        self.gpio
            .as_ref()
            .is_some_and(GbaCartridgeGpio::has_light_sensor)
    }

    pub fn provisioned_gyro_sensor(&self) -> bool {
        self.gpio
            .as_ref()
            .is_some_and(GbaCartridgeGpio::has_gyro_sensor)
    }

    pub fn provisioned_rumble(&self) -> bool {
        self.gpio.as_ref().is_some_and(GbaCartridgeGpio::has_rumble)
    }

    pub fn provisioned_tilt_sensor(&self) -> bool {
        self.tilt_sensor.is_some()
    }

    pub fn rumble_active(&self) -> bool {
        self.gpio.as_ref().is_some_and(GbaCartridgeGpio::rumble_active)
    }

    pub fn light_sensor_luminance_level(&self) -> Option<u8> {
        self.gpio
            .as_ref()
            .and_then(GbaCartridgeGpio::light_sensor_luminance_level)
    }

    pub fn gyro_sensor_sample(&self) -> Option<u16> {
        self.gpio
            .as_ref()
            .and_then(GbaCartridgeGpio::gyro_sensor_sample)
    }

    pub fn rtc_control(&self) -> Option<u8> {
        self.gpio.as_ref().and_then(GbaCartridgeGpio::rtc_control)
    }

    pub fn rtc_time_bytes(&self) -> Option<[u8; 7]> {
        self.gpio.as_ref().and_then(GbaCartridgeGpio::rtc_time_bytes)
    }

    pub fn gpio_control_register_value(&self) -> Option<u8> {
        self.gpio
            .as_ref()
            .map(GbaCartridgeGpio::visible_control_register_value)
    }

    pub fn gpio_direction_register_value(&self) -> Option<u8> {
        self.gpio
            .as_ref()
            .map(GbaCartridgeGpio::visible_direction_register_value)
    }

    pub fn gpio_data_register_value(&self) -> Option<u8> {
        self.gpio
            .as_ref()
            .map(GbaCartridgeGpio::visible_data_register_value)
    }

    pub fn advance_rtc_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) {
        if let Some(gpio) = self.gpio.as_mut() {
            gpio.advance_rtc_cycles(elapsed_cycles);
        }
    }

    pub fn advance_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) -> bool {
        self.advance_rtc_cycles(elapsed_cycles);
        self.save_device.advance_cycles(elapsed_cycles)
    }

    pub fn tilt_sensor_sample_levels(&self) -> Option<(u16, u16)> {
        self.tilt_sensor
            .as_ref()
            .map(GbaCartridgeTiltSensor::configured_sample_levels)
    }

    pub const fn pristine_rom_byte_count(&self) -> usize {
        self.pristine_rom_byte_count
    }

    pub const fn visible_rom_byte_count(&self) -> usize {
        self.visible_rom_byte_count
    }

    pub fn visible_rom_bytes(&self) -> &[u8] {
        &self.rom_bytes[..self.visible_rom_byte_count]
    }

    pub const fn loaded_save_byte_count(&self) -> Option<usize> {
        self.loaded_save_byte_count
    }

    pub fn rom_loaded(&self) -> bool {
        !self.rom_bytes.is_empty()
    }

    pub fn load_save_bytes(
        &mut self,
        save_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        if !self.rom_loaded() {
            return Err(DolrusError::new("gba cartridge save bytes require cartridge ROM bytes to be loaded first"));
        }

        let (persistent_save_device_bytes, rtc_persistent_state) = split_persistent_save_bytes(save_bytes, self.provisioned_rtc_gpio())?;
        self.save_device.load_bytes(persistent_save_device_bytes)?;
        if let Some(rtc_persistent_state) = rtc_persistent_state {
            if let Some(gpio) = self.gpio.as_mut() {
                gpio.load_rtc_persistent_state(rtc_persistent_state);
            }
        }
        if self.provisioned_e_reader() {
            self.initialize_e_reader_calibration_regions()?;
        }
        self.loaded_save_byte_count = Some(save_bytes.len());

        Ok(())
    }

    pub fn provision_save_type(
        &mut self,
        provisioned_save_type: Option<GbaCartridgeSaveType>,
    ) -> Result<(), DolrusError> {
        if !self.rom_loaded() {
            return Err(DolrusError::new(
                "gba cartridge save-type provisioning requires cartridge ROM bytes to be loaded first",
            ));
        }

        if self.provisioned_save_type() == provisioned_save_type {
            return Ok(());
        }

        self.save_device = GbaCartridgeSaveDevice::from_detected_save_type(provisioned_save_type);
        self.loaded_save_byte_count = None;
        if provisioned_save_type != Some(GbaCartridgeSaveType::Flash1M) {
            self.e_reader = None;
        }
        Ok(())
    }

    pub fn provision_rtc_backed_gpio(
        &mut self,
        rtc_backed_gpio_enabled: bool,
    ) -> Result<(), DolrusError> {
        if !self.rom_loaded() {
            return Err(DolrusError::new(
                "gba cartridge RTC-backed GPIO provisioning requires cartridge ROM bytes to be loaded first",
            ));
        }

        if self.provisioned_rtc_gpio() == rtc_backed_gpio_enabled {
            return Ok(());
        }

        self.gpio = build_provisioned_gpio(
            self.gpio.as_ref(),
            rtc_backed_gpio_enabled,
            self.provisioned_gyro_sensor(),
            self.provisioned_light_sensor(),
            self.provisioned_rumble(),
        );
        Ok(())
    }

    pub fn provision_light_sensor(
        &mut self,
        light_sensor_enabled: bool,
    ) -> Result<(), DolrusError> {
        if !self.rom_loaded() {
            return Err(DolrusError::new(
                "gba cartridge light-sensor provisioning requires cartridge ROM bytes to be loaded first",
            ));
        }

        if self.provisioned_light_sensor() == light_sensor_enabled {
            return Ok(());
        }

        self.gpio = build_provisioned_gpio(
            self.gpio.as_ref(),
            self.provisioned_rtc_gpio(),
            self.provisioned_gyro_sensor(),
            light_sensor_enabled,
            self.provisioned_rumble(),
        );
        Ok(())
    }

    pub fn provision_gyro_sensor(
        &mut self,
        gyro_sensor_enabled: bool,
    ) -> Result<(), DolrusError> {
        if !self.rom_loaded() {
            return Err(DolrusError::new(
                "gba cartridge gyro-sensor provisioning requires cartridge ROM bytes to be loaded first",
            ));
        }

        if self.provisioned_gyro_sensor() == gyro_sensor_enabled {
            return Ok(());
        }

        self.gpio = build_provisioned_gpio(
            self.gpio.as_ref(),
            self.provisioned_rtc_gpio(),
            gyro_sensor_enabled,
            self.provisioned_light_sensor(),
            self.provisioned_rumble(),
        );
        Ok(())
    }

    pub fn provision_rumble(
        &mut self,
        rumble_enabled: bool,
    ) -> Result<(), DolrusError> {
        if !self.rom_loaded() {
            return Err(DolrusError::new(
                "gba cartridge rumble provisioning requires cartridge ROM bytes to be loaded first",
            ));
        }

        if self.provisioned_rumble() == rumble_enabled {
            return Ok(());
        }

        self.gpio = build_provisioned_gpio(
            self.gpio.as_ref(),
            self.provisioned_rtc_gpio(),
            self.provisioned_gyro_sensor(),
            self.provisioned_light_sensor(),
            rumble_enabled,
        );
        Ok(())
    }

    pub fn provision_e_reader(
        &mut self,
        e_reader_enabled: bool,
    ) -> Result<(), DolrusError> {
        if !self.rom_loaded() {
            return Err(DolrusError::new(
                "gba cartridge e-reader provisioning requires cartridge ROM bytes to be loaded first",
            ));
        }

        if self.provisioned_e_reader() == e_reader_enabled {
            return Ok(());
        }
        if !e_reader_enabled {
            self.e_reader = None;
            return Ok(());
        }
        if self.provisioned_save_type() != Some(GbaCartridgeSaveType::Flash1M) {
            return Err(DolrusError::new(
                "gba cartridge e-reader provisioning requires Flash1M save storage to be provisioned first",
            ));
        }

        self.initialize_e_reader_calibration_regions()?;

        self.e_reader = Some(GbaCartridgeEReader::new());
        Ok(())
    }

    pub fn set_light_sensor_luminance_level(
        &mut self,
        luminance_level: u8,
    ) -> Result<(), DolrusError> {
        let Some(gpio) = self.gpio.as_mut() else {
            return Err(DolrusError::new("gba cartridge light-sensor luminance requires a provisioned light sensor"));
        };

        if gpio.set_light_sensor_luminance_level(luminance_level) {
            return Ok(());
        }

        Err(DolrusError::new("gba cartridge light-sensor luminance requires a provisioned light sensor"))
    }

    pub fn set_gyro_sensor_sample(
        &mut self,
        sample: u16,
    ) -> Result<(), DolrusError> {
        let Some(gpio) = self.gpio.as_mut() else {
            return Err(DolrusError::new("gba cartridge gyro-sensor sample requires a provisioned gyro sensor"));
        };

        if gpio.set_gyro_sensor_sample(sample) {
            return Ok(());
        }

        Err(DolrusError::new("gba cartridge gyro-sensor sample requires a provisioned gyro sensor"))
    }

    pub fn queue_e_reader_scan_card(
        &mut self,
        scanline_blocks: Vec<[u16; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT]>,
    ) -> Result<(), DolrusError> {
        let Some(e_reader) = self.e_reader.as_mut() else {
            return Err(DolrusError::new("gba cartridge e-reader scan-card queueing requires a provisioned e-reader"));
        };

        e_reader.queue_scan_card(scanline_blocks);
        Ok(())
    }

    pub fn queue_e_reader_scan_card_bytes(
        &mut self,
        scan_card_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        let Some(e_reader) = self.e_reader.as_mut() else {
            return Err(DolrusError::new("gba cartridge e-reader scan-card queueing requires a provisioned e-reader"));
        };

        e_reader.queue_scan_card_bytes(scan_card_bytes);
        Ok(())
    }

    pub fn queued_e_reader_scan_card_count(&self) -> usize {
        self.e_reader
            .as_ref()
            .map(GbaCartridgeEReader::queued_scan_card_count)
            .unwrap_or(0)
    }

    pub fn e_reader_scan_status(&self) -> Option<GbaCartridgeEReaderScanStatus> {
        self.e_reader.as_ref().map(GbaCartridgeEReader::scan_status)
    }

    pub fn set_e_reader_scan_enabled(
        &mut self,
        scan_enabled: bool,
    ) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
        let Some(e_reader) = self.e_reader.as_mut() else {
            return Err(DolrusError::new("gba cartridge e-reader control requires a provisioned e-reader"));
        };

        Ok(e_reader.set_scan_enabled_from_host(scan_enabled))
    }

    pub fn set_e_reader_scan_height(
        &mut self,
        configured_scan_height: u16,
    ) -> Result<(), DolrusError> {
        self.ensure_e_reader_is_provisioned()?;

        let [scan_height_low, scan_height_high] = configured_scan_height.to_le_bytes();
        self.begin_e_reader_serial_session()?;
        self.write_e_reader_serial_byte(0x22)?;
        self.write_e_reader_serial_byte(0x14)?;
        self.write_e_reader_serial_byte(scan_height_high)?;
        self.write_e_reader_serial_byte(scan_height_low)?;

        Ok(())
    }

    pub fn advance_e_reader_scanline(&mut self) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
        let Some(e_reader) = self.e_reader.as_mut() else {
            return Err(DolrusError::new("gba cartridge e-reader control requires a provisioned e-reader"));
        };

        Ok(e_reader.advance_scanline_from_host())
    }

    pub fn reset_e_reader(&mut self) -> Result<(), DolrusError> {
        self.ensure_e_reader_is_provisioned()?;
        self.write_u8(GBA_CARTRIDGE_E_READER_RESET_LOCAL_ADDRESS, 0x02)?;
        Ok(())
    }

    pub fn provision_tilt_sensor(
        &mut self,
        tilt_sensor_enabled: bool,
    ) -> Result<(), DolrusError> {
        if !self.rom_loaded() {
            return Err(DolrusError::new(
                "gba cartridge tilt-sensor provisioning requires cartridge ROM bytes to be loaded first",
            ));
        }

        if self.provisioned_tilt_sensor() == tilt_sensor_enabled {
            return Ok(());
        }

        self.tilt_sensor = tilt_sensor_enabled.then(GbaCartridgeTiltSensor::new);
        Ok(())
    }

    pub fn set_tilt_sensor_sample_levels(
        &mut self,
        x_sample: u16,
        y_sample: u16,
    ) -> Result<(), DolrusError> {
        let Some(tilt_sensor) = self.tilt_sensor.as_mut() else {
            return Err(DolrusError::new("gba cartridge tilt-sensor sample levels require a provisioned tilt sensor"));
        };

        tilt_sensor.set_sample_levels(x_sample, y_sample);
        Ok(())
    }

    pub fn save_bytes(&self) -> Option<Vec<u8>> {
        self.save_device.save_bytes().map(|save_bytes| {
            build_persistent_save_bytes(
                save_bytes,
                self.gpio
                    .as_ref()
                    .and_then(GbaCartridgeGpio::rtc_persistent_state),
            )
        })
    }

    pub fn reset_volatile_hardware_state_preserving_media(&mut self) {
        self.save_device.reset_volatile_state_preserving_storage();
        if let Some(gpio) = self.gpio.as_mut() {
            gpio.reset_volatile_state_preserving_external_configuration();
        }
        if let Some(e_reader) = self.e_reader.as_mut() {
            e_reader.reset_volatile_state_preserving_queued_scan_cards();
        }
        if let Some(tilt_sensor) = self.tilt_sensor.as_mut() {
            tilt_sensor.reset_volatile_state_preserving_configured_samples();
        }
    }

    fn ensure_e_reader_is_provisioned(&self) -> Result<(), DolrusError> {
        if self.provisioned_e_reader() {
            return Ok(());
        }

        Err(DolrusError::new("gba cartridge e-reader control requires a provisioned e-reader"))
    }

    fn begin_e_reader_serial_session(&mut self) -> Result<(), DolrusError> {
        self.write_u8(GBA_CARTRIDGE_E_READER_CONTROL0_LOCAL_ADDRESS, 0x03)?;
        self.write_u8(GBA_CARTRIDGE_E_READER_CONTROL0_LOCAL_ADDRESS, 0x02)?;
        self.write_u8(GBA_CARTRIDGE_E_READER_CONTROL0_LOCAL_ADDRESS, 0x00)?;
        Ok(())
    }

    fn write_e_reader_serial_byte(
        &mut self,
        value: u8,
    ) -> Result<(), DolrusError> {
        for bit_index in (0..8).rev() {
            let data_bit = (value >> bit_index) & 0x1;
            let high_control = 0x06 | data_bit;
            let low_control = 0x04 | data_bit;
            self.write_u8(GBA_CARTRIDGE_E_READER_CONTROL0_LOCAL_ADDRESS, high_control)?;
            self.write_u8(GBA_CARTRIDGE_E_READER_CONTROL0_LOCAL_ADDRESS, low_control)?;
        }

        Ok(())
    }

    fn initialize_e_reader_calibration_regions(&mut self) -> Result<(), DolrusError> {
        let calibration_template = GbaCartridgeEReader::calibration_template();
        let calibration_region_byte_count = GbaCartridgeEReader::calibration_region_byte_count();
        if self
            .save_device
            .initialize_flash_region_if_erased(EREADER_CALIBRATION_REGION_0_OFFSET, calibration_region_byte_count, calibration_template)
            && self
                .save_device
                .initialize_flash_region_if_erased(EREADER_CALIBRATION_REGION_1_OFFSET, calibration_region_byte_count, calibration_template)
        {
            return Ok(());
        }

        Err(DolrusError::new(
            "gba cartridge e-reader provisioning requires Flash1M save storage to be provisioned first",
        ))
    }

    pub fn load_rom_bytes(
        &mut self,
        rom_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        let rom_load_plan = GbaCartridgeRomLoadPlan::from_rom_bytes(rom_bytes)?;
        self.load_rom_plan(&rom_load_plan)
    }

    pub fn load_rom_plan(
        &mut self,
        rom_load_plan: &GbaCartridgeRomLoadPlan,
    ) -> Result<(), DolrusError> {
        let detected_save_type = rom_load_plan.detected_save_type();
        let detected_rtc_gpio = rom_load_plan.detected_rtc_gpio();
        let detected_gpio = GbaCartridgeGpio::new_with_devices(detected_rtc_gpio, false, false, false);

        self.detected_rtc_gpio = detected_rtc_gpio;
        self.detected_save_type = detected_save_type;
        self.e_reader = None;
        self.gpio = detected_gpio;
        self.header = Some(rom_load_plan.header().clone());
        self.loaded_save_byte_count = None;
        self.rom_bytes = rom_load_plan.normalized_rom_bytes.clone();
        self.pristine_rom_byte_count = rom_load_plan.pristine_rom_byte_count();
        self.save_device = GbaCartridgeSaveDevice::from_detected_save_type(detected_save_type);
        self.tilt_sensor = None;
        self.visible_rom_byte_count = rom_load_plan.visible_rom_byte_count();
        Ok(())
    }

    pub fn replace_rom_bytes_preserving_hardware_state_for_testing(
        &mut self,
        rom_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        if !self.rom_loaded() {
            return Err(DolrusError::new(
                "gba cartridge ROM replacement requires cartridge ROM bytes to be loaded first",
            ));
        }
        if rom_bytes.is_empty() {
            return Err(DolrusError::new("gba cartridge ROM must contain at least one byte"));
        }
        if rom_bytes.len() > GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gba cartridge ROMs larger than {GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT} bytes are not supported by the current cartridge slice"
            )));
        }

        let replacement_rom_load_plan = GbaCartridgeRomLoadPlan::from_rom_bytes(rom_bytes)?;
        let replacement_detected_save_type = replacement_rom_load_plan.detected_save_type();
        let replacement_detected_rtc_gpio = replacement_rom_load_plan.detected_rtc_gpio();
        if replacement_detected_save_type != self.detected_save_type || replacement_detected_rtc_gpio != self.detected_rtc_gpio {
            return Err(DolrusError::new(
                "gba cartridge ROM replacement would change detected hardware state; use a fresh cartridge load instead",
            ));
        }

        self.header = Some(replacement_rom_load_plan.header().clone());
        self.rom_bytes = replacement_rom_load_plan.normalized_rom_bytes.clone();
        self.pristine_rom_byte_count = replacement_rom_load_plan.pristine_rom_byte_count();
        self.visible_rom_byte_count = replacement_rom_load_plan.visible_rom_byte_count();
        Ok(())
    }

    pub fn force_eeprom_settle_remaining_cycles_for_testing(
        &mut self,
        settle_remaining_cycles: u32,
    ) -> Result<(), DolrusError> {
        if !self
            .save_device
            .force_eeprom_settle_remaining_cycles_for_testing(settle_remaining_cycles)
        {
            return Err(DolrusError::new(
                "gba cartridge EEPROM settle forcing requires EEPROM save storage to be provisioned",
            ));
        }

        Ok(())
    }

    pub fn read_rom_u8(
        &self,
        local_address: u32,
    ) -> Result<u8, DolrusError> {
        if let Some(e_reader_byte) = self.read_e_reader_rom_u8(local_address) {
            return Ok(e_reader_byte);
        }
        if let Some(gpio_byte) = self.read_gpio_u8(local_address) {
            return Ok(gpio_byte);
        }
        if let Some(tilt_sensor_byte) = self.read_tilt_sensor_u8(local_address) {
            return Ok(tilt_sensor_byte);
        }

        let local_address_index = local_address as usize;
        if local_address_index >= GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gba cartridge local ROM address 0x{local_address:08X} is out of range"
            )));
        }

        if local_address_index < self.visible_rom_byte_count {
            return self
                .rom_bytes
                .get(local_address_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("gba cartridge local ROM address 0x{local_address:08X} is out of range")));
        }

        Ok(open_bus_byte(local_address))
    }

    pub fn read_rom_halfword_aligned(
        &self,
        local_address: u32,
    ) -> Result<u16, DolrusError> {
        self.validate_rom_read_range(local_address, 2)?;
        if let Some(loaded_value) = self.read_common_case_rom_halfword_aligned(local_address) {
            return Ok(loaded_value);
        }
        if self.rom_read_requires_byte_fallback(local_address, 2) {
            return Ok(u16::from_le_bytes([
                self.read_rom_u8(local_address)?,
                self.read_rom_u8(local_address + 1)?,
            ]));
        }

        Ok(self.read_visible_rom_halfword_or_open_bus(local_address))
    }

    pub fn read_rom_word_aligned(
        &self,
        local_address: u32,
    ) -> Result<u32, DolrusError> {
        self.validate_rom_read_range(local_address, 4)?;
        if let Some(loaded_value) = self.read_common_case_rom_word_aligned(local_address) {
            return Ok(loaded_value);
        }
        if self.rom_read_requires_byte_fallback(local_address, 4) {
            return Ok(u32::from_le_bytes([
                self.read_rom_u8(local_address)?,
                self.read_rom_u8(local_address + 1)?,
                self.read_rom_u8(local_address + 2)?,
                self.read_rom_u8(local_address + 3)?,
            ]));
        }

        Ok(self.read_visible_rom_word_or_open_bus(local_address))
    }

    pub fn read_eeprom_halfword(&mut self) -> Option<u16> {
        self.save_device.read_eeprom_halfword()
    }

    pub fn read_eeprom_side_effect_free_halfword(&self) -> Option<u16> {
        self.save_device.read_eeprom_side_effect_free_halfword()
    }

    pub fn write_eeprom_halfword(
        &mut self,
        value: u16,
        remaining_transfer_unit_count: u32,
    ) -> bool {
        self.save_device
            .write_eeprom_halfword(value, remaining_transfer_unit_count)
    }

    #[cfg(test)]
    pub(crate) fn gpio_mut_for_testing(&mut self) -> Option<&mut GbaCartridgeGpio> {
        self.gpio.as_mut()
    }

    fn read_save_u8(
        &self,
        local_address: u32,
    ) -> u8 {
        if let Some(e_reader_byte) = self.read_e_reader_save_u8(local_address) {
            return e_reader_byte;
        }

        self.save_device.read_u8(local_address)
    }

    fn read_e_reader_save_u8(
        &self,
        local_address: u32,
    ) -> Option<u8> {
        self.e_reader.as_ref()?.read_save_u8(local_address)
    }

    fn read_e_reader_rom_u8(
        &self,
        local_address: u32,
    ) -> Option<u8> {
        self.e_reader.as_ref()?.read_rom_u8(local_address)
    }

    fn read_gpio_u8(
        &self,
        local_address: u32,
    ) -> Option<u8> {
        self.gpio.as_ref()?.read_u8(local_address)
    }

    fn read_tilt_sensor_u8(
        &self,
        local_address: u32,
    ) -> Option<u8> {
        self.tilt_sensor.as_ref()?.read_u8(local_address)
    }

    fn write_save_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) -> GbaCartridgeGamePakInterruptRequest {
        if let Some(write_outcome) = self.write_e_reader_save_u8(local_address, value) {
            if write_outcome.was_handled() {
                return write_outcome.game_pak_interrupt_request();
            }
        }

        self.save_device.write_u8(local_address, value);
        GbaCartridgeGamePakInterruptRequest::none()
    }

    fn write_e_reader_save_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) -> Option<crate::gba_cartridge_e_reader::GbaCartridgeEReaderWriteOutcome> {
        let Some(e_reader) = self.e_reader.as_mut() else {
            return None;
        };

        Some(e_reader.write_save_u8(local_address, value))
    }

    fn write_gpio_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) -> bool {
        let Some(gpio) = self.gpio.as_mut() else {
            return false;
        };

        gpio.write_u8(local_address, value)
    }

    fn write_tilt_sensor_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) -> bool {
        let Some(tilt_sensor) = self.tilt_sensor.as_mut() else {
            return false;
        };

        tilt_sensor.write_u8(local_address, value)
    }

    fn validate_rom_read_range(
        &self,
        local_address: u32,
        byte_count: u32,
    ) -> Result<(), DolrusError> {
        let end_local_address = local_address
            .checked_add(byte_count.saturating_sub(1))
            .ok_or_else(|| DolrusError::new(format!("gba cartridge local ROM address 0x{local_address:08X} is out of range")))?;
        if end_local_address >= GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 {
            return Err(DolrusError::new(format!(
                "gba cartridge local ROM address 0x{local_address:08X} is out of range"
            )));
        }

        Ok(())
    }

    fn rom_read_requires_byte_fallback(
        &self,
        local_address: u32,
        byte_count: u32,
    ) -> bool {
        if byte_count == 0 {
            return false;
        }
        let Some(end_local_address) = local_address
            .checked_add(byte_count)
            .and_then(|end_exclusive| end_exclusive.checked_sub(1))
        else {
            return true;
        };
        if self.provisioned_e_reader() && end_local_address >= GBA_CARTRIDGE_E_READER_ROM_REGISTER_LOCAL_START_ADDRESS {
            return true;
        }
        if self.gpio.is_some()
            && ranges_intersect(
                local_address,
                end_local_address,
                GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS,
                GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS + 1,
            )
        {
            return true;
        }
        if self.tilt_sensor.is_some()
            && (range_contains(local_address, end_local_address, GBA_CARTRIDGE_TILT_SENSOR_X_LOW_LOCAL_ADDRESS)
                || range_contains(local_address, end_local_address, GBA_CARTRIDGE_TILT_SENSOR_X_HIGH_LOCAL_ADDRESS)
                || range_contains(local_address, end_local_address, GBA_CARTRIDGE_TILT_SENSOR_Y_LOW_LOCAL_ADDRESS)
                || range_contains(local_address, end_local_address, GBA_CARTRIDGE_TILT_SENSOR_Y_HIGH_LOCAL_ADDRESS))
        {
            return true;
        }

        false
    }

    pub fn read_common_case_rom_bytes(
        &self,
        local_address: u32,
        byte_count: usize,
    ) -> Option<&[u8]> {
        let byte_count_u32 = u32::try_from(byte_count).ok()?;
        let local_address_index = usize::try_from(local_address).ok()?;
        let end_local_address_index = local_address_index.checked_add(byte_count)?;
        if end_local_address_index > self.visible_rom_byte_count || self.rom_read_requires_byte_fallback(local_address, byte_count_u32) {
            return None;
        }

        self.rom_bytes.get(local_address_index..end_local_address_index)
    }

    pub fn read_common_case_rom_halfword_aligned(
        &self,
        local_address: u32,
    ) -> Option<u16> {
        let local_address_index = local_address as usize;
        if local_address_index + 1 >= self.visible_rom_byte_count || self.rom_read_requires_byte_fallback(local_address, 2) {
            return None;
        }

        Some(u16::from_le_bytes([
            self.rom_bytes[local_address_index],
            self.rom_bytes[local_address_index + 1],
        ]))
    }

    pub fn read_common_case_rom_byte(
        &self,
        local_address: u32,
    ) -> Option<u8> {
        let local_address_index = local_address as usize;
        if local_address_index >= self.visible_rom_byte_count || self.rom_read_requires_byte_fallback(local_address, 1) {
            return None;
        }

        self.rom_bytes.get(local_address_index).copied()
    }

    pub fn read_common_case_rom_word_aligned(
        &self,
        local_address: u32,
    ) -> Option<u32> {
        let local_address_index = local_address as usize;
        if local_address_index + 3 >= self.visible_rom_byte_count || self.rom_read_requires_byte_fallback(local_address, 4) {
            return None;
        }

        Some(u32::from_le_bytes([
            self.rom_bytes[local_address_index],
            self.rom_bytes[local_address_index + 1],
            self.rom_bytes[local_address_index + 2],
            self.rom_bytes[local_address_index + 3],
        ]))
    }

    fn read_visible_rom_byte_or_open_bus(
        &self,
        local_address: u32,
    ) -> u8 {
        let local_address_index = local_address as usize;
        if local_address_index < self.visible_rom_byte_count {
            return self.rom_bytes[local_address_index];
        }

        open_bus_byte(local_address)
    }

    fn read_visible_rom_halfword_or_open_bus(
        &self,
        local_address: u32,
    ) -> u16 {
        let local_address_index = local_address as usize;
        if local_address_index + 1 < self.visible_rom_byte_count {
            return u16::from_le_bytes([
                self.rom_bytes[local_address_index],
                self.rom_bytes[local_address_index + 1],
            ]);
        }

        u16::from_le_bytes([
            self.read_visible_rom_byte_or_open_bus(local_address),
            self.read_visible_rom_byte_or_open_bus(local_address + 1),
        ])
    }

    fn read_visible_rom_word_or_open_bus(
        &self,
        local_address: u32,
    ) -> u32 {
        let local_address_index = local_address as usize;
        if local_address_index + 3 < self.visible_rom_byte_count {
            return u32::from_le_bytes([
                self.rom_bytes[local_address_index],
                self.rom_bytes[local_address_index + 1],
                self.rom_bytes[local_address_index + 2],
                self.rom_bytes[local_address_index + 3],
            ]);
        }

        u32::from_le_bytes([
            self.read_visible_rom_byte_or_open_bus(local_address),
            self.read_visible_rom_byte_or_open_bus(local_address + 1),
            self.read_visible_rom_byte_or_open_bus(local_address + 2),
            self.read_visible_rom_byte_or_open_bus(local_address + 3),
        ])
    }
}

fn build_provisioned_gpio(
    existing_gpio: Option<&GbaCartridgeGpio>,
    rtc_backed_gpio_enabled: bool,
    gyro_sensor_enabled: bool,
    light_sensor_enabled: bool,
    rumble_enabled: bool,
) -> Option<GbaCartridgeGpio> {
    if let Some(existing_gpio) = existing_gpio {
        return existing_gpio.reconfigure_devices_preserving_external_configuration(
            rtc_backed_gpio_enabled,
            gyro_sensor_enabled,
            light_sensor_enabled,
            rumble_enabled,
        );
    }

    GbaCartridgeGpio::new_with_devices(rtc_backed_gpio_enabled, gyro_sensor_enabled, light_sensor_enabled, rumble_enabled)
}

impl BusDevice for GbaCartridge {
    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        if address < GBA_CARTRIDGE_SAVE_WINDOW_LOCAL_START_ADDRESS {
            return self.read_rom_u8(address);
        }

        let Some(save_local_address) = address.checked_sub(GBA_CARTRIDGE_SAVE_WINDOW_LOCAL_START_ADDRESS) else {
            return Err(DolrusError::new(format!("gba cartridge local address 0x{address:08X} is out of range")));
        };

        Ok(self.read_save_u8(save_local_address))
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.write_u8_and_report_game_pak_interrupt(address, value)
            .map(|_| ())
    }
}

impl GbaCartridge {
    pub fn write_u8_and_report_game_pak_interrupt(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
        if address < GBA_CARTRIDGE_SAVE_WINDOW_LOCAL_START_ADDRESS {
            if self
                .e_reader
                .as_mut()
                .is_some_and(|e_reader| e_reader.write_rom_u8(address, value))
            {
                return Ok(GbaCartridgeGamePakInterruptRequest::none());
            }
            if self.write_gpio_u8(address, value) {
                return Ok(GbaCartridgeGamePakInterruptRequest::none());
            }
            if self.write_tilt_sensor_u8(address, value) {
                return Ok(GbaCartridgeGamePakInterruptRequest::none());
            }

            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }

        let Some(save_local_address) = address.checked_sub(GBA_CARTRIDGE_SAVE_WINDOW_LOCAL_START_ADDRESS) else {
            return Err(DolrusError::new(format!("gba cartridge local address 0x{address:08X} is out of range")));
        };

        Ok(self.write_save_u8(save_local_address, value))
    }
}

fn normalize_rom_bytes(rom_bytes: &[u8]) -> (Arc<Vec<u8>>, usize) {
    if rom_bytes.len() == GBA_CLASSIC_NES_ROM_BYTE_COUNT {
        // Classic NES cartridges expose a 1 MiB image as four mirrored megabytes.
        let mut normalized_rom_bytes = Vec::with_capacity(GBA_CLASSIC_NES_VISIBLE_ROM_BYTE_COUNT);
        for _mirror_index in 0..4 {
            normalized_rom_bytes.extend_from_slice(rom_bytes);
        }

        return (Arc::new(normalized_rom_bytes), GBA_CLASSIC_NES_VISIBLE_ROM_BYTE_COUNT);
    }

    (Arc::new(rom_bytes.to_vec()), rom_bytes.len())
}

fn normalize_rom_byte_vec(rom_bytes: Vec<u8>) -> (Arc<Vec<u8>>, usize) {
    if rom_bytes.len() == GBA_CLASSIC_NES_ROM_BYTE_COUNT {
        return normalize_rom_bytes(&rom_bytes);
    }

    let visible_rom_byte_count = rom_bytes.len();
    (Arc::new(rom_bytes), visible_rom_byte_count)
}

fn validate_rom_byte_count(rom_byte_count: usize) -> Result<(), DolrusError> {
    if rom_byte_count == 0 {
        return Err(DolrusError::new("gba cartridge ROM must contain at least one byte"));
    }

    if rom_byte_count > GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT {
        return Err(DolrusError::new(format!(
            "gba cartridge ROMs larger than {GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT} bytes are not supported by the current cartridge slice"
        )));
    }

    Ok(())
}

fn open_bus_byte(local_address: u32) -> u8 {
    (((local_address >> 1) >> ((local_address & 0x1) * 8)) & 0xFF) as u8
}

fn range_contains(
    start: u32,
    end: u32,
    address: u32,
) -> bool {
    start <= address && address <= end
}

fn ranges_intersect(
    first_start: u32,
    first_end: u32,
    second_start: u32,
    second_end: u32,
) -> bool {
    first_start <= second_end && second_start <= first_end
}
