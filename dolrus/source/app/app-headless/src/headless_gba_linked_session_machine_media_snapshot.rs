use emulation_gba_loader::GbaProgramLoadReport;
use emulation_gba_machine::{GbaMachineDisplayState, GbaMachineRuntimeState};

use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot {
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
    rtc_control: Option<u8>,
    rtc_time_bytes: Option<[u8; 7]>,
    light_sensor_luminance_level: Option<u8>,
    gyro_sensor_sample: Option<u16>,
    tilt_sensor_sample_levels: Option<(u16, u16)>,
}

impl HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot {
    pub(crate) const fn new(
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
            rtc_control: None,
            rtc_time_bytes: None,
            light_sensor_luminance_level: None,
            gyro_sensor_sample: None,
            tilt_sensor_sample_levels: None,
        }
    }

    pub(crate) const fn with_rtc_state(
        mut self,
        rtc_control: Option<u8>,
        rtc_time_bytes: Option<[u8; 7]>,
    ) -> Self {
        self.rtc_control = rtc_control;
        self.rtc_time_bytes = rtc_time_bytes;
        self
    }

    pub(crate) const fn with_light_sensor_luminance_level(
        mut self,
        light_sensor_luminance_level: Option<u8>,
    ) -> Self {
        self.light_sensor_luminance_level = light_sensor_luminance_level;
        self
    }

    pub(crate) const fn with_gyro_sensor_sample(
        mut self,
        gyro_sensor_sample: Option<u16>,
    ) -> Self {
        self.gyro_sensor_sample = gyro_sensor_sample;
        self
    }

    pub(crate) const fn with_tilt_sensor_sample_levels(
        mut self,
        tilt_sensor_sample_levels: Option<(u16, u16)>,
    ) -> Self {
        self.tilt_sensor_sample_levels = tilt_sensor_sample_levels;
        self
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

    pub const fn rtc_control(&self) -> Option<u8> {
        self.rtc_control
    }

    pub const fn rtc_time_bytes(&self) -> Option<[u8; 7]> {
        self.rtc_time_bytes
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

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionMachineMediaSnapshot {
    machine_load_report: Option<GbaProgramLoadReport>,
    machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
    cartridge_rom_source_path: Option<String>,
    machine_display_state: Option<GbaMachineDisplayState>,
    machine_runtime_state: Option<GbaMachineRuntimeState>,
    machine_cartridge_hardware_snapshot: Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot>,
}

impl HeadlessGbaLinkedSessionMachineMediaSnapshot {
    pub(crate) fn new(
        machine_load_report: Option<GbaProgramLoadReport>,
        machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
        cartridge_rom_source_path: Option<String>,
    ) -> Self {
        Self {
            machine_load_report,
            machine_media_provenance,
            cartridge_rom_source_path,
            machine_display_state: None,
            machine_runtime_state: None,
            machine_cartridge_hardware_snapshot: None,
        }
    }

    pub(crate) const fn with_display_state(
        mut self,
        machine_display_state: Option<GbaMachineDisplayState>,
    ) -> Self {
        self.machine_display_state = machine_display_state;
        self
    }

    pub(crate) const fn with_runtime_state(
        mut self,
        machine_runtime_state: Option<GbaMachineRuntimeState>,
    ) -> Self {
        self.machine_runtime_state = machine_runtime_state;
        self
    }

    pub(crate) const fn with_cartridge_hardware_snapshot(
        mut self,
        machine_cartridge_hardware_snapshot: Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot>,
    ) -> Self {
        self.machine_cartridge_hardware_snapshot = machine_cartridge_hardware_snapshot;
        self
    }

    pub fn machine_load_report(&self) -> Option<&GbaProgramLoadReport> {
        self.machine_load_report.as_ref()
    }

    pub const fn machine_media_provenance(&self) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.machine_media_provenance
    }

    pub fn cartridge_rom_source_path(&self) -> Option<&str> {
        self.cartridge_rom_source_path.as_deref()
    }

    pub const fn machine_display_state(&self) -> Option<GbaMachineDisplayState> {
        self.machine_display_state
    }

    pub const fn machine_runtime_state(&self) -> Option<GbaMachineRuntimeState> {
        self.machine_runtime_state
    }

    pub const fn machine_cartridge_hardware_snapshot(&self) -> Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot> {
        self.machine_cartridge_hardware_snapshot
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionFinalMachineMediaView<'a> {
    console_index: usize,
    machine_media_snapshot: &'a HeadlessGbaLinkedSessionMachineMediaSnapshot,
}

impl<'a> HeadlessGbaLinkedSessionFinalMachineMediaView<'a> {
    pub(crate) const fn new(
        console_index: usize,
        machine_media_snapshot: &'a HeadlessGbaLinkedSessionMachineMediaSnapshot,
    ) -> Self {
        Self {
            console_index,
            machine_media_snapshot,
        }
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub fn machine_load_report(&self) -> Option<&'a GbaProgramLoadReport> {
        self.machine_media_snapshot.machine_load_report()
    }

    pub const fn machine_media_provenance(&self) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.machine_media_snapshot.machine_media_provenance()
    }

    pub fn cartridge_rom_source_path(&self) -> Option<&'a str> {
        self.machine_media_snapshot.cartridge_rom_source_path()
    }

    pub const fn machine_display_state(&self) -> Option<GbaMachineDisplayState> {
        self.machine_media_snapshot.machine_display_state()
    }

    pub const fn machine_runtime_state(&self) -> Option<GbaMachineRuntimeState> {
        self.machine_media_snapshot.machine_runtime_state()
    }

    pub const fn machine_cartridge_hardware_snapshot(&self) -> Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot> {
        self.machine_media_snapshot
            .machine_cartridge_hardware_snapshot()
    }
}
