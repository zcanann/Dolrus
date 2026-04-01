use emulation_gba_loader::GbaProgramLoadReport;

use crate::headless_gba_linked_session_machine_media_snapshot::{
    HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot, HeadlessGbaLinkedSessionMachineMediaSnapshot,
};
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionAppliedProgramLoadUpdate {
    session_step_index: usize,
    console_index: usize,
    replaced_machine_media_snapshot: HeadlessGbaLinkedSessionMachineMediaSnapshot,
    machine_load_report: GbaProgramLoadReport,
    machine_cartridge_hardware_snapshot: Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot>,
    machine_media_provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
    cartridge_rom_source_path: Option<String>,
}

impl HeadlessGbaLinkedSessionAppliedProgramLoadUpdate {
    pub fn new(
        session_step_index: usize,
        console_index: usize,
        replaced_machine_media_snapshot: HeadlessGbaLinkedSessionMachineMediaSnapshot,
        machine_load_report: GbaProgramLoadReport,
        machine_cartridge_hardware_snapshot: Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot>,
        machine_media_provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
        cartridge_rom_source_path: Option<String>,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
            replaced_machine_media_snapshot,
            machine_load_report,
            machine_cartridge_hardware_snapshot,
            machine_media_provenance,
            cartridge_rom_source_path,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub fn replaced_machine_load_report(&self) -> Option<&GbaProgramLoadReport> {
        self.replaced_machine_media_snapshot.machine_load_report()
    }

    pub const fn replaced_machine_media_provenance(&self) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.replaced_machine_media_snapshot.machine_media_provenance()
    }

    pub fn replaced_cartridge_rom_source_path(&self) -> Option<&str> {
        self.replaced_machine_media_snapshot.cartridge_rom_source_path()
    }

    pub const fn replaced_machine_cartridge_hardware_snapshot(&self) -> Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot> {
        self.replaced_machine_media_snapshot
            .machine_cartridge_hardware_snapshot()
    }

    pub const fn machine_load_report(&self) -> &GbaProgramLoadReport {
        &self.machine_load_report
    }

    pub const fn machine_cartridge_hardware_snapshot(&self) -> Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot> {
        self.machine_cartridge_hardware_snapshot
    }

    pub const fn machine_media_provenance(&self) -> HeadlessGbaLinkedSessionProgramMediaProvenance {
        self.machine_media_provenance
    }

    pub fn cartridge_rom_source_path(&self) -> Option<&str> {
        self.cartridge_rom_source_path.as_deref()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate {
    session_step_index: usize,
    console_index: usize,
    replaced_cartridge_save: bool,
    queued_scan_card_count: usize,
    light_sensor_luminance_level: Option<u8>,
    gyro_sensor_sample: Option<u16>,
    tilt_sensor_sample_levels: Option<(u16, u16)>,
    e_reader_scan_enabled: Option<bool>,
    e_reader_scan_height: Option<u16>,
    advanced_e_reader_scanline: bool,
    reset_e_reader: bool,
    machine_load_report: GbaProgramLoadReport,
    machine_cartridge_hardware_snapshot: Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot>,
    machine_media_provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
    cartridge_rom_source_path: Option<String>,
}

impl HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate {
    pub fn new(
        session_step_index: usize,
        console_index: usize,
        replaced_cartridge_save: bool,
        queued_scan_card_count: usize,
        machine_load_report: GbaProgramLoadReport,
        machine_cartridge_hardware_snapshot: Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot>,
        machine_media_provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
        cartridge_rom_source_path: Option<String>,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
            replaced_cartridge_save,
            queued_scan_card_count,
            light_sensor_luminance_level: None,
            gyro_sensor_sample: None,
            tilt_sensor_sample_levels: None,
            e_reader_scan_enabled: None,
            e_reader_scan_height: None,
            advanced_e_reader_scanline: false,
            reset_e_reader: false,
            machine_load_report,
            machine_cartridge_hardware_snapshot,
            machine_media_provenance,
            cartridge_rom_source_path,
        }
    }

    pub fn with_light_sensor_luminance_level(
        mut self,
        light_sensor_luminance_level: u8,
    ) -> Self {
        self.light_sensor_luminance_level = Some(light_sensor_luminance_level);
        self
    }

    pub fn with_gyro_sensor_sample(
        mut self,
        gyro_sensor_sample: u16,
    ) -> Self {
        self.gyro_sensor_sample = Some(gyro_sensor_sample);
        self
    }

    pub fn with_tilt_sensor_sample_levels(
        mut self,
        x_sample: u16,
        y_sample: u16,
    ) -> Self {
        self.tilt_sensor_sample_levels = Some((x_sample, y_sample));
        self
    }

    pub fn with_e_reader_scan_enabled(
        mut self,
        scan_enabled: bool,
    ) -> Self {
        self.e_reader_scan_enabled = Some(scan_enabled);
        self
    }

    pub fn with_e_reader_scan_height(
        mut self,
        scan_height: u16,
    ) -> Self {
        self.e_reader_scan_height = Some(scan_height);
        self
    }

    pub fn with_e_reader_scanline_advance(mut self) -> Self {
        self.advanced_e_reader_scanline = true;
        self
    }

    pub fn with_e_reader_reset(mut self) -> Self {
        self.reset_e_reader = true;
        self
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn replaced_cartridge_save(&self) -> bool {
        self.replaced_cartridge_save
    }

    pub const fn queued_scan_card_count(&self) -> usize {
        self.queued_scan_card_count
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

    pub const fn e_reader_scan_enabled(&self) -> Option<bool> {
        self.e_reader_scan_enabled
    }

    pub const fn e_reader_scan_height(&self) -> Option<u16> {
        self.e_reader_scan_height
    }

    pub const fn advanced_e_reader_scanline(&self) -> bool {
        self.advanced_e_reader_scanline
    }

    pub const fn reset_e_reader(&self) -> bool {
        self.reset_e_reader
    }

    pub const fn machine_load_report(&self) -> &GbaProgramLoadReport {
        &self.machine_load_report
    }

    pub const fn machine_cartridge_hardware_snapshot(&self) -> Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot> {
        self.machine_cartridge_hardware_snapshot
    }

    pub const fn machine_media_provenance(&self) -> HeadlessGbaLinkedSessionProgramMediaProvenance {
        self.machine_media_provenance
    }

    pub fn cartridge_rom_source_path(&self) -> Option<&str> {
        self.cartridge_rom_source_path.as_deref()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionAppliedProgramClearUpdate {
    session_step_index: usize,
    console_index: usize,
    cleared_machine_media_snapshot: HeadlessGbaLinkedSessionMachineMediaSnapshot,
    machine_media_snapshot_after_clear: HeadlessGbaLinkedSessionMachineMediaSnapshot,
}

impl HeadlessGbaLinkedSessionAppliedProgramClearUpdate {
    pub(crate) const fn new(
        session_step_index: usize,
        console_index: usize,
        cleared_machine_media_snapshot: HeadlessGbaLinkedSessionMachineMediaSnapshot,
        machine_media_snapshot_after_clear: HeadlessGbaLinkedSessionMachineMediaSnapshot,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
            cleared_machine_media_snapshot,
            machine_media_snapshot_after_clear,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub fn cleared_machine_load_report(&self) -> Option<&GbaProgramLoadReport> {
        self.cleared_machine_media_snapshot.machine_load_report()
    }

    pub const fn cleared_machine_media_provenance(&self) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.cleared_machine_media_snapshot.machine_media_provenance()
    }

    pub fn cleared_cartridge_rom_source_path(&self) -> Option<&str> {
        self.cleared_machine_media_snapshot.cartridge_rom_source_path()
    }

    pub const fn cleared_machine_cartridge_hardware_snapshot(&self) -> Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot> {
        self.cleared_machine_media_snapshot
            .machine_cartridge_hardware_snapshot()
    }

    pub fn machine_load_report_after_clear(&self) -> Option<&GbaProgramLoadReport> {
        self.machine_media_snapshot_after_clear.machine_load_report()
    }

    pub const fn machine_media_provenance_after_clear(&self) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.machine_media_snapshot_after_clear
            .machine_media_provenance()
    }

    pub fn cartridge_rom_source_path_after_clear(&self) -> Option<&str> {
        self.machine_media_snapshot_after_clear
            .cartridge_rom_source_path()
    }

    pub const fn machine_cartridge_hardware_snapshot_after_clear(&self) -> Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot> {
        self.machine_media_snapshot_after_clear
            .machine_cartridge_hardware_snapshot()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionAppliedProgramUpdate {
    Load(HeadlessGbaLinkedSessionAppliedProgramLoadUpdate),
    UpdateCartridgeState(HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate),
    Clear(HeadlessGbaLinkedSessionAppliedProgramClearUpdate),
}

impl From<HeadlessGbaLinkedSessionAppliedProgramLoadUpdate> for HeadlessGbaLinkedSessionAppliedProgramUpdate {
    fn from(applied_program_load_update: HeadlessGbaLinkedSessionAppliedProgramLoadUpdate) -> Self {
        Self::Load(applied_program_load_update)
    }
}

impl From<HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate> for HeadlessGbaLinkedSessionAppliedProgramUpdate {
    fn from(applied_program_update_cartridge_state: HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate) -> Self {
        Self::UpdateCartridgeState(applied_program_update_cartridge_state)
    }
}

impl From<HeadlessGbaLinkedSessionAppliedProgramClearUpdate> for HeadlessGbaLinkedSessionAppliedProgramUpdate {
    fn from(applied_program_clear_update: HeadlessGbaLinkedSessionAppliedProgramClearUpdate) -> Self {
        Self::Clear(applied_program_clear_update)
    }
}

impl HeadlessGbaLinkedSessionAppliedProgramUpdate {
    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::Load(applied_program_load_update) => applied_program_load_update.session_step_index(),
            Self::UpdateCartridgeState(applied_program_update_cartridge_state) => applied_program_update_cartridge_state.session_step_index(),
            Self::Clear(applied_program_clear_update) => applied_program_clear_update.session_step_index(),
        }
    }
}
