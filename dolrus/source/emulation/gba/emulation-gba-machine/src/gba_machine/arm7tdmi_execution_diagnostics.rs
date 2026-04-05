use std::collections::{BTreeMap, VecDeque};

use emulation_arm_arm7tdmi::{
    Arm7tdmiArmBlockDataTransferOpcode, Arm7tdmiArmHalfwordSignedDataTransferOffset, Arm7tdmiArmHalfwordSignedDataTransferOpcode,
    Arm7tdmiArmSingleDataTransferOffset, Arm7tdmiArmSingleDataTransferOpcode, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferOpcode,
    decode_arm7tdmi_arm_block_data_transfer_opcode, decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode, decode_arm7tdmi_arm_single_data_transfer_opcode,
    decode_arm7tdmi_thumb_block_data_transfer_opcode,
};
use emulation_arm_core::{ARM_GENERAL_REGISTER_COUNT, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::{ArmShiftAmount, ArmShiftType, ArmShiftedRegisterOperandSpec};

use super::GbaMachine;
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

const ARM7TDMI_RECENT_CONTROL_TRANSFER_HISTORY_LIMIT: usize = 8;
const ARM7TDMI_RECENT_CONTROL_TRANSFER_TARGET_WINDOW_LIMIT: usize = ARM7TDMI_RECENT_CONTROL_TRANSFER_HISTORY_LIMIT;
const ARM7TDMI_RECENT_CONTROL_TRANSFER_TARGET_WINDOW_SLOT_COUNT: usize = 5;
const ARM7TDMI_RECENT_HLE_SOFTWARE_INTERRUPT_HISTORY_LIMIT: usize = 8;
const ARM7TDMI_RECENT_DATA_LOAD_HISTORY_LIMIT: usize = 16;
const ARM7TDMI_TRACKED_DATA_LOAD_HISTORY_LIMIT: usize = 16384;
const ARM7TDMI_RECENT_GENERAL_REGISTER_WRITE_HISTORY_LIMIT: usize = 24;
const ARM7TDMI_REGISTER_VALUE_SOURCE_CHAIN_LIMIT: usize = 4;
const ARM7TDMI_RECENT_PROGRAM_STATUS_REGISTER_HISTORY_LIMIT: usize = 8;
const ARM7TDMI_RECENT_WORK_RAM_WRITE_HISTORY_LIMIT: usize = 16;
const ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT: usize = 4096;
const ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT: usize = 5;
const ARM7TDMI_SURROUNDING_WORD_WINDOW_SLOT_COUNT: usize = 9;
const ARM7TDMI_WATCHED_STACK_ADDRESSES: [u32; 31] = [
    0x0300_7DCC,
    0x0300_7DCE,
    0x0300_7E0C,
    0x0300_7E0E,
    0x0300_7E24,
    0x0300_7E26,
    0x0300_7E28,
    0x0300_7E2A,
    0x0300_7E2C,
    0x0300_7E2E,
    0x0300_7E30,
    0x0300_7E32,
    0x0300_7E34,
    0x0300_7E36,
    0x0300_7E38,
    0x0300_7E3A,
    0x0300_7E3C,
    0x0300_7E3E,
    0x0300_7E40,
    0x0300_7E42,
    0x0300_7E44,
    0x0300_7E60,
    0x0300_7E62,
    0x0300_7E64,
    0x0300_7E66,
    0x0300_7E68,
    0x0300_7E6A,
    0x0300_7E6C,
    0x0300_7E6E,
    0x0300_7E70,
    0x0300_7E72,
];
const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_EWRAM_END_ADDRESS: u32 = 0x02FF_FFFF;
const GBA_EWRAM_BYTE_COUNT: u32 = 0x0004_0000;
const GBA_IWRAM_START_ADDRESS: u32 = 0x0300_0000;
const GBA_IWRAM_END_ADDRESS: u32 = 0x03FF_FFFF;
const GBA_IWRAM_BYTE_COUNT: u32 = 0x0000_8000;

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiExecutionDiagnostics {
    recent_control_transfer_history: GbaMachineArm7tdmiRecentControlTransferHistory,
    recent_data_load_history: GbaMachineArm7tdmiRecentDataLoadHistory,
    tracked_data_load_history: GbaMachineArm7tdmiTrackedDataLoadHistory,
    recent_general_register_write_history: GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory,
    recent_hle_software_interrupt_history: GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory,
    recent_program_status_register_history: GbaMachineArm7tdmiRecentProgramStatusRegisterHistory,
    recent_work_ram_write_history: GbaMachineArm7tdmiRecentWorkRamWriteHistory,
    tracked_work_ram_write_history: GbaMachineArm7tdmiTrackedWorkRamWriteHistory,
    latest_general_register_value_sources: [Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
    active_hle_software_interrupt: Option<(ArmExecutionMode, u32, GbaMachineHleSoftwareInterrupt)>,
    current_instruction_sequence_number: Option<u64>,
    current_instruction_general_register_values: Option<[u32; ARM_GENERAL_REGISTER_COUNT]>,
    current_instruction_general_register_value_sources: Option<[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT]>,
    next_instruction_sequence_number: u64,
}

impl GbaMachineArm7tdmiExecutionDiagnostics {
    pub(crate) fn new() -> Self {
        Self {
            recent_control_transfer_history: GbaMachineArm7tdmiRecentControlTransferHistory::new(),
            recent_data_load_history: GbaMachineArm7tdmiRecentDataLoadHistory::new(),
            tracked_data_load_history: GbaMachineArm7tdmiTrackedDataLoadHistory::new(),
            recent_general_register_write_history: GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory::new(),
            recent_hle_software_interrupt_history: GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory::new(),
            recent_program_status_register_history: GbaMachineArm7tdmiRecentProgramStatusRegisterHistory::new(),
            recent_work_ram_write_history: GbaMachineArm7tdmiRecentWorkRamWriteHistory::new(),
            tracked_work_ram_write_history: GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new(),
            latest_general_register_value_sources: [None; ARM_GENERAL_REGISTER_COUNT],
            active_hle_software_interrupt: None,
            current_instruction_sequence_number: None,
            current_instruction_general_register_values: None,
            current_instruction_general_register_value_sources: None,
            next_instruction_sequence_number: 0,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.recent_control_transfer_history.clear();
        self.recent_data_load_history.clear();
        self.tracked_data_load_history.clear();
        self.recent_general_register_write_history.clear();
        self.recent_hle_software_interrupt_history.clear();
        self.recent_program_status_register_history.clear();
        self.recent_work_ram_write_history.clear();
        self.tracked_work_ram_write_history.clear();
        self.latest_general_register_value_sources = [None; ARM_GENERAL_REGISTER_COUNT];
        self.active_hle_software_interrupt = None;
        self.current_instruction_sequence_number = None;
        self.current_instruction_general_register_values = None;
        self.current_instruction_general_register_value_sources = None;
        self.next_instruction_sequence_number = 0;
    }

    pub(crate) fn begin_instruction(
        &mut self,
        current_instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
    ) -> u64 {
        let instruction_sequence_number = self.next_instruction_sequence_number;
        self.next_instruction_sequence_number = self.next_instruction_sequence_number.saturating_add(1);
        self.current_instruction_sequence_number = Some(instruction_sequence_number);
        self.current_instruction_general_register_values = Some(*current_instruction_general_register_values);
        self.current_instruction_general_register_value_sources = Some(self.latest_general_register_value_sources);
        instruction_sequence_number
    }

    pub(crate) fn finish_instruction(&mut self) {
        self.current_instruction_sequence_number = None;
        self.current_instruction_general_register_values = None;
        self.current_instruction_general_register_value_sources = None;
    }

    pub(crate) fn memory_view(&mut self) -> GbaMachineArm7tdmiMemoryDiagnosticsView<'_> {
        GbaMachineArm7tdmiMemoryDiagnosticsView {
            instruction_sequence_number: self.current_instruction_sequence_number,
            instruction_general_register_values: self.current_instruction_general_register_values,
            instruction_general_register_value_sources: self.current_instruction_general_register_value_sources,
            recent_data_load_history: &mut self.recent_data_load_history,
            tracked_data_load_history: &mut self.tracked_data_load_history,
            recent_work_ram_write_history: &mut self.recent_work_ram_write_history,
            tracked_work_ram_write_history: &mut self.tracked_work_ram_write_history,
        }
    }

    pub(crate) fn record_control_transfer(
        &mut self,
        source_execution_mode: ArmExecutionMode,
        source_instruction_address: u32,
        source_opcode_bits: u32,
        target_execution_mode: ArmExecutionMode,
        target_instruction_address: u32,
    ) {
        self.recent_control_transfer_history.record_control_transfer(
            source_execution_mode,
            source_instruction_address,
            source_opcode_bits,
            target_execution_mode,
            target_instruction_address,
        );
    }

    pub(crate) fn record_software_interrupt(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) {
        self.recent_hle_software_interrupt_history
            .record_software_interrupt(execution_mode, instruction_address, software_interrupt);
    }

    pub(crate) fn begin_hle_software_interrupt(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) {
        self.active_hle_software_interrupt = Some((execution_mode, instruction_address, software_interrupt));
    }

    pub(crate) fn clear_active_hle_software_interrupt(&mut self) {
        self.active_hle_software_interrupt = None;
    }

    pub(crate) fn record_program_status_register_change(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        opcode_bits: u32,
        previous_program_status_register_bits: u32,
        current_program_status_register_bits: u32,
        previous_saved_program_status_register_bits: Option<u32>,
        current_saved_program_status_register_bits: Option<u32>,
    ) {
        self.recent_program_status_register_history
            .record_program_status_register_change(
                execution_mode,
                instruction_address,
                opcode_bits,
                previous_program_status_register_bits,
                current_program_status_register_bits,
                previous_saved_program_status_register_bits,
                current_saved_program_status_register_bits,
            );
    }

    pub(crate) fn record_register_changes(
        &mut self,
        instruction_sequence_number: u64,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        opcode_bits: u32,
        software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
        previous_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        current_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
    ) {
        self.recent_general_register_write_history
            .record_register_changes(
                instruction_sequence_number,
                execution_mode,
                instruction_address,
                opcode_bits,
                software_interrupt,
                previous_general_register_values,
                current_general_register_values,
            );
        for register_index in 0..ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            let previous_value = previous_general_register_values[register_index];
            let current_value = current_general_register_values[register_index];
            if previous_value == current_value {
                continue;
            }

            self.latest_general_register_value_sources[register_index] = Some(GbaMachineArm7tdmiRecentGeneralRegisterWrite {
                instruction_sequence_number,
                execution_mode,
                instruction_address,
                opcode_bits,
                software_interrupt,
                register_index,
                previous_value,
                current_value,
            });
        }
    }

    pub(crate) fn record_active_hle_work_ram_write(
        &mut self,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
    ) {
        let Some((execution_mode, instruction_address, software_interrupt)) = self.active_hle_software_interrupt else {
            return;
        };

        self.recent_work_ram_write_history
            .record_hle_write(execution_mode, instruction_address, software_interrupt, access_width, address, value);
        self.tracked_work_ram_write_history
            .record_hle_write(execution_mode, instruction_address, software_interrupt, access_width, address, value);
    }
}

pub(crate) struct GbaMachineArm7tdmiMemoryDiagnosticsView<'diagnostics> {
    instruction_sequence_number: Option<u64>,
    instruction_general_register_values: Option<[u32; ARM_GENERAL_REGISTER_COUNT]>,
    instruction_general_register_value_sources: Option<[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT]>,
    recent_data_load_history: &'diagnostics mut GbaMachineArm7tdmiRecentDataLoadHistory,
    tracked_data_load_history: &'diagnostics mut GbaMachineArm7tdmiTrackedDataLoadHistory,
    recent_work_ram_write_history: &'diagnostics mut GbaMachineArm7tdmiRecentWorkRamWriteHistory,
    tracked_work_ram_write_history: &'diagnostics mut GbaMachineArm7tdmiTrackedWorkRamWriteHistory,
}

impl GbaMachineArm7tdmiMemoryDiagnosticsView<'_> {
    pub(crate) fn record_data_load(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
    ) {
        let Some(instruction_sequence_number) = self.instruction_sequence_number else {
            return;
        };
        let Some(instruction_general_register_values) = self.instruction_general_register_values else {
            return;
        };
        let Some(instruction_general_register_value_sources) = self.instruction_general_register_value_sources else {
            return;
        };

        self.recent_data_load_history.record_load(
            instruction_sequence_number,
            &instruction_general_register_values,
            &instruction_general_register_value_sources,
            execution_mode,
            instruction_address,
            access_width,
            address,
            value,
        );
        self.tracked_data_load_history.record_load(
            instruction_sequence_number,
            &instruction_general_register_values,
            &instruction_general_register_value_sources,
            execution_mode,
            instruction_address,
            access_width,
            address,
            value,
        );
    }

    pub(crate) fn record_work_ram_write(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
    ) {
        match (self.instruction_general_register_values, self.instruction_general_register_value_sources) {
            (Some(instruction_general_register_values), Some(instruction_general_register_value_sources)) => {
                self.recent_work_ram_write_history
                    .record_write_with_instruction_snapshot(
                        self.instruction_sequence_number,
                        execution_mode,
                        instruction_address,
                        &instruction_general_register_values,
                        &instruction_general_register_value_sources,
                        access_width,
                        address,
                        value,
                    );
                self.tracked_work_ram_write_history
                    .record_write_with_instruction_snapshot(
                        self.instruction_sequence_number,
                        execution_mode,
                        instruction_address,
                        &instruction_general_register_values,
                        &instruction_general_register_value_sources,
                        access_width,
                        address,
                        value,
                    );
            }
            _ => {
                self.recent_work_ram_write_history
                    .record_write(execution_mode, instruction_address, access_width, address, value);
                self.tracked_work_ram_write_history
                    .record_write(execution_mode, instruction_address, access_width, address, value);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiRecentControlTransfer {
    source_execution_mode: ArmExecutionMode,
    source_instruction_address: u32,
    source_opcode_bits: u32,
    target_execution_mode: ArmExecutionMode,
    target_instruction_address: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiRecentControlTransferWorkRamEndpointKind {
    Source,
    Target,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiRecentControlTransferWorkRamEndpoint {
    kind: GbaMachineArm7tdmiRecentControlTransferWorkRamEndpointKind,
    execution_mode: ArmExecutionMode,
    bus_address: u32,
    canonical_address: u32,
    region: GbaMachineArm7tdmiWorkRamRegion,
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiRecentControlTransferHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentControlTransfer>,
}

impl GbaMachineArm7tdmiRecentControlTransferHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_RECENT_CONTROL_TRANSFER_HISTORY_LIMIT),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(crate) fn record_control_transfer(
        &mut self,
        source_execution_mode: ArmExecutionMode,
        source_instruction_address: u32,
        source_opcode_bits: u32,
        target_execution_mode: ArmExecutionMode,
        target_instruction_address: u32,
    ) {
        if self.entries.len() == ARM7TDMI_RECENT_CONTROL_TRANSFER_HISTORY_LIMIT {
            self.entries.pop_front();
        }

        self.entries.push_back(GbaMachineArm7tdmiRecentControlTransfer {
            source_execution_mode,
            source_instruction_address,
            source_opcode_bits,
            target_execution_mode,
            target_instruction_address,
        });
    }

    fn format_for_error(&self) -> String {
        if self.entries.is_empty() {
            return "recent control transfers: none".to_owned();
        }

        let mut formatted_history = String::from("recent control transfers:");
        for control_transfer in &self.entries {
            let opcode_width_hex_digits = match control_transfer.source_execution_mode {
                ArmExecutionMode::Arm => 8,
                ArmExecutionMode::Thumb => 4,
            };
            formatted_history.push_str(&format!(
                "\n  {:?} 0x{:08X}: 0x{:0opcode_width_hex_digits$X} -> {:?} 0x{:08X}",
                control_transfer.source_execution_mode,
                control_transfer.source_instruction_address,
                control_transfer.source_opcode_bits,
                control_transfer.target_execution_mode,
                control_transfer.target_instruction_address,
            ));
        }

        formatted_history
    }

    fn recent_unique_target_transfers(&self) -> Vec<GbaMachineArm7tdmiRecentControlTransfer> {
        let mut recent_target_windows = Vec::with_capacity(ARM7TDMI_RECENT_CONTROL_TRANSFER_TARGET_WINDOW_LIMIT);
        for control_transfer in self.entries.iter().rev() {
            let target_window_already_recorded = recent_target_windows
                .iter()
                .any(|recorded_control_transfer: &GbaMachineArm7tdmiRecentControlTransfer| {
                    recorded_control_transfer.target_execution_mode == control_transfer.target_execution_mode
                        && recorded_control_transfer.target_instruction_address == control_transfer.target_instruction_address
                });
            if target_window_already_recorded {
                continue;
            }

            recent_target_windows.push(*control_transfer);
            if recent_target_windows.len() == ARM7TDMI_RECENT_CONTROL_TRANSFER_TARGET_WINDOW_LIMIT {
                break;
            }
        }

        recent_target_windows.reverse();
        recent_target_windows
    }

    fn recent_unique_work_ram_endpoints(&self) -> Vec<GbaMachineArm7tdmiRecentControlTransferWorkRamEndpoint> {
        let mut recent_work_ram_endpoints = Vec::new();

        for control_transfer in &self.entries {
            collect_recent_unique_work_ram_endpoint(
                &mut recent_work_ram_endpoints,
                GbaMachineArm7tdmiRecentControlTransferWorkRamEndpointKind::Source,
                control_transfer.source_execution_mode,
                control_transfer.source_instruction_address,
            );
            collect_recent_unique_work_ram_endpoint(
                &mut recent_work_ram_endpoints,
                GbaMachineArm7tdmiRecentControlTransferWorkRamEndpointKind::Target,
                control_transfer.target_execution_mode,
                control_transfer.target_instruction_address,
            );
        }

        recent_work_ram_endpoints
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiRecentHleSoftwareInterrupt {
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    repeat_count: u32,
    software_interrupt: GbaMachineHleSoftwareInterrupt,
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentHleSoftwareInterrupt>,
}

impl GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_RECENT_HLE_SOFTWARE_INTERRUPT_HISTORY_LIMIT),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(crate) fn record_software_interrupt(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) {
        if let Some(last_software_interrupt) = self.entries.back_mut() {
            if last_software_interrupt.execution_mode == execution_mode
                && last_software_interrupt.instruction_address == instruction_address
                && last_software_interrupt.software_interrupt == software_interrupt
            {
                last_software_interrupt.repeat_count = last_software_interrupt.repeat_count.saturating_add(1);
                return;
            }
        }

        if self.entries.len() == ARM7TDMI_RECENT_HLE_SOFTWARE_INTERRUPT_HISTORY_LIMIT {
            self.entries.pop_front();
        }

        self.entries
            .push_back(GbaMachineArm7tdmiRecentHleSoftwareInterrupt {
                execution_mode,
                instruction_address,
                repeat_count: 1,
                software_interrupt,
            });
    }

    fn format_for_error(&self) -> String {
        if self.entries.is_empty() {
            return "recent HLE software interrupts: none".to_owned();
        }

        let mut formatted_history = String::from("recent HLE software interrupts:");
        for software_interrupt in &self.entries {
            let repeat_suffix = if software_interrupt.repeat_count == 1 {
                String::new()
            } else {
                format!(" (x{})", software_interrupt.repeat_count)
            };
            formatted_history.push_str(&format!(
                "\n  {:?} 0x{:08X}: {:?}{repeat_suffix}",
                software_interrupt.execution_mode, software_interrupt.instruction_address, software_interrupt.software_interrupt,
            ));
        }

        formatted_history
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiRecentProgramStatusRegisterChange {
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    previous_program_status_register_bits: u32,
    current_program_status_register_bits: u32,
    previous_saved_program_status_register_bits: Option<u32>,
    current_saved_program_status_register_bits: Option<u32>,
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiRecentProgramStatusRegisterHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentProgramStatusRegisterChange>,
}

impl GbaMachineArm7tdmiRecentProgramStatusRegisterHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_RECENT_PROGRAM_STATUS_REGISTER_HISTORY_LIMIT),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(crate) fn record_program_status_register_change(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        opcode_bits: u32,
        previous_program_status_register_bits: u32,
        current_program_status_register_bits: u32,
        previous_saved_program_status_register_bits: Option<u32>,
        current_saved_program_status_register_bits: Option<u32>,
    ) {
        if previous_program_status_register_bits == current_program_status_register_bits
            && previous_saved_program_status_register_bits == current_saved_program_status_register_bits
        {
            return;
        }

        if self.entries.len() == ARM7TDMI_RECENT_PROGRAM_STATUS_REGISTER_HISTORY_LIMIT {
            self.entries.pop_front();
        }

        self.entries
            .push_back(GbaMachineArm7tdmiRecentProgramStatusRegisterChange {
                execution_mode,
                instruction_address,
                opcode_bits,
                previous_program_status_register_bits,
                current_program_status_register_bits,
                previous_saved_program_status_register_bits,
                current_saved_program_status_register_bits,
            });
    }

    fn format_for_error(&self) -> String {
        if self.entries.is_empty() {
            return "recent program status register changes: none".to_owned();
        }

        let mut formatted_history = String::from("recent program status register changes:");
        for status_register_change in &self.entries {
            let opcode_width_hex_digits = match status_register_change.execution_mode {
                ArmExecutionMode::Arm => 8,
                ArmExecutionMode::Thumb => 4,
            };
            formatted_history.push_str(&format!(
                "\n  {:?} 0x{:08X}: 0x{:0opcode_width_hex_digits$X} cpsr 0x{:08X} -> 0x{:08X}",
                status_register_change.execution_mode,
                status_register_change.instruction_address,
                status_register_change.opcode_bits,
                status_register_change.previous_program_status_register_bits,
                status_register_change.current_program_status_register_bits,
            ));
            if status_register_change.previous_saved_program_status_register_bits != status_register_change.current_saved_program_status_register_bits {
                formatted_history.push_str(&format!(
                    " spsr {} -> {}",
                    format_optional_program_status_register_bits(status_register_change.previous_saved_program_status_register_bits),
                    format_optional_program_status_register_bits(status_register_change.current_saved_program_status_register_bits),
                ));
            }
        }

        formatted_history
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiRecentDataLoad {
    instruction_sequence_number: u64,
    instruction_load_index: u8,
    instruction_general_register_values: [u32; ARM_GENERAL_REGISTER_COUNT],
    instruction_general_register_value_sources: [Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    address: u32,
    value: u32,
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiRecentDataLoadHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentDataLoad>,
}

impl GbaMachineArm7tdmiRecentDataLoadHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_RECENT_DATA_LOAD_HISTORY_LIMIT),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    fn record_load(
        &mut self,
        instruction_sequence_number: u64,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
    ) {
        let instruction_load_index = self
            .entries
            .back()
            .filter(|entry| entry.instruction_sequence_number == instruction_sequence_number)
            .map_or(0, |entry| entry.instruction_load_index.saturating_add(1));

        if self.entries.len() == ARM7TDMI_RECENT_DATA_LOAD_HISTORY_LIMIT {
            self.entries.pop_front();
        }

        self.entries.push_back(GbaMachineArm7tdmiRecentDataLoad {
            instruction_sequence_number,
            instruction_load_index,
            instruction_general_register_values: *instruction_general_register_values,
            instruction_general_register_value_sources: *instruction_general_register_value_sources,
            execution_mode,
            instruction_address,
            access_width,
            address,
            value,
        });
    }

    fn format_for_error(&self) -> String {
        if self.entries.is_empty() {
            return "recent data loads: none".to_owned();
        }

        let mut formatted_history = String::from("recent data loads:");
        for data_load in &self.entries {
            formatted_history.push_str(&format!("\n  {}", format_recent_data_load(data_load)));
        }

        formatted_history
    }
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiTrackedDataLoadHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentDataLoad>,
    latest_loads_by_instruction: BTreeMap<(u8, u32), GbaMachineArm7tdmiRecentDataLoad>,
}

impl GbaMachineArm7tdmiTrackedDataLoadHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_TRACKED_DATA_LOAD_HISTORY_LIMIT),
            latest_loads_by_instruction: BTreeMap::new(),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.latest_loads_by_instruction.clear();
    }

    fn record_load(
        &mut self,
        instruction_sequence_number: u64,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
    ) {
        let instruction_load_index = self
            .entries
            .back()
            .filter(|entry| entry.instruction_sequence_number == instruction_sequence_number)
            .map_or(0, |entry| entry.instruction_load_index.saturating_add(1));
        let recorded_load = GbaMachineArm7tdmiRecentDataLoad {
            instruction_sequence_number,
            instruction_load_index,
            instruction_general_register_values: *instruction_general_register_values,
            instruction_general_register_value_sources: *instruction_general_register_value_sources,
            execution_mode,
            instruction_address,
            access_width,
            address,
            value,
        };

        if self.entries.len() == ARM7TDMI_TRACKED_DATA_LOAD_HISTORY_LIMIT {
            self.entries.pop_front();
        }

        self.latest_loads_by_instruction
            .insert(tracked_data_load_instruction_key(execution_mode, instruction_address), recorded_load);
        self.entries.push_back(recorded_load);
    }

    fn latest_load_for_instruction(
        &self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) -> Option<&GbaMachineArm7tdmiRecentDataLoad> {
        self.latest_loads_by_instruction
            .get(&tracked_data_load_instruction_key(execution_mode, instruction_address))
    }

    #[cfg(test)]
    fn load_for_instruction_sequence_number(
        &self,
        instruction_sequence_number: u64,
    ) -> Option<&GbaMachineArm7tdmiRecentDataLoad> {
        self.entries
            .iter()
            .rev()
            .find(|entry| entry.instruction_sequence_number == instruction_sequence_number)
    }

    fn loads_for_instruction_sequence_number(
        &self,
        instruction_sequence_number: u64,
    ) -> Vec<&GbaMachineArm7tdmiRecentDataLoad> {
        self.entries
            .iter()
            .filter(|entry| entry.instruction_sequence_number == instruction_sequence_number)
            .collect()
    }
}

fn tracked_data_load_instruction_key(
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> (u8, u32) {
    let execution_mode_key = match execution_mode {
        ArmExecutionMode::Arm => 0,
        ArmExecutionMode::Thumb => 1,
    };

    (execution_mode_key, instruction_address)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiRecentGeneralRegisterWrite {
    instruction_sequence_number: u64,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
    register_index: usize,
    previous_value: u32,
    current_value: u32,
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentGeneralRegisterWrite>,
}

impl GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_RECENT_GENERAL_REGISTER_WRITE_HISTORY_LIMIT),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(crate) fn record_register_changes(
        &mut self,
        instruction_sequence_number: u64,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        opcode_bits: u32,
        software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
        previous_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        current_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
    ) {
        for register_index in 0..ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            let previous_value = previous_general_register_values[register_index];
            let current_value = current_general_register_values[register_index];
            if previous_value == current_value {
                continue;
            }

            if self.entries.len() == ARM7TDMI_RECENT_GENERAL_REGISTER_WRITE_HISTORY_LIMIT {
                self.entries.pop_front();
            }

            self.entries
                .push_back(GbaMachineArm7tdmiRecentGeneralRegisterWrite {
                    instruction_sequence_number,
                    execution_mode,
                    instruction_address,
                    opcode_bits,
                    software_interrupt,
                    register_index,
                    previous_value,
                    current_value,
                });
        }
    }

    fn format_for_error(&self) -> String {
        if self.entries.is_empty() {
            return "recent general register writes: none".to_owned();
        }

        let mut formatted_history = String::from("recent general register writes:");
        for register_write in &self.entries {
            formatted_history.push_str(&format!("\n  {}", format_recent_general_register_write(register_write)));
        }

        formatted_history
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiWorkRamRegion {
    Ewram,
    Iwram,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiRecentWorkRamWrite {
    instruction_sequence_number: Option<u64>,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
    instruction_general_register_values: Option<[u32; ARM_GENERAL_REGISTER_COUNT]>,
    instruction_general_register_value_sources: Option<[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT]>,
    access_width: Arm7tdmiMemoryAccessWidth,
    bus_address: u32,
    canonical_address: u32,
    region: GbaMachineArm7tdmiWorkRamRegion,
    value: u32,
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiRecentWorkRamWriteHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentWorkRamWrite>,
}

impl GbaMachineArm7tdmiRecentWorkRamWriteHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_RECENT_WORK_RAM_WRITE_HISTORY_LIMIT),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(crate) fn record_write(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(None, execution_mode, instruction_address, None, None, None, access_width, bus_address, value);
    }

    fn record_write_with_instruction_snapshot(
        &mut self,
        instruction_sequence_number: Option<u64>,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(
            instruction_sequence_number,
            execution_mode,
            instruction_address,
            None,
            Some(*instruction_general_register_values),
            Some(*instruction_general_register_value_sources),
            access_width,
            bus_address,
            value,
        );
    }

    pub(crate) fn record_hle_write(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(
            None,
            execution_mode,
            instruction_address,
            Some(software_interrupt),
            None,
            None,
            access_width,
            bus_address,
            value,
        );
    }

    fn record_write_with_context(
        &mut self,
        instruction_sequence_number: Option<u64>,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
        instruction_general_register_values: Option<[u32; ARM_GENERAL_REGISTER_COUNT]>,
        instruction_general_register_value_sources: Option<[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT]>,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        let Some((region, canonical_address)) = canonical_work_ram_address(bus_address) else {
            return;
        };

        if self.entries.len() == ARM7TDMI_RECENT_WORK_RAM_WRITE_HISTORY_LIMIT {
            self.entries.pop_front();
        }

        self.entries.push_back(GbaMachineArm7tdmiRecentWorkRamWrite {
            instruction_sequence_number,
            execution_mode,
            instruction_address,
            software_interrupt,
            instruction_general_register_values,
            instruction_general_register_value_sources,
            access_width,
            bus_address,
            canonical_address,
            region,
            value,
        });
    }

    fn format_for_error(&self) -> String {
        if self.entries.is_empty() {
            return "recent work RAM writes: none".to_owned();
        }

        let mut formatted_history = String::from("recent work RAM writes:");
        for work_ram_write in &self.entries {
            formatted_history.push_str(&format!("\n  {}", format_recent_work_ram_write(work_ram_write)));
        }

        formatted_history
    }
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiTrackedWorkRamWriteHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentWorkRamWrite>,
    watched_stack_last_writes: [Option<GbaMachineArm7tdmiRecentWorkRamWrite>; ARM7TDMI_WATCHED_STACK_ADDRESSES.len()],
}

impl GbaMachineArm7tdmiTrackedWorkRamWriteHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT),
            watched_stack_last_writes: [None; ARM7TDMI_WATCHED_STACK_ADDRESSES.len()],
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.watched_stack_last_writes.fill(None);
    }

    pub(crate) fn record_write(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(None, execution_mode, instruction_address, None, None, None, access_width, bus_address, value);
    }

    fn record_write_with_instruction_snapshot(
        &mut self,
        instruction_sequence_number: Option<u64>,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(
            instruction_sequence_number,
            execution_mode,
            instruction_address,
            None,
            Some(*instruction_general_register_values),
            Some(*instruction_general_register_value_sources),
            access_width,
            bus_address,
            value,
        );
    }

    pub(crate) fn record_hle_write(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        self.record_write_with_context(
            None,
            execution_mode,
            instruction_address,
            Some(software_interrupt),
            None,
            None,
            access_width,
            bus_address,
            value,
        );
    }

    fn record_write_with_context(
        &mut self,
        instruction_sequence_number: Option<u64>,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
        instruction_general_register_values: Option<[u32; ARM_GENERAL_REGISTER_COUNT]>,
        instruction_general_register_value_sources: Option<[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT]>,
        access_width: Arm7tdmiMemoryAccessWidth,
        bus_address: u32,
        value: u32,
    ) {
        let Some((region, canonical_address)) = canonical_work_ram_address(bus_address) else {
            return;
        };
        let recorded_write = GbaMachineArm7tdmiRecentWorkRamWrite {
            instruction_sequence_number,
            execution_mode,
            instruction_address,
            software_interrupt,
            instruction_general_register_values,
            instruction_general_register_value_sources,
            access_width,
            bus_address,
            canonical_address,
            region,
            value,
        };

        if let Some(watched_stack_address_index) = watched_stack_address_index(canonical_address) {
            self.watched_stack_last_writes[watched_stack_address_index] = Some(recorded_write);
        }

        if self.entries.len() == ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT {
            self.entries.pop_front();
        }

        self.entries.push_back(recorded_write);
    }

    fn format_for_recent_control_transfer_addresses(
        &self,
        recent_control_transfer_history: &GbaMachineArm7tdmiRecentControlTransferHistory,
    ) -> String {
        let recent_work_ram_endpoints = recent_control_transfer_history.recent_unique_work_ram_endpoints();
        if recent_work_ram_endpoints.is_empty() {
            return "tracked work RAM writes for recent control transfer addresses: none".to_owned();
        }

        let mut formatted_history = String::from("tracked work RAM writes for recent control transfer addresses:");
        for work_ram_endpoint in recent_work_ram_endpoints {
            let endpoint_kind_label = match work_ram_endpoint.kind {
                GbaMachineArm7tdmiRecentControlTransferWorkRamEndpointKind::Source => "source",
                GbaMachineArm7tdmiRecentControlTransferWorkRamEndpointKind::Target => "target",
            };
            let endpoint_address = format_work_ram_endpoint_address(work_ram_endpoint.bus_address);
            formatted_history.push_str(&format!(
                "\n  {endpoint_kind_label} {:?} {endpoint_address}: ",
                work_ram_endpoint.execution_mode
            ));
            if let Some(last_write) = self.latest_write_for_canonical_address(work_ram_endpoint.canonical_address) {
                formatted_history.push_str(&format_recent_work_ram_write(last_write));
            } else {
                formatted_history.push_str("none");
            }
        }

        formatted_history
    }

    fn format_for_watched_stack_addresses(&self) -> String {
        let mut formatted_history = String::from("tracked work RAM writes for watched stack addresses:");
        for (watched_stack_address_index, watched_stack_address) in ARM7TDMI_WATCHED_STACK_ADDRESSES.into_iter().enumerate() {
            formatted_history.push_str(&format!("\n  0x{watched_stack_address:08X}: "));
            if let Some(last_write) = self.watched_stack_last_writes[watched_stack_address_index].as_ref() {
                formatted_history.push_str(&format_recent_work_ram_write(last_write));
            } else {
                formatted_history.push_str("none");
            }
        }

        formatted_history
    }

    fn watched_stack_latest_writes_grouped_by_instruction(&self) -> Vec<(GbaMachineArm7tdmiRecentWorkRamWrite, Vec<u32>)> {
        let mut grouped_writes: Vec<(GbaMachineArm7tdmiRecentWorkRamWrite, Vec<u32>)> = Vec::new();

        for (watched_stack_address_index, watched_stack_address) in ARM7TDMI_WATCHED_STACK_ADDRESSES.into_iter().enumerate() {
            let Some(last_write) = self.watched_stack_last_writes[watched_stack_address_index] else {
                continue;
            };

            if let Some((_, grouped_addresses)) = grouped_writes.iter_mut().find(|(grouped_write, _)| {
                grouped_write.execution_mode == last_write.execution_mode
                    && grouped_write.instruction_address == last_write.instruction_address
                    && grouped_write.software_interrupt == last_write.software_interrupt
            }) {
                grouped_addresses.push(watched_stack_address);
            } else {
                grouped_writes.push((last_write, vec![watched_stack_address]));
            }
        }

        grouped_writes
    }

    fn latest_write_for_canonical_address(
        &self,
        canonical_address: u32,
    ) -> Option<&GbaMachineArm7tdmiRecentWorkRamWrite> {
        self.entries
            .iter()
            .rev()
            .find(|entry| entry.canonical_address == canonical_address)
            .or_else(|| {
                watched_stack_address_index(canonical_address)
                    .and_then(|watched_stack_address_index| self.watched_stack_last_writes[watched_stack_address_index].as_ref())
            })
    }

    fn latest_write_for_canonical_address_before_instruction_sequence_number(
        &self,
        canonical_address: u32,
        instruction_sequence_number: u64,
    ) -> Option<&GbaMachineArm7tdmiRecentWorkRamWrite> {
        self.entries.iter().rev().find(|entry| {
            entry.canonical_address == canonical_address
                && entry
                    .instruction_sequence_number
                    .is_some_and(|entry_sequence_number| entry_sequence_number < instruction_sequence_number)
        })
    }
}

impl GbaMachine {
    pub(super) fn decorate_arm7tdmi_execution_error(
        &self,
        error_message: &str,
    ) -> String {
        format!(
            "{error_message}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
            format_arm7tdmi_register_snapshot(&self.arm7tdmi_register_file),
            self.format_arm7tdmi_current_fetch_window(),
            self.format_arm7tdmi_link_register_word_window(),
            self.format_arm7tdmi_stack_word_window(),
            self.arm7tdmi_execution_diagnostics
                .recent_program_status_register_history
                .format_for_error(),
            self.arm7tdmi_execution_diagnostics
                .recent_data_load_history
                .format_for_error(),
            self.arm7tdmi_execution_diagnostics
                .recent_general_register_write_history
                .format_for_error(),
            self.arm7tdmi_execution_diagnostics
                .recent_work_ram_write_history
                .format_for_error(),
            self.arm7tdmi_execution_diagnostics
                .tracked_work_ram_write_history
                .format_for_recent_control_transfer_addresses(
                    &self
                        .arm7tdmi_execution_diagnostics
                        .recent_control_transfer_history
                ),
            self.arm7tdmi_execution_diagnostics
                .tracked_work_ram_write_history
                .format_for_watched_stack_addresses(),
            self.format_arm7tdmi_watched_stack_producer_instruction_windows(),
            self.format_arm7tdmi_watched_stack_producer_source_loads(),
            self.arm7tdmi_execution_diagnostics
                .recent_hle_software_interrupt_history
                .format_for_error(),
            self.arm7tdmi_execution_diagnostics
                .recent_control_transfer_history
                .format_for_error(),
            self.format_arm7tdmi_recent_control_transfer_target_windows(),
        )
    }
}

fn format_optional_program_status_register_bits(program_status_register_bits: Option<u32>) -> String {
    match program_status_register_bits {
        Some(program_status_register_bits) => format!("0x{program_status_register_bits:08X}"),
        None => "unavailable".to_owned(),
    }
}

fn format_work_ram_endpoint_address(bus_address: u32) -> String {
    let Some((region, canonical_address)) = canonical_work_ram_address(bus_address) else {
        return format!("0x{bus_address:08X}");
    };
    if bus_address == canonical_address {
        return format!("0x{bus_address:08X}");
    }

    let region_label = match region {
        GbaMachineArm7tdmiWorkRamRegion::Ewram => "ewram",
        GbaMachineArm7tdmiWorkRamRegion::Iwram => "iwram",
    };
    format!("0x{bus_address:08X} ({region_label}=0x{canonical_address:08X})")
}

fn format_recent_data_load(data_load: &GbaMachineArm7tdmiRecentDataLoad) -> String {
    let width_label = match data_load.access_width {
        Arm7tdmiMemoryAccessWidth::Byte => "load8",
        Arm7tdmiMemoryAccessWidth::Halfword => "load16",
        Arm7tdmiMemoryAccessWidth::Word => "load32",
    };

    format!(
        "{:?} 0x{:08X}: {width_label} {} -> 0x{:08X}",
        data_load.execution_mode,
        data_load.instruction_address,
        format_work_ram_endpoint_address(data_load.address),
        data_load.value,
    )
}

fn format_watched_stack_address_list(watched_stack_addresses: &[u32]) -> String {
    watched_stack_addresses
        .iter()
        .map(|watched_stack_address| format!("0x{watched_stack_address:08X}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn surrounding_instruction_window_addresses(
    execution_mode: ArmExecutionMode,
    center_instruction_address: u32,
    slot_count: usize,
) -> Vec<u32> {
    let instruction_width_bytes = execution_mode.instruction_width_bytes();
    let half_window_slot_count = (slot_count / 2) as u32;
    let first_window_address = center_instruction_address.wrapping_sub(half_window_slot_count.wrapping_mul(instruction_width_bytes));

    (0..slot_count as u32)
        .map(|slot_index| first_window_address.wrapping_add(slot_index.wrapping_mul(instruction_width_bytes)))
        .collect()
}

fn format_recent_general_register_write(register_write: &GbaMachineArm7tdmiRecentGeneralRegisterWrite) -> String {
    let opcode_width_hex_digits = match register_write.execution_mode {
        ArmExecutionMode::Arm => 8,
        ArmExecutionMode::Thumb => 4,
    };

    format!(
        "{}: 0x{:0opcode_width_hex_digits$X} r{} 0x{:08X} -> 0x{:08X}",
        format_instruction_context(
            register_write.execution_mode,
            register_write.instruction_address,
            register_write.software_interrupt,
        ),
        register_write.opcode_bits,
        register_write.register_index,
        register_write.previous_value,
        register_write.current_value,
    )
}

fn format_arm7tdmi_halfword_transfer_offset(
    offset: &Arm7tdmiArmHalfwordSignedDataTransferOffset,
    tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
) -> (String, Option<usize>) {
    match offset {
        Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset) => (format!("#0x{immediate_offset:X}"), None),
        Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(register_index) => (
            format!("r{register_index}=0x{:08X}", tracked_load.instruction_general_register_values[*register_index]),
            Some(*register_index),
        ),
    }
}

fn format_arm7tdmi_single_transfer_offset(
    offset: &Arm7tdmiArmSingleDataTransferOffset,
    tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
) -> (String, Option<usize>) {
    match offset {
        Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset) => (format!("#0x{immediate_offset:X}"), None),
        Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec) => (
            format_arm7tdmi_shifted_register_offset_operand(offset_operand_spec, tracked_load),
            Some(offset_operand_spec.source_register_index),
        ),
    }
}

fn format_arm7tdmi_halfword_write_transfer_offset(
    offset: &Arm7tdmiArmHalfwordSignedDataTransferOffset,
    instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
) -> (String, Option<usize>) {
    match offset {
        Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset) => (format!("#0x{immediate_offset:X}"), None),
        Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(register_index) => (
            format!("r{register_index}=0x{:08X}", instruction_general_register_values[*register_index]),
            Some(*register_index),
        ),
    }
}

fn format_arm7tdmi_single_write_transfer_offset(
    offset: &Arm7tdmiArmSingleDataTransferOffset,
    instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
) -> (String, Option<usize>) {
    match offset {
        Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset) => (format!("#0x{immediate_offset:X}"), None),
        Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec) => (
            format_arm7tdmi_shifted_register_write_offset_operand(offset_operand_spec, instruction_general_register_values),
            Some(offset_operand_spec.source_register_index),
        ),
    }
}

fn format_arm7tdmi_shifted_register_offset_operand(
    offset_operand_spec: &ArmShiftedRegisterOperandSpec,
    tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
) -> String {
    let source_register_value = tracked_load.instruction_general_register_values[offset_operand_spec.source_register_index];
    let shift_suffix = match offset_operand_spec.shift_amount {
        ArmShiftAmount::Immediate(shift_amount) => {
            if shift_amount == 0 {
                String::new()
            } else {
                format!(" {} #{}", format_arm7tdmi_shift_type(offset_operand_spec.shift_type), shift_amount)
            }
        }
        ArmShiftAmount::Register(shift_register_index) => format!(
            " {} r{}=0x{:08X}",
            format_arm7tdmi_shift_type(offset_operand_spec.shift_type),
            shift_register_index,
            tracked_load.instruction_general_register_values[shift_register_index]
        ),
    };

    format!("r{}=0x{:08X}{shift_suffix}", offset_operand_spec.source_register_index, source_register_value)
}

fn format_arm7tdmi_shifted_register_write_offset_operand(
    offset_operand_spec: &ArmShiftedRegisterOperandSpec,
    instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
) -> String {
    let source_register_value = instruction_general_register_values[offset_operand_spec.source_register_index];
    let shift_suffix = match offset_operand_spec.shift_amount {
        ArmShiftAmount::Immediate(shift_amount) => {
            if shift_amount == 0 {
                String::new()
            } else {
                format!(" {} #{}", format_arm7tdmi_shift_type(offset_operand_spec.shift_type), shift_amount)
            }
        }
        ArmShiftAmount::Register(shift_register_index) => format!(
            " {} r{}=0x{:08X}",
            format_arm7tdmi_shift_type(offset_operand_spec.shift_type),
            shift_register_index,
            instruction_general_register_values[shift_register_index]
        ),
    };

    format!("r{}=0x{:08X}{shift_suffix}", offset_operand_spec.source_register_index, source_register_value)
}

fn format_arm7tdmi_addressing_operand(
    base_register_index: usize,
    add_offset: bool,
    pre_index: bool,
    offset_description: &str,
) -> String {
    let sign = if add_offset { '+' } else { '-' };
    if pre_index {
        return format!("[r{base_register_index}, {sign}{offset_description}]");
    }

    format!("[r{base_register_index}], {sign}{offset_description}")
}

fn format_arm7tdmi_shift_type(shift_type: ArmShiftType) -> &'static str {
    match shift_type {
        ArmShiftType::LogicalLeft => "lsl",
        ArmShiftType::LogicalRight => "lsr",
        ArmShiftType::ArithmeticRight => "asr",
        ArmShiftType::RotateRight => "ror",
    }
}

fn format_recent_work_ram_write(work_ram_write: &GbaMachineArm7tdmiRecentWorkRamWrite) -> String {
    let width_label = match work_ram_write.access_width {
        Arm7tdmiMemoryAccessWidth::Byte => "store8",
        Arm7tdmiMemoryAccessWidth::Halfword => "store16",
        Arm7tdmiMemoryAccessWidth::Word => "store32",
    };
    let canonical_suffix = if work_ram_write.bus_address == work_ram_write.canonical_address {
        String::new()
    } else {
        let region_label = match work_ram_write.region {
            GbaMachineArm7tdmiWorkRamRegion::Ewram => "ewram",
            GbaMachineArm7tdmiWorkRamRegion::Iwram => "iwram",
        };
        format!(" ({region_label}=0x{:08X})", work_ram_write.canonical_address)
    };

    format!(
        "{}: {width_label} 0x{:08X}{canonical_suffix} <- 0x{:08X}",
        format_instruction_context(
            work_ram_write.execution_mode,
            work_ram_write.instruction_address,
            work_ram_write.software_interrupt,
        ),
        work_ram_write.bus_address,
        work_ram_write.value,
    )
}

fn format_instruction_context(
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
) -> String {
    match software_interrupt {
        Some(software_interrupt) => format!(
            "{:?} 0x{:08X} HLE {}",
            execution_mode,
            instruction_address,
            hle_software_interrupt_label(software_interrupt),
        ),
        None => format!("{:?} 0x{:08X}", execution_mode, instruction_address),
    }
}

fn hle_software_interrupt_label(software_interrupt: GbaMachineHleSoftwareInterrupt) -> &'static str {
    match software_interrupt {
        GbaMachineHleSoftwareInterrupt::ArcTan { .. } => "ArcTan",
        GbaMachineHleSoftwareInterrupt::ArcTan2 { .. } => "ArcTan2",
        GbaMachineHleSoftwareInterrupt::BgAffineSet { .. } => "BgAffineSet",
        GbaMachineHleSoftwareInterrupt::BitUnPack { .. } => "BitUnPack",
        GbaMachineHleSoftwareInterrupt::CpuFastSet { .. } => "CpuFastSet",
        GbaMachineHleSoftwareInterrupt::CpuSet { .. } => "CpuSet",
        GbaMachineHleSoftwareInterrupt::Div { .. } => "Div",
        GbaMachineHleSoftwareInterrupt::DivArm { .. } => "DivArm",
        GbaMachineHleSoftwareInterrupt::Diff16BitUnFilter { .. } => "Diff16BitUnFilter",
        GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterVram { .. } => "Diff8BitUnFilterVram",
        GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterWram { .. } => "Diff8BitUnFilterWram",
        GbaMachineHleSoftwareInterrupt::GetBiosChecksum => "GetBiosChecksum",
        GbaMachineHleSoftwareInterrupt::HuffUnComp { .. } => "HuffUnComp",
        GbaMachineHleSoftwareInterrupt::IntrWait { .. } => "IntrWait",
        GbaMachineHleSoftwareInterrupt::Lz77UnCompVram { .. } => "Lz77UnCompVram",
        GbaMachineHleSoftwareInterrupt::Lz77UnCompWram { .. } => "Lz77UnCompWram",
        GbaMachineHleSoftwareInterrupt::MidiKey2Freq { .. } => "MidiKey2Freq",
        GbaMachineHleSoftwareInterrupt::ObjAffineSet { .. } => "ObjAffineSet",
        GbaMachineHleSoftwareInterrupt::RegisterRamReset { .. } => "RegisterRamReset",
        GbaMachineHleSoftwareInterrupt::RlUnCompVram { .. } => "RlUnCompVram",
        GbaMachineHleSoftwareInterrupt::RlUnCompWram { .. } => "RlUnCompWram",
        GbaMachineHleSoftwareInterrupt::Sqrt { .. } => "Sqrt",
        GbaMachineHleSoftwareInterrupt::VBlankIntrWait => "VBlankIntrWait",
    }
}

fn format_load_destination_register_index_from_opcode_bits(
    execution_mode: ArmExecutionMode,
    opcode_bits: u32,
) -> Option<usize> {
    match execution_mode {
        ArmExecutionMode::Arm => {
            if let Some(opcode) = decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits) {
                return match opcode {
                    Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
                        destination_register_index, ..
                    }
                    | Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
                        destination_register_index, ..
                    }
                    | Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
                        destination_register_index, ..
                    } => Some(destination_register_index),
                    Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword { .. } => None,
                };
            }

            match decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits) {
                Some(Arm7tdmiArmSingleDataTransferOpcode::Load {
                    destination_register_index, ..
                }) => Some(destination_register_index),
                Some(Arm7tdmiArmSingleDataTransferOpcode::Store { .. }) | None => None,
            }
        }
        ArmExecutionMode::Thumb => None,
    }
}

fn format_arm7tdmi_block_transfer_destination_register_index(
    register_list: u16,
    instruction_load_index: u8,
) -> Option<usize> {
    format_arm7tdmi_block_transfer_register_index(register_list, instruction_load_index as usize)
}

fn format_arm7tdmi_block_transfer_register_index(
    register_list: u16,
    transfer_index: usize,
) -> Option<usize> {
    if register_list == 0 {
        return (transfer_index == 0).then_some(ARM_PROGRAM_COUNTER_REGISTER_INDEX);
    }

    let mut matched_transfer_index = 0usize;
    for register_index in 0..=ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        if register_list & (1 << register_index) == 0 {
            continue;
        }

        if matched_transfer_index == transfer_index {
            return Some(register_index);
        }

        matched_transfer_index = matched_transfer_index.saturating_add(1);
    }

    None
}

fn format_arm7tdmi_block_transfer_operation(register_list: u16) -> String {
    if register_list == 0 {
        return "{pc}".to_owned();
    }

    let register_indexes = (0..=ARM_PROGRAM_COUNTER_REGISTER_INDEX)
        .filter(|register_index| register_list & (1 << register_index) != 0)
        .collect::<Vec<_>>();
    let mut formatted_register_list = String::from("{");
    let mut register_list_index = 0usize;
    while register_list_index < register_indexes.len() {
        let range_start_register = register_indexes[register_list_index];
        let mut range_end_register = range_start_register;

        while register_list_index + 1 < register_indexes.len() && register_indexes[register_list_index + 1] == range_end_register + 1 {
            register_list_index += 1;
            range_end_register = register_indexes[register_list_index];
        }

        if formatted_register_list.len() > 1 {
            formatted_register_list.push_str(", ");
        }

        if range_start_register == range_end_register {
            formatted_register_list.push_str(&format!("r{range_start_register}"));
        } else {
            formatted_register_list.push_str(&format!("r{range_start_register}-r{range_end_register}"));
        }

        register_list_index += 1;
    }

    formatted_register_list.push('}');
    formatted_register_list
}

fn format_arm7tdmi_block_transfer_mnemonic(
    load: bool,
    increment_address: bool,
    pre_index: bool,
) -> &'static str {
    match (load, increment_address, pre_index) {
        (true, true, false) => "ldmia",
        (true, true, true) => "ldmib",
        (true, false, false) => "ldmda",
        (true, false, true) => "ldmdb",
        (false, true, false) => "stmia",
        (false, true, true) => "stmib",
        (false, false, false) => "stmda",
        (false, false, true) => "stmdb",
    }
}

fn resolve_arm7tdmi_block_transfer_store_source_register_index(
    register_list: u16,
    bus_address: u32,
    base_register_value: u32,
    increment_address: bool,
    pre_index: bool,
) -> Option<usize> {
    let start_address = resolve_arm7tdmi_block_transfer_start_address(base_register_value, register_list, increment_address, pre_index) & !0b11;
    let transfer_word_address = bus_address & !0b11;
    let transfer_offset_bytes = transfer_word_address.wrapping_sub(start_address);
    if transfer_offset_bytes % 4 != 0 {
        return None;
    }

    format_arm7tdmi_block_transfer_register_index(register_list, (transfer_offset_bytes / 4) as usize)
}

fn format_arm7tdmi_block_transfer_writeback_value(
    base_address: u32,
    register_list: u16,
    increment_address: bool,
) -> u32 {
    let transferred_bytes = if register_list == 0 {
        16 * 4
    } else {
        register_list.count_ones().wrapping_mul(4)
    };

    if increment_address {
        base_address.wrapping_add(transferred_bytes)
    } else {
        base_address.wrapping_sub(transferred_bytes)
    }
}

fn format_arm7tdmi_thumb_block_transfer_load_writeback_description(
    base_register_index: usize,
    base_register_value: u32,
    register_list: u16,
    increment_address: bool,
) -> String {
    if register_list != 0 && register_list & (1 << base_register_index) != 0 {
        return format!(", writeback r{base_register_index}=<skipped>");
    }

    let writeback_value = format_arm7tdmi_block_transfer_writeback_value(base_register_value, register_list, increment_address);
    format!(", writeback r{base_register_index}=0x{writeback_value:08X}")
}

fn resolve_arm7tdmi_block_transfer_start_address(
    base_address: u32,
    register_list: u16,
    increment_address: bool,
    pre_index: bool,
) -> u32 {
    if increment_address {
        if pre_index { base_address.wrapping_add(4) } else { base_address }
    } else {
        let transferred_bytes = if register_list == 0 {
            16 * 4
        } else {
            register_list.count_ones().wrapping_mul(4)
        };
        if pre_index {
            base_address.wrapping_sub(transferred_bytes)
        } else {
            base_address.wrapping_sub(transferred_bytes).wrapping_add(4)
        }
    }
}

fn indent_multiline_text(
    text: &str,
    line_prefix: &str,
) -> String {
    let mut formatted_text = String::new();
    for (line_index, line) in text.lines().enumerate() {
        if line_index != 0 {
            formatted_text.push('\n');
        }
        formatted_text.push_str(line_prefix);
        formatted_text.push_str(line);
    }

    formatted_text
}

fn register_value_source_chain_line_prefix(depth: usize) -> String {
    format!("{}{}", " ".repeat(10), "  ".repeat(depth))
}

fn collect_recent_unique_work_ram_endpoint(
    recent_work_ram_endpoints: &mut Vec<GbaMachineArm7tdmiRecentControlTransferWorkRamEndpoint>,
    endpoint_kind: GbaMachineArm7tdmiRecentControlTransferWorkRamEndpointKind,
    execution_mode: ArmExecutionMode,
    bus_address: u32,
) {
    let Some((region, canonical_address)) = canonical_work_ram_address(bus_address) else {
        return;
    };
    let endpoint = GbaMachineArm7tdmiRecentControlTransferWorkRamEndpoint {
        kind: endpoint_kind,
        execution_mode,
        bus_address,
        canonical_address,
        region,
    };
    if recent_work_ram_endpoints.contains(&endpoint) {
        return;
    }

    recent_work_ram_endpoints.push(endpoint);
}

fn format_arm7tdmi_register_snapshot(register_file: &ArmRegisterFile) -> String {
    let mut formatted_register_snapshot = String::from("registers:");

    for register_index in 0..ARM_GENERAL_REGISTER_COUNT {
        match register_file.read_register(register_index) {
            Ok(register_value) => formatted_register_snapshot.push_str(&format!(" r{register_index}=0x{register_value:08X}")),
            Err(error) => formatted_register_snapshot.push_str(&format!(" r{register_index}=<error:{}>", error.message())),
        }
    }

    formatted_register_snapshot.push_str(&format!(" cpsr=0x{:08X}", register_file.program_status_register().bits()));
    match register_file.saved_program_status_register() {
        Ok(saved_program_status_register) => {
            formatted_register_snapshot.push_str(&format!(" spsr=0x{:08X}", saved_program_status_register.bits()));
        }
        Err(_) => formatted_register_snapshot.push_str(" spsr=unavailable"),
    }

    formatted_register_snapshot
}

impl GbaMachine {
    fn format_arm7tdmi_link_register_word_window(&self) -> String {
        self.format_arm7tdmi_word_window("link-register word window", 14)
    }

    fn format_arm7tdmi_stack_word_window(&self) -> String {
        self.format_arm7tdmi_word_window("stack word window", 13)
    }

    fn format_arm7tdmi_word_window(
        &self,
        label: &str,
        register_index: usize,
    ) -> String {
        let center_address = match self.arm7tdmi_register_file.read_register(register_index) {
            Ok(center_address) => center_address,
            Err(error) => return format!("{label}: unavailable ({})", error.message()),
        };
        let aligned_center_address = center_address & !0b11;
        let half_window_slot_count = (ARM7TDMI_SURROUNDING_WORD_WINDOW_SLOT_COUNT / 2) as u32;
        let first_window_address = aligned_center_address.wrapping_sub(half_window_slot_count.wrapping_mul(ArmExecutionMode::Arm.instruction_width_bytes()));

        let mut formatted_window = format!("{label} (current=0x{center_address:08X}):");
        for slot_index in 0..ARM7TDMI_SURROUNDING_WORD_WINDOW_SLOT_COUNT as u32 {
            let slot_address = first_window_address.wrapping_add(slot_index.wrapping_mul(ArmExecutionMode::Arm.instruction_width_bytes()));
            let slot_prefix = if slot_address == aligned_center_address { "=>" } else { "  " };
            match self.load_arm7tdmi_diagnostic_word(slot_address) {
                Some(word_value) => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: 0x{word_value:08X}"));
                }
                None => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: <unavailable>"));
                }
            }
        }

        formatted_window
    }

    fn format_arm7tdmi_current_fetch_window(&self) -> String {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let instruction_address = match current_instruction_address_for_diagnostics(&self.arm7tdmi_register_file, execution_mode) {
            Some(instruction_address) => instruction_address,
            None => return "current fetch window: unavailable".to_owned(),
        };

        let instruction_width_bytes = execution_mode.instruction_width_bytes();
        let half_window_slot_count = (ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT / 2) as u32;
        let first_window_address = instruction_address.wrapping_sub(half_window_slot_count.wrapping_mul(instruction_width_bytes));

        let mut formatted_fetch_window = format!("current fetch window ({:?}, current=0x{instruction_address:08X}):", execution_mode);
        for slot_index in 0..ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT as u32 {
            let slot_address = first_window_address.wrapping_add(slot_index.wrapping_mul(instruction_width_bytes));
            let slot_prefix = if slot_address == instruction_address { "=>" } else { "  " };
            match self.load_arm7tdmi_diagnostic_opcode(slot_address, execution_mode) {
                Some(opcode_bits) => {
                    let opcode_width_hex_digits = match execution_mode {
                        ArmExecutionMode::Arm => 8,
                        ArmExecutionMode::Thumb => 4,
                    };
                    formatted_fetch_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: 0x{opcode_bits:0opcode_width_hex_digits$X}",));
                }
                None => {
                    formatted_fetch_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: <unavailable>"));
                }
            }
        }

        let program_counter_value = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap_or_default();
        formatted_fetch_window.push_str(&format!(" (pc-register=0x{program_counter_value:08X})"));

        formatted_fetch_window
    }

    fn format_arm7tdmi_recent_control_transfer_target_windows(&self) -> String {
        let recent_target_windows = self
            .arm7tdmi_execution_diagnostics
            .recent_control_transfer_history
            .recent_unique_target_transfers();
        if recent_target_windows.is_empty() {
            return "recent control transfer target windows: none".to_owned();
        }

        let mut formatted_target_windows = String::from("recent control transfer target windows:");
        for control_transfer in recent_target_windows {
            formatted_target_windows.push('\n');
            formatted_target_windows.push_str(&self.format_arm7tdmi_control_transfer_target_window(&control_transfer));
        }

        formatted_target_windows
    }

    fn format_arm7tdmi_control_transfer_target_window(
        &self,
        control_transfer: &GbaMachineArm7tdmiRecentControlTransfer,
    ) -> String {
        let instruction_width_bytes = control_transfer.target_execution_mode.instruction_width_bytes();
        let half_window_slot_count = (ARM7TDMI_RECENT_CONTROL_TRANSFER_TARGET_WINDOW_SLOT_COUNT / 2) as u32;
        let first_window_address = control_transfer
            .target_instruction_address
            .wrapping_sub(half_window_slot_count.wrapping_mul(instruction_width_bytes));
        let opcode_width_hex_digits = match control_transfer.target_execution_mode {
            ArmExecutionMode::Arm => 8,
            ArmExecutionMode::Thumb => 4,
        };

        let mut formatted_window = format!(
            "  {:?} target from {:?} 0x{:08X} (current=0x{:08X}):",
            control_transfer.target_execution_mode,
            control_transfer.source_execution_mode,
            control_transfer.source_instruction_address,
            control_transfer.target_instruction_address,
        );
        for slot_index in 0..ARM7TDMI_RECENT_CONTROL_TRANSFER_TARGET_WINDOW_SLOT_COUNT as u32 {
            let slot_address = first_window_address.wrapping_add(slot_index.wrapping_mul(instruction_width_bytes));
            let slot_prefix = if slot_address == control_transfer.target_instruction_address {
                "=>"
            } else {
                "  "
            };
            match self.load_arm7tdmi_diagnostic_opcode(slot_address, control_transfer.target_execution_mode) {
                Some(opcode_bits) => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: 0x{opcode_bits:0opcode_width_hex_digits$X}"));
                }
                None => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: <unavailable>"));
                }
            }
        }

        formatted_window
    }

    fn format_arm7tdmi_watched_stack_producer_instruction_windows(&self) -> String {
        let watched_stack_latest_writes = self
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .watched_stack_latest_writes_grouped_by_instruction();
        if watched_stack_latest_writes.is_empty() {
            return "watched stack producer instruction windows: none".to_owned();
        }

        let mut formatted_windows = String::from("watched stack producer instruction windows:");
        for (tracked_write, watched_stack_addresses) in watched_stack_latest_writes {
            formatted_windows.push('\n');
            formatted_windows.push_str(&self.format_arm7tdmi_watched_stack_producer_instruction_window(&tracked_write, &watched_stack_addresses));
        }

        formatted_windows
    }

    fn format_arm7tdmi_watched_stack_producer_instruction_window(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        watched_stack_addresses: &[u32],
    ) -> String {
        let watched_stack_address_list = format_watched_stack_address_list(watched_stack_addresses);
        let instruction_window_addresses = surrounding_instruction_window_addresses(
            tracked_write.execution_mode,
            tracked_write.instruction_address,
            ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT,
        );
        let opcode_width_hex_digits = match tracked_write.execution_mode {
            ArmExecutionMode::Arm => 8,
            ArmExecutionMode::Thumb => 4,
        };

        let mut formatted_window = format!(
            "  {} producer for {watched_stack_address_list} (current=0x{:08X}):",
            format_instruction_context(
                tracked_write.execution_mode,
                tracked_write.instruction_address,
                tracked_write.software_interrupt
            ),
            tracked_write.instruction_address,
        );
        for slot_address in instruction_window_addresses {
            let slot_prefix = if slot_address == tracked_write.instruction_address { "=>" } else { "  " };
            match self.load_arm7tdmi_diagnostic_opcode(slot_address, tracked_write.execution_mode) {
                Some(opcode_bits) => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: 0x{opcode_bits:0opcode_width_hex_digits$X}"));
                }
                None => {
                    formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: <unavailable>"));
                }
            }
        }

        formatted_window
    }

    fn format_arm7tdmi_watched_stack_producer_source_loads(&self) -> String {
        let watched_stack_latest_writes = self
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .watched_stack_latest_writes_grouped_by_instruction();
        if watched_stack_latest_writes.is_empty() {
            return "watched stack producer source loads: none".to_owned();
        }

        let mut formatted_source_loads = String::from("watched stack producer source loads:");
        for (tracked_write, watched_stack_addresses) in watched_stack_latest_writes {
            formatted_source_loads.push('\n');
            formatted_source_loads.push_str(&self.format_arm7tdmi_watched_stack_producer_source_load_group(&tracked_write, &watched_stack_addresses));
        }

        formatted_source_loads
    }

    fn format_arm7tdmi_watched_stack_producer_source_load_group(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        watched_stack_addresses: &[u32],
    ) -> String {
        let watched_stack_address_list = format_watched_stack_address_list(watched_stack_addresses);
        let producer_context = format_instruction_context(
            tracked_write.execution_mode,
            tracked_write.instruction_address,
            tracked_write.software_interrupt,
        );
        let tracked_loads = surrounding_instruction_window_addresses(
            tracked_write.execution_mode,
            tracked_write.instruction_address,
            ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT,
        )
        .into_iter()
        .filter_map(|instruction_address| {
            self.arm7tdmi_execution_diagnostics
                .tracked_data_load_history
                .latest_load_for_instruction(tracked_write.execution_mode, instruction_address)
        })
        .copied()
        .collect::<Vec<_>>();

        let mut formatted_group = format!("  {producer_context} producer for {watched_stack_address_list}:");
        if tracked_loads.is_empty() {
            formatted_group.push_str("\n    none");
            return formatted_group;
        }

        for tracked_load in tracked_loads {
            formatted_group.push_str(&format!("\n    {}", format_recent_data_load(&tracked_load)));
            formatted_group.push_str(&format!(
                "\n      {}",
                self.format_arm7tdmi_data_load_register_provenance_with_depth(&tracked_load, 0)
            ));
            formatted_group.push('\n');
            formatted_group.push_str(&indent_multiline_text(
                &format!("source {}", self.format_arm7tdmi_data_load_source_write(&tracked_load, 1)),
                "      ",
            ));
        }

        formatted_group
    }

    fn format_arm7tdmi_data_load_register_provenance_with_depth(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        depth: usize,
    ) -> String {
        match tracked_load.execution_mode {
            ArmExecutionMode::Arm => self.format_arm7tdmi_arm_data_load_register_provenance(tracked_load, depth),
            ArmExecutionMode::Thumb => self.format_arm7tdmi_thumb_data_load_register_provenance(tracked_load, depth),
        }
    }

    fn format_arm7tdmi_arm_data_load_register_provenance(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        depth: usize,
    ) -> String {
        let Some(opcode_bits) = self.load_arm7tdmi_diagnostic_opcode(tracked_load.instruction_address, tracked_load.execution_mode) else {
            return "provenance: opcode unavailable".to_owned();
        };

        if let Some(opcode) = decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits) {
            return self.format_arm7tdmi_arm_halfword_data_load_register_provenance(tracked_load, opcode, depth);
        }
        if let Some(opcode) = decode_arm7tdmi_arm_block_data_transfer_opcode(opcode_bits) {
            return self.format_arm7tdmi_arm_block_data_load_register_provenance(tracked_load, opcode, depth);
        }
        if let Some(opcode) = decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits) {
            return self.format_arm7tdmi_arm_single_data_load_register_provenance(tracked_load, opcode, depth);
        }

        format!("provenance: opcode 0x{opcode_bits:08X} is not a decoded ARM load/store class")
    }

    fn format_arm7tdmi_thumb_data_load_register_provenance(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        depth: usize,
    ) -> String {
        let Some(opcode_bits) = self.load_arm7tdmi_diagnostic_opcode(tracked_load.instruction_address, tracked_load.execution_mode) else {
            return "provenance: opcode unavailable".to_owned();
        };
        let opcode_bits = opcode_bits as u16;

        if let Some(opcode) = decode_arm7tdmi_thumb_block_data_transfer_opcode(opcode_bits) {
            return self.format_arm7tdmi_thumb_block_data_load_register_provenance(tracked_load, opcode, depth);
        }

        format!("provenance: opcode 0x{opcode_bits:04X} is not a decoded Thumb block-data load")
    }

    fn format_arm7tdmi_arm_block_data_load_register_provenance(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        opcode: Arm7tdmiArmBlockDataTransferOpcode,
        depth: usize,
    ) -> String {
        let (base_register_index, register_list, increment_address, pre_index, writeback) = match opcode {
            Arm7tdmiArmBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
                writeback,
                ..
            } => (base_register_index, register_list, increment_address, pre_index, writeback),
            Arm7tdmiArmBlockDataTransferOpcode::Store { .. } => {
                return "provenance: tracked load did not decode as an ARM block-data load".to_owned();
            }
        };

        let Some(destination_register_index) = format_arm7tdmi_block_transfer_destination_register_index(register_list, tracked_load.instruction_load_index)
        else {
            return "provenance: tracked block transfer load destination register could not be resolved".to_owned();
        };

        let base_register_value = tracked_load.instruction_general_register_values[base_register_index];
        let destination_register_value = tracked_load.value;
        let writeback_description = if !writeback {
            String::new()
        } else if register_list != 0 && register_list & (1 << base_register_index) != 0 {
            format!(", writeback r{base_register_index}=<skipped>")
        } else {
            let writeback_value = format_arm7tdmi_block_transfer_writeback_value(base_register_value, register_list, increment_address);
            format!(", writeback r{base_register_index}=0x{writeback_value:08X}")
        };
        let mut formatted_provenance = format!(
            "provenance: {} r{base_register_index}{}{}; pre r{base_register_index}=0x{base_register_value:08X}, effective 0x{:08X}, loaded r{destination_register_index}=0x{destination_register_value:08X}{writeback_description}",
            format_arm7tdmi_block_transfer_mnemonic(true, increment_address, pre_index),
            if writeback { "!, " } else { ", " },
            format_arm7tdmi_block_transfer_operation(register_list),
            tracked_load.address,
        );
        formatted_provenance.push_str(&format!(
            "\n        base register source: {}",
            self.format_arm7tdmi_register_value_source(tracked_load.instruction_general_register_value_sources[base_register_index], depth)
        ));

        formatted_provenance
    }

    fn format_arm7tdmi_thumb_block_data_load_register_provenance(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        opcode: Arm7tdmiThumbBlockDataTransferOpcode,
        depth: usize,
    ) -> String {
        let (base_register_index, register_list, increment_address, pre_index) = match opcode {
            Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
            } => (base_register_index, register_list, increment_address, pre_index),
            Arm7tdmiThumbBlockDataTransferOpcode::Store { .. } => {
                return "provenance: tracked load did not decode as a Thumb block-data load".to_owned();
            }
        };

        let Some(destination_register_index) = format_arm7tdmi_block_transfer_destination_register_index(register_list, tracked_load.instruction_load_index)
        else {
            return "provenance: tracked block transfer load destination register could not be resolved".to_owned();
        };

        let base_register_value = tracked_load.instruction_general_register_values[base_register_index];
        let destination_register_value = tracked_load.value;
        let writeback_description =
            format_arm7tdmi_thumb_block_transfer_load_writeback_description(base_register_index, base_register_value, register_list, increment_address);
        let mut formatted_provenance = format!(
            "provenance: {} r{base_register_index}!, {}; pre r{base_register_index}=0x{base_register_value:08X}, effective 0x{:08X}, loaded r{destination_register_index}=0x{destination_register_value:08X}{writeback_description}",
            format_arm7tdmi_block_transfer_mnemonic(true, increment_address, pre_index),
            format_arm7tdmi_block_transfer_operation(register_list),
            tracked_load.address,
        );
        formatted_provenance.push_str(&format!(
            "\n        base register source: {}",
            self.format_arm7tdmi_register_value_source(tracked_load.instruction_general_register_value_sources[base_register_index], depth)
        ));

        formatted_provenance
    }

    fn format_arm7tdmi_arm_halfword_data_load_register_provenance(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        opcode: Arm7tdmiArmHalfwordSignedDataTransferOpcode,
        depth: usize,
    ) -> String {
        let (transfer_label, base_register_index, destination_register_index, add_offset, pre_index, writeback, offset) = match opcode {
            Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            } => (
                "ldrh",
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            ),
            Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            } => (
                "ldrsb",
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            ),
            Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            } => (
                "ldrsh",
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            ),
            Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword { .. } => {
                return "provenance: tracked load did not decode as an ARM halfword load".to_owned();
            }
        };

        let base_register_value = tracked_load.instruction_general_register_values[base_register_index];
        let destination_register_value = tracked_load.value;
        let (offset_description, offset_register_index) = format_arm7tdmi_halfword_transfer_offset(&offset, tracked_load);
        let addressing_operand = format_arm7tdmi_addressing_operand(base_register_index, add_offset, pre_index, &offset_description);
        let writeback_description = self.format_arm7tdmi_arm_base_writeback_description(
            tracked_load,
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset_register_index,
        );
        let mut formatted_provenance = format!(
            "provenance: {transfer_label} r{destination_register_index}, {addressing_operand}; pre r{base_register_index}=0x{base_register_value:08X}, effective 0x{:08X}, loaded r{destination_register_index}=0x{destination_register_value:08X}{writeback_description}",
            tracked_load.address,
        );
        formatted_provenance.push_str(&format!(
            "\n        base register source: {}",
            self.format_arm7tdmi_register_value_source(tracked_load.instruction_general_register_value_sources[base_register_index], depth)
        ));
        if let Some(offset_register_index) = offset_register_index {
            formatted_provenance.push_str(&format!(
                "\n        offset register source: {}",
                self.format_arm7tdmi_register_value_source(tracked_load.instruction_general_register_value_sources[offset_register_index], depth)
            ));
        }

        formatted_provenance
    }

    fn format_arm7tdmi_arm_single_data_load_register_provenance(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        opcode: Arm7tdmiArmSingleDataTransferOpcode,
        depth: usize,
    ) -> String {
        let (transfer_label, base_register_index, destination_register_index, add_offset, pre_index, writeback, offset) = match opcode {
            Arm7tdmiArmSingleDataTransferOpcode::Load {
                base_register_index,
                destination_register_index,
                access_width,
                add_offset,
                pre_index,
                writeback,
                offset,
            } => (
                match access_width {
                    Arm7tdmiMemoryAccessWidth::Byte => "ldrb",
                    Arm7tdmiMemoryAccessWidth::Halfword => "ldr16",
                    Arm7tdmiMemoryAccessWidth::Word => "ldr",
                },
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            ),
            Arm7tdmiArmSingleDataTransferOpcode::Store { .. } => {
                return "provenance: tracked load did not decode as an ARM single-data load".to_owned();
            }
        };

        let base_register_value = tracked_load.instruction_general_register_values[base_register_index];
        let destination_register_value = tracked_load.value;
        let (offset_description, offset_register_index) = format_arm7tdmi_single_transfer_offset(&offset, tracked_load);
        let addressing_operand = format_arm7tdmi_addressing_operand(base_register_index, add_offset, pre_index, &offset_description);
        let writeback_description = self.format_arm7tdmi_arm_base_writeback_description(
            tracked_load,
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset_register_index,
        );
        let mut formatted_provenance = format!(
            "provenance: {transfer_label} r{destination_register_index}, {addressing_operand}; pre r{base_register_index}=0x{base_register_value:08X}, effective 0x{:08X}, loaded r{destination_register_index}=0x{destination_register_value:08X}{writeback_description}",
            tracked_load.address,
        );
        formatted_provenance.push_str(&format!(
            "\n        base register source: {}",
            self.format_arm7tdmi_register_value_source(tracked_load.instruction_general_register_value_sources[base_register_index], depth)
        ));
        if let Some(offset_register_index) = offset_register_index {
            formatted_provenance.push_str(&format!(
                "\n        offset register source: {}",
                self.format_arm7tdmi_register_value_source(tracked_load.instruction_general_register_value_sources[offset_register_index], depth)
            ));
        }

        formatted_provenance
    }

    fn format_arm7tdmi_work_ram_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        depth: usize,
    ) -> Option<String> {
        let instruction_general_register_values = tracked_write.instruction_general_register_values?;
        let instruction_general_register_value_sources = tracked_write.instruction_general_register_value_sources?;

        match tracked_write.execution_mode {
            ArmExecutionMode::Arm => {
                let opcode_bits = self.load_arm7tdmi_diagnostic_opcode(tracked_write.instruction_address, tracked_write.execution_mode)?;

                if let Some(opcode) = decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits) {
                    return self.format_arm7tdmi_arm_halfword_work_ram_write_provenance(
                        tracked_write,
                        &instruction_general_register_values,
                        &instruction_general_register_value_sources,
                        opcode,
                        depth,
                    );
                }
                if let Some(opcode) = decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits) {
                    return self.format_arm7tdmi_arm_single_work_ram_write_provenance(
                        tracked_write,
                        &instruction_general_register_values,
                        &instruction_general_register_value_sources,
                        opcode,
                        depth,
                    );
                }
                if let Some(opcode) = decode_arm7tdmi_arm_block_data_transfer_opcode(opcode_bits) {
                    return self.format_arm7tdmi_arm_block_work_ram_write_provenance(
                        tracked_write,
                        &instruction_general_register_values,
                        &instruction_general_register_value_sources,
                        opcode,
                        depth,
                    );
                }

                Some(format!("provenance: opcode 0x{opcode_bits:08X} is not a decoded ARM load/store class"))
            }
            ArmExecutionMode::Thumb => self.format_arm7tdmi_thumb_work_ram_write_provenance(
                tracked_write,
                &instruction_general_register_values,
                &instruction_general_register_value_sources,
                depth,
            ),
        }
    }

    fn format_arm7tdmi_thumb_work_ram_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        depth: usize,
    ) -> Option<String> {
        let opcode_bits = self.load_arm7tdmi_diagnostic_opcode(tracked_write.instruction_address, tracked_write.execution_mode)? as u16;

        if let Some(opcode) = decode_arm7tdmi_thumb_block_data_transfer_opcode(opcode_bits) {
            return self.format_arm7tdmi_thumb_block_work_ram_write_provenance(
                tracked_write,
                instruction_general_register_values,
                instruction_general_register_value_sources,
                opcode,
                depth,
            );
        }

        Some(format!("provenance: opcode 0x{opcode_bits:04X} is not a decoded Thumb block-data store"))
    }

    fn format_arm7tdmi_arm_block_work_ram_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        opcode: Arm7tdmiArmBlockDataTransferOpcode,
        depth: usize,
    ) -> Option<String> {
        let (base_register_index, register_list, increment_address, pre_index, writeback) = match opcode {
            Arm7tdmiArmBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
                writeback,
                ..
            } => (base_register_index, register_list, increment_address, pre_index, writeback),
            Arm7tdmiArmBlockDataTransferOpcode::Load { .. } => return None,
        };

        let base_register_value = instruction_general_register_values[base_register_index];
        let Some(source_register_index) = resolve_arm7tdmi_block_transfer_store_source_register_index(
            register_list,
            tracked_write.bus_address,
            base_register_value,
            increment_address,
            pre_index,
        ) else {
            return Some("provenance: tracked block transfer store source register could not be resolved".to_owned());
        };

        let source_register_value = if source_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            instruction_general_register_values[source_register_index].wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes())
        } else {
            instruction_general_register_values[source_register_index]
        };
        let writeback_description = if !writeback {
            String::new()
        } else {
            let writeback_value = format_arm7tdmi_block_transfer_writeback_value(base_register_value, register_list, increment_address);
            format!(", writeback r{base_register_index}=0x{writeback_value:08X}")
        };
        let mut formatted_provenance = format!(
            "provenance: {} r{base_register_index}{}{}; pre r{base_register_index}=0x{base_register_value:08X}, effective 0x{:08X}, stored r{source_register_index}=0x{source_register_value:08X}{writeback_description}",
            format_arm7tdmi_block_transfer_mnemonic(false, increment_address, pre_index),
            if writeback { "!, " } else { ", " },
            format_arm7tdmi_block_transfer_operation(register_list),
            tracked_write.bus_address & !0b11,
        );
        formatted_provenance.push_str(&format!(
            "\n        base register source: {}",
            self.format_arm7tdmi_register_value_source(instruction_general_register_value_sources[base_register_index], depth)
        ));
        formatted_provenance.push_str(&format!(
            "\n        source register source: {}",
            self.format_arm7tdmi_register_value_source(instruction_general_register_value_sources[source_register_index], depth)
        ));

        Some(formatted_provenance)
    }

    fn format_arm7tdmi_thumb_block_work_ram_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        opcode: Arm7tdmiThumbBlockDataTransferOpcode,
        depth: usize,
    ) -> Option<String> {
        let (base_register_index, register_list, increment_address, pre_index) = match opcode {
            Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
            } => (base_register_index, register_list, increment_address, pre_index),
            Arm7tdmiThumbBlockDataTransferOpcode::Load { .. } => return None,
        };

        let base_register_value = instruction_general_register_values[base_register_index];
        let Some(source_register_index) = resolve_arm7tdmi_block_transfer_store_source_register_index(
            register_list,
            tracked_write.bus_address,
            base_register_value,
            increment_address,
            pre_index,
        ) else {
            return Some("provenance: tracked block transfer store source register could not be resolved".to_owned());
        };

        let source_register_value = if source_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            instruction_general_register_values[source_register_index].wrapping_add(ArmExecutionMode::Thumb.instruction_width_bytes())
        } else {
            instruction_general_register_values[source_register_index]
        };
        let writeback_value = format_arm7tdmi_block_transfer_writeback_value(base_register_value, register_list, increment_address);
        let mut formatted_provenance = format!(
            "provenance: {} r{base_register_index}!, {}; pre r{base_register_index}=0x{base_register_value:08X}, effective 0x{:08X}, stored r{source_register_index}=0x{source_register_value:08X}, writeback r{base_register_index}=0x{writeback_value:08X}",
            format_arm7tdmi_block_transfer_mnemonic(false, increment_address, pre_index),
            format_arm7tdmi_block_transfer_operation(register_list),
            tracked_write.bus_address & !0b11,
        );
        formatted_provenance.push_str(&format!(
            "\n        base register source: {}",
            self.format_arm7tdmi_register_value_source(instruction_general_register_value_sources[base_register_index], depth)
        ));
        formatted_provenance.push_str(&format!(
            "\n        source register source: {}",
            self.format_arm7tdmi_register_value_source(instruction_general_register_value_sources[source_register_index], depth)
        ));

        Some(formatted_provenance)
    }

    fn format_arm7tdmi_arm_halfword_work_ram_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        opcode: Arm7tdmiArmHalfwordSignedDataTransferOpcode,
        depth: usize,
    ) -> Option<String> {
        let (transfer_label, base_register_index, source_register_index, add_offset, pre_index, offset) = match opcode {
            Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
                base_register_index,
                source_register_index,
                add_offset,
                pre_index,
                offset,
                ..
            } => ("strh", base_register_index, source_register_index, add_offset, pre_index, offset),
            Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword { .. }
            | Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte { .. }
            | Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword { .. } => return None,
        };

        let base_register_value = instruction_general_register_values[base_register_index];
        let source_register_value = instruction_general_register_values[source_register_index];
        let (offset_description, offset_register_index) = format_arm7tdmi_halfword_write_transfer_offset(&offset, instruction_general_register_values);
        let addressing_operand = format_arm7tdmi_addressing_operand(base_register_index, add_offset, pre_index, &offset_description);
        let mut formatted_provenance = format!(
            "provenance: {transfer_label} r{source_register_index}, {addressing_operand}; pre r{base_register_index}=0x{base_register_value:08X}, effective 0x{:08X}, stored r{source_register_index}=0x{source_register_value:08X}",
            tracked_write.bus_address,
        );
        formatted_provenance.push_str(&format!(
            "\n        base register source: {}",
            self.format_arm7tdmi_register_value_source(instruction_general_register_value_sources[base_register_index], depth)
        ));
        formatted_provenance.push_str(&format!(
            "\n        source register source: {}",
            self.format_arm7tdmi_register_value_source(instruction_general_register_value_sources[source_register_index], depth)
        ));
        if let Some(offset_register_index) = offset_register_index {
            formatted_provenance.push_str(&format!(
                "\n        offset register source: {}",
                self.format_arm7tdmi_register_value_source(instruction_general_register_value_sources[offset_register_index], depth)
            ));
        }

        Some(formatted_provenance)
    }

    fn format_arm7tdmi_arm_single_work_ram_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        opcode: Arm7tdmiArmSingleDataTransferOpcode,
        depth: usize,
    ) -> Option<String> {
        let (transfer_label, base_register_index, source_register_index, add_offset, pre_index, offset) = match opcode {
            Arm7tdmiArmSingleDataTransferOpcode::Store {
                base_register_index,
                source_register_index,
                access_width,
                add_offset,
                pre_index,
                offset,
                ..
            } => (
                match access_width {
                    Arm7tdmiMemoryAccessWidth::Byte => "strb",
                    Arm7tdmiMemoryAccessWidth::Halfword => "str16",
                    Arm7tdmiMemoryAccessWidth::Word => "str",
                },
                base_register_index,
                source_register_index,
                add_offset,
                pre_index,
                offset,
            ),
            Arm7tdmiArmSingleDataTransferOpcode::Load { .. } => return None,
        };

        let base_register_value = instruction_general_register_values[base_register_index];
        let source_register_value = instruction_general_register_values[source_register_index];
        let (offset_description, offset_register_index) = format_arm7tdmi_single_write_transfer_offset(&offset, instruction_general_register_values);
        let addressing_operand = format_arm7tdmi_addressing_operand(base_register_index, add_offset, pre_index, &offset_description);
        let mut formatted_provenance = format!(
            "provenance: {transfer_label} r{source_register_index}, {addressing_operand}; pre r{base_register_index}=0x{base_register_value:08X}, effective 0x{:08X}, stored r{source_register_index}=0x{source_register_value:08X}",
            tracked_write.bus_address,
        );
        formatted_provenance.push_str(&format!(
            "\n        base register source: {}",
            self.format_arm7tdmi_register_value_source(instruction_general_register_value_sources[base_register_index], depth)
        ));
        formatted_provenance.push_str(&format!(
            "\n        source register source: {}",
            self.format_arm7tdmi_register_value_source(instruction_general_register_value_sources[source_register_index], depth)
        ));
        if let Some(offset_register_index) = offset_register_index {
            formatted_provenance.push_str(&format!(
                "\n        offset register source: {}",
                self.format_arm7tdmi_register_value_source(instruction_general_register_value_sources[offset_register_index], depth)
            ));
        }

        Some(formatted_provenance)
    }

    fn format_arm7tdmi_arm_base_writeback_description(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        base_register_index: usize,
        destination_register_index: usize,
        add_offset: bool,
        pre_index: bool,
        writeback: bool,
        offset_register_index: Option<usize>,
    ) -> String {
        if !writeback {
            return String::new();
        }

        let base_writeback_value = if pre_index {
            Some(tracked_load.address)
        } else if base_register_index != destination_register_index {
            None
        } else {
            offset_register_index.map(|register_index| {
                let offset_value = tracked_load.instruction_general_register_values[register_index];
                let base_register_value = tracked_load.instruction_general_register_values[base_register_index];
                if add_offset {
                    base_register_value.wrapping_add(offset_value)
                } else {
                    base_register_value.wrapping_sub(offset_value)
                }
            })
        };

        match base_writeback_value {
            Some(base_writeback_value) => format!(", writeback r{base_register_index}=0x{base_writeback_value:08X}"),
            None => format!(", writeback r{base_register_index}=<unavailable>"),
        }
    }

    fn format_arm7tdmi_register_value_source(
        &self,
        register_write: Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>,
        depth: usize,
    ) -> String {
        let Some(register_write) = register_write else {
            return "none".to_owned();
        };

        let mut formatted_source = format_recent_general_register_write(&register_write);
        if depth >= ARM7TDMI_REGISTER_VALUE_SOURCE_CHAIN_LIMIT {
            return formatted_source;
        }

        let Some(source_load) = self.resolve_arm7tdmi_register_write_source_load(&register_write) else {
            return formatted_source;
        };

        let nested_line_prefix = register_value_source_chain_line_prefix(depth);
        formatted_source.push('\n');
        formatted_source.push_str(&nested_line_prefix);
        formatted_source.push_str("source load: ");
        formatted_source.push_str(&format_recent_data_load(source_load));
        formatted_source.push('\n');
        formatted_source.push_str(&indent_multiline_text(
            &self.format_arm7tdmi_data_load_register_provenance_with_depth(source_load, depth + 1),
            &nested_line_prefix,
        ));
        formatted_source.push('\n');
        formatted_source.push_str(&nested_line_prefix);
        formatted_source.push_str("source ");
        formatted_source.push_str(&self.format_arm7tdmi_data_load_source_write(source_load, depth + 1));

        formatted_source
    }

    fn resolve_arm7tdmi_register_write_source_load(
        &self,
        register_write: &GbaMachineArm7tdmiRecentGeneralRegisterWrite,
    ) -> Option<&GbaMachineArm7tdmiRecentDataLoad> {
        self.arm7tdmi_execution_diagnostics
            .tracked_data_load_history
            .loads_for_instruction_sequence_number(register_write.instruction_sequence_number)
            .into_iter()
            .find(|tracked_load| self.arm7tdmi_data_load_matches_register_write(tracked_load, register_write))
            .or_else(|| {
                self.arm7tdmi_execution_diagnostics
                    .tracked_data_load_history
                    .entries
                    .iter()
                    .rev()
                    .find(|tracked_load| self.arm7tdmi_data_load_matches_register_write(tracked_load, register_write))
            })
    }

    fn resolve_arm7tdmi_data_load_destination_register_index(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
    ) -> Option<usize> {
        let opcode_bits = self.load_arm7tdmi_diagnostic_opcode(tracked_load.instruction_address, tracked_load.execution_mode)?;
        if let Some(destination_register_index) = format_load_destination_register_index_from_opcode_bits(tracked_load.execution_mode, opcode_bits) {
            return Some(destination_register_index);
        }

        match tracked_load.execution_mode {
            ArmExecutionMode::Arm => match decode_arm7tdmi_arm_block_data_transfer_opcode(opcode_bits) {
                Some(Arm7tdmiArmBlockDataTransferOpcode::Load { register_list, .. }) => {
                    format_arm7tdmi_block_transfer_destination_register_index(register_list, tracked_load.instruction_load_index)
                }
                Some(Arm7tdmiArmBlockDataTransferOpcode::Store { .. }) | None => None,
            },
            ArmExecutionMode::Thumb => match decode_arm7tdmi_thumb_block_data_transfer_opcode(opcode_bits as u16) {
                Some(Arm7tdmiThumbBlockDataTransferOpcode::Load { register_list, .. }) => {
                    format_arm7tdmi_block_transfer_destination_register_index(register_list, tracked_load.instruction_load_index)
                }
                Some(Arm7tdmiThumbBlockDataTransferOpcode::Store { .. }) | None => None,
            },
        }
    }

    fn arm7tdmi_data_load_matches_register_write(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        register_write: &GbaMachineArm7tdmiRecentGeneralRegisterWrite,
    ) -> bool {
        tracked_load.execution_mode == register_write.execution_mode
            && tracked_load.instruction_address == register_write.instruction_address
            && tracked_load.value == register_write.current_value
            && self.resolve_arm7tdmi_data_load_destination_register_index(tracked_load) == Some(register_write.register_index)
    }

    fn format_arm7tdmi_data_load_source_write(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        depth: usize,
    ) -> String {
        let Some((_, canonical_address)) = canonical_work_ram_address(tracked_load.address) else {
            return "write: not tracked (non-work-RAM source)".to_owned();
        };

        let last_write = self
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .latest_write_for_canonical_address_before_instruction_sequence_number(canonical_address, tracked_load.instruction_sequence_number)
            .or_else(|| {
                self.arm7tdmi_execution_diagnostics
                    .tracked_work_ram_write_history
                    .latest_write_for_canonical_address(canonical_address)
                    .filter(|latest_retained_write| {
                        latest_retained_write
                            .instruction_sequence_number
                            .is_some_and(|latest_instruction_sequence_number| latest_instruction_sequence_number < tracked_load.instruction_sequence_number)
                    })
            });

        let (source_write_prefix, last_write) = match last_write {
            Some(last_write) => ("write: ", last_write),
            None => {
                let Some(latest_retained_write) = self
                    .arm7tdmi_execution_diagnostics
                    .tracked_work_ram_write_history
                    .latest_write_for_canonical_address(canonical_address)
                else {
                    return "write: none".to_owned();
                };

                let source_write_prefix = match latest_retained_write.instruction_sequence_number {
                    Some(latest_instruction_sequence_number) if latest_instruction_sequence_number >= tracked_load.instruction_sequence_number => {
                        "write: none before load; latest retained write is later: "
                    }
                    Some(_) => "write: ",
                    None => "write: none before load; latest retained write has no instruction sequence: ",
                };

                (source_write_prefix, latest_retained_write)
            }
        };

        let mut formatted_source_write = format!("{source_write_prefix}{}", format_recent_work_ram_write(last_write));
        if depth >= ARM7TDMI_REGISTER_VALUE_SOURCE_CHAIN_LIMIT {
            return formatted_source_write;
        }

        let Some(write_provenance) = self.format_arm7tdmi_work_ram_write_provenance(last_write, depth) else {
            return formatted_source_write;
        };

        formatted_source_write.push('\n');
        formatted_source_write.push_str(&indent_multiline_text(&write_provenance, &register_value_source_chain_line_prefix(depth)));

        formatted_source_write
    }

    fn load_arm7tdmi_diagnostic_opcode(
        &self,
        address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Option<u32> {
        match execution_mode {
            ArmExecutionMode::Arm => {
                let byte_0 = self.memory_map.read_u8(address).ok()?;
                let byte_1 = self.memory_map.read_u8(address.wrapping_add(1)).ok()?;
                let byte_2 = self.memory_map.read_u8(address.wrapping_add(2)).ok()?;
                let byte_3 = self.memory_map.read_u8(address.wrapping_add(3)).ok()?;
                Some(u32::from_le_bytes([byte_0, byte_1, byte_2, byte_3]))
            }
            ArmExecutionMode::Thumb => {
                let byte_0 = self.memory_map.read_u8(address).ok()?;
                let byte_1 = self.memory_map.read_u8(address.wrapping_add(1)).ok()?;
                Some(u16::from_le_bytes([byte_0, byte_1]) as u32)
            }
        }
    }

    fn load_arm7tdmi_diagnostic_word(
        &self,
        address: u32,
    ) -> Option<u32> {
        let byte_0 = self.memory_map.read_u8(address).ok()?;
        let byte_1 = self.memory_map.read_u8(address.wrapping_add(1)).ok()?;
        let byte_2 = self.memory_map.read_u8(address.wrapping_add(2)).ok()?;
        let byte_3 = self.memory_map.read_u8(address.wrapping_add(3)).ok()?;
        Some(u32::from_le_bytes([byte_0, byte_1, byte_2, byte_3]))
    }
}

fn current_instruction_address_for_diagnostics(
    register_file: &ArmRegisterFile,
    execution_mode: ArmExecutionMode,
) -> Option<u32> {
    let biased_program_counter = register_file
        .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
        .ok()?;
    let pipeline_bias = execution_mode.instruction_width_bytes().wrapping_mul(2);

    Some(biased_program_counter.wrapping_sub(pipeline_bias))
}

fn canonical_work_ram_address(address: u32) -> Option<(GbaMachineArm7tdmiWorkRamRegion, u32)> {
    if (GBA_EWRAM_START_ADDRESS..=GBA_EWRAM_END_ADDRESS).contains(&address) {
        let local_address = (address - GBA_EWRAM_START_ADDRESS) % GBA_EWRAM_BYTE_COUNT;
        return Some((GbaMachineArm7tdmiWorkRamRegion::Ewram, GBA_EWRAM_START_ADDRESS + local_address));
    }

    if (GBA_IWRAM_START_ADDRESS..=GBA_IWRAM_END_ADDRESS).contains(&address) {
        let local_address = (address - GBA_IWRAM_START_ADDRESS) % GBA_IWRAM_BYTE_COUNT;
        return Some((GbaMachineArm7tdmiWorkRamRegion::Iwram, GBA_IWRAM_START_ADDRESS + local_address));
    }

    None
}

fn watched_stack_address_index(canonical_address: u32) -> Option<usize> {
    ARM7TDMI_WATCHED_STACK_ADDRESSES
        .iter()
        .position(|watched_stack_address| *watched_stack_address == canonical_address)
}

#[cfg(test)]
mod tests {
    use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
    use emulation_arm_core::{ARM_GENERAL_REGISTER_COUNT, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmProgramStatusRegister, ArmRegisterFile};

    use super::{
        ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT, GbaMachineArm7tdmiRecentControlTransfer, GbaMachineArm7tdmiRecentControlTransferHistory,
        GbaMachineArm7tdmiRecentDataLoadHistory, GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory, GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory,
        GbaMachineArm7tdmiRecentProgramStatusRegisterHistory, GbaMachineArm7tdmiRecentWorkRamWriteHistory, GbaMachineArm7tdmiTrackedDataLoadHistory,
        GbaMachineArm7tdmiTrackedWorkRamWriteHistory,
    };
    use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

    #[test]
    fn recent_control_transfer_history_keeps_only_the_most_recent_entries() {
        let mut recent_control_transfer_history = GbaMachineArm7tdmiRecentControlTransferHistory::new();

        for instruction_index in 0..10u32 {
            recent_control_transfer_history.record_control_transfer(
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0800_0000 + instruction_index * 4,
                0xEA00_0000 + instruction_index,
                emulation_arm_core::ArmExecutionMode::Thumb,
                0x0200_0000 + instruction_index * 2,
            );
        }

        let formatted_history = recent_control_transfer_history.format_for_error();

        assert!(!formatted_history.contains("0x08000000"));
        assert!(!formatted_history.contains("0x08000004"));
        assert!(formatted_history.contains("0x08000008"));
        assert!(formatted_history.contains("-> Thumb 0x02000012"));
    }

    #[test]
    fn recent_control_transfer_target_windows_keep_every_recent_unique_target_in_history_order() {
        let mut recent_control_transfer_history = GbaMachineArm7tdmiRecentControlTransferHistory::new();

        recent_control_transfer_history.record_control_transfer(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000,
            0xEA00_0001,
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0100,
        );
        recent_control_transfer_history.record_control_transfer(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0004,
            0xEA00_0002,
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0200_0200,
        );
        recent_control_transfer_history.record_control_transfer(
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0200_0200,
            0x0000_E000,
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0100,
        );
        recent_control_transfer_history.record_control_transfer(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0008,
            0xEA00_0003,
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0300,
        );

        let recent_unique_target_transfers = recent_control_transfer_history.recent_unique_target_transfers();

        assert_eq!(
            recent_unique_target_transfers,
            vec![
                GbaMachineArm7tdmiRecentControlTransfer {
                    source_execution_mode: emulation_arm_core::ArmExecutionMode::Arm,
                    source_instruction_address: 0x0200_0004,
                    source_opcode_bits: 0xEA00_0002,
                    target_execution_mode: emulation_arm_core::ArmExecutionMode::Thumb,
                    target_instruction_address: 0x0200_0200,
                },
                GbaMachineArm7tdmiRecentControlTransfer {
                    source_execution_mode: emulation_arm_core::ArmExecutionMode::Thumb,
                    source_instruction_address: 0x0200_0200,
                    source_opcode_bits: 0x0000_E000,
                    target_execution_mode: emulation_arm_core::ArmExecutionMode::Arm,
                    target_instruction_address: 0x0200_0100,
                },
                GbaMachineArm7tdmiRecentControlTransfer {
                    source_execution_mode: emulation_arm_core::ArmExecutionMode::Arm,
                    source_instruction_address: 0x0200_0008,
                    source_opcode_bits: 0xEA00_0003,
                    target_execution_mode: emulation_arm_core::ArmExecutionMode::Arm,
                    target_instruction_address: 0x0200_0300,
                },
            ]
        );
    }

    #[test]
    fn recent_hle_software_interrupt_history_keeps_only_the_most_recent_entries() {
        let mut recent_hle_software_interrupt_history = GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory::new();

        for instruction_index in 0..10u32 {
            recent_hle_software_interrupt_history.record_software_interrupt(
                emulation_arm_core::ArmExecutionMode::Thumb,
                0x0800_0000 + instruction_index * 2,
                GbaMachineHleSoftwareInterrupt::Sqrt { input: instruction_index },
            );
        }

        let formatted_history = recent_hle_software_interrupt_history.format_for_error();

        assert!(!formatted_history.contains("0x08000000"));
        assert!(!formatted_history.contains("0x08000002"));
        assert!(formatted_history.contains("0x08000004"));
        assert!(formatted_history.contains("Sqrt { input: 9 }"));
    }

    #[test]
    fn recent_hle_software_interrupt_history_coalesces_consecutive_duplicate_entries() {
        let mut recent_hle_software_interrupt_history = GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory::new();

        recent_hle_software_interrupt_history.record_software_interrupt(
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0800_0010,
            GbaMachineHleSoftwareInterrupt::VBlankIntrWait,
        );
        recent_hle_software_interrupt_history.record_software_interrupt(
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0800_0010,
            GbaMachineHleSoftwareInterrupt::VBlankIntrWait,
        );
        recent_hle_software_interrupt_history.record_software_interrupt(
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0800_0010,
            GbaMachineHleSoftwareInterrupt::VBlankIntrWait,
        );

        let formatted_history = recent_hle_software_interrupt_history.format_for_error();

        assert_eq!(formatted_history.matches("VBlankIntrWait").count(), 1);
        assert!(formatted_history.contains("VBlankIntrWait (x3)"));
    }

    #[test]
    fn recent_program_status_register_history_keeps_only_the_most_recent_entries() {
        let mut recent_program_status_register_history = GbaMachineArm7tdmiRecentProgramStatusRegisterHistory::new();

        for instruction_index in 0..10u32 {
            recent_program_status_register_history.record_program_status_register_change(
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_0000 + instruction_index * 4,
                0xE350_0000 + instruction_index,
                0x0000_001F,
                0x4000_001F + instruction_index,
                None,
                None,
            );
        }

        let formatted_history = recent_program_status_register_history.format_for_error();

        assert!(!formatted_history.contains("0x02000000"));
        assert!(!formatted_history.contains("0x02000004"));
        assert!(formatted_history.contains("0x02000008"));
        assert!(formatted_history.contains("cpsr 0x0000001F -> 0x40000028"));
    }

    #[test]
    fn recent_program_status_register_history_ignores_unchanged_entries() {
        let mut recent_program_status_register_history = GbaMachineArm7tdmiRecentProgramStatusRegisterHistory::new();

        recent_program_status_register_history.record_program_status_register_change(
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0800_0000,
            0x0000_D000,
            0x6000_001F,
            0x6000_001F,
            Some(0xA000_001F),
            Some(0xA000_001F),
        );

        assert_eq!(
            recent_program_status_register_history.format_for_error(),
            "recent program status register changes: none"
        );
    }

    #[test]
    fn recent_data_load_history_keeps_only_the_most_recent_entries() {
        let mut recent_data_load_history = GbaMachineArm7tdmiRecentDataLoadHistory::new();

        for instruction_index in 0..18u32 {
            recent_data_load_history.record_load(
                u64::from(instruction_index),
                &[0; ARM_GENERAL_REGISTER_COUNT],
                &[None; ARM_GENERAL_REGISTER_COUNT],
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_0000 + instruction_index * 4,
                Arm7tdmiMemoryAccessWidth::Word,
                0x0200_1000 + instruction_index * 4,
                0xA0A0_0000 + instruction_index,
            );
        }

        let formatted_history = recent_data_load_history.format_for_error();

        assert!(!formatted_history.contains("0x02000000: load32 0x02001000"));
        assert!(!formatted_history.contains("0x02000004: load32 0x02001004"));
        assert!(formatted_history.contains("0x02000008: load32 0x02001008"));
        assert!(formatted_history.contains("0x02000044: load32 0x02001044"));
    }

    #[test]
    fn tracked_data_load_history_keeps_the_latest_load_for_each_instruction() {
        let mut tracked_data_load_history = GbaMachineArm7tdmiTrackedDataLoadHistory::new();

        tracked_data_load_history.record_load(
            0,
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_0BB4,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E64,
            0x0000_7E70,
        );
        tracked_data_load_history.record_load(
            1,
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_0BB4,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E64,
            0x0000_0000,
        );

        let latest_load = tracked_data_load_history
            .latest_load_for_instruction(emulation_arm_core::ArmExecutionMode::Arm, 0x0300_0BB4)
            .unwrap();

        assert_eq!(latest_load.address, 0x0300_7E64);
        assert_eq!(latest_load.value, 0x0000_0000);
    }

    #[test]
    fn tracked_data_load_history_preserves_exact_sequence_instances_for_repeated_instructions() {
        let mut tracked_data_load_history = GbaMachineArm7tdmiTrackedDataLoadHistory::new();

        tracked_data_load_history.record_load(
            17,
            &[0x0200_0300, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_0BB4,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0000_0BB0,
            0x0000_1234,
        );
        tracked_data_load_history.record_load(
            41,
            &[0x0200_0400, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_0BB4,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0000_0BB2,
            0x0000_5678,
        );

        let earlier_load = tracked_data_load_history
            .load_for_instruction_sequence_number(17)
            .unwrap();
        let later_load = tracked_data_load_history
            .latest_load_for_instruction(emulation_arm_core::ArmExecutionMode::Arm, 0x0300_0BB4)
            .unwrap();

        assert_eq!(earlier_load.address, 0x0000_0BB0);
        assert_eq!(earlier_load.value, 0x0000_1234);
        assert_eq!(later_load.instruction_sequence_number, 41);
        assert_eq!(later_load.address, 0x0000_0BB2);
        assert_eq!(later_load.value, 0x0000_5678);
    }

    #[test]
    fn tracked_data_load_history_preserves_latest_loads_after_exact_history_eviction() {
        let mut tracked_data_load_history = GbaMachineArm7tdmiTrackedDataLoadHistory::new();

        tracked_data_load_history.record_load(
            0,
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[None; ARM_GENERAL_REGISTER_COUNT],
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_0BB4,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0000_0BB0,
            0x0000_1234,
        );

        for instruction_index in 0..super::ARM7TDMI_TRACKED_DATA_LOAD_HISTORY_LIMIT as u32 {
            tracked_data_load_history.record_load(
                instruction_index as u64 + 1,
                &[0; ARM_GENERAL_REGISTER_COUNT],
                &[None; ARM_GENERAL_REGISTER_COUNT],
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_0000 + instruction_index * 4,
                Arm7tdmiMemoryAccessWidth::Word,
                0x0200_8000 + instruction_index * 4,
                0xABCD_0000 + instruction_index,
            );
        }

        let latest_load = tracked_data_load_history
            .latest_load_for_instruction(emulation_arm_core::ArmExecutionMode::Arm, 0x0300_0BB4)
            .unwrap();

        assert_eq!(latest_load.instruction_sequence_number, 0);
        assert_eq!(latest_load.address, 0x0000_0BB0);
        assert_eq!(latest_load.value, 0x0000_1234);
        assert!(
            tracked_data_load_history
                .load_for_instruction_sequence_number(0)
                .is_none()
        );
    }

    #[test]
    fn tracked_data_load_history_preserves_register_value_source_snapshots_after_later_register_changes() {
        let mut execution_diagnostics = super::GbaMachineArm7tdmiExecutionDiagnostics::new();
        execution_diagnostics.record_register_changes(
            1,
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0004,
            0xE3A0_00BB,
            None,
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[0x0000_0BB0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        );
        let register_value_sources = execution_diagnostics.latest_general_register_value_sources;

        for instruction_index in 0..32u64 {
            execution_diagnostics.record_register_changes(
                instruction_index + 2,
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_0100 + instruction_index as u32 * 4,
                0xE3A0_1000,
                None,
                &[
                    0,
                    instruction_index as u32,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                ],
                &[
                    0,
                    instruction_index as u32 + 1,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                ],
            );
        }

        let mut tracked_data_load_history = GbaMachineArm7tdmiTrackedDataLoadHistory::new();
        tracked_data_load_history.record_load(
            10,
            &[0x0000_0BB0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            &register_value_sources,
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_0BB4,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0000_0BB0,
            0,
        );

        let latest_load = tracked_data_load_history
            .latest_load_for_instruction(emulation_arm_core::ArmExecutionMode::Arm, 0x0300_0BB4)
            .unwrap();

        assert_eq!(
            latest_load.instruction_general_register_value_sources[0]
                .unwrap()
                .instruction_address,
            0x0200_0004
        );
    }

    #[test]
    fn recent_general_register_write_history_formats_hle_contexts() {
        let mut recent_general_register_write_history = GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory::new();

        recent_general_register_write_history.record_register_changes(
            0,
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0000,
            0xEF00_000B,
            Some(GbaMachineHleSoftwareInterrupt::CpuSet {
                source_address: 0x0800_0100,
                destination_address: 0x0200_0200,
                control: 0x0400_0001,
            }),
            &[0; ARM_GENERAL_REGISTER_COUNT],
            &[0x1234_5678, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        );

        let formatted_history = recent_general_register_write_history.format_for_error();

        assert!(formatted_history.contains("recent general register writes:"));
        assert!(formatted_history.contains("Arm 0x08000000 HLE CpuSet: 0xEF00000B r0 0x00000000 -> 0x12345678"));
    }

    #[test]
    fn recent_work_ram_write_history_keeps_only_the_most_recent_ram_entries() {
        let mut recent_work_ram_write_history = GbaMachineArm7tdmiRecentWorkRamWriteHistory::new();

        for instruction_index in 0..18u32 {
            recent_work_ram_write_history.record_write(
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_0000 + instruction_index * 4,
                Arm7tdmiMemoryAccessWidth::Word,
                0x0200_1000 + instruction_index * 4,
                0xA0A0_0000 + instruction_index,
            );
        }

        let formatted_history = recent_work_ram_write_history.format_for_error();

        assert!(!formatted_history.contains("0x02000000: store32 0x02001000"));
        assert!(!formatted_history.contains("0x02000004: store32 0x02001004"));
        assert!(formatted_history.contains("0x02000008: store32 0x02001008"));
        assert!(formatted_history.contains("0x02000044: store32 0x02001044"));
    }

    #[test]
    fn recent_work_ram_write_history_formats_mirrored_addresses_with_canonical_targets() {
        let mut recent_work_ram_write_history = GbaMachineArm7tdmiRecentWorkRamWriteHistory::new();

        recent_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_0060,
            Arm7tdmiMemoryAccessWidth::Word,
            0x02FC_0C64,
            0x1234_5678,
        );

        let formatted_history = recent_work_ram_write_history.format_for_error();

        assert!(formatted_history.contains("Arm 0x03000060: store32 0x02FC0C64 (ewram=0x02000C64) <- 0x12345678"));
    }

    #[test]
    fn recent_work_ram_write_history_formats_hle_write_contexts() {
        let mut recent_work_ram_write_history = GbaMachineArm7tdmiRecentWorkRamWriteHistory::new();

        recent_work_ram_write_history.record_hle_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0000,
            GbaMachineHleSoftwareInterrupt::CpuSet {
                source_address: 0x0800_0100,
                destination_address: 0x0200_0200,
                control: 0x0400_0001,
            },
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_0200,
            0x9796_9594,
        );

        let formatted_history = recent_work_ram_write_history.format_for_error();

        assert!(formatted_history.contains("Arm 0x08000000 HLE CpuSet:"));
        assert!(formatted_history.contains("store32 0x02000200"));
        assert!(formatted_history.contains("0x97969594"));
    }

    #[test]
    fn recent_work_ram_write_history_ignores_non_ram_addresses() {
        let mut recent_work_ram_write_history = GbaMachineArm7tdmiRecentWorkRamWriteHistory::new();

        recent_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0800_0010,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0400_0000,
            0x0000_BEEF,
        );

        assert_eq!(recent_work_ram_write_history.format_for_error(), "recent work RAM writes: none");
    }

    #[test]
    fn tracked_work_ram_write_history_keeps_the_latest_write_for_each_canonical_address() {
        let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0000,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0200_0100,
            0x0000_1234,
        );
        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0200_0002,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0200_0100,
            0x0000_5678,
        );

        let latest_write = tracked_work_ram_write_history
            .latest_write_for_canonical_address(0x0200_0100)
            .unwrap();

        assert_eq!(latest_write.execution_mode, emulation_arm_core::ArmExecutionMode::Thumb);
        assert_eq!(latest_write.instruction_address, 0x0200_0002);
        assert_eq!(latest_write.value, 0x0000_5678);
    }

    #[test]
    fn tracked_work_ram_write_history_can_resolve_the_latest_write_before_a_later_load_sequence() {
        let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();
        let instruction_general_register_values = [0; ARM_GENERAL_REGISTER_COUNT];
        let instruction_general_register_value_sources = [None; ARM_GENERAL_REGISTER_COUNT];

        tracked_work_ram_write_history.record_write_with_instruction_snapshot(
            Some(10),
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_29A8,
            &instruction_general_register_values,
            &instruction_general_register_value_sources,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E2C,
            0x0000_1111,
        );
        tracked_work_ram_write_history.record_write_with_instruction_snapshot(
            Some(20),
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0801_6FCA,
            &instruction_general_register_values,
            &instruction_general_register_value_sources,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E2C,
            0x0000_2222,
        );

        let latest_write = tracked_work_ram_write_history
            .latest_write_for_canonical_address(0x0300_7E2C)
            .unwrap();
        let prior_write = tracked_work_ram_write_history
            .latest_write_for_canonical_address_before_instruction_sequence_number(0x0300_7E2C, 20)
            .unwrap();

        assert_eq!(latest_write.instruction_address, 0x0801_6FCA);
        assert_eq!(latest_write.value, 0x0000_2222);
        assert_eq!(prior_write.instruction_address, 0x0300_29A8);
        assert_eq!(prior_write.value, 0x0000_1111);
    }

    #[test]
    fn tracked_work_ram_write_history_formats_recent_control_transfer_endpoints() {
        let mut recent_control_transfer_history = GbaMachineArm7tdmiRecentControlTransferHistory::new();
        let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

        recent_control_transfer_history.record_control_transfer(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_0C5C,
            0x1AFF_0000,
            emulation_arm_core::ArmExecutionMode::Arm,
            0x02FC_0C64,
        );
        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_0BFC,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_0C5C,
            0x1AFF_0000,
        );

        let formatted_history = tracked_work_ram_write_history.format_for_recent_control_transfer_addresses(&recent_control_transfer_history);

        assert!(formatted_history.contains("tracked work RAM writes for recent control transfer addresses:"));
        assert!(formatted_history.contains("source Arm 0x03000C5C: Arm 0x03000BFC: store32 0x03000C5C <- 0x1AFF0000"));
        assert!(formatted_history.contains("target Arm 0x02FC0C64 (ewram=0x02000C64): none"));
    }

    #[test]
    fn tracked_work_ram_write_history_formats_hle_writes_for_recent_control_transfer_targets() {
        let mut recent_control_transfer_history = GbaMachineArm7tdmiRecentControlTransferHistory::new();
        let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

        recent_control_transfer_history.record_control_transfer(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0004,
            0xEA00_007D,
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0200_0200,
        );
        tracked_work_ram_write_history.record_hle_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0800_0000,
            GbaMachineHleSoftwareInterrupt::CpuSet {
                source_address: 0x0800_0100,
                destination_address: 0x0200_0200,
                control: 0x0400_0001,
            },
            Arm7tdmiMemoryAccessWidth::Word,
            0x0200_0200,
            0x9796_9594,
        );

        let formatted_history = tracked_work_ram_write_history.format_for_recent_control_transfer_addresses(&recent_control_transfer_history);

        assert!(formatted_history.contains("target Arm 0x02000200: Arm 0x08000000 HLE CpuSet: store32 0x02000200 <- 0x97969594"));
    }

    #[test]
    fn tracked_work_ram_write_history_formats_watched_stack_addresses() {
        let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_245C,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7DCC,
            0x0000_7E1A,
        );
        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_0804,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E62,
            0x0000_02FC,
        );
        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0800_1000,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E6A,
            0x0000_0300,
        );

        let formatted_history = tracked_work_ram_write_history.format_for_watched_stack_addresses();

        assert!(formatted_history.contains("tracked work RAM writes for watched stack addresses:"));
        assert!(formatted_history.contains("0x03007DCC: Arm 0x0300245C: store16 0x03007DCC <- 0x00007E1A"));
        assert!(formatted_history.contains("0x03007DCE: none"));
        assert!(formatted_history.contains("0x03007E0C: none"));
        assert!(formatted_history.contains("0x03007E0E: none"));
        assert!(formatted_history.contains("0x03007E24: none"));
        assert!(formatted_history.contains("0x03007E26: none"));
        assert!(formatted_history.contains("0x03007E28: none"));
        assert!(formatted_history.contains("0x03007E2A: none"));
        assert!(formatted_history.contains("0x03007E2C: none"));
        assert!(formatted_history.contains("0x03007E2E: none"));
        assert!(formatted_history.contains("0x03007E30: none"));
        assert!(formatted_history.contains("0x03007E32: none"));
        assert!(formatted_history.contains("0x03007E34: none"));
        assert!(formatted_history.contains("0x03007E36: none"));
        assert!(formatted_history.contains("0x03007E38: none"));
        assert!(formatted_history.contains("0x03007E3A: none"));
        assert!(formatted_history.contains("0x03007E3C: none"));
        assert!(formatted_history.contains("0x03007E3E: none"));
        assert!(formatted_history.contains("0x03007E40: none"));
        assert!(formatted_history.contains("0x03007E42: none"));
        assert!(formatted_history.contains("0x03007E44: none"));
        assert!(formatted_history.contains("0x03007E60: none"));
        assert!(formatted_history.contains("0x03007E62: Arm 0x03000804: store16 0x03007E62 <- 0x000002FC"));
        assert!(formatted_history.contains("0x03007E66: none"));
        assert!(formatted_history.contains("0x03007E6A: Thumb 0x08001000: store16 0x03007E6A <- 0x00000300"));
        assert!(formatted_history.contains("0x03007E6E: none"));
        assert!(formatted_history.contains("0x03007E72: none"));
    }

    #[test]
    fn watched_stack_addresses_survive_tracked_history_eviction() {
        let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_2A0C,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E2C,
            0x0000_0000,
        );
        for write_index in 0..ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u32 {
            tracked_work_ram_write_history.record_write(
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_0000 + write_index * 4,
                Arm7tdmiMemoryAccessWidth::Word,
                0x0200_1000 + write_index * 4,
                0xABCD_0000 + write_index,
            );
        }

        let formatted_history = tracked_work_ram_write_history.format_for_watched_stack_addresses();

        assert!(formatted_history.contains("0x03007E2C: Arm 0x03002A0C: store16 0x03007E2C <- 0x00000000"));
    }

    #[test]
    fn earlier_owner_rom_stack_frame_addresses_survive_tracked_history_eviction() {
        let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_29A8,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E24,
            0x0000_1234,
        );
        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_29A8,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E42,
            0x0000_5678,
        );
        for write_index in 0..ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u32 {
            tracked_work_ram_write_history.record_write(
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_0000 + write_index * 4,
                Arm7tdmiMemoryAccessWidth::Word,
                0x0200_1000 + write_index * 4,
                0xABCD_0000 + write_index,
            );
        }

        let formatted_history = tracked_work_ram_write_history.format_for_watched_stack_addresses();

        assert!(formatted_history.contains("0x03007E24: Arm 0x030029A8: store16 0x03007E24 <- 0x00001234"));
        assert!(formatted_history.contains("0x03007E42: Arm 0x030029A8: store16 0x03007E42 <- 0x00005678"));
    }

    #[test]
    fn watched_stack_lookup_falls_back_after_tracked_history_eviction() {
        let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_29A8,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E2C,
            0x0000_0000,
        );
        for write_index in 0..ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u32 {
            tracked_work_ram_write_history.record_write(
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_0000 + write_index * 4,
                Arm7tdmiMemoryAccessWidth::Word,
                0x0200_1000 + write_index * 4,
                0xABCD_0000 + write_index,
            );
        }

        let latest_write = tracked_work_ram_write_history
            .latest_write_for_canonical_address(0x0300_7E2C)
            .unwrap();

        assert_eq!(latest_write.instruction_address, 0x0300_29A8);
        assert_eq!(latest_write.bus_address, 0x0300_7E2C);
        assert_eq!(latest_write.value, 0x0000_0000);
    }

    #[test]
    fn deeper_watched_stack_addresses_survive_tracked_history_eviction() {
        let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Thumb,
            0x0801_6FCA,
            Arm7tdmiMemoryAccessWidth::Word,
            0x0300_7E30,
            0x0000_0000,
        );
        for write_index in 0..ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT as u32 {
            tracked_work_ram_write_history.record_write(
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0200_0000 + write_index * 4,
                Arm7tdmiMemoryAccessWidth::Word,
                0x0200_1000 + write_index * 4,
                0xABCD_0000 + write_index,
            );
        }

        let latest_write = tracked_work_ram_write_history
            .latest_write_for_canonical_address(0x0300_7E30)
            .unwrap();

        assert_eq!(latest_write.instruction_address, 0x0801_6FCA);
        assert_eq!(latest_write.bus_address, 0x0300_7E30);
        assert_eq!(latest_write.value, 0x0000_0000);
    }

    #[test]
    fn watched_stack_latest_writes_are_grouped_by_producer_instruction() {
        let mut tracked_work_ram_write_history = GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new();

        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_0BBC,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E6A,
            0x0000_0000,
        );
        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_0BBC,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E6E,
            0x0000_002E,
        );
        tracked_work_ram_write_history.record_write(
            emulation_arm_core::ArmExecutionMode::Arm,
            0x0300_2570,
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0300_7E64,
            0x0000_7E70,
        );

        let grouped_writes = tracked_work_ram_write_history.watched_stack_latest_writes_grouped_by_instruction();

        assert_eq!(grouped_writes.len(), 2);
        assert_eq!(grouped_writes[0].0.instruction_address, 0x0300_2570);
        assert_eq!(grouped_writes[0].1, vec![0x0300_7E64]);
        assert_eq!(grouped_writes[1].0.instruction_address, 0x0300_0BBC);
        assert_eq!(grouped_writes[1].1, vec![0x0300_7E6A, 0x0300_7E6E]);
    }

    #[test]
    fn register_snapshot_reports_missing_saved_program_status_registers_as_unavailable() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();

        let formatted_register_snapshot = super::format_arm7tdmi_register_snapshot(&register_file);

        assert!(formatted_register_snapshot.contains("r15=0x08000008"));
        assert!(formatted_register_snapshot.contains("cpsr=0x0000001F"));
        assert!(formatted_register_snapshot.contains("spsr=unavailable"));
    }

    #[test]
    fn register_snapshot_reports_saved_program_status_registers_when_the_current_mode_has_one() {
        let mut register_file = ArmRegisterFile::default();
        let mut irq_program_status_register = ArmProgramStatusRegister::from_bits(0);
        irq_program_status_register.set_privilege_mode(emulation_arm_core::ArmPrivilegeMode::Irq);
        register_file.apply_cpsr(irq_program_status_register).unwrap();
        register_file
            .set_saved_program_status_register(ArmProgramStatusRegister::from_bits(0xA000_001F))
            .unwrap();

        let formatted_register_snapshot = super::format_arm7tdmi_register_snapshot(&register_file);

        assert!(formatted_register_snapshot.contains("cpsr=0x00000012"));
        assert!(formatted_register_snapshot.contains("spsr=0xA000001F"));
    }
}
