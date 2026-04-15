use std::collections::{BTreeMap, VecDeque};

use emulation_arm_arm7tdmi::{
    Arm7tdmiArmBlockDataTransferOpcode, Arm7tdmiArmHalfwordSignedDataTransferOffset, Arm7tdmiArmHalfwordSignedDataTransferOpcode,
    Arm7tdmiArmSingleDataTransferOffset, Arm7tdmiArmSingleDataTransferOpcode, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferOpcode,
    Arm7tdmiThumbLoadStoreOpcode, Arm7tdmiThumbLoadStoreOperation, decode_arm7tdmi_arm_block_data_transfer_opcode,
    decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode, decode_arm7tdmi_arm_single_data_transfer_opcode,
    decode_arm7tdmi_thumb_block_data_transfer_opcode, decode_arm7tdmi_thumb_load_store_opcode,
};
use emulation_arm_core::{
    ARM_GENERAL_REGISTER_COUNT, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmRegisterFile,
};
use emulation_arm_interpreter::{
    ArmShiftAmount, ArmShiftType, ArmShiftedRegisterOperandSpec, ThumbAddSubtractSecondOperand, ThumbAddressOperationOpcode, ThumbDataProcessingOpcode,
    ThumbImmediateDataProcessingOperation, decode_thumb_address_operation_opcode, decode_thumb_data_processing_opcode,
};
use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_io::{
    GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_HALTCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET,
    GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_REGISTER_VCOUNT_OFFSET,
    GBA_IO_REGISTER_WAITCNT_OFFSET,
};

mod general_register_history;
mod work_ram_history;

use self::general_register_history::{
    GbaMachineArm7tdmiRecentGeneralRegisterWrite, GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory, GbaMachineArm7tdmiTrackedGeneralRegisterWrite,
    GbaMachineArm7tdmiTrackedGeneralRegisterWriteHistory, GbaMachineArm7tdmiTrackedStackPointerBankSwap,
};
pub(crate) use self::work_ram_history::GbaMachineArm7tdmiMachineWorkRamWriteContext;
use self::work_ram_history::{
    GbaMachineArm7tdmiDmaWorkRamWriteContext, GbaMachineArm7tdmiRecentWorkRamWrite, GbaMachineArm7tdmiRecentWorkRamWriteHistory,
    GbaMachineArm7tdmiRetainedWorkRamSourceRegionWriteHistory, GbaMachineArm7tdmiTrackedWorkRamWriteHistory,
    GbaMachineArm7tdmiTrackedWorkRamWriteRetentionWindow, GbaMachineArm7tdmiWorkRamRegion,
};

use super::GbaMachine;
use crate::{
    GbaMachineRecentHleSoftwareInterruptEntry, GbaMachineRecentHleSoftwareInterruptState, gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt,
};

const ARM7TDMI_RECENT_CONTROL_TRANSFER_HISTORY_LIMIT: usize = 8;
const ARM7TDMI_RECENT_CONTROL_TRANSFER_TARGET_WINDOW_LIMIT: usize = ARM7TDMI_RECENT_CONTROL_TRANSFER_HISTORY_LIMIT;
const ARM7TDMI_RECENT_CONTROL_TRANSFER_TARGET_WINDOW_SLOT_COUNT: usize = 5;
const ARM7TDMI_RECENT_HLE_SOFTWARE_INTERRUPT_HISTORY_LIMIT: usize = 8;
const ARM7TDMI_RECENT_DATA_LOAD_HISTORY_LIMIT: usize = 16;
const ARM7TDMI_RECENT_DATA_STORE_HISTORY_LIMIT: usize = 16;
const ARM7TDMI_TRACKED_DATA_LOAD_HISTORY_LIMIT: usize = 16384;
const ARM7TDMI_SHARED_CALLBACK_SURFACE_TRACKED_DATA_LOAD_HISTORY_LIMIT: usize = 256;
const ARM7TDMI_RECENT_GENERAL_REGISTER_WRITE_HISTORY_LIMIT: usize = 24;
const ARM7TDMI_TRACKED_GENERAL_REGISTER_WRITE_HISTORY_LIMIT: usize = 16384;
const ARM7TDMI_REGISTER_VALUE_SOURCE_CHAIN_LIMIT: usize = 5;
const ARM7TDMI_MISALIGNED_STACK_BASE_REGISTER_WRITE_HISTORY_LIMIT: usize = 32;
const ARM7TDMI_STACK_BASE_ALIGNMENT_TRANSITION_HISTORY_LIMIT: usize = 32;
const ARM7TDMI_RECENT_PROGRAM_STATUS_REGISTER_HISTORY_LIMIT: usize = 8;
const ARM7TDMI_RECENT_WORK_RAM_WRITE_HISTORY_LIMIT: usize = 16;
const ARM7TDMI_RETAINED_STACK_BASE_SOURCE_REGION_WRITE_HISTORY_LIMIT: usize = 32;
const ARM7TDMI_TRACKED_WORK_RAM_WRITE_HISTORY_LIMIT: usize = 4096;
const ARM7TDMI_SHARED_CALLBACK_SURFACE_TRACKED_WRITE_HISTORY_LIMIT: usize = 256;
const ARM7TDMI_RETAINED_SOURCE_REGION_WRITE_HISTORY_LIMIT: usize = 4;
const ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT: usize = 5;
const ARM7TDMI_SURROUNDING_WORD_WINDOW_SLOT_COUNT: usize = 9;
const ARM7TDMI_CURRENT_STACK_HALFWORD_WINDOW_WORD_SLOT_COUNT: usize = 11;
const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_EWRAM_END_ADDRESS: u32 = 0x02FF_FFFF;
const GBA_EWRAM_BYTE_COUNT: u32 = 0x0004_0000;
const GBA_IWRAM_START_ADDRESS: u32 = 0x0300_0000;
const GBA_IWRAM_END_ADDRESS: u32 = 0x03FF_FFFF;
const GBA_IWRAM_BYTE_COUNT: u32 = 0x0000_8000;
const GBA_GAME_PAK_ROM_START_ADDRESS: u32 = 0x0800_0000;
const GBA_GAME_PAK_ROM_END_ADDRESS: u32 = 0x0E00_0000;
const THUMB_PROGRAM_COUNTER_RELATIVE_BASE_MASK: u32 = 0xFFFF_FFFC;
const ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES: [u32; 6] = [
    0x0300_0C28,
    0x0300_0C6C,
    0x0300_0C70,
    0x0300_0C74,
    0x0300_0C78,
    0x0300_0C7C,
];

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiExecutionDiagnostics {
    enabled: bool,
    shared_callback_surface_tracking_enabled: bool,
    recent_control_transfer_history: GbaMachineArm7tdmiRecentControlTransferHistory,
    recent_data_load_history: GbaMachineArm7tdmiRecentDataLoadHistory,
    recent_data_store_history: GbaMachineArm7tdmiRecentDataStoreHistory,
    tracked_data_load_history: GbaMachineArm7tdmiTrackedDataLoadHistory,
    tracked_shared_callback_surface_data_load_history: GbaMachineArm7tdmiTrackedDataLoadHistory,
    recent_general_register_write_history: GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory,
    tracked_general_register_write_history: GbaMachineArm7tdmiTrackedGeneralRegisterWriteHistory,
    recent_hle_software_interrupt_history: GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory,
    recent_program_status_register_history: GbaMachineArm7tdmiRecentProgramStatusRegisterHistory,
    recent_work_ram_write_history: GbaMachineArm7tdmiRecentWorkRamWriteHistory,
    tracked_work_ram_write_history: GbaMachineArm7tdmiTrackedWorkRamWriteHistory,
    tracked_shared_callback_surface_work_ram_write_history: GbaMachineArm7tdmiTrackedWorkRamWriteHistory,
    retained_stack_base_source_region_write_history: GbaMachineArm7tdmiRetainedWorkRamSourceRegionWriteHistory,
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
            enabled: true,
            shared_callback_surface_tracking_enabled: false,
            recent_control_transfer_history: GbaMachineArm7tdmiRecentControlTransferHistory::new(),
            recent_data_load_history: GbaMachineArm7tdmiRecentDataLoadHistory::new(),
            recent_data_store_history: GbaMachineArm7tdmiRecentDataStoreHistory::new(),
            tracked_data_load_history: GbaMachineArm7tdmiTrackedDataLoadHistory::new(),
            tracked_shared_callback_surface_data_load_history: GbaMachineArm7tdmiTrackedDataLoadHistory::new_with_limit(
                ARM7TDMI_SHARED_CALLBACK_SURFACE_TRACKED_DATA_LOAD_HISTORY_LIMIT,
            ),
            recent_general_register_write_history: GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory::new(),
            tracked_general_register_write_history: GbaMachineArm7tdmiTrackedGeneralRegisterWriteHistory::new(),
            recent_hle_software_interrupt_history: GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory::new(),
            recent_program_status_register_history: GbaMachineArm7tdmiRecentProgramStatusRegisterHistory::new(),
            recent_work_ram_write_history: GbaMachineArm7tdmiRecentWorkRamWriteHistory::new(),
            tracked_work_ram_write_history: GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new(),
            tracked_shared_callback_surface_work_ram_write_history: GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new_with_limit(
                ARM7TDMI_SHARED_CALLBACK_SURFACE_TRACKED_WRITE_HISTORY_LIMIT,
            ),
            retained_stack_base_source_region_write_history: GbaMachineArm7tdmiRetainedWorkRamSourceRegionWriteHistory::new(),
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
        self.recent_data_store_history.clear();
        self.tracked_data_load_history.clear();
        self.tracked_shared_callback_surface_data_load_history.clear();
        self.recent_general_register_write_history.clear();
        self.tracked_general_register_write_history.clear();
        self.recent_hle_software_interrupt_history.clear();
        self.recent_program_status_register_history.clear();
        self.recent_work_ram_write_history.clear();
        self.tracked_work_ram_write_history.clear();
        self.tracked_shared_callback_surface_work_ram_write_history
            .clear();
        self.retained_stack_base_source_region_write_history.clear();
        self.shared_callback_surface_tracking_enabled = false;
        self.latest_general_register_value_sources = [None; ARM_GENERAL_REGISTER_COUNT];
        self.active_hle_software_interrupt = None;
        self.current_instruction_sequence_number = None;
        self.current_instruction_general_register_values = None;
        self.current_instruction_general_register_value_sources = None;
        self.next_instruction_sequence_number = 0;
    }

    pub(crate) const fn enabled(&self) -> bool {
        self.enabled
    }

    pub(crate) const fn shared_callback_surface_tracking_enabled(&self) -> bool {
        self.shared_callback_surface_tracking_enabled
    }

    pub(crate) fn set_enabled(
        &mut self,
        enabled: bool,
    ) {
        if self.enabled == enabled {
            return;
        }

        self.enabled = enabled;
        self.clear();
    }

    #[cfg(test)]
    pub(crate) fn format_recent_work_ram_writes_for_error(&self) -> String {
        self.recent_work_ram_write_history.format_for_error()
    }

    pub(crate) fn begin_instruction(
        &mut self,
        current_instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
    ) -> u64 {
        if !self.enabled {
            return 0;
        }

        let instruction_sequence_number = self.reserve_execution_sequence_number();
        self.current_instruction_sequence_number = Some(instruction_sequence_number);
        self.current_instruction_general_register_values = Some(*current_instruction_general_register_values);
        self.current_instruction_general_register_value_sources = Some(self.latest_general_register_value_sources);
        instruction_sequence_number
    }

    pub(crate) fn finish_instruction(&mut self) {
        if !self.enabled {
            return;
        }

        self.current_instruction_sequence_number = None;
        self.current_instruction_general_register_values = None;
        self.current_instruction_general_register_value_sources = None;
    }

    fn reserve_execution_sequence_number(&mut self) -> u64 {
        let sequence_number = self.next_instruction_sequence_number;
        self.next_instruction_sequence_number = self.next_instruction_sequence_number.saturating_add(1);
        sequence_number
    }

    pub(crate) fn memory_view(&mut self) -> GbaMachineArm7tdmiMemoryDiagnosticsView<'_> {
        GbaMachineArm7tdmiMemoryDiagnosticsView {
            enabled: self.enabled,
            instruction_sequence_number: self.current_instruction_sequence_number,
            instruction_general_register_values: self.current_instruction_general_register_values,
            instruction_general_register_value_sources: self.current_instruction_general_register_value_sources,
            shared_callback_surface_tracking_enabled: &mut self.shared_callback_surface_tracking_enabled,
            recent_data_load_history: &mut self.recent_data_load_history,
            recent_data_store_history: &mut self.recent_data_store_history,
            tracked_data_load_history: &mut self.tracked_data_load_history,
            tracked_shared_callback_surface_data_load_history: &mut self.tracked_shared_callback_surface_data_load_history,
            recent_work_ram_write_history: &mut self.recent_work_ram_write_history,
            tracked_work_ram_write_history: &mut self.tracked_work_ram_write_history,
            tracked_shared_callback_surface_work_ram_write_history: &mut self.tracked_shared_callback_surface_work_ram_write_history,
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
        if !self.enabled {
            return;
        }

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
        if !self.enabled {
            return;
        }

        self.recent_hle_software_interrupt_history
            .record_software_interrupt(execution_mode, instruction_address, software_interrupt);
    }

    pub(crate) fn begin_hle_software_interrupt(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) {
        if !self.enabled {
            return;
        }

        self.active_hle_software_interrupt = Some((execution_mode, instruction_address, software_interrupt));
    }

    pub(crate) fn clear_active_hle_software_interrupt(&mut self) {
        if !self.enabled {
            return;
        }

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
        if !self.enabled {
            return;
        }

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
        if !self.enabled {
            return;
        }

        let instruction_general_register_values = self
            .current_instruction_general_register_values
            .unwrap_or(*previous_general_register_values);
        let instruction_general_register_value_sources = self
            .current_instruction_general_register_value_sources
            .unwrap_or(self.latest_general_register_value_sources);
        let program_status_register_change = self
            .recent_program_status_register_history
            .latest_change_for_instruction(execution_mode, instruction_address, opcode_bits);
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
        self.tracked_general_register_write_history
            .record_register_changes(
                instruction_sequence_number,
                execution_mode,
                instruction_address,
                opcode_bits,
                software_interrupt,
                program_status_register_change,
                &instruction_general_register_values,
                &instruction_general_register_value_sources,
                previous_general_register_values,
                current_general_register_values,
            );
        self.retain_misaligned_stack_base_source_region_writes(
            instruction_sequence_number,
            execution_mode,
            opcode_bits,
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

    fn retain_misaligned_stack_base_source_region_writes(
        &mut self,
        instruction_sequence_number: u64,
        execution_mode: ArmExecutionMode,
        opcode_bits: u32,
        previous_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        current_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
    ) {
        let tracked_loads = self
            .tracked_data_load_history
            .loads_for_instruction_sequence_number(instruction_sequence_number);
        if tracked_loads.is_empty() {
            return;
        }

        for register_index in [11usize, 13usize] {
            let previous_value = previous_general_register_values[register_index];
            let current_value = current_general_register_values[register_index];
            if previous_value == current_value || current_value & 0b11 == 0 {
                continue;
            }

            let Some(source_load) = tracked_loads.iter().copied().find(|tracked_load| {
                tracked_load.value == current_value
                    && tracked_data_load_destination_register_index_from_opcode_bits(execution_mode, opcode_bits, tracked_load.instruction_load_index)
                        == Some(register_index)
            }) else {
                continue;
            };

            let aligned_source_address = source_load.access_width.aligned_address(source_load.address);
            let Some((_, first_canonical_address)) = canonical_work_ram_address(aligned_source_address) else {
                continue;
            };
            let byte_count = source_load.access_width.byte_count();
            let writes_before_load = self
                .tracked_work_ram_write_history
                .latest_writes_touching_canonical_address_range_before_instruction_sequence_number(
                    first_canonical_address,
                    byte_count,
                    source_load.instruction_sequence_number,
                    ARM7TDMI_RETAINED_SOURCE_REGION_WRITE_HISTORY_LIMIT,
                )
                .into_iter()
                .copied()
                .collect::<Vec<_>>();
            self.retained_stack_base_source_region_write_history
                .retain_writes_before_load(source_load.instruction_sequence_number, first_canonical_address, byte_count, writes_before_load);
        }
    }

    pub(crate) fn record_active_hle_work_ram_write(
        &mut self,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
    ) {
        if !self.enabled {
            return;
        }

        let Some((execution_mode, instruction_address, software_interrupt)) = self.active_hle_software_interrupt else {
            return;
        };

        self.recent_work_ram_write_history
            .record_hle_write(execution_mode, instruction_address, software_interrupt, access_width, address, value);
        self.tracked_work_ram_write_history
            .record_hle_write(execution_mode, instruction_address, software_interrupt, access_width, address, value);
        if work_ram_access_touches_canonical_addresses(access_width, address, &ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES) {
            self.enable_shared_callback_surface_tracking_for_address(instruction_address);
            if self.shared_callback_surface_tracking_enabled {
                self.tracked_shared_callback_surface_work_ram_write_history
                    .record_hle_write(execution_mode, instruction_address, software_interrupt, access_width, address, value);
            }
        }
    }

    pub(crate) fn record_dma_work_ram_write(
        &mut self,
        channel_id: GbaDmaChannelId,
        source_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
        remaining_transfer_unit_count: u32,
    ) {
        if !self.enabled {
            return;
        }

        let instruction_sequence_number = self.reserve_execution_sequence_number();
        self.recent_work_ram_write_history.record_dma_write(
            instruction_sequence_number,
            channel_id,
            source_address,
            access_width,
            address,
            value,
            remaining_transfer_unit_count,
        );
        self.tracked_work_ram_write_history.record_dma_write(
            instruction_sequence_number,
            channel_id,
            source_address,
            access_width,
            address,
            value,
            remaining_transfer_unit_count,
        );
        if work_ram_access_touches_canonical_addresses(access_width, address, &ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES) {
            self.enable_shared_callback_surface_tracking_for_address(source_address);
            if self.shared_callback_surface_tracking_enabled {
                self.tracked_shared_callback_surface_work_ram_write_history
                    .record_dma_write(
                        instruction_sequence_number,
                        channel_id,
                        source_address,
                        access_width,
                        address,
                        value,
                        remaining_transfer_unit_count,
                    );
            }
        }
    }

    pub(crate) fn record_machine_work_ram_write(
        &mut self,
        machine_write_context: GbaMachineArm7tdmiMachineWorkRamWriteContext,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
    ) {
        if !self.enabled {
            return;
        }

        self.recent_work_ram_write_history
            .record_machine_write(machine_write_context, access_width, address, value);
        self.tracked_work_ram_write_history
            .record_machine_write(machine_write_context, access_width, address, value);
        if self.shared_callback_surface_tracking_enabled
            && work_ram_access_touches_canonical_addresses(access_width, address, &ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES)
        {
            self.tracked_shared_callback_surface_work_ram_write_history
                .record_machine_write(machine_write_context, access_width, address, value);
        }
    }

    pub(crate) fn recent_hle_software_interrupt_state(&self) -> GbaMachineRecentHleSoftwareInterruptState {
        if !self.enabled {
            return GbaMachineRecentHleSoftwareInterruptState::default();
        }

        self.recent_hle_software_interrupt_history.snapshot_state()
    }

    fn enable_shared_callback_surface_tracking_for_address(
        &mut self,
        address: u32,
    ) {
        if gba_address_is_in_game_pak_rom_region(address) {
            self.shared_callback_surface_tracking_enabled = true;
        }
    }
}

pub(crate) struct GbaMachineArm7tdmiMemoryDiagnosticsView<'diagnostics> {
    enabled: bool,
    instruction_sequence_number: Option<u64>,
    instruction_general_register_values: Option<[u32; ARM_GENERAL_REGISTER_COUNT]>,
    instruction_general_register_value_sources: Option<[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT]>,
    shared_callback_surface_tracking_enabled: &'diagnostics mut bool,
    recent_data_load_history: &'diagnostics mut GbaMachineArm7tdmiRecentDataLoadHistory,
    recent_data_store_history: &'diagnostics mut GbaMachineArm7tdmiRecentDataStoreHistory,
    tracked_data_load_history: &'diagnostics mut GbaMachineArm7tdmiTrackedDataLoadHistory,
    tracked_shared_callback_surface_data_load_history: &'diagnostics mut GbaMachineArm7tdmiTrackedDataLoadHistory,
    recent_work_ram_write_history: &'diagnostics mut GbaMachineArm7tdmiRecentWorkRamWriteHistory,
    tracked_work_ram_write_history: &'diagnostics mut GbaMachineArm7tdmiTrackedWorkRamWriteHistory,
    tracked_shared_callback_surface_work_ram_write_history: &'diagnostics mut GbaMachineArm7tdmiTrackedWorkRamWriteHistory,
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
        if !self.enabled {
            return;
        }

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
        if work_ram_access_touches_canonical_addresses(access_width, address, &ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES) {
            self.enable_shared_callback_surface_tracking_for_address(instruction_address);
            if self.shared_callback_surface_tracking_enabled() {
                self.tracked_shared_callback_surface_data_load_history
                    .record_load(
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
        }
    }

    pub(crate) fn record_work_ram_write(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
    ) {
        if !self.enabled {
            return;
        }

        let touches_shared_callback_surface =
            work_ram_access_touches_canonical_addresses(access_width, address, &ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES);
        if touches_shared_callback_surface {
            self.enable_shared_callback_surface_tracking_for_address(instruction_address);
        }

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
                if touches_shared_callback_surface && self.shared_callback_surface_tracking_enabled() {
                    self.tracked_shared_callback_surface_work_ram_write_history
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
            }
            _ => {
                self.recent_work_ram_write_history
                    .record_write(execution_mode, instruction_address, access_width, address, value);
                self.tracked_work_ram_write_history
                    .record_write(execution_mode, instruction_address, access_width, address, value);
                if touches_shared_callback_surface && self.shared_callback_surface_tracking_enabled() {
                    self.tracked_shared_callback_surface_work_ram_write_history
                        .record_write(execution_mode, instruction_address, access_width, address, value);
                }
            }
        }
    }

    pub(crate) fn record_data_store(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
    ) {
        if !self.enabled {
            return;
        }

        self.recent_data_store_history
            .record_store(execution_mode, instruction_address, access_width, address, value);
    }

    fn enable_shared_callback_surface_tracking_for_address(
        &mut self,
        address: u32,
    ) {
        if gba_address_is_in_game_pak_rom_region(address) {
            *self.shared_callback_surface_tracking_enabled = true;
        }
    }

    fn shared_callback_surface_tracking_enabled(&self) -> bool {
        *self.shared_callback_surface_tracking_enabled
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiRecentDataStore {
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    address: u32,
    value: u32,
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

    fn snapshot_state(&self) -> GbaMachineRecentHleSoftwareInterruptState {
        GbaMachineRecentHleSoftwareInterruptState::new(
            self.entries
                .iter()
                .map(|software_interrupt| {
                    GbaMachineRecentHleSoftwareInterruptEntry::new(
                        software_interrupt.execution_mode,
                        software_interrupt.instruction_address,
                        software_interrupt.repeat_count,
                        format_hle_software_interrupt_summary(software_interrupt.software_interrupt),
                    )
                })
                .collect(),
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiRecentProgramStatusRegisterChange {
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

    fn latest_change_for_instruction(
        &self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        opcode_bits: u32,
    ) -> Option<GbaMachineArm7tdmiRecentProgramStatusRegisterChange> {
        self.entries
            .iter()
            .rev()
            .copied()
            .find(|status_register_change| {
                status_register_change.execution_mode == execution_mode
                    && status_register_change.instruction_address == instruction_address
                    && status_register_change.opcode_bits == opcode_bits
            })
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
pub(crate) struct GbaMachineArm7tdmiRecentDataStoreHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentDataStore>,
}

impl GbaMachineArm7tdmiRecentDataStoreHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_RECENT_DATA_STORE_HISTORY_LIMIT),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    fn record_store(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
    ) {
        if self.entries.len() == ARM7TDMI_RECENT_DATA_STORE_HISTORY_LIMIT {
            self.entries.pop_front();
        }

        self.entries.push_back(GbaMachineArm7tdmiRecentDataStore {
            execution_mode,
            instruction_address,
            access_width,
            address,
            value,
        });
    }

    fn format_for_error(&self) -> String {
        if self.entries.is_empty() {
            return "recent data stores: none".to_owned();
        }

        let mut formatted_history = String::from("recent data stores:");
        for data_store in &self.entries {
            formatted_history.push_str(&format!("\n  {}", format_recent_data_store(data_store)));
        }

        formatted_history
    }
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiTrackedDataLoadHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentDataLoad>,
    latest_loads_by_instruction: BTreeMap<(u8, u32), GbaMachineArm7tdmiRecentDataLoad>,
    max_entry_count: usize,
}

impl GbaMachineArm7tdmiTrackedDataLoadHistory {
    pub(crate) fn new() -> Self {
        Self::new_with_limit(ARM7TDMI_TRACKED_DATA_LOAD_HISTORY_LIMIT)
    }

    pub(crate) fn new_with_limit(max_entry_count: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(max_entry_count),
            latest_loads_by_instruction: BTreeMap::new(),
            max_entry_count,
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
    ) -> GbaMachineArm7tdmiRecentDataLoad {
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

        if self.entries.len() == self.max_entry_count {
            self.entries.pop_front();
        }

        self.latest_loads_by_instruction
            .insert(tracked_data_load_instruction_key(execution_mode, instruction_address), recorded_load);
        self.entries.push_back(recorded_load);
        recorded_load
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

    fn latest_load_for_canonical_address(
        &self,
        canonical_address: u32,
    ) -> Option<&GbaMachineArm7tdmiRecentDataLoad> {
        self.entries
            .iter()
            .rev()
            .find(|entry| data_load_touches_canonical_address(entry, canonical_address))
    }

    fn latest_loads_for_canonical_addresses(
        &self,
        canonical_addresses: &[u32],
    ) -> Vec<(u32, GbaMachineArm7tdmiRecentDataLoad)> {
        canonical_addresses
            .iter()
            .filter_map(|canonical_address| {
                self.latest_load_for_canonical_address(*canonical_address)
                    .copied()
                    .map(|tracked_load| (*canonical_address, tracked_load))
            })
            .collect()
    }

    fn latest_loads_grouped_by_instruction_for_canonical_addresses(
        &self,
        canonical_addresses: &[u32],
    ) -> Vec<(GbaMachineArm7tdmiRecentDataLoad, Vec<u32>)> {
        let mut grouped_loads: Vec<(GbaMachineArm7tdmiRecentDataLoad, Vec<u32>)> = Vec::new();

        for (canonical_address, tracked_load) in self.latest_loads_for_canonical_addresses(canonical_addresses) {
            if let Some((_, grouped_addresses)) = grouped_loads
                .iter_mut()
                .find(|(grouped_load, _)| same_data_load_consumer_context(grouped_load, &tracked_load))
            {
                grouped_addresses.push(canonical_address);
            } else {
                grouped_loads.push((tracked_load, vec![canonical_address]));
            }
        }

        grouped_loads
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

fn data_load_touches_canonical_address(
    tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
    canonical_address: u32,
) -> bool {
    let Some((_, load_canonical_address)) = canonical_work_ram_address(tracked_load.address) else {
        return false;
    };
    let first_canonical_address = tracked_load
        .access_width
        .aligned_address(load_canonical_address);
    let last_canonical_address = first_canonical_address.saturating_add(tracked_load.access_width.byte_count().saturating_sub(1));

    first_canonical_address <= canonical_address && canonical_address <= last_canonical_address
}

fn same_data_load_consumer_context(
    left_load: &GbaMachineArm7tdmiRecentDataLoad,
    right_load: &GbaMachineArm7tdmiRecentDataLoad,
) -> bool {
    left_load.instruction_sequence_number == right_load.instruction_sequence_number
        && left_load.execution_mode == right_load.execution_mode
        && left_load.instruction_address == right_load.instruction_address
}

impl GbaMachine {
    pub(super) fn decorate_arm7tdmi_execution_error(
        &self,
        error_message: &str,
    ) -> String {
        [
            error_message.to_owned(),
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
                .recent_data_store_history
                .format_for_error(),
            self.arm7tdmi_execution_diagnostics
                .recent_general_register_write_history
                .format_for_error(),
            self.format_arm7tdmi_current_stack_base_register_value_sources(),
            self.format_arm7tdmi_recent_misaligned_stack_base_register_writes(),
            self.arm7tdmi_execution_diagnostics
                .recent_work_ram_write_history
                .format_for_error(),
            self.arm7tdmi_execution_diagnostics
                .tracked_work_ram_write_history
                .format_for_recent_control_transfer_addresses(
                    &self
                        .arm7tdmi_execution_diagnostics
                        .recent_control_transfer_history,
                ),
            self.format_arm7tdmi_current_stack_window_work_ram_writes(),
            self.format_arm7tdmi_current_stack_window_producer_instruction_windows(),
            self.format_arm7tdmi_current_stack_window_producer_write_provenances(),
            self.format_arm7tdmi_current_stack_window_producer_source_loads(),
            self.format_arm7tdmi_shared_callback_surface_work_ram_writes(),
            self.format_arm7tdmi_shared_callback_surface_data_loads(),
            self.format_arm7tdmi_shared_callback_surface_consumer_instruction_windows(),
            self.format_arm7tdmi_shared_callback_surface_consumer_load_provenances(),
            self.format_arm7tdmi_shared_callback_surface_consumer_source_writes(),
            self.format_arm7tdmi_shared_callback_surface_producer_instruction_windows(),
            self.format_arm7tdmi_shared_callback_surface_producer_write_provenances(),
            self.format_arm7tdmi_shared_callback_surface_producer_source_loads(),
            self.arm7tdmi_execution_diagnostics
                .recent_hle_software_interrupt_history
                .format_for_error(),
            self.arm7tdmi_execution_diagnostics
                .recent_control_transfer_history
                .format_for_error(),
            self.format_arm7tdmi_recent_control_transfer_target_windows(),
        ]
        .join("\n")
    }
}

fn format_optional_program_status_register_bits(program_status_register_bits: Option<u32>) -> String {
    match program_status_register_bits {
        Some(program_status_register_bits) => format!("0x{program_status_register_bits:08X}"),
        None => "unavailable".to_owned(),
    }
}

fn format_work_ram_endpoint_address(bus_address: u32) -> String {
    if let Some(io_register_address) = format_io_register_address(bus_address) {
        return io_register_address;
    }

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

fn format_recent_data_store(data_store: &GbaMachineArm7tdmiRecentDataStore) -> String {
    let width_label = match data_store.access_width {
        Arm7tdmiMemoryAccessWidth::Byte => "store8",
        Arm7tdmiMemoryAccessWidth::Halfword => "store16",
        Arm7tdmiMemoryAccessWidth::Word => "store32",
    };

    format!(
        "{:?} 0x{:08X}: {width_label} {} <- 0x{:08X}",
        data_store.execution_mode,
        data_store.instruction_address,
        format_work_ram_endpoint_address(data_store.address),
        data_store.value,
    )
}

fn format_io_register_address(bus_address: u32) -> Option<String> {
    let register_offset = (0x0400_0000..0x0401_0000)
        .contains(&bus_address)
        .then(|| (bus_address - 0x0400_0000) as u16)?;
    let register_name = format_io_register_name(register_offset)
        .map(|register_name| format!("({register_name})"))
        .unwrap_or_else(|| format!("(io+0x{register_offset:04X})"));
    Some(format!("0x{bus_address:08X}{register_name}"))
}

fn format_io_register_name(register_offset: u16) -> Option<&'static str> {
    match register_offset {
        GBA_IO_REGISTER_DISPCNT_OFFSET => Some("DISPCNT"),
        GBA_IO_REGISTER_DISPSTAT_OFFSET => Some("DISPSTAT"),
        GBA_IO_REGISTER_VCOUNT_OFFSET => Some("VCOUNT"),
        GBA_IO_REGISTER_KEYINPUT_OFFSET => Some("KEYINPUT"),
        GBA_IO_REGISTER_KEYCNT_OFFSET => Some("KEYCNT"),
        GBA_IO_REGISTER_IE_OFFSET => Some("IE"),
        GBA_IO_REGISTER_IF_OFFSET => Some("IF"),
        GBA_IO_REGISTER_WAITCNT_OFFSET => Some("WAITCNT"),
        GBA_IO_REGISTER_IME_OFFSET => Some("IME"),
        GBA_IO_REGISTER_POSTFLG_OFFSET => Some("POSTFLG"),
        GBA_IO_REGISTER_HALTCNT_OFFSET => Some("HALTCNT"),
        _ => None,
    }
}

fn format_arm7tdmi_data_load_alignment_detail(tracked_load: &GbaMachineArm7tdmiRecentDataLoad) -> Option<String> {
    let aligned_source_address = tracked_load.access_width.aligned_address(tracked_load.address);
    if aligned_source_address == tracked_load.address {
        return None;
    }

    let width_label = match tracked_load.access_width {
        Arm7tdmiMemoryAccessWidth::Byte => "load8",
        Arm7tdmiMemoryAccessWidth::Halfword => "load16",
        Arm7tdmiMemoryAccessWidth::Word => "load32",
    };
    let rotation_bits = tracked_load
        .access_width
        .load_rotation_bits(tracked_load.address);
    let raw_loaded_value = tracked_load.value.rotate_left(rotation_bits);

    Some(format!(
        "alignment detail: unaligned {width_label} at 0x{:08X} used aligned source 0x{aligned_source_address:08X}, raw 0x{raw_loaded_value:08X}, rotate-right {rotation_bits} -> 0x{:08X}",
        tracked_load.address, tracked_load.value,
    ))
}

fn format_work_ram_address_list(canonical_addresses: &[u32]) -> String {
    canonical_addresses
        .iter()
        .map(|canonical_address| format!("0x{canonical_address:08X}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn surrounding_word_window_addresses(
    center_address: u32,
    slot_count: usize,
) -> Vec<u32> {
    let aligned_center_address = center_address & !0b11;
    let half_window_slot_count = (slot_count / 2) as u32;
    let first_window_address = aligned_center_address.wrapping_sub(half_window_slot_count.wrapping_mul(ArmExecutionMode::Arm.instruction_width_bytes()));

    (0..slot_count as u32)
        .map(|slot_index| first_window_address.wrapping_add(slot_index.wrapping_mul(ArmExecutionMode::Arm.instruction_width_bytes())))
        .collect()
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

impl GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory {
    fn format_for_error(&self) -> String {
        let mut register_writes = self.entries().peekable();
        if register_writes.peek().is_none() {
            return "recent general register writes: none".to_owned();
        }

        let mut formatted_history = String::from("recent general register writes:");
        for register_write in register_writes {
            formatted_history.push_str(&format!("\n  {}", format_recent_general_register_write(register_write)));
        }

        formatted_history
    }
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

fn format_arm7tdmi_stack_pointer_bank_swap_provenance(
    tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite,
    stack_pointer_bank_swap: GbaMachineArm7tdmiTrackedStackPointerBankSwap,
) -> String {
    format!(
        "provenance: banked stack-pointer swap after CPSR privilege mode change {} -> {}; r13 switched 0x{:08X} -> 0x{:08X}",
        format_arm_privilege_mode_label(stack_pointer_bank_swap.previous_privilege_mode),
        format_arm_privilege_mode_label(stack_pointer_bank_swap.current_privilege_mode),
        tracked_write.register_write.previous_value,
        tracked_write.register_write.current_value,
    )
}

fn format_arm_privilege_mode_label(privilege_mode: ArmPrivilegeMode) -> String {
    format!("{privilege_mode:?}(0x{:02X})", privilege_mode.bits())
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
    let instruction_context = format_work_ram_write_context_entry(work_ram_write);

    format!(
        "{}: {width_label} 0x{:08X}{canonical_suffix} <- 0x{:08X}",
        instruction_context, work_ram_write.bus_address, work_ram_write.value,
    )
}

fn format_work_ram_write_context_entry(work_ram_write: &GbaMachineArm7tdmiRecentWorkRamWrite) -> String {
    if let Some(dma_transfer_context) = work_ram_write.dma_transfer_context {
        return format_dma_work_ram_write_context(dma_transfer_context);
    }

    if let Some(machine_write_context) = work_ram_write.machine_write_context {
        return format_machine_work_ram_write_context(machine_write_context);
    }

    format_instruction_context(
        work_ram_write.execution_mode,
        work_ram_write.instruction_address,
        work_ram_write.software_interrupt,
    )
}

fn format_work_ram_write_producer_context(work_ram_write: &GbaMachineArm7tdmiRecentWorkRamWrite) -> String {
    if let Some(machine_write_context) = work_ram_write.machine_write_context {
        return format_machine_work_ram_write_context(machine_write_context);
    }

    format_instruction_context(
        work_ram_write.execution_mode,
        work_ram_write.instruction_address,
        work_ram_write.software_interrupt,
    )
}

fn format_dma_work_ram_write_context(dma_transfer_context: GbaMachineArm7tdmiDmaWorkRamWriteContext) -> String {
    format!("DMA {:?} src 0x{:08X}", dma_transfer_context.channel_id, dma_transfer_context.source_address)
}

fn format_machine_work_ram_write_context(machine_write_context: GbaMachineArm7tdmiMachineWorkRamWriteContext) -> String {
    match machine_write_context {
        GbaMachineArm7tdmiMachineWorkRamWriteContext::NoBiosIrqAcknowledgeFlagsUpdate => "Machine no-BIOS IRQ acknowledge flags update".to_owned(),
        GbaMachineArm7tdmiMachineWorkRamWriteContext::NoBiosIrqScratchWordsClear => "Machine no-BIOS IRQ scratch-word clear".to_owned(),
    }
}

fn format_arm7tdmi_work_ram_retention_note(
    retention_window: GbaMachineArm7tdmiTrackedWorkRamWriteRetentionWindow,
    load_instruction_sequence_number: u64,
) -> String {
    if retention_window.evicted_entry_count == 0 {
        return format!(
            "retention note: tracked work-RAM write history has not evicted any entries before load sequence {load_instruction_sequence_number}, so a missing before-load source is more likely untracked or absent."
        );
    }

    let unsequenced_suffix = if retention_window.unsequenced_retained_write_count == 0 {
        String::new()
    } else {
        format!("; retained unsequenced writes={}", retention_window.unsequenced_retained_write_count)
    };

    match (
        retention_window.oldest_retained_instruction_sequence_number,
        retention_window.newest_retained_instruction_sequence_number,
    ) {
        (Some(oldest_sequence_number), Some(newest_sequence_number)) if oldest_sequence_number > load_instruction_sequence_number => {
            format!(
                "retention note: tracked work-RAM write history evicted {} older entries; the retained sequenced window starts at {} and ends at {} while this load is sequence {}, so any earlier source-region write would already be outside retained history{}.",
                retention_window.evicted_entry_count, oldest_sequence_number, newest_sequence_number, load_instruction_sequence_number, unsequenced_suffix,
            )
        }
        (Some(oldest_sequence_number), Some(newest_sequence_number)) => {
            format!(
                "retention note: tracked work-RAM write history evicted {} older entries; retained sequenced writes span {}..{} and still reach back before load sequence {}, so only writes older than {} could have fallen out of retained history{}.",
                retention_window.evicted_entry_count,
                oldest_sequence_number,
                newest_sequence_number,
                load_instruction_sequence_number,
                oldest_sequence_number,
                unsequenced_suffix,
            )
        }
        _ => format!(
            "retention note: tracked work-RAM write history evicted {} older entries, but none of the retained writes carry instruction sequence numbers for comparison against load sequence {}{}.",
            retention_window.evicted_entry_count, load_instruction_sequence_number, unsequenced_suffix,
        ),
    }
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
        GbaMachineHleSoftwareInterrupt::CustomHalt { .. } => "CustomHalt",
        GbaMachineHleSoftwareInterrupt::CpuFastSet { .. } => "CpuFastSet",
        GbaMachineHleSoftwareInterrupt::CpuSet { .. } => "CpuSet",
        GbaMachineHleSoftwareInterrupt::Div { .. } => "Div",
        GbaMachineHleSoftwareInterrupt::DivArm { .. } => "DivArm",
        GbaMachineHleSoftwareInterrupt::Diff16BitUnFilter { .. } => "Diff16BitUnFilter",
        GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterVram { .. } => "Diff8BitUnFilterVram",
        GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterWram { .. } => "Diff8BitUnFilterWram",
        GbaMachineHleSoftwareInterrupt::GetBiosChecksum => "GetBiosChecksum",
        GbaMachineHleSoftwareInterrupt::Halt => "Halt",
        GbaMachineHleSoftwareInterrupt::HuffUnComp { .. } => "HuffUnComp",
        GbaMachineHleSoftwareInterrupt::IntrWait { .. } => "IntrWait",
        GbaMachineHleSoftwareInterrupt::Lz77UnCompVram { .. } => "Lz77UnCompVram",
        GbaMachineHleSoftwareInterrupt::Lz77UnCompWram { .. } => "Lz77UnCompWram",
        GbaMachineHleSoftwareInterrupt::MidiKey2Freq { .. } => "MidiKey2Freq",
        GbaMachineHleSoftwareInterrupt::MultiBoot => "MultiBoot",
        GbaMachineHleSoftwareInterrupt::MusicPlayerContinue => "MusicPlayerContinue",
        GbaMachineHleSoftwareInterrupt::MusicPlayerFadeOut => "MusicPlayerFadeOut",
        GbaMachineHleSoftwareInterrupt::MusicPlayerOpen => "MusicPlayerOpen",
        GbaMachineHleSoftwareInterrupt::MusicPlayerStart => "MusicPlayerStart",
        GbaMachineHleSoftwareInterrupt::MusicPlayerStop => "MusicPlayerStop",
        GbaMachineHleSoftwareInterrupt::ObjAffineSet { .. } => "ObjAffineSet",
        GbaMachineHleSoftwareInterrupt::RegisterRamReset { .. } => "RegisterRamReset",
        GbaMachineHleSoftwareInterrupt::SoundChannelClear => "SoundChannelClear",
        GbaMachineHleSoftwareInterrupt::SoundBias { .. } => "SoundBias",
        GbaMachineHleSoftwareInterrupt::SoundDriverGetJumpList { .. } => "SoundDriverGetJumpList",
        GbaMachineHleSoftwareInterrupt::SoundDriverInit => "SoundDriverInit",
        GbaMachineHleSoftwareInterrupt::SoundDriverMain => "SoundDriverMain",
        GbaMachineHleSoftwareInterrupt::SoundDriverMode => "SoundDriverMode",
        GbaMachineHleSoftwareInterrupt::SoundDriverVsync => "SoundDriverVsync",
        GbaMachineHleSoftwareInterrupt::SoundDriverVsyncOff => "SoundDriverVsyncOff",
        GbaMachineHleSoftwareInterrupt::SoundDriverVsyncOn => "SoundDriverVsyncOn",
        GbaMachineHleSoftwareInterrupt::RlUnCompVram { .. } => "RlUnCompVram",
        GbaMachineHleSoftwareInterrupt::RlUnCompWram { .. } => "RlUnCompWram",
        GbaMachineHleSoftwareInterrupt::SoftReset => "SoftReset",
        GbaMachineHleSoftwareInterrupt::Stop => "Stop",
        GbaMachineHleSoftwareInterrupt::HardReset => "HardReset",
        GbaMachineHleSoftwareInterrupt::Sqrt { .. } => "Sqrt",
        GbaMachineHleSoftwareInterrupt::VBlankIntrWait => "VBlankIntrWait",
    }
}

fn format_hle_software_interrupt_summary(software_interrupt: GbaMachineHleSoftwareInterrupt) -> String {
    match software_interrupt {
        GbaMachineHleSoftwareInterrupt::ArcTan { input } => {
            format!("ArcTan(input=0x{input:08X})")
        }
        GbaMachineHleSoftwareInterrupt::ArcTan2 { x, y } => {
            format!("ArcTan2(x=0x{x:08X},y=0x{y:08X})")
        }
        GbaMachineHleSoftwareInterrupt::BgAffineSet {
            destination_address,
            source_address,
            transform_count,
        } => {
            format!("BgAffineSet(src=0x{source_address:08X},dst=0x{destination_address:08X},count={transform_count})")
        }
        GbaMachineHleSoftwareInterrupt::BitUnPack {
            destination_address,
            info_address,
            source_address,
        } => {
            format!("BitUnPack(src=0x{source_address:08X},dst=0x{destination_address:08X},info=0x{info_address:08X})")
        }
        GbaMachineHleSoftwareInterrupt::CustomHalt { halt_control } => {
            format!("CustomHalt(ctrl=0x{halt_control:02X})")
        }
        GbaMachineHleSoftwareInterrupt::CpuFastSet {
            control,
            destination_address,
            source_address,
        } => {
            format!("CpuFastSet(src=0x{source_address:08X},dst=0x{destination_address:08X},ctrl=0x{control:08X})")
        }
        GbaMachineHleSoftwareInterrupt::CpuSet {
            control,
            destination_address,
            source_address,
        } => {
            format!("CpuSet(src=0x{source_address:08X},dst=0x{destination_address:08X},ctrl=0x{control:08X})")
        }
        GbaMachineHleSoftwareInterrupt::Div { denominator, numerator } => {
            format!("Div(num=0x{numerator:08X},den=0x{denominator:08X})")
        }
        GbaMachineHleSoftwareInterrupt::DivArm { denominator, numerator } => {
            format!("DivArm(num=0x{numerator:08X},den=0x{denominator:08X})")
        }
        GbaMachineHleSoftwareInterrupt::Diff16BitUnFilter {
            destination_address,
            source_address,
        } => {
            format!("Diff16BitUnFilter(src=0x{source_address:08X},dst=0x{destination_address:08X})")
        }
        GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterVram {
            destination_address,
            source_address,
        } => {
            format!("Diff8BitUnFilterVram(src=0x{source_address:08X},dst=0x{destination_address:08X})")
        }
        GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterWram {
            destination_address,
            source_address,
        } => {
            format!("Diff8BitUnFilterWram(src=0x{source_address:08X},dst=0x{destination_address:08X})")
        }
        GbaMachineHleSoftwareInterrupt::GetBiosChecksum => "GetBiosChecksum".to_owned(),
        GbaMachineHleSoftwareInterrupt::Halt => "Halt".to_owned(),
        GbaMachineHleSoftwareInterrupt::HuffUnComp {
            destination_address,
            source_address,
        } => {
            format!("HuffUnComp(src=0x{source_address:08X},dst=0x{destination_address:08X})")
        }
        GbaMachineHleSoftwareInterrupt::IntrWait {
            discard_existing,
            interrupt_mask,
        } => {
            format!("IntrWait(discard={},mask=0x{interrupt_mask:04X})", if discard_existing { 1 } else { 0 })
        }
        GbaMachineHleSoftwareInterrupt::Lz77UnCompVram {
            destination_address,
            source_address,
        } => {
            format!("Lz77UnCompVram(src=0x{source_address:08X},dst=0x{destination_address:08X})")
        }
        GbaMachineHleSoftwareInterrupt::Lz77UnCompWram {
            destination_address,
            source_address,
        } => {
            format!("Lz77UnCompWram(src=0x{source_address:08X},dst=0x{destination_address:08X})")
        }
        GbaMachineHleSoftwareInterrupt::MidiKey2Freq {
            fractional_key,
            key_argument_address,
            pitch,
        } => {
            format!("MidiKey2Freq(key_arg=0x{key_argument_address:08X},pitch=0x{pitch:08X},frac=0x{fractional_key:08X})")
        }
        GbaMachineHleSoftwareInterrupt::MultiBoot => "MultiBoot".to_owned(),
        GbaMachineHleSoftwareInterrupt::MusicPlayerContinue => "MusicPlayerContinue".to_owned(),
        GbaMachineHleSoftwareInterrupt::MusicPlayerFadeOut => "MusicPlayerFadeOut".to_owned(),
        GbaMachineHleSoftwareInterrupt::MusicPlayerOpen => "MusicPlayerOpen".to_owned(),
        GbaMachineHleSoftwareInterrupt::MusicPlayerStart => "MusicPlayerStart".to_owned(),
        GbaMachineHleSoftwareInterrupt::MusicPlayerStop => "MusicPlayerStop".to_owned(),
        GbaMachineHleSoftwareInterrupt::ObjAffineSet {
            destination_address,
            destination_stride,
            source_address,
            transform_count,
        } => {
            format!("ObjAffineSet(src=0x{source_address:08X},dst=0x{destination_address:08X},count={transform_count},stride={destination_stride})")
        }
        GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags } => {
            format!("RegisterRamReset(flags=0x{reset_flags:02X})")
        }
        GbaMachineHleSoftwareInterrupt::RlUnCompVram {
            destination_address,
            source_address,
        } => {
            format!("RlUnCompVram(src=0x{source_address:08X},dst=0x{destination_address:08X})")
        }
        GbaMachineHleSoftwareInterrupt::RlUnCompWram {
            destination_address,
            source_address,
        } => {
            format!("RlUnCompWram(src=0x{source_address:08X},dst=0x{destination_address:08X})")
        }
        GbaMachineHleSoftwareInterrupt::SoundChannelClear => "SoundChannelClear".to_owned(),
        GbaMachineHleSoftwareInterrupt::SoundBias { bias_level } => {
            format!("SoundBias(level=0x{bias_level:08X})")
        }
        GbaMachineHleSoftwareInterrupt::SoundDriverGetJumpList { destination_address } => {
            format!("SoundDriverGetJumpList(dst=0x{destination_address:08X})")
        }
        GbaMachineHleSoftwareInterrupt::SoundDriverInit => "SoundDriverInit".to_owned(),
        GbaMachineHleSoftwareInterrupt::SoundDriverMain => "SoundDriverMain".to_owned(),
        GbaMachineHleSoftwareInterrupt::SoundDriverMode => "SoundDriverMode".to_owned(),
        GbaMachineHleSoftwareInterrupt::SoundDriverVsync => "SoundDriverVsync".to_owned(),
        GbaMachineHleSoftwareInterrupt::SoundDriverVsyncOff => "SoundDriverVsyncOff".to_owned(),
        GbaMachineHleSoftwareInterrupt::SoundDriverVsyncOn => "SoundDriverVsyncOn".to_owned(),
        GbaMachineHleSoftwareInterrupt::SoftReset => "SoftReset".to_owned(),
        GbaMachineHleSoftwareInterrupt::Stop => "Stop".to_owned(),
        GbaMachineHleSoftwareInterrupt::HardReset => "HardReset".to_owned(),
        GbaMachineHleSoftwareInterrupt::Sqrt { input } => {
            format!("Sqrt(input=0x{input:08X})")
        }
        GbaMachineHleSoftwareInterrupt::VBlankIntrWait => "VBlankIntrWait".to_owned(),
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
        ArmExecutionMode::Thumb => match decode_arm7tdmi_thumb_load_store_opcode(opcode_bits as u16) {
            Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad {
                destination_register_index, ..
            }) => Some(destination_register_index),
            Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                data_register_index,
                operation,
                ..
            })
            | Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                data_register_index,
                operation,
                ..
            }) => match operation {
                Arm7tdmiThumbLoadStoreOperation::LoadWord
                | Arm7tdmiThumbLoadStoreOperation::LoadByte
                | Arm7tdmiThumbLoadStoreOperation::LoadHalfword
                | Arm7tdmiThumbLoadStoreOperation::LoadSignedByte
                | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => Some(data_register_index),
                Arm7tdmiThumbLoadStoreOperation::StoreWord | Arm7tdmiThumbLoadStoreOperation::StoreByte | Arm7tdmiThumbLoadStoreOperation::StoreHalfword => {
                    None
                }
            },
            None => None,
        },
    }
}

fn format_arm7tdmi_block_transfer_destination_register_index(
    register_list: u16,
    instruction_load_index: u8,
) -> Option<usize> {
    format_arm7tdmi_block_transfer_register_index(register_list, instruction_load_index as usize)
}

fn tracked_data_load_destination_register_index_from_opcode_bits(
    execution_mode: ArmExecutionMode,
    opcode_bits: u32,
    instruction_load_index: u8,
) -> Option<usize> {
    if let Some(destination_register_index) = format_load_destination_register_index_from_opcode_bits(execution_mode, opcode_bits) {
        return Some(destination_register_index);
    }

    match execution_mode {
        ArmExecutionMode::Arm => match decode_arm7tdmi_arm_block_data_transfer_opcode(opcode_bits) {
            Some(Arm7tdmiArmBlockDataTransferOpcode::Load { register_list, .. }) => {
                format_arm7tdmi_block_transfer_destination_register_index(register_list, instruction_load_index)
            }
            Some(Arm7tdmiArmBlockDataTransferOpcode::Store { .. }) | None => None,
        },
        ArmExecutionMode::Thumb => match decode_arm7tdmi_thumb_block_data_transfer_opcode(opcode_bits as u16) {
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Load { register_list, .. }) => {
                format_arm7tdmi_block_transfer_destination_register_index(register_list, instruction_load_index)
            }
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Store { .. }) | None => None,
        },
    }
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
    pub(crate) fn format_arm7tdmi_register_snapshot_report(&self) -> String {
        format_arm7tdmi_register_snapshot(&self.arm7tdmi_register_file)
    }

    pub(crate) fn format_arm7tdmi_recent_data_load_report(&self) -> String {
        self.arm7tdmi_execution_diagnostics
            .recent_data_load_history
            .format_for_error()
    }

    pub(crate) fn format_arm7tdmi_recent_data_store_report(&self) -> String {
        self.arm7tdmi_execution_diagnostics
            .recent_data_store_history
            .format_for_error()
    }

    pub(crate) fn format_arm7tdmi_recent_general_register_write_report(&self) -> String {
        self.arm7tdmi_execution_diagnostics
            .recent_general_register_write_history
            .format_for_error()
    }

    pub(crate) fn format_arm7tdmi_recent_control_transfer_report(&self) -> String {
        self.arm7tdmi_execution_diagnostics
            .recent_control_transfer_history
            .format_for_error()
    }

    #[cfg(test)]
    pub(crate) fn format_arm7tdmi_register_value_sources_report(
        &self,
        label: &str,
        register_indices: &[usize],
    ) -> String {
        self.format_arm7tdmi_current_register_value_sources(label, register_indices)
    }

    fn format_arm7tdmi_link_register_word_window(&self) -> String {
        self.format_arm7tdmi_word_window("link-register word window", 14)
    }

    fn format_arm7tdmi_stack_word_window(&self) -> String {
        self.format_arm7tdmi_word_window("stack word window", 13)
    }

    fn format_arm7tdmi_current_stack_base_register_value_sources(&self) -> String {
        self.format_arm7tdmi_current_register_value_sources("current stack-base register value sources", &[11, 12, 13])
    }

    fn format_arm7tdmi_recent_misaligned_stack_base_register_writes(&self) -> String {
        const STACK_BASE_REGISTER_INDICES: [usize; 2] = [11, 13];

        let mut formatted_history = String::from("retained misaligned stack-base register writes:");
        let mut current_misaligned_registers = Vec::new();
        for register_index in STACK_BASE_REGISTER_INDICES {
            let Ok(register_value) = self.arm7tdmi_register_file.read_register(register_index) else {
                continue;
            };
            if register_value & 0b11 == 0 {
                continue;
            }

            current_misaligned_registers.push(format!("r{register_index}=0x{register_value:08X}"));
        }

        if current_misaligned_registers.is_empty() {
            formatted_history.push_str("\n  current registers: none");
        } else {
            formatted_history.push_str("\n  current registers: ");
            formatted_history.push_str(&current_misaligned_registers.join(", "));
        }

        let alignment_transitions = self
            .arm7tdmi_execution_diagnostics
            .tracked_general_register_write_history
            .retained_stack_base_alignment_transition_writes()
            .rev()
            .collect::<Vec<_>>();
        if alignment_transitions.is_empty() {
            formatted_history.push_str("\n  retained alignment transitions: none");
        } else {
            formatted_history.push_str("\n  retained alignment transitions:");
            for tracked_write in alignment_transitions {
                formatted_history.push_str(&format!("\n    {}", format_recent_general_register_write(&tracked_write.register_write)));
                if let Some(write_provenance) = self.format_arm7tdmi_tracked_register_write_provenance_with_depth(tracked_write, 1) {
                    formatted_history.push('\n');
                    formatted_history.push_str(&indent_multiline_text(&write_provenance, "      "));
                }
            }
        }

        let misaligned_writes = self
            .arm7tdmi_execution_diagnostics
            .tracked_general_register_write_history
            .retained_misaligned_stack_base_register_writes()
            .rev()
            .collect::<Vec<_>>();
        if misaligned_writes.is_empty() {
            formatted_history.push_str("\n  none");
            return formatted_history;
        }

        for tracked_write in misaligned_writes {
            formatted_history.push_str(&format!("\n  {}", format_recent_general_register_write(&tracked_write.register_write)));
            if let Some(write_provenance) = self.format_arm7tdmi_tracked_register_write_provenance_with_depth(tracked_write, 1) {
                formatted_history.push('\n');
                formatted_history.push_str(&indent_multiline_text(&write_provenance, "    "));
            }
        }

        formatted_history
    }

    fn format_arm7tdmi_current_register_value_sources(
        &self,
        label: &str,
        register_indices: &[usize],
    ) -> String {
        let mut formatted_sources = format!("{label}:");
        for &register_index in register_indices {
            match self.arm7tdmi_register_file.read_register(register_index) {
                Ok(register_value) => {
                    formatted_sources.push_str(&format!("\n  r{register_index}=0x{register_value:08X}"));
                    formatted_sources.push('\n');
                    formatted_sources.push_str(&indent_multiline_text(
                        &self.format_arm7tdmi_register_value_source(
                            self.arm7tdmi_execution_diagnostics
                                .latest_general_register_value_sources[register_index],
                            0,
                        ),
                        "    ",
                    ));
                }
                Err(error) => {
                    formatted_sources.push_str(&format!("\n  r{register_index}=<unavailable:{}>", error.message()));
                }
            }
        }

        formatted_sources
    }

    fn arm7tdmi_current_stack_halfword_window_addresses(&self) -> Option<Vec<u32>> {
        let stack_pointer = self.arm7tdmi_register_file.read_register(13).ok()?;
        Some(
            surrounding_word_window_addresses(stack_pointer, ARM7TDMI_CURRENT_STACK_HALFWORD_WINDOW_WORD_SLOT_COUNT)
                .into_iter()
                .flat_map(|word_address| [word_address, word_address.wrapping_add(2)])
                .collect(),
        )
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
        let mut formatted_window = format!("{label} (current=0x{center_address:08X}):");
        for slot_address in surrounding_word_window_addresses(center_address, ARM7TDMI_SURROUNDING_WORD_WINDOW_SLOT_COUNT) {
            let aligned_center_address = center_address & !0b11;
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

    pub(crate) fn format_arm7tdmi_current_fetch_window(&self) -> String {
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

    pub(crate) fn format_arm7tdmi_recent_control_transfer_target_windows(&self) -> String {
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

    fn format_arm7tdmi_work_ram_write_producer_instruction_window(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        canonical_addresses: &[u32],
    ) -> String {
        let address_list = format_work_ram_address_list(canonical_addresses);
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
            "  {} producer for {address_list} (current=0x{:08X}):",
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

    fn format_arm7tdmi_data_load_consumer_instruction_window(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        canonical_addresses: &[u32],
    ) -> String {
        let address_list = format_work_ram_address_list(canonical_addresses);
        let instruction_window_addresses = surrounding_instruction_window_addresses(
            tracked_load.execution_mode,
            tracked_load.instruction_address,
            ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT,
        );
        let opcode_width_hex_digits = match tracked_load.execution_mode {
            ArmExecutionMode::Arm => 8,
            ArmExecutionMode::Thumb => 4,
        };

        let mut formatted_window = format!(
            "  {} consumer for {address_list} (current=0x{:08X}):",
            format_instruction_context(tracked_load.execution_mode, tracked_load.instruction_address, None),
            tracked_load.instruction_address,
        );
        for slot_address in instruction_window_addresses {
            let slot_prefix = if slot_address == tracked_load.instruction_address { "=>" } else { "  " };
            match self.load_arm7tdmi_diagnostic_opcode(slot_address, tracked_load.execution_mode) {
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

    fn format_arm7tdmi_current_stack_window_work_ram_writes(&self) -> String {
        let Some(current_stack_window_addresses) = self.arm7tdmi_current_stack_halfword_window_addresses() else {
            return "tracked work RAM writes for current stack window addresses: unavailable".to_owned();
        };
        self.format_arm7tdmi_work_ram_writes_for_canonical_addresses(
            "tracked work RAM writes for current stack window addresses",
            &current_stack_window_addresses,
        )
    }

    pub(crate) fn format_arm7tdmi_current_stack_window_producer_instruction_windows(&self) -> String {
        let Some(current_stack_window_addresses) = self.arm7tdmi_current_stack_halfword_window_addresses() else {
            return "current stack window producer instruction windows: unavailable".to_owned();
        };
        let current_stack_latest_writes = self
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .latest_writes_grouped_by_instruction_for_canonical_addresses(&current_stack_window_addresses);
        self.format_arm7tdmi_work_ram_write_producer_instruction_windows("current stack window producer instruction windows", current_stack_latest_writes)
    }

    pub(crate) fn format_arm7tdmi_current_stack_window_producer_source_loads(&self) -> String {
        let Some(current_stack_window_addresses) = self.arm7tdmi_current_stack_halfword_window_addresses() else {
            return "current stack window producer source loads: unavailable".to_owned();
        };
        let current_stack_latest_writes = self
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .latest_writes_grouped_by_instruction_for_canonical_addresses(&current_stack_window_addresses);
        self.format_arm7tdmi_work_ram_write_producer_source_loads("current stack window producer source loads", current_stack_latest_writes)
    }

    pub(crate) fn format_arm7tdmi_current_stack_window_producer_write_provenances(&self) -> String {
        let Some(current_stack_window_addresses) = self.arm7tdmi_current_stack_halfword_window_addresses() else {
            return "current stack window producer write provenance: unavailable".to_owned();
        };
        let current_stack_latest_writes = self
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .latest_writes_grouped_by_instruction_for_canonical_addresses(&current_stack_window_addresses);
        self.format_arm7tdmi_work_ram_write_provenances("current stack window producer write provenance", current_stack_latest_writes)
    }

    pub(crate) fn format_arm7tdmi_shared_callback_surface_work_ram_writes(&self) -> String {
        if !self
            .arm7tdmi_execution_diagnostics
            .shared_callback_surface_tracking_enabled()
        {
            return String::new();
        }

        let latest_writes = self
            .arm7tdmi_execution_diagnostics
            .tracked_shared_callback_surface_work_ram_write_history
            .latest_writes_for_canonical_addresses(&ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES);
        if latest_writes.is_empty() {
            return "tracked work RAM writes for shared callback surface addresses: none".to_owned();
        }

        let mut formatted_history = String::from("tracked work RAM writes for shared callback surface addresses:");
        for (canonical_address, last_write) in latest_writes {
            formatted_history.push_str(&format!("\n  0x{canonical_address:08X}: {}", format_recent_work_ram_write(&last_write)));
        }

        formatted_history
    }

    #[cfg(test)]
    pub(crate) fn format_arm7tdmi_shared_callback_surface_current_values(&self) -> String {
        if !self
            .arm7tdmi_execution_diagnostics
            .shared_callback_surface_tracking_enabled()
        {
            return String::new();
        }

        let mut formatted_values = String::from("shared callback surface current values:");
        formatted_values.push_str(&format!(
            "\n  0x03000C28 (gate byte): {}",
            self.format_arm7tdmi_diagnostic_byte_value(0x0300_0C28)
        ));
        formatted_values.push_str(&format!(
            "\n  0x03000C6C (alternate stack word): {}",
            self.format_arm7tdmi_diagnostic_word_value(0x0300_0C6C)
        ));
        formatted_values.push_str(&format!(
            "\n  0x03000C70 (saved stack word): {}",
            self.format_arm7tdmi_diagnostic_word_value(0x0300_0C70)
        ));
        formatted_values.push_str(&format!(
            "\n  0x03000C74 (saved context word): {}",
            self.format_arm7tdmi_diagnostic_word_value(0x0300_0C74)
        ));
        formatted_values.push_str(&format!(
            "\n  0x03000C78 (callback entry word): {}",
            self.format_arm7tdmi_diagnostic_word_value(0x0300_0C78)
        ));
        formatted_values.push_str(&format!(
            "\n  0x03000C7C (callback counter halfword): {}",
            self.format_arm7tdmi_diagnostic_halfword_value(0x0300_0C7C)
        ));
        formatted_values
    }

    pub(crate) fn format_arm7tdmi_shared_callback_surface_data_loads(&self) -> String {
        if !self
            .arm7tdmi_execution_diagnostics
            .shared_callback_surface_tracking_enabled()
        {
            return String::new();
        }

        let latest_loads = self
            .arm7tdmi_execution_diagnostics
            .tracked_shared_callback_surface_data_load_history
            .latest_loads_for_canonical_addresses(&ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES)
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        if latest_loads.is_empty() {
            return "tracked data loads from shared callback surface addresses: none".to_owned();
        }

        let mut formatted_history = String::from("tracked data loads from shared callback surface addresses:");
        for canonical_address in ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES {
            let formatted_load = latest_loads
                .get(&canonical_address)
                .map_or_else(|| "none".to_owned(), format_recent_data_load);
            formatted_history.push_str(&format!("\n  0x{canonical_address:08X}: {formatted_load}"));
        }

        formatted_history
    }

    pub(crate) fn format_arm7tdmi_shared_callback_surface_consumer_instruction_windows(&self) -> String {
        if !self
            .arm7tdmi_execution_diagnostics
            .shared_callback_surface_tracking_enabled()
        {
            return String::new();
        }

        let grouped_loads = self
            .arm7tdmi_execution_diagnostics
            .tracked_shared_callback_surface_data_load_history
            .latest_loads_grouped_by_instruction_for_canonical_addresses(&ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES);
        self.format_arm7tdmi_data_load_consumer_instruction_windows("shared callback surface consumer instruction windows", grouped_loads)
    }

    pub(crate) fn format_arm7tdmi_shared_callback_surface_consumer_load_provenances(&self) -> String {
        if !self
            .arm7tdmi_execution_diagnostics
            .shared_callback_surface_tracking_enabled()
        {
            return String::new();
        }

        let grouped_loads = self
            .arm7tdmi_execution_diagnostics
            .tracked_shared_callback_surface_data_load_history
            .latest_loads_grouped_by_instruction_for_canonical_addresses(&ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES);
        self.format_arm7tdmi_data_load_consumer_load_provenances("shared callback surface consumer load provenance", grouped_loads)
    }

    pub(crate) fn format_arm7tdmi_shared_callback_surface_consumer_source_writes(&self) -> String {
        if !self
            .arm7tdmi_execution_diagnostics
            .shared_callback_surface_tracking_enabled()
        {
            return String::new();
        }

        let grouped_loads = self
            .arm7tdmi_execution_diagnostics
            .tracked_shared_callback_surface_data_load_history
            .latest_loads_grouped_by_instruction_for_canonical_addresses(&ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES);
        self.format_arm7tdmi_data_load_consumer_source_writes("shared callback surface consumer source writes", grouped_loads)
    }

    pub(crate) fn format_arm7tdmi_shared_callback_surface_producer_instruction_windows(&self) -> String {
        if !self
            .arm7tdmi_execution_diagnostics
            .shared_callback_surface_tracking_enabled()
        {
            return String::new();
        }

        let grouped_writes = self
            .arm7tdmi_execution_diagnostics
            .tracked_shared_callback_surface_work_ram_write_history
            .latest_writes_grouped_by_instruction_for_canonical_addresses(&ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES);
        self.format_arm7tdmi_work_ram_write_producer_instruction_windows("shared callback surface producer instruction windows", grouped_writes)
    }

    pub(crate) fn format_arm7tdmi_shared_callback_surface_producer_source_loads(&self) -> String {
        if !self
            .arm7tdmi_execution_diagnostics
            .shared_callback_surface_tracking_enabled()
        {
            return String::new();
        }

        let grouped_writes = self
            .arm7tdmi_execution_diagnostics
            .tracked_shared_callback_surface_work_ram_write_history
            .latest_writes_grouped_by_instruction_for_canonical_addresses(&ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES);
        self.format_arm7tdmi_work_ram_write_producer_source_loads("shared callback surface producer source loads", grouped_writes)
    }

    pub(crate) fn format_arm7tdmi_shared_callback_surface_producer_write_provenances(&self) -> String {
        if !self
            .arm7tdmi_execution_diagnostics
            .shared_callback_surface_tracking_enabled()
        {
            return String::new();
        }

        let grouped_writes = self
            .arm7tdmi_execution_diagnostics
            .tracked_shared_callback_surface_work_ram_write_history
            .latest_writes_grouped_by_instruction_for_canonical_addresses(&ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES);
        self.format_arm7tdmi_work_ram_write_provenances("shared callback surface producer write provenance", grouped_writes)
    }

    fn format_arm7tdmi_work_ram_writes_for_canonical_addresses(
        &self,
        label: &str,
        canonical_addresses: &[u32],
    ) -> String {
        let latest_writes = self
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
            .latest_writes_for_canonical_addresses(canonical_addresses);
        if latest_writes.is_empty() {
            return format!("{label}: none");
        }

        let mut formatted_history = format!("{label}:");
        for (canonical_address, last_write) in latest_writes {
            formatted_history.push_str(&format!("\n  0x{canonical_address:08X}: {}", format_recent_work_ram_write(&last_write)));
        }

        formatted_history
    }

    fn format_arm7tdmi_work_ram_write_producer_instruction_windows(
        &self,
        label: &str,
        grouped_writes: Vec<(GbaMachineArm7tdmiRecentWorkRamWrite, Vec<u32>)>,
    ) -> String {
        if grouped_writes.is_empty() {
            return format!("{label}: none");
        }

        let mut formatted_windows = format!("{label}:");
        for (tracked_write, canonical_addresses) in grouped_writes {
            formatted_windows.push('\n');
            formatted_windows.push_str(&self.format_arm7tdmi_work_ram_write_producer_instruction_window(&tracked_write, &canonical_addresses));
        }

        formatted_windows
    }

    fn format_arm7tdmi_data_load_consumer_instruction_windows(
        &self,
        label: &str,
        grouped_loads: Vec<(GbaMachineArm7tdmiRecentDataLoad, Vec<u32>)>,
    ) -> String {
        if grouped_loads.is_empty() {
            return format!("{label}: none");
        }

        let mut formatted_windows = format!("{label}:");
        for (tracked_load, canonical_addresses) in grouped_loads {
            formatted_windows.push('\n');
            formatted_windows.push_str(&self.format_arm7tdmi_data_load_consumer_instruction_window(&tracked_load, &canonical_addresses));
        }

        formatted_windows
    }

    fn format_arm7tdmi_data_load_consumer_load_provenances(
        &self,
        label: &str,
        grouped_loads: Vec<(GbaMachineArm7tdmiRecentDataLoad, Vec<u32>)>,
    ) -> String {
        if grouped_loads.is_empty() {
            return format!("{label}: none");
        }

        let mut formatted_provenances = format!("{label}:");
        for (tracked_load, canonical_addresses) in grouped_loads {
            formatted_provenances.push('\n');
            formatted_provenances.push_str(&self.format_arm7tdmi_data_load_consumer_provenance_group(&tracked_load, &canonical_addresses));
        }

        formatted_provenances
    }

    fn format_arm7tdmi_data_load_consumer_source_writes(
        &self,
        label: &str,
        grouped_loads: Vec<(GbaMachineArm7tdmiRecentDataLoad, Vec<u32>)>,
    ) -> String {
        if grouped_loads.is_empty() {
            return format!("{label}: none");
        }

        let mut formatted_source_writes = format!("{label}:");
        for (tracked_load, canonical_addresses) in grouped_loads {
            formatted_source_writes.push('\n');
            formatted_source_writes.push_str(&self.format_arm7tdmi_data_load_consumer_source_write_group(&tracked_load, &canonical_addresses));
        }

        formatted_source_writes
    }

    fn format_arm7tdmi_work_ram_write_producer_source_loads(
        &self,
        label: &str,
        grouped_writes: Vec<(GbaMachineArm7tdmiRecentWorkRamWrite, Vec<u32>)>,
    ) -> String {
        if grouped_writes.is_empty() {
            return format!("{label}: none");
        }

        let mut formatted_source_loads = format!("{label}:");
        for (tracked_write, canonical_addresses) in grouped_writes {
            formatted_source_loads.push('\n');
            formatted_source_loads.push_str(&self.format_arm7tdmi_work_ram_write_producer_source_load_group(&tracked_write, &canonical_addresses));
        }

        formatted_source_loads
    }

    fn format_arm7tdmi_work_ram_write_provenances(
        &self,
        label: &str,
        grouped_writes: Vec<(GbaMachineArm7tdmiRecentWorkRamWrite, Vec<u32>)>,
    ) -> String {
        if grouped_writes.is_empty() {
            return format!("{label}: none");
        }

        let mut formatted_provenances = format!("{label}:");
        for (tracked_write, canonical_addresses) in grouped_writes {
            formatted_provenances.push('\n');
            formatted_provenances.push_str(&self.format_arm7tdmi_work_ram_write_provenance_group(&tracked_write, &canonical_addresses));
        }

        formatted_provenances
    }

    fn format_arm7tdmi_work_ram_write_provenance_group(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        canonical_addresses: &[u32],
    ) -> String {
        let address_list = format_work_ram_address_list(canonical_addresses);
        let producer_context = format_work_ram_write_producer_context(tracked_write);
        let mut formatted_group = format!("  {producer_context} producer for {address_list}:");
        for canonical_address in canonical_addresses {
            formatted_group.push_str(&format!("\n    0x{canonical_address:08X}:"));
            let Some(write_entry) = self
                .arm7tdmi_execution_diagnostics
                .tracked_work_ram_write_history
                .latest_write_for_canonical_address(*canonical_address)
            else {
                formatted_group.push_str("\n      unavailable");
                continue;
            };
            let Some(write_provenance) = self.format_arm7tdmi_work_ram_write_provenance(write_entry, 0) else {
                formatted_group.push_str("\n      unavailable");
                continue;
            };

            formatted_group.push('\n');
            formatted_group.push_str(&indent_multiline_text(&write_provenance, "      "));
        }

        formatted_group
    }

    fn format_arm7tdmi_data_load_consumer_provenance_group(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        canonical_addresses: &[u32],
    ) -> String {
        let address_list = format_work_ram_address_list(canonical_addresses);
        let consumer_context = format_instruction_context(tracked_load.execution_mode, tracked_load.instruction_address, None);
        let mut formatted_group = format!("  {consumer_context} consumer for {address_list}:");
        for canonical_address in canonical_addresses {
            formatted_group.push_str(&format!("\n    0x{canonical_address:08X}:"));
            let Some(load_entry) = self
                .arm7tdmi_execution_diagnostics
                .tracked_shared_callback_surface_data_load_history
                .latest_load_for_canonical_address(*canonical_address)
            else {
                formatted_group.push_str("\n      unavailable");
                continue;
            };

            formatted_group.push('\n');
            formatted_group.push_str(&indent_multiline_text(
                &self.format_arm7tdmi_data_load_register_provenance_with_depth(load_entry, 0),
                "      ",
            ));
        }

        formatted_group
    }

    fn format_arm7tdmi_data_load_consumer_source_write_group(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        canonical_addresses: &[u32],
    ) -> String {
        let address_list = format_work_ram_address_list(canonical_addresses);
        let consumer_context = format_instruction_context(tracked_load.execution_mode, tracked_load.instruction_address, None);
        let mut formatted_group = format!("  {consumer_context} consumer for {address_list}:");
        for canonical_address in canonical_addresses {
            formatted_group.push_str(&format!("\n    0x{canonical_address:08X}:"));
            let Some(load_entry) = self
                .arm7tdmi_execution_diagnostics
                .tracked_shared_callback_surface_data_load_history
                .latest_load_for_canonical_address(*canonical_address)
            else {
                formatted_group.push_str("\n      unavailable");
                continue;
            };

            formatted_group.push_str(&format!("\n      {}", format_recent_data_load(load_entry)));
            formatted_group.push('\n');
            formatted_group.push_str(&indent_multiline_text(&self.format_arm7tdmi_data_load_source_word_window(load_entry), "      "));
            formatted_group.push('\n');
            formatted_group.push_str(&indent_multiline_text(
                &format!("source {}", self.format_arm7tdmi_data_load_source_write(load_entry, 0)),
                "      ",
            ));
        }

        formatted_group
    }

    fn format_arm7tdmi_work_ram_write_producer_source_load_group(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        canonical_addresses: &[u32],
    ) -> String {
        let address_list = format_work_ram_address_list(canonical_addresses);
        let producer_context = format_work_ram_write_producer_context(tracked_write);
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

        let mut formatted_group = format!("  {producer_context} producer for {address_list}:");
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
                &self.format_arm7tdmi_data_load_source_word_window(&tracked_load),
                "      ",
            ));
            formatted_group.push('\n');
            formatted_group.push_str(&indent_multiline_text(
                &format!("source {}", self.format_arm7tdmi_data_load_source_write(&tracked_load, 1)),
                "      ",
            ));
        }

        formatted_group
    }

    fn format_arm7tdmi_data_load_source_word_window(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
    ) -> String {
        let aligned_center_address = tracked_load.address & !0b11;
        let half_window_slot_count = (ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT / 2) as u32;
        let first_window_address = aligned_center_address.wrapping_sub(half_window_slot_count.wrapping_mul(ArmExecutionMode::Arm.instruction_width_bytes()));

        let mut formatted_window = format!("source word window (current=0x{:08X}):", tracked_load.address);
        for slot_index in 0..ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT as u32 {
            let slot_address = first_window_address.wrapping_add(slot_index.wrapping_mul(ArmExecutionMode::Arm.instruction_width_bytes()));
            let slot_prefix = if slot_address == aligned_center_address { "=>" } else { "  " };
            match self.load_arm7tdmi_diagnostic_word(slot_address) {
                Some(word_value) => formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: 0x{word_value:08X}")),
                None => formatted_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: <unavailable>")),
            }
        }

        formatted_window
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
        if let Some(opcode) = decode_arm7tdmi_thumb_load_store_opcode(opcode_bits) {
            return self.format_arm7tdmi_thumb_load_store_data_load_register_provenance(tracked_load, opcode, depth);
        }

        format!("provenance: opcode 0x{opcode_bits:04X} is not a decoded Thumb load/store class")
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

    fn format_arm7tdmi_thumb_load_store_data_load_register_provenance(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        opcode: Arm7tdmiThumbLoadStoreOpcode,
        depth: usize,
    ) -> String {
        match opcode {
            Arm7tdmiThumbLoadStoreOpcode::LiteralLoad {
                destination_register_index,
                immediate_offset,
            } => {
                let program_counter_value = tracked_load.instruction_general_register_values[ARM_PROGRAM_COUNTER_REGISTER_INDEX];
                let aligned_base_value = program_counter_value & THUMB_PROGRAM_COUNTER_RELATIVE_BASE_MASK;
                let destination_register_value = tracked_load.value;
                let mut formatted_provenance = format!(
                    "provenance: ldr r{destination_register_index}, [r{ARM_PROGRAM_COUNTER_REGISTER_INDEX}, +#0x{immediate_offset:X}]; pre r{ARM_PROGRAM_COUNTER_REGISTER_INDEX}=0x{program_counter_value:08X}, aligned base=0x{aligned_base_value:08X}, effective 0x{:08X}, loaded r{destination_register_index}=0x{destination_register_value:08X}",
                    tracked_load.address,
                );
                formatted_provenance.push_str(&format!(
                    "\n        base register source: {}",
                    self.format_arm7tdmi_register_value_source(
                        tracked_load.instruction_general_register_value_sources[ARM_PROGRAM_COUNTER_REGISTER_INDEX],
                        depth,
                    )
                ));

                formatted_provenance
            }
            Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                base_register_index,
                offset_register_index,
                data_register_index,
                operation,
            } => self.format_arm7tdmi_thumb_single_data_load_register_provenance(
                tracked_load,
                base_register_index,
                data_register_index,
                Some(offset_register_index),
                format!(
                    "r{offset_register_index}=0x{:08X}",
                    tracked_load.instruction_general_register_values[offset_register_index]
                ),
                operation,
                depth,
            ),
            Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                base_register_index,
                data_register_index,
                immediate_offset,
                operation,
            } => self.format_arm7tdmi_thumb_single_data_load_register_provenance(
                tracked_load,
                base_register_index,
                data_register_index,
                None,
                format!("#0x{immediate_offset:X}"),
                operation,
                depth,
            ),
        }
    }

    fn format_arm7tdmi_thumb_single_data_load_register_provenance(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        base_register_index: usize,
        destination_register_index: usize,
        offset_register_index: Option<usize>,
        offset_description: String,
        operation: Arm7tdmiThumbLoadStoreOperation,
        depth: usize,
    ) -> String {
        let transfer_label = match operation {
            Arm7tdmiThumbLoadStoreOperation::LoadWord => "ldr",
            Arm7tdmiThumbLoadStoreOperation::LoadByte => "ldrb",
            Arm7tdmiThumbLoadStoreOperation::LoadHalfword => "ldrh",
            Arm7tdmiThumbLoadStoreOperation::LoadSignedByte => "ldrsb",
            Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => "ldrsh",
            Arm7tdmiThumbLoadStoreOperation::StoreWord | Arm7tdmiThumbLoadStoreOperation::StoreByte | Arm7tdmiThumbLoadStoreOperation::StoreHalfword => {
                return "provenance: tracked load did not decode as a Thumb single-data load".to_owned();
            }
        };

        let base_register_value = tracked_load.instruction_general_register_values[base_register_index];
        let destination_register_value = tracked_load.value;
        let addressing_operand = format_arm7tdmi_addressing_operand(base_register_index, true, true, &offset_description);
        let mut formatted_provenance = format!(
            "provenance: {transfer_label} r{destination_register_index}, {addressing_operand}; pre r{base_register_index}=0x{base_register_value:08X}, effective 0x{:08X}, loaded r{destination_register_index}=0x{destination_register_value:08X}",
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
        if let Some(alignment_detail) = format_arm7tdmi_data_load_alignment_detail(tracked_load) {
            formatted_provenance.push_str(&format!("\n        {alignment_detail}"));
        }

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
        if let Some(alignment_detail) = format_arm7tdmi_data_load_alignment_detail(tracked_load) {
            formatted_provenance.push_str(&format!("\n        {alignment_detail}"));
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
        if let Some(alignment_detail) = format_arm7tdmi_data_load_alignment_detail(tracked_load) {
            formatted_provenance.push_str(&format!("\n        {alignment_detail}"));
        }

        formatted_provenance
    }

    fn format_arm7tdmi_work_ram_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        depth: usize,
    ) -> Option<String> {
        if let Some(dma_transfer_context) = tracked_write.dma_transfer_context {
            return Some(format!(
                "provenance: DMA {:?} transferred 0x{:08X} from 0x{:08X} to 0x{:08X}; remaining units after transfer={}",
                dma_transfer_context.channel_id,
                tracked_write.value,
                dma_transfer_context.source_address,
                tracked_write.bus_address,
                dma_transfer_context.remaining_transfer_unit_count,
            ));
        }

        if let Some(machine_write_context) = tracked_write.machine_write_context {
            return Some(format!(
                "provenance: {} wrote 0x{:08X} to 0x{:08X}",
                format_machine_work_ram_write_provenance_label(machine_write_context),
                tracked_write.value,
                tracked_write.bus_address,
            ));
        }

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
        if let Some(opcode) = decode_arm7tdmi_thumb_load_store_opcode(opcode_bits) {
            return self.format_arm7tdmi_thumb_load_store_work_ram_write_provenance(
                tracked_write,
                instruction_general_register_values,
                instruction_general_register_value_sources,
                opcode,
                depth,
            );
        }

        Some(format!("provenance: opcode 0x{opcode_bits:04X} is not a decoded Thumb store class"))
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

    fn format_arm7tdmi_thumb_load_store_work_ram_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        opcode: Arm7tdmiThumbLoadStoreOpcode,
        depth: usize,
    ) -> Option<String> {
        match opcode {
            Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { .. } => None,
            Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                base_register_index,
                offset_register_index,
                data_register_index,
                operation,
            } => self.format_arm7tdmi_thumb_single_work_ram_write_provenance(
                tracked_write,
                instruction_general_register_values,
                instruction_general_register_value_sources,
                base_register_index,
                data_register_index,
                Some(offset_register_index),
                format!("r{offset_register_index}=0x{:08X}", instruction_general_register_values[offset_register_index]),
                operation,
                depth,
            ),
            Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                base_register_index,
                data_register_index,
                immediate_offset,
                operation,
            } => self.format_arm7tdmi_thumb_single_work_ram_write_provenance(
                tracked_write,
                instruction_general_register_values,
                instruction_general_register_value_sources,
                base_register_index,
                data_register_index,
                None,
                format!("#0x{immediate_offset:X}"),
                operation,
                depth,
            ),
        }
    }

    fn format_arm7tdmi_thumb_single_work_ram_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiRecentWorkRamWrite,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        base_register_index: usize,
        source_register_index: usize,
        offset_register_index: Option<usize>,
        offset_description: String,
        operation: Arm7tdmiThumbLoadStoreOperation,
        depth: usize,
    ) -> Option<String> {
        let transfer_label = match operation {
            Arm7tdmiThumbLoadStoreOperation::StoreWord => "str",
            Arm7tdmiThumbLoadStoreOperation::StoreByte => "strb",
            Arm7tdmiThumbLoadStoreOperation::StoreHalfword => "strh",
            Arm7tdmiThumbLoadStoreOperation::LoadWord
            | Arm7tdmiThumbLoadStoreOperation::LoadByte
            | Arm7tdmiThumbLoadStoreOperation::LoadHalfword
            | Arm7tdmiThumbLoadStoreOperation::LoadSignedByte
            | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => return None,
        };

        let base_register_value = instruction_general_register_values[base_register_index];
        let source_register_value = instruction_general_register_values[source_register_index];
        let addressing_operand = format_arm7tdmi_addressing_operand(base_register_index, true, true, &offset_description);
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

    fn resolve_arm7tdmi_tracked_register_write(
        &self,
        register_write: &GbaMachineArm7tdmiRecentGeneralRegisterWrite,
    ) -> Option<&GbaMachineArm7tdmiTrackedGeneralRegisterWrite> {
        self.arm7tdmi_execution_diagnostics
            .tracked_general_register_write_history
            .tracked_write_for_register_write(register_write)
    }

    fn format_arm7tdmi_tracked_register_write_provenance_with_depth(
        &self,
        tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite,
        depth: usize,
    ) -> Option<String> {
        let instruction_provenance = match tracked_write.register_write.execution_mode {
            ArmExecutionMode::Arm => self.format_arm7tdmi_arm_tracked_register_write_provenance(tracked_write, depth),
            ArmExecutionMode::Thumb => self.format_arm7tdmi_thumb_tracked_register_write_provenance(tracked_write, depth),
        };

        instruction_provenance
            .or_else(|| {
                tracked_write
                    .stack_pointer_bank_swap
                    .map(|stack_pointer_bank_swap| format_arm7tdmi_stack_pointer_bank_swap_provenance(tracked_write, stack_pointer_bank_swap))
            })
            .or_else(|| {
                let source_load = self.resolve_arm7tdmi_register_write_source_load(&tracked_write.register_write)?;
                Some(self.format_arm7tdmi_tracked_register_write_load_provenance_with_depth(tracked_write, source_load, depth))
            })
    }

    fn format_arm7tdmi_tracked_register_write_load_provenance_with_depth(
        &self,
        tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite,
        source_load: &GbaMachineArm7tdmiRecentDataLoad,
        depth: usize,
    ) -> String {
        let register_index = tracked_write.register_write.register_index;
        let mut formatted_provenance = format!("provenance: loaded r{register_index} from memory via {}", format_recent_data_load(source_load));
        formatted_provenance.push('\n');
        formatted_provenance.push_str(&indent_multiline_text(
            &format!("load {}", self.format_arm7tdmi_data_load_register_provenance_with_depth(source_load, depth)),
            "        ",
        ));
        formatted_provenance.push('\n');
        formatted_provenance.push_str(&indent_multiline_text(
            &format!("source {}", self.format_arm7tdmi_data_load_source_write(source_load, depth)),
            "        ",
        ));

        formatted_provenance
    }

    fn format_arm7tdmi_arm_tracked_register_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite,
        depth: usize,
    ) -> Option<String> {
        self.format_arm7tdmi_arm_data_processing_immediate_register_write_provenance(tracked_write, depth)
            .or_else(|| self.format_arm7tdmi_arm_data_processing_register_write_provenance(tracked_write, depth))
            .or_else(|| {
                decode_arm7tdmi_arm_block_data_transfer_opcode(tracked_write.register_write.opcode_bits)
                    .and_then(|opcode| self.format_arm7tdmi_arm_block_transfer_writeback_register_provenance(tracked_write, opcode, depth))
            })
    }

    fn format_arm7tdmi_thumb_tracked_register_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite,
        depth: usize,
    ) -> Option<String> {
        self.format_arm7tdmi_thumb_data_processing_register_write_provenance(tracked_write, depth)
            .or_else(|| self.format_arm7tdmi_thumb_address_operation_register_write_provenance(tracked_write, depth))
            .or_else(|| {
                decode_arm7tdmi_thumb_block_data_transfer_opcode(tracked_write.register_write.opcode_bits as u16)
                    .and_then(|opcode| self.format_arm7tdmi_thumb_block_transfer_writeback_register_provenance(tracked_write, opcode, depth))
            })
    }

    fn format_arm7tdmi_thumb_data_processing_register_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite,
        depth: usize,
    ) -> Option<String> {
        let opcode = decode_thumb_data_processing_opcode(tracked_write.register_write.opcode_bits as u16)?;

        match opcode {
            ThumbDataProcessingOpcode::ShiftByImmediate {
                destination_register_index,
                shifted_operand_spec,
            } => {
                if destination_register_index != tracked_write.register_write.register_index {
                    return None;
                }

                let ArmShiftAmount::Immediate(shift_amount) = shifted_operand_spec.shift_amount else {
                    return None;
                };
                let source_register_index = shifted_operand_spec.source_register_index;
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                let result_register_value = tracked_write.register_write.current_value;
                let mnemonic = match shifted_operand_spec.shift_type {
                    ArmShiftType::LogicalLeft => "lsl",
                    ArmShiftType::LogicalRight => "lsr",
                    ArmShiftType::ArithmeticRight => "asr",
                    ArmShiftType::RotateRight => return None,
                };
                let mut formatted_provenance = format!(
                    "provenance: {mnemonic} r{destination_register_index}, r{source_register_index}, #0x{shift_amount:X}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                );
                formatted_provenance.push_str(&format!(
                    "\n        source register source: {}",
                    self.format_arm7tdmi_register_value_source(tracked_write.instruction_general_register_value_sources[source_register_index], depth,)
                ));

                Some(formatted_provenance)
            }
            ThumbDataProcessingOpcode::AddSubtract {
                source_register_index,
                destination_register_index,
                second_operand,
                subtract,
            } => {
                if destination_register_index != tracked_write.register_write.register_index {
                    return None;
                }

                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                let result_register_value = tracked_write.register_write.current_value;
                let mnemonic = if subtract { "sub" } else { "add" };
                let formatted_provenance = match second_operand {
                    ThumbAddSubtractSecondOperand::Register(second_operand_register_index) => {
                        let second_operand_register_value = tracked_write.instruction_general_register_values[second_operand_register_index];
                        let mut formatted_provenance = format!(
                            "provenance: {mnemonic} r{destination_register_index}, r{source_register_index}, r{second_operand_register_index}; pre r{source_register_index}=0x{source_register_value:08X}, pre r{second_operand_register_index}=0x{second_operand_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                        );
                        formatted_provenance.push_str(&format!(
                            "\n        source register source: {}",
                            self.format_arm7tdmi_register_value_source(tracked_write.instruction_general_register_value_sources[source_register_index], depth,)
                        ));
                        formatted_provenance.push_str(&format!(
                            "\n        second operand source: {}",
                            self.format_arm7tdmi_register_value_source(
                                tracked_write.instruction_general_register_value_sources[second_operand_register_index],
                                depth,
                            )
                        ));
                        formatted_provenance
                    }
                    ThumbAddSubtractSecondOperand::Immediate(immediate_value) => {
                        let mut formatted_provenance = format!(
                            "provenance: {mnemonic} r{destination_register_index}, r{source_register_index}, #0x{immediate_value:X}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                        );
                        formatted_provenance.push_str(&format!(
                            "\n        source register source: {}",
                            self.format_arm7tdmi_register_value_source(tracked_write.instruction_general_register_value_sources[source_register_index], depth,)
                        ));
                        formatted_provenance
                    }
                };

                Some(formatted_provenance)
            }
            ThumbDataProcessingOpcode::Immediate {
                register_index,
                immediate,
                operation,
            } => {
                if register_index != tracked_write.register_write.register_index {
                    return None;
                }

                let result_register_value = tracked_write.register_write.current_value;
                match operation {
                    ThumbImmediateDataProcessingOperation::Move => Some(format!(
                        "provenance: mov r{register_index}, #0x{immediate:X}; result r{register_index}=0x{result_register_value:08X}"
                    )),
                    ThumbImmediateDataProcessingOperation::Compare => None,
                    ThumbImmediateDataProcessingOperation::Add | ThumbImmediateDataProcessingOperation::Subtract => {
                        let source_register_value = tracked_write.instruction_general_register_values[register_index];
                        let mnemonic = match operation {
                            ThumbImmediateDataProcessingOperation::Add => "add",
                            ThumbImmediateDataProcessingOperation::Subtract => "sub",
                            ThumbImmediateDataProcessingOperation::Move | ThumbImmediateDataProcessingOperation::Compare => {
                                return None;
                            }
                        };
                        let mut formatted_provenance = format!(
                            "provenance: {mnemonic} r{register_index}, #0x{immediate:X}; pre r{register_index}=0x{source_register_value:08X}, result r{register_index}=0x{result_register_value:08X}"
                        );
                        formatted_provenance.push_str(&format!(
                            "\n        source register source: {}",
                            self.format_arm7tdmi_register_value_source(tracked_write.instruction_general_register_value_sources[register_index], depth,)
                        ));

                        Some(formatted_provenance)
                    }
                }
            }
        }
    }

    fn format_arm7tdmi_thumb_address_operation_register_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite,
        depth: usize,
    ) -> Option<String> {
        let opcode = decode_thumb_address_operation_opcode(tracked_write.register_write.opcode_bits as u16)?;

        match opcode {
            ThumbAddressOperationOpcode::AddToRegister {
                destination_register_index,
                base_register_index,
                immediate_offset,
            } => {
                if destination_register_index != tracked_write.register_write.register_index {
                    return None;
                }

                let base_register_value = tracked_write.instruction_general_register_values[base_register_index];
                let result_register_value = tracked_write.register_write.current_value;
                let mut formatted_provenance = if base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
                    let aligned_base_value = base_register_value & THUMB_PROGRAM_COUNTER_RELATIVE_BASE_MASK;
                    format!(
                        "provenance: add r{destination_register_index}, r{base_register_index}, #0x{immediate_offset:X}; pre r{base_register_index}=0x{base_register_value:08X}, aligned base=0x{aligned_base_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                    )
                } else {
                    format!(
                        "provenance: add r{destination_register_index}, r{base_register_index}, #0x{immediate_offset:X}; pre r{base_register_index}=0x{base_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                    )
                };
                formatted_provenance.push_str(&format!(
                    "\n        base register source: {}",
                    self.format_arm7tdmi_register_value_source(tracked_write.instruction_general_register_value_sources[base_register_index], depth,)
                ));

                Some(formatted_provenance)
            }
            ThumbAddressOperationOpcode::AdjustStackPointer { subtract, immediate_offset } => {
                if tracked_write.register_write.register_index != ARM_STACK_POINTER_REGISTER_INDEX {
                    return None;
                }

                let stack_pointer_value = tracked_write.instruction_general_register_values[ARM_STACK_POINTER_REGISTER_INDEX];
                let result_register_value = tracked_write.register_write.current_value;
                let mnemonic = if subtract { "sub" } else { "add" };
                let mut formatted_provenance = format!(
                    "provenance: {mnemonic} r{ARM_STACK_POINTER_REGISTER_INDEX}, #0x{immediate_offset:X}; pre r{ARM_STACK_POINTER_REGISTER_INDEX}=0x{stack_pointer_value:08X}, result r{ARM_STACK_POINTER_REGISTER_INDEX}=0x{result_register_value:08X}"
                );
                formatted_provenance.push_str(&format!(
                    "\n        source register source: {}",
                    self.format_arm7tdmi_register_value_source(
                        tracked_write.instruction_general_register_value_sources[ARM_STACK_POINTER_REGISTER_INDEX],
                        depth,
                    )
                ));

                Some(formatted_provenance)
            }
        }
    }

    fn format_arm7tdmi_arm_data_processing_immediate_register_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite,
        depth: usize,
    ) -> Option<String> {
        let opcode_bits = tracked_write.register_write.opcode_bits;
        if opcode_bits & 0x0E00_0000 != 0x0200_0000 {
            return None;
        }

        let destination_register_index = ((opcode_bits >> 12) & 0xF) as usize;
        if destination_register_index != tracked_write.register_write.register_index {
            return None;
        }

        let source_register_index = ((opcode_bits >> 16) & 0xF) as usize;
        let immediate_value = u32::from((opcode_bits & 0xFF) as u8).rotate_right(((opcode_bits >> 8) & 0xF) * 2);
        let operation_code = ((opcode_bits >> 21) & 0xF) as u8;
        let result_register_value = tracked_write.register_write.current_value;

        let mut formatted_provenance = match operation_code {
            0x0 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: and r{destination_register_index}, r{source_register_index}, #0x{immediate_value:X}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x1 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: eor r{destination_register_index}, r{source_register_index}, #0x{immediate_value:X}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x2 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: sub r{destination_register_index}, r{source_register_index}, #0x{immediate_value:X}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x3 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: rsb r{destination_register_index}, r{source_register_index}, #0x{immediate_value:X}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x4 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: add r{destination_register_index}, r{source_register_index}, #0x{immediate_value:X}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x5 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: adc r{destination_register_index}, r{source_register_index}, #0x{immediate_value:X}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x6 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: sbc r{destination_register_index}, r{source_register_index}, #0x{immediate_value:X}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x7 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: rsc r{destination_register_index}, r{source_register_index}, #0x{immediate_value:X}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0xC => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: orr r{destination_register_index}, r{source_register_index}, #0x{immediate_value:X}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0xD => format!(
                "provenance: mov r{destination_register_index}, #0x{immediate_value:X}; result r{destination_register_index}=0x{result_register_value:08X}"
            ),
            0xE => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: bic r{destination_register_index}, r{source_register_index}, #0x{immediate_value:X}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0xF => format!(
                "provenance: mvn r{destination_register_index}, #0x{immediate_value:X}; result r{destination_register_index}=0x{result_register_value:08X}"
            ),
            _ => return None,
        };

        if matches!(operation_code, 0x0 | 0x1 | 0x2 | 0x3 | 0x4 | 0x5 | 0x6 | 0x7 | 0xC | 0xE) {
            formatted_provenance.push_str(&format!(
                "\n        source register source: {}",
                self.format_arm7tdmi_register_value_source(tracked_write.instruction_general_register_value_sources[source_register_index], depth,)
            ));
        }

        Some(formatted_provenance)
    }

    fn format_arm7tdmi_arm_data_processing_register_write_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite,
        depth: usize,
    ) -> Option<String> {
        let opcode_bits = tracked_write.register_write.opcode_bits;
        if opcode_bits & 0x0E00_0000 != 0 {
            return None;
        }

        let shifted_operand_spec = emulation_arm_interpreter::decode_arm_shifted_register_operand_spec(opcode_bits)?;
        let destination_register_index = ((opcode_bits >> 12) & 0xF) as usize;
        if destination_register_index != tracked_write.register_write.register_index {
            return None;
        }

        let source_register_index = ((opcode_bits >> 16) & 0xF) as usize;
        let second_operand_description =
            format_arm7tdmi_shifted_register_write_offset_operand(&shifted_operand_spec, &tracked_write.instruction_general_register_values);
        let result_register_value = tracked_write.register_write.current_value;
        let operation_code = ((opcode_bits >> 21) & 0xF) as u8;

        let mut formatted_provenance = match operation_code {
            0x0 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: and r{destination_register_index}, r{source_register_index}, {second_operand_description}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x1 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: eor r{destination_register_index}, r{source_register_index}, {second_operand_description}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x2 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: sub r{destination_register_index}, r{source_register_index}, {second_operand_description}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x3 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: rsb r{destination_register_index}, r{source_register_index}, {second_operand_description}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x4 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: add r{destination_register_index}, r{source_register_index}, {second_operand_description}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x5 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: adc r{destination_register_index}, r{source_register_index}, {second_operand_description}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x6 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: sbc r{destination_register_index}, r{source_register_index}, {second_operand_description}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0x7 => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: rsc r{destination_register_index}, r{source_register_index}, {second_operand_description}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0xC => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: orr r{destination_register_index}, r{source_register_index}, {second_operand_description}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0xD => format!(
                "provenance: mov r{destination_register_index}, {second_operand_description}; result r{destination_register_index}=0x{result_register_value:08X}"
            ),
            0xE => {
                let source_register_value = tracked_write.instruction_general_register_values[source_register_index];
                format!(
                    "provenance: bic r{destination_register_index}, r{source_register_index}, {second_operand_description}; pre r{source_register_index}=0x{source_register_value:08X}, result r{destination_register_index}=0x{result_register_value:08X}"
                )
            }
            0xF => format!(
                "provenance: mvn r{destination_register_index}, {second_operand_description}; result r{destination_register_index}=0x{result_register_value:08X}"
            ),
            _ => return None,
        };

        if matches!(operation_code, 0x0 | 0x1 | 0x2 | 0x3 | 0x4 | 0x5 | 0x6 | 0x7 | 0xC | 0xE) {
            formatted_provenance.push_str(&format!(
                "\n        source register source: {}",
                self.format_arm7tdmi_register_value_source(tracked_write.instruction_general_register_value_sources[source_register_index], depth,)
            ));
        }
        formatted_provenance.push_str(&format!(
            "\n        shifted operand source: {}",
            self.format_arm7tdmi_register_value_source(
                tracked_write.instruction_general_register_value_sources[shifted_operand_spec.source_register_index],
                depth,
            )
        ));
        if let ArmShiftAmount::Register(shift_register_index) = shifted_operand_spec.shift_amount {
            formatted_provenance.push_str(&format!(
                "\n        shift register source: {}",
                self.format_arm7tdmi_register_value_source(tracked_write.instruction_general_register_value_sources[shift_register_index], depth,)
            ));
        }

        Some(formatted_provenance)
    }

    fn format_arm7tdmi_arm_block_transfer_writeback_register_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite,
        opcode: Arm7tdmiArmBlockDataTransferOpcode,
        depth: usize,
    ) -> Option<String> {
        let (is_load, base_register_index, register_list, increment_address, pre_index, writeback) = match opcode {
            Arm7tdmiArmBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
                writeback,
                ..
            } => (true, base_register_index, register_list, increment_address, pre_index, writeback),
            Arm7tdmiArmBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
                writeback,
                ..
            } => (false, base_register_index, register_list, increment_address, pre_index, writeback),
        };
        if !writeback || base_register_index != tracked_write.register_write.register_index {
            return None;
        }

        let base_register_value = tracked_write.instruction_general_register_values[base_register_index];
        let writeback_value = tracked_write.register_write.current_value;
        let mut formatted_provenance = format!(
            "provenance: {} r{base_register_index}!, {}; pre r{base_register_index}=0x{base_register_value:08X}, writeback r{base_register_index}=0x{writeback_value:08X}",
            format_arm7tdmi_block_transfer_mnemonic(is_load, increment_address, pre_index),
            format_arm7tdmi_block_transfer_operation(register_list),
        );
        formatted_provenance.push_str(&format!(
            "\n        base register source: {}",
            self.format_arm7tdmi_register_value_source(tracked_write.instruction_general_register_value_sources[base_register_index], depth,)
        ));

        Some(formatted_provenance)
    }

    fn format_arm7tdmi_thumb_block_transfer_writeback_register_provenance(
        &self,
        tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite,
        opcode: Arm7tdmiThumbBlockDataTransferOpcode,
        depth: usize,
    ) -> Option<String> {
        let (is_load, base_register_index, register_list, increment_address, pre_index) = match opcode {
            Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
            } => (true, base_register_index, register_list, increment_address, pre_index),
            Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
            } => (false, base_register_index, register_list, increment_address, pre_index),
        };
        if base_register_index != tracked_write.register_write.register_index {
            return None;
        }

        let base_register_value = tracked_write.instruction_general_register_values[base_register_index];
        let writeback_value = tracked_write.register_write.current_value;
        let mut formatted_provenance = format!(
            "provenance: {} r{base_register_index}!, {}; pre r{base_register_index}=0x{base_register_value:08X}, writeback r{base_register_index}=0x{writeback_value:08X}",
            format_arm7tdmi_block_transfer_mnemonic(is_load, increment_address, pre_index),
            format_arm7tdmi_block_transfer_operation(register_list),
        );
        formatted_provenance.push_str(&format!(
            "\n        base register source: {}",
            self.format_arm7tdmi_register_value_source(tracked_write.instruction_general_register_value_sources[base_register_index], depth,)
        ));

        Some(formatted_provenance)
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

        let tracked_write = self.resolve_arm7tdmi_tracked_register_write(&register_write);
        let Some(source_load) = self.resolve_arm7tdmi_register_write_source_load(&register_write) else {
            let Some(tracked_write) = tracked_write else {
                return formatted_source;
            };
            let Some(register_write_provenance) = self.format_arm7tdmi_tracked_register_write_provenance_with_depth(tracked_write, depth + 1) else {
                return formatted_source;
            };

            let nested_line_prefix = register_value_source_chain_line_prefix(depth);
            formatted_source.push('\n');
            formatted_source.push_str(&indent_multiline_text(&register_write_provenance, &nested_line_prefix));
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
        tracked_data_load_destination_register_index_from_opcode_bits(tracked_load.execution_mode, opcode_bits, tracked_load.instruction_load_index)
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
        let tracked_work_ram_write_history = self.arm7tdmi_tracked_work_ram_write_history_for_data_load_source(tracked_load);
        let aligned_source_address = tracked_load.access_width.aligned_address(tracked_load.address);
        let Some((_, first_canonical_address)) = canonical_work_ram_address(aligned_source_address) else {
            return "write: not tracked (non-work-RAM source)".to_owned();
        };
        let source_region_byte_count = tracked_load.access_width.byte_count();
        let retained_writes_before_load =
            self.retained_stack_base_source_region_writes_for_load(tracked_load.instruction_sequence_number, first_canonical_address, source_region_byte_count);
        let (source_write_prefix, last_write) = if aligned_source_address == tracked_load.address {
            let last_write = tracked_work_ram_write_history
                .latest_write_for_canonical_address_before_instruction_sequence_number(first_canonical_address, tracked_load.instruction_sequence_number)
                .or_else(|| {
                    tracked_work_ram_write_history
                        .latest_write_for_canonical_address(first_canonical_address)
                        .filter(|latest_retained_write| {
                            latest_retained_write
                                .instruction_sequence_number
                                .is_some_and(|latest_instruction_sequence_number| latest_instruction_sequence_number < tracked_load.instruction_sequence_number)
                        })
                });

            match last_write {
                Some(last_write) => ("write: ", *last_write),
                None => {
                    if let Some(retained_source_write) = retained_writes_before_load.first().copied() {
                        ("write: ", retained_source_write)
                    } else {
                        let Some(latest_retained_write) = tracked_work_ram_write_history.latest_write_for_canonical_address(first_canonical_address) else {
                            return self.append_arm7tdmi_data_load_source_region_write_history("write: none".to_owned(), tracked_load, depth);
                        };

                        let source_write_prefix = match latest_retained_write.instruction_sequence_number {
                            Some(latest_instruction_sequence_number) if latest_instruction_sequence_number >= tracked_load.instruction_sequence_number => {
                                "write: none before load; latest retained write is later: "
                            }
                            Some(_) => "write: ",
                            None => "write: none before load; latest retained write has no instruction sequence: ",
                        };

                        (source_write_prefix, *latest_retained_write)
                    }
                }
            }
        } else {
            let last_write = tracked_work_ram_write_history
                .latest_writes_touching_canonical_address_range_before_instruction_sequence_number(
                    first_canonical_address,
                    source_region_byte_count,
                    tracked_load.instruction_sequence_number,
                    1,
                )
                .into_iter()
                .next()
                .copied();

            match last_write {
                Some(last_write) => ("write: ", last_write),
                None => {
                    if let Some(retained_source_write) = retained_writes_before_load.first().copied() {
                        ("write: ", retained_source_write)
                    } else {
                        let Some(earliest_retained_write_after_load) = tracked_work_ram_write_history
                            .earliest_writes_touching_canonical_address_range_from_instruction_sequence_number(
                                first_canonical_address,
                                source_region_byte_count,
                                tracked_load.instruction_sequence_number,
                                1,
                            )
                            .into_iter()
                            .next()
                            .copied()
                        else {
                            return self.append_arm7tdmi_data_load_source_region_write_history("write: none".to_owned(), tracked_load, depth);
                        };

                        let source_write_prefix = match earliest_retained_write_after_load.instruction_sequence_number {
                            Some(earliest_instruction_sequence_number) if earliest_instruction_sequence_number >= tracked_load.instruction_sequence_number => {
                                "write: none before load; earliest retained write after load: "
                            }
                            Some(_) => "write: ",
                            None => "write: none before load; retained write has no instruction sequence: ",
                        };

                        (source_write_prefix, earliest_retained_write_after_load)
                    }
                }
            }
        };

        let mut formatted_source_write = format!("{source_write_prefix}{}", format_recent_work_ram_write(&last_write));
        if depth >= ARM7TDMI_REGISTER_VALUE_SOURCE_CHAIN_LIMIT {
            return formatted_source_write;
        }

        let Some(write_provenance) = self.format_arm7tdmi_work_ram_write_provenance(&last_write, depth) else {
            return self.append_arm7tdmi_data_load_source_region_write_history(formatted_source_write, tracked_load, depth);
        };

        formatted_source_write.push('\n');
        formatted_source_write.push_str(&indent_multiline_text(&write_provenance, &register_value_source_chain_line_prefix(depth)));

        self.append_arm7tdmi_data_load_source_region_write_history(formatted_source_write, tracked_load, depth)
    }

    fn arm7tdmi_tracked_work_ram_write_history_for_data_load_source(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
    ) -> &GbaMachineArm7tdmiTrackedWorkRamWriteHistory {
        if work_ram_access_touches_canonical_addresses(
            tracked_load.access_width,
            tracked_load.address,
            &ARM7TDMI_SHARED_CALLBACK_SURFACE_CANONICAL_ADDRESSES,
        ) {
            return &self
                .arm7tdmi_execution_diagnostics
                .tracked_shared_callback_surface_work_ram_write_history;
        }

        &self
            .arm7tdmi_execution_diagnostics
            .tracked_work_ram_write_history
    }

    fn append_arm7tdmi_data_load_source_region_write_history(
        &self,
        mut formatted_source_write: String,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
        depth: usize,
    ) -> String {
        let Some(source_region_write_history) = self.format_arm7tdmi_data_load_source_region_write_history(tracked_load) else {
            return formatted_source_write;
        };

        formatted_source_write.push('\n');
        formatted_source_write.push_str(&indent_multiline_text(
            &source_region_write_history,
            &register_value_source_chain_line_prefix(depth),
        ));
        formatted_source_write
    }

    fn format_arm7tdmi_data_load_source_region_write_history(
        &self,
        tracked_load: &GbaMachineArm7tdmiRecentDataLoad,
    ) -> Option<String> {
        let tracked_work_ram_write_history = self.arm7tdmi_tracked_work_ram_write_history_for_data_load_source(tracked_load);
        let aligned_source_address = tracked_load.access_width.aligned_address(tracked_load.address);
        let Some((_, first_canonical_address)) = canonical_work_ram_address(aligned_source_address) else {
            return None;
        };
        let source_region_byte_count = tracked_load.access_width.byte_count();
        let retained_writes_before_load = self
            .arm7tdmi_tracked_work_ram_write_history_for_data_load_source(tracked_load)
            .latest_writes_touching_canonical_address_range_before_instruction_sequence_number(
                first_canonical_address,
                source_region_byte_count,
                tracked_load.instruction_sequence_number,
                ARM7TDMI_RETAINED_SOURCE_REGION_WRITE_HISTORY_LIMIT,
            )
            .into_iter()
            .copied()
            .collect::<Vec<_>>();
        let retained_writes_before_load = if retained_writes_before_load.is_empty() {
            self.retained_stack_base_source_region_writes_for_load(tracked_load.instruction_sequence_number, first_canonical_address, source_region_byte_count)
                .to_vec()
        } else {
            retained_writes_before_load
        };
        let retained_writes_after_load = self
            .arm7tdmi_tracked_work_ram_write_history_for_data_load_source(tracked_load)
            .earliest_writes_touching_canonical_address_range_from_instruction_sequence_number(
                first_canonical_address,
                source_region_byte_count,
                tracked_load.instruction_sequence_number,
                ARM7TDMI_RETAINED_SOURCE_REGION_WRITE_HISTORY_LIMIT,
            )
            .into_iter()
            .copied()
            .collect::<Vec<_>>();
        if retained_writes_before_load.is_empty() && retained_writes_after_load.is_empty() {
            return None;
        }

        let last_canonical_address = first_canonical_address.saturating_add(source_region_byte_count.saturating_sub(1));
        let mut formatted_history = format!("retained source-region writes for 0x{first_canonical_address:08X}..0x{last_canonical_address:08X}:");
        if retained_writes_before_load.is_empty() {
            formatted_history.push_str("\n  before load: none");
        } else {
            formatted_history.push_str("\n  before load:");
            for retained_write in &retained_writes_before_load {
                formatted_history.push_str(&format!("\n    {}", format_recent_work_ram_write(retained_write)));
            }
        }

        if retained_writes_after_load.is_empty() {
            formatted_history.push_str("\n  after load: none");
        } else {
            formatted_history.push_str("\n  after load:");
            for retained_write in &retained_writes_after_load {
                formatted_history.push_str(&format!("\n    {}", format_recent_work_ram_write(retained_write)));
            }
        }

        if retained_writes_before_load.is_empty() {
            formatted_history.push_str("\n  ");
            formatted_history.push_str(&format_arm7tdmi_work_ram_retention_note(
                tracked_work_ram_write_history.retention_window(),
                tracked_load.instruction_sequence_number,
            ));
        }

        Some(formatted_history)
    }

    fn retained_stack_base_source_region_writes_for_load(
        &self,
        instruction_sequence_number: u64,
        first_canonical_address: u32,
        byte_count: u32,
    ) -> &[GbaMachineArm7tdmiRecentWorkRamWrite] {
        self.arm7tdmi_execution_diagnostics
            .retained_stack_base_source_region_write_history
            .writes_before_load_for_region(instruction_sequence_number, first_canonical_address, byte_count)
            .unwrap_or(&[])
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

    #[cfg(test)]
    fn format_arm7tdmi_diagnostic_byte_value(
        &self,
        address: u32,
    ) -> String {
        self.memory_map
            .read_u8(address)
            .map(|value| format!("0x{value:02X}"))
            .unwrap_or_else(|_| "<unavailable>".to_owned())
    }

    #[cfg(test)]
    fn format_arm7tdmi_diagnostic_halfword_value(
        &self,
        address: u32,
    ) -> String {
        let byte_0 = match self.memory_map.read_u8(address) {
            Ok(byte_0) => byte_0,
            Err(_) => return "<unavailable>".to_owned(),
        };
        let byte_1 = match self.memory_map.read_u8(address.wrapping_add(1)) {
            Ok(byte_1) => byte_1,
            Err(_) => return "<unavailable>".to_owned(),
        };

        format!("0x{:04X}", u16::from_le_bytes([byte_0, byte_1]))
    }

    #[cfg(test)]
    fn format_arm7tdmi_diagnostic_word_value(
        &self,
        address: u32,
    ) -> String {
        self.load_arm7tdmi_diagnostic_word(address)
            .map(|value| format!("0x{value:08X}"))
            .unwrap_or_else(|| "<unavailable>".to_owned())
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

fn format_machine_work_ram_write_provenance_label(machine_write_context: GbaMachineArm7tdmiMachineWorkRamWriteContext) -> &'static str {
    match machine_write_context {
        GbaMachineArm7tdmiMachineWorkRamWriteContext::NoBiosIrqAcknowledgeFlagsUpdate => "machine-owned no-BIOS IRQ acknowledge-flags helper",
        GbaMachineArm7tdmiMachineWorkRamWriteContext::NoBiosIrqScratchWordsClear => "machine-owned no-BIOS IRQ scratch-word clear",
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

fn work_ram_access_touches_canonical_addresses(
    access_width: Arm7tdmiMemoryAccessWidth,
    address: u32,
    canonical_addresses: &[u32],
) -> bool {
    let Some((_, canonical_address)) = canonical_work_ram_address(address) else {
        return false;
    };
    let first_canonical_address = access_width.aligned_address(canonical_address);
    let last_canonical_address = first_canonical_address.saturating_add(access_width.byte_count().saturating_sub(1));

    canonical_addresses
        .iter()
        .any(|tracked_address| first_canonical_address <= *tracked_address && *tracked_address <= last_canonical_address)
}

fn gba_address_is_in_game_pak_rom_region(address: u32) -> bool {
    (GBA_GAME_PAK_ROM_START_ADDRESS..GBA_GAME_PAK_ROM_END_ADDRESS).contains(&address)
}

#[cfg(test)]
mod tests;
