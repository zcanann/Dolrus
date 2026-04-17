use emulation_gba_loader::GbaProgramLoadReport;
use emulation_gba_machine::{
    GbaMachineCartridgeHardwareState, GbaMachineDisplayState, GbaMachineExecutionDiagnosticReport, GbaMachineRecentHleSoftwareInterruptState,
    GbaMachineRuntimeState,
};
use emulation_gba_serial::GbaSerialPortState;

use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

pub type HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot = GbaMachineCartridgeHardwareState;
pub type HeadlessGbaLinkedSessionMachineSerialPortSnapshot = GbaSerialPortState;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionMachineMediaSnapshot {
    machine_load_report: Option<GbaProgramLoadReport>,
    machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
    cartridge_rom_source_path: Option<String>,
    machine_display_state: Option<GbaMachineDisplayState>,
    machine_runtime_state: Option<GbaMachineRuntimeState>,
    machine_serial_port_snapshot: Option<HeadlessGbaLinkedSessionMachineSerialPortSnapshot>,
    machine_execution_diagnostic_report: Option<GbaMachineExecutionDiagnosticReport>,
    machine_recent_hle_software_interrupt_state: Option<GbaMachineRecentHleSoftwareInterruptState>,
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
            machine_serial_port_snapshot: None,
            machine_execution_diagnostic_report: None,
            machine_recent_hle_software_interrupt_state: None,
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

    pub(crate) fn with_serial_port_snapshot(
        mut self,
        machine_serial_port_snapshot: Option<HeadlessGbaLinkedSessionMachineSerialPortSnapshot>,
    ) -> Self {
        self.machine_serial_port_snapshot = machine_serial_port_snapshot;
        self
    }

    pub(crate) fn with_execution_diagnostic_report(
        mut self,
        machine_execution_diagnostic_report: Option<GbaMachineExecutionDiagnosticReport>,
    ) -> Self {
        self.machine_execution_diagnostic_report = machine_execution_diagnostic_report;
        self
    }

    pub(crate) fn with_recent_hle_software_interrupt_state(
        mut self,
        machine_recent_hle_software_interrupt_state: Option<GbaMachineRecentHleSoftwareInterruptState>,
    ) -> Self {
        self.machine_recent_hle_software_interrupt_state = machine_recent_hle_software_interrupt_state;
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

    pub fn machine_serial_port_snapshot(&self) -> Option<&HeadlessGbaLinkedSessionMachineSerialPortSnapshot> {
        self.machine_serial_port_snapshot.as_ref()
    }

    pub fn machine_execution_diagnostic_report(&self) -> Option<&GbaMachineExecutionDiagnosticReport> {
        self.machine_execution_diagnostic_report.as_ref()
    }

    pub fn machine_recent_hle_software_interrupt_state(&self) -> Option<&GbaMachineRecentHleSoftwareInterruptState> {
        self.machine_recent_hle_software_interrupt_state.as_ref()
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

    pub fn machine_serial_port_snapshot(&self) -> Option<&'a HeadlessGbaLinkedSessionMachineSerialPortSnapshot> {
        self.machine_media_snapshot.machine_serial_port_snapshot()
    }

    pub fn machine_execution_diagnostic_report(&self) -> Option<&'a GbaMachineExecutionDiagnosticReport> {
        self.machine_media_snapshot
            .machine_execution_diagnostic_report()
    }

    pub fn machine_recent_hle_software_interrupt_state(&self) -> Option<&'a GbaMachineRecentHleSoftwareInterruptState> {
        self.machine_media_snapshot
            .machine_recent_hle_software_interrupt_state()
    }

    pub const fn machine_cartridge_hardware_snapshot(&self) -> Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot> {
        self.machine_media_snapshot
            .machine_cartridge_hardware_snapshot()
    }
}
