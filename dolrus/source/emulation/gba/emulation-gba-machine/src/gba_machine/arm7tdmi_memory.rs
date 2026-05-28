use common_errors::DolrusError;
use common_types::ScratchVec;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::{ArmExecutionMode, ArmRegisterFile};
use emulation_gba_audio::GbaAudioController;
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaController};
use emulation_gba_input::GbaInputController;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET};
use emulation_gba_memory::GbaMemoryMap;
use emulation_gba_ppu::GbaPpuController;
use emulation_gba_serial::GbaSerialController;
use emulation_gba_timers::GbaTimerController;

use super::{
    GbaMachine,
    arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockCursor,
    arm7tdmi_block_store::GbaMachineArm7tdmiBlockStore,
    arm7tdmi_decode_cache::GbaMachineArm7tdmiDecodeCache,
    arm7tdmi_execution_diagnostics::GbaMachineArm7tdmiMemoryDiagnosticsView,
    arm7tdmi_irq_delivery::{request_game_pak_interrupt_from_register_bank, synchronize_arm7tdmi_irq_entry_delay_from_register_bank},
    arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState,
    arm7tdmi_sequential_fetch_queue::GbaMachineArm7tdmiPrefetchedOpcodeState,
    arm7tdmi_timing::{
        GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiGamePakPrefetchState, GbaMachineArm7tdmiInstructionCycleCounter,
        GbaMachineArm7tdmiInstructionTimingOutcome, GbaMachineArm7tdmiTimingSurface,
    },
    audio_mmio_replay::{
        GbaMachineAudioMmioHalfwordSnapshot, GbaMachineInstructionAudioMmioReplayPlan, GbaMachineInstructionAudioMmioReplayTracker,
        GbaMachineInstructionAudioMmioWriteEvent, GbaMachineInstructionAudioMmioWriteKind, capture_audio_mmio_snapshot,
    },
    dma_audio_binding::refresh_audio_dma_binding_for_channel,
    mmio_addressing::{GBA_IO_START_ADDRESS, local_io_register_offset, next_halfword_address},
    mmio_ownership::{
        GbaMachineOwnedMmioHalfwordKind, audio_mmio_word_register_offset, dma_channel_id_for_register_offset, machine_owned_mmio_halfword_kind,
        machine_owned_mmio_halfword_kind_for_register_offset,
    },
    mmio_store::store_machine_mmio_halfword,
    runtime_deadline_cache::GbaMachineRuntimeDeadlineCache,
    system_control::{write_halt_control_byte, write_post_boot_flag, write_system_control_halfword},
};

const GBA_BIOS_END_ADDRESS: u32 = 0x0000_3FFF;
const GBA_BUS_ADDRESS_MASK: u32 = 0x0FFF_FFFF;
const GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS: u32 = 0x0300_004C;
const GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS: u32 = 0x03FF_FFFC;
const GBA_NO_BIOS_IRQ_HANDLER_WINDOW_WORD_COUNT: u32 = 8;
const GBA_NO_BIOS_IRQ_HANDLER_CALLBACK_LITERAL_ADDRESS: u32 = GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + 24;
const GBA_SHARED_CALLBACK_ENTRY_WORD_ADDRESS: u32 = 0x0300_0C78;

pub(crate) struct GbaMachineArm7tdmiMemoryView<'machine> {
    audio_controller: &'machine mut GbaAudioController,
    audio_dma_bindings: &'machine mut [Option<GbaDmaChannelId>; 2],
    arm7tdmi_active_block_cursor: &'machine mut GbaMachineArm7tdmiActiveBlockCursor,
    arm7tdmi_block_store: &'machine mut GbaMachineArm7tdmiBlockStore,
    arm7tdmi_decode_cache: &'machine mut GbaMachineArm7tdmiDecodeCache,
    arm7tdmi_execution_diagnostics: GbaMachineArm7tdmiMemoryDiagnosticsView<'machine>,
    arm7tdmi_irq_entry_delay_remaining_cycles: &'machine mut Option<u32>,
    arm7tdmi_low_power_state: &'machine mut Option<GbaMachineArm7tdmiLowPowerState>,
    active_game_pak_irq_entry_delay_cycles: &'machine mut Option<u32>,
    dma_controller: &'machine mut GbaDmaController,
    input_controller: &'machine mut GbaInputController,
    instruction_runtime_state: &'machine mut GbaMachineArm7tdmiInstructionRuntimeState,
    instruction_audio_mmio_snapshot_halfword_scratch: &'machine mut ScratchVec<GbaMachineAudioMmioHalfwordSnapshot>,
    instruction_audio_mmio_write_event_scratch: &'machine mut ScratchVec<GbaMachineInstructionAudioMmioWriteEvent>,
    runtime_deadline_cache: &'machine mut GbaMachineRuntimeDeadlineCache,
    memory_map: &'machine mut GbaMemoryMap,
    arm7tdmi_timing_surface: &'machine mut GbaMachineArm7tdmiTimingSurface,
    arm7tdmi_timing_surface_generation: &'machine mut u32,
    pending_game_pak_irq_entry_delay_cycles: &'machine mut Option<u32>,
    ppu_controller: &'machine mut GbaPpuController,
    serial_controller: &'machine mut GbaSerialController,
    timer_controller: &'machine mut GbaTimerController,
}

pub(crate) struct GbaMachineArm7tdmiExecutionContext<'machine> {
    pub(super) register_file: &'machine mut ArmRegisterFile,
    pub(super) memory_view: GbaMachineArm7tdmiMemoryView<'machine>,
}

#[derive(Debug)]
pub(super) struct GbaMachineArm7tdmiInstructionRuntimeState {
    instruction_cycle_counter: Option<GbaMachineArm7tdmiInstructionCycleCounter>,
    instruction_audio_mmio_replay_tracker: Option<GbaMachineInstructionAudioMmioReplayTracker>,
    current_instruction_fetch_stream: Option<GbaMachineArm7tdmiCurrentInstructionFetchStream>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiCurrentInstructionFetchStream {
    access_width: Arm7tdmiMemoryAccessWidth,
    access_region: GbaMachineArm7tdmiAccessRegion,
    kind: GbaMachineArm7tdmiCurrentInstructionFetchStreamKind,
    instruction_address: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiCurrentInstructionFetchStreamKind {
    Bios,
    CommonMapped,
    CommonVisibleRom { cartridge_local_address: u32 },
    Fallback,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDataLoadAccess {
    access_width: Arm7tdmiMemoryAccessWidth,
    address: u32,
    kind: GbaMachineArm7tdmiDataLoadAccessKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiDataLoadAccessKind {
    Bios { current_instruction_executes_in_bios: bool },
    CommonMapped,
    CommonVisibleRom { cartridge_local_address: u32 },
    Fallback,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDataStoreAccess {
    access_width: Arm7tdmiMemoryAccessWidth,
    address: u32,
    value: u32,
    kind: GbaMachineArm7tdmiDataStoreAccessKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiDataStoreAccessKind {
    CommonMapped,
    Fallback,
}

impl GbaMachineArm7tdmiInstructionRuntimeState {
    pub(super) const fn new() -> Self {
        Self {
            instruction_cycle_counter: None,
            instruction_audio_mmio_replay_tracker: None,
            current_instruction_fetch_stream: None,
        }
    }

    pub(super) fn reset(&mut self) {
        self.instruction_cycle_counter = None;
        self.instruction_audio_mmio_replay_tracker = None;
        self.current_instruction_fetch_stream = None;
    }

    pub(super) const fn is_idle(&self) -> bool {
        self.instruction_cycle_counter.is_none() && self.instruction_audio_mmio_replay_tracker.is_none() && self.current_instruction_fetch_stream.is_none()
    }

    const fn instruction_fetch_pending(&self) -> bool {
        match self.instruction_cycle_counter {
            Some(instruction_cycle_counter) => instruction_cycle_counter.instruction_fetch_pending(),
            None => false,
        }
    }

    const fn current_instruction_address(&self) -> Option<u32> {
        match self.instruction_cycle_counter {
            Some(instruction_cycle_counter) => Some(instruction_cycle_counter.current_instruction_address()),
            None => None,
        }
    }

    const fn current_instruction_execution_mode(&self) -> Option<ArmExecutionMode> {
        match self.instruction_cycle_counter {
            Some(instruction_cycle_counter) => Some(instruction_cycle_counter.current_execution_mode()),
            None => None,
        }
    }

    const fn current_instruction_context(&self) -> Option<(u32, ArmExecutionMode)> {
        match self.instruction_cycle_counter {
            Some(instruction_cycle_counter) => Some((
                instruction_cycle_counter.current_instruction_address(),
                instruction_cycle_counter.current_execution_mode(),
            )),
            None => None,
        }
    }
}

impl GbaMachineArm7tdmiCurrentInstructionFetchStream {
    fn build(
        memory_map: &GbaMemoryMap,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Self {
        let access_width = execution_mode_access_width(execution_mode);
        let access_region = GbaMachineArm7tdmiAccessRegion::from_address(instruction_address);
        let kind = if is_bios_address(instruction_address) {
            GbaMachineArm7tdmiCurrentInstructionFetchStreamKind::Bios
        } else if is_common_mapped_region_address(instruction_address) {
            GbaMachineArm7tdmiCurrentInstructionFetchStreamKind::CommonMapped
        } else if let Some(cartridge_local_address) = memory_map.common_visible_rom_local_address(instruction_address) {
            GbaMachineArm7tdmiCurrentInstructionFetchStreamKind::CommonVisibleRom { cartridge_local_address }
        } else {
            GbaMachineArm7tdmiCurrentInstructionFetchStreamKind::Fallback
        };

        Self {
            access_width,
            access_region,
            kind,
            instruction_address,
        }
    }

    fn matches(
        self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> bool {
        self.instruction_address == access_width.aligned_address(address) && self.access_width == access_width
    }

    fn consume_opcode_bits(
        self,
        memory_view: &mut GbaMachineArm7tdmiMemoryView<'_>,
        prefetched_opcode_state: Option<GbaMachineArm7tdmiPrefetchedOpcodeState>,
    ) -> Result<u32, DolrusError> {
        let opcode_bits = match prefetched_opcode_state {
            Some(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(prefetched_opcode_bits)) => prefetched_opcode_bits,
            Some(GbaMachineArm7tdmiPrefetchedOpcodeState::AddressOnly) | None => self.load_stream_opcode_bits(memory_view)?,
        };
        if matches!(self.kind, GbaMachineArm7tdmiCurrentInstructionFetchStreamKind::Bios)
            && memory_view
                .instruction_runtime_state
                .instruction_fetch_pending()
        {
            memory_view
                .memory_map
                .latch_bios_sequential_prefetch_word(self.instruction_address, self.access_width.byte_count())?;
        }
        if let Some(instruction_cycle_counter) = memory_view
            .instruction_runtime_state
            .instruction_cycle_counter
            .as_mut()
        {
            instruction_cycle_counter.record_current_instruction_fetch_with_current_timing_surface()?;
        }

        Ok(opcode_bits)
    }

    fn load_stream_opcode_bits(
        self,
        memory_view: &mut GbaMachineArm7tdmiMemoryView<'_>,
    ) -> Result<u32, DolrusError> {
        match self.kind {
            GbaMachineArm7tdmiCurrentInstructionFetchStreamKind::Bios => {
                memory_view
                    .memory_map
                    .load_cpu_visible_bios_value(self.instruction_address, self.access_width, true)
            }
            GbaMachineArm7tdmiCurrentInstructionFetchStreamKind::CommonMapped => memory_view
                .memory_map
                .load_common_mapped_opcode_bits(self.instruction_address, self.access_width),
            GbaMachineArm7tdmiCurrentInstructionFetchStreamKind::CommonVisibleRom { cartridge_local_address } => memory_view
                .memory_map
                .load_common_visible_rom_opcode_bits_for_local_address(cartridge_local_address, self.access_width),
            GbaMachineArm7tdmiCurrentInstructionFetchStreamKind::Fallback => memory_view
                .memory_map
                .load_sequential_fetch_opcode_bits(self.instruction_address, self.access_width),
        }
    }

    fn matches_instruction_context(
        self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> bool {
        self.instruction_address == instruction_address && self.access_width == execution_mode_access_width(execution_mode)
    }
}

impl GbaMachineArm7tdmiDataLoadAccess {
    fn classify(
        memory_view: &GbaMachineArm7tdmiMemoryView<'_>,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Self {
        let kind = classify_data_load_access_kind(memory_view, address, access_width);
        Self { access_width, address, kind }
    }

    fn load_value(
        self,
        memory_view: &mut GbaMachineArm7tdmiMemoryView<'_>,
    ) -> Result<u32, DolrusError> {
        match self.kind {
            GbaMachineArm7tdmiDataLoadAccessKind::Bios {
                current_instruction_executes_in_bios,
            } => memory_view
                .memory_map
                .load_cpu_visible_bios_value(self.address, self.access_width, current_instruction_executes_in_bios),
            GbaMachineArm7tdmiDataLoadAccessKind::CommonMapped => memory_view
                .memory_map
                .load_common_mapped_value(self.address, self.access_width),
            GbaMachineArm7tdmiDataLoadAccessKind::CommonVisibleRom { cartridge_local_address } => memory_view
                .memory_map
                .load_common_visible_rom_value_for_local_address(cartridge_local_address, self.access_width),
            GbaMachineArm7tdmiDataLoadAccessKind::Fallback => match self.access_width {
                Arm7tdmiMemoryAccessWidth::Byte => memory_view.memory_map.load_byte_value(self.address),
                Arm7tdmiMemoryAccessWidth::Halfword => memory_view.memory_map.load_halfword_value(self.address),
                Arm7tdmiMemoryAccessWidth::Word => memory_view.memory_map.load_word_value(self.address),
            },
        }
    }
}

impl GbaMachineArm7tdmiDataStoreAccess {
    fn classify(
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Self {
        let kind = classify_data_store_access_kind(address, access_width);
        Self {
            access_width,
            address,
            value,
            kind,
        }
    }

    fn store_common_mapped_value(
        self,
        memory_view: &mut GbaMachineArm7tdmiMemoryView<'_>,
    ) -> Result<(), DolrusError> {
        memory_view
            .memory_map
            .store_common_mapped_value(self.address, self.access_width, self.value)?;
        memory_view.invalidate_arm7tdmi_decode_cache_for_work_ram_write(self.address, self.access_width);
        Ok(())
    }
}

impl Drop for GbaMachineArm7tdmiExecutionContext<'_> {
    fn drop(&mut self) {
        if !self.memory_view.instruction_runtime_state.is_idle() {
            self.memory_view.instruction_runtime_state.reset();
        }
    }
}

impl GbaMachine {
    pub(super) fn invalidate_arm7tdmi_decode_cache_for_work_ram_write(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) {
        self.invalidate_arm7tdmi_decode_cache_for_work_ram_write_range(address, access_width.byte_count());
    }

    pub(super) fn invalidate_arm7tdmi_decode_cache_for_work_ram_write_range(
        &mut self,
        address: u32,
        byte_count: u32,
    ) {
        self.arm7tdmi_block_store
            .invalidate_work_ram_write_range_and_preserve_current_active_cursor(&mut self.arm7tdmi_active_block_cursor, address, byte_count);
        self.arm7tdmi_decode_cache
            .invalidate_work_ram_write_range(address, byte_count);
    }

    #[cfg(test)]
    pub(crate) fn with_arm7tdmi_memory<ResultValue>(
        &mut self,
        callback: impl FnOnce(&mut dyn Arm7tdmiMemory) -> Result<ResultValue, DolrusError>,
    ) -> Result<ResultValue, DolrusError> {
        self.with_arm7tdmi_execution_context(|_register_file, memory| callback(memory))
    }

    #[cfg(test)]
    pub(crate) fn with_arm7tdmi_execution_context<ResultValue>(
        &mut self,
        callback: impl FnOnce(&mut ArmRegisterFile, &mut GbaMachineArm7tdmiMemoryView<'_>) -> Result<ResultValue, DolrusError>,
    ) -> Result<ResultValue, DolrusError> {
        let mut execution_context = self.begin_arm7tdmi_execution_context();
        let register_file = &mut *execution_context.register_file;
        let memory_view = &mut execution_context.memory_view;
        callback(register_file, memory_view)
    }

    pub(crate) fn begin_arm7tdmi_execution_context(&mut self) -> GbaMachineArm7tdmiExecutionContext<'_> {
        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let (instruction_audio_mmio_snapshot_halfword_scratch, instruction_audio_mmio_write_event_scratch) =
            self.runtime_scratch.instruction_audio_mmio_replay_scratch();

        GbaMachineArm7tdmiExecutionContext {
            register_file: &mut self.arm7tdmi_register_file,
            memory_view: GbaMachineArm7tdmiMemoryView {
                audio_controller: &mut self.audio_controller,
                audio_dma_bindings: &mut self.audio_dma_bindings,
                arm7tdmi_active_block_cursor: &mut self.arm7tdmi_active_block_cursor,
                arm7tdmi_block_store: &mut self.arm7tdmi_block_store,
                arm7tdmi_decode_cache: &mut self.arm7tdmi_decode_cache,
                arm7tdmi_execution_diagnostics: self.arm7tdmi_execution_diagnostics.memory_view(),
                arm7tdmi_irq_entry_delay_remaining_cycles: &mut self.arm7tdmi_irq_entry_delay_remaining_cycles,
                arm7tdmi_low_power_state: &mut self.arm7tdmi_low_power_state,
                active_game_pak_irq_entry_delay_cycles: &mut self.active_game_pak_irq_entry_delay_cycles,
                dma_controller: &mut self.dma_controller,
                input_controller: &mut self.input_controller,
                instruction_runtime_state: &mut self.arm7tdmi_instruction_runtime_state,
                instruction_audio_mmio_snapshot_halfword_scratch,
                instruction_audio_mmio_write_event_scratch,
                runtime_deadline_cache: &mut self.runtime_deadline_cache,
                memory_map: &mut self.memory_map,
                arm7tdmi_timing_surface: &mut self.arm7tdmi_timing_surface,
                arm7tdmi_timing_surface_generation: &mut self.arm7tdmi_timing_surface_generation,
                pending_game_pak_irq_entry_delay_cycles: &mut self.pending_game_pak_irq_entry_delay_cycles,
                ppu_controller: &mut self.ppu_controller,
                serial_controller: &mut self.serial_controller,
                timer_controller: &mut self.timer_controller,
            },
        }
    }
}

impl Arm7tdmiMemory for GbaMachineArm7tdmiMemoryView<'_> {
    fn load_data_byte_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        let data_load_access = GbaMachineArm7tdmiDataLoadAccess::classify(self, address, Arm7tdmiMemoryAccessWidth::Byte);
        let loaded_value = data_load_access.load_value(self)?;
        self.finish_data_load(data_load_access, loaded_value)?;
        Ok(loaded_value)
    }

    fn load_byte_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        let current_load = self.prepare_current_load(address, Arm7tdmiMemoryAccessWidth::Byte)?;

        let loaded_value = if self
            .instruction_runtime_state
            .current_instruction_address()
            .is_some()
            && is_bios_address(address)
        {
            self.memory_map
                .load_cpu_visible_bios_value(address, Arm7tdmiMemoryAccessWidth::Byte, self.current_instruction_executes_in_bios())
        } else {
            self.memory_map.load_byte_value(address)
        }?;
        self.finish_current_load(current_load, address, Arm7tdmiMemoryAccessWidth::Byte, loaded_value)?;
        Ok(loaded_value)
    }

    fn load_data_halfword_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        let data_load_access = GbaMachineArm7tdmiDataLoadAccess::classify(self, address, Arm7tdmiMemoryAccessWidth::Halfword);
        let loaded_value = data_load_access.load_value(self)?;
        self.finish_data_load(data_load_access, loaded_value)?;
        Ok(loaded_value)
    }

    fn load_halfword_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        let current_load = self.prepare_current_load(address, Arm7tdmiMemoryAccessWidth::Halfword)?;

        let loaded_value = if self
            .instruction_runtime_state
            .current_instruction_address()
            .is_some()
            && is_bios_address(address)
        {
            self.memory_map
                .load_cpu_visible_bios_value(address, Arm7tdmiMemoryAccessWidth::Halfword, self.current_instruction_executes_in_bios())
        } else {
            self.memory_map.load_halfword_value(address)
        }?;
        self.finish_current_load(current_load, address, Arm7tdmiMemoryAccessWidth::Halfword, loaded_value)?;
        Ok(loaded_value)
    }

    fn load_data_word_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        let loaded_value =
            if let Some(synthetic_no_bios_irq_handler_value) = self.synthetic_no_bios_irq_handler_data_load(address, Arm7tdmiMemoryAccessWidth::Word)? {
                synthetic_no_bios_irq_handler_value
            } else {
                let data_load_access = GbaMachineArm7tdmiDataLoadAccess::classify(self, address, Arm7tdmiMemoryAccessWidth::Word);
                let loaded_value = data_load_access.load_value(self)?;
                self.finish_data_load(data_load_access, loaded_value)?;
                return Ok(loaded_value);
            };
        self.record_data_load_timing(address, Arm7tdmiMemoryAccessWidth::Word)?;
        self.record_recent_data_load(address, Arm7tdmiMemoryAccessWidth::Word, loaded_value);
        Ok(loaded_value)
    }

    fn load_word_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        let current_load = self.prepare_current_load(address, Arm7tdmiMemoryAccessWidth::Word)?;

        let loaded_value =
            if let Some(synthetic_no_bios_irq_handler_value) = self.synthetic_no_bios_irq_handler_data_load(address, Arm7tdmiMemoryAccessWidth::Word)? {
                synthetic_no_bios_irq_handler_value
            } else if self
                .instruction_runtime_state
                .current_instruction_address()
                .is_some()
                && is_bios_address(address)
            {
                self.memory_map
                    .load_cpu_visible_bios_value(address, Arm7tdmiMemoryAccessWidth::Word, self.current_instruction_executes_in_bios())?
            } else {
                self.memory_map.load_word_value(address)?
            };
        self.finish_current_load(current_load, address, Arm7tdmiMemoryAccessWidth::Word, loaded_value)?;
        Ok(loaded_value)
    }

    fn store_data_byte_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        let data_store_access = GbaMachineArm7tdmiDataStoreAccess::classify(address, Arm7tdmiMemoryAccessWidth::Byte, value);
        if data_store_access.kind == GbaMachineArm7tdmiDataStoreAccessKind::CommonMapped {
            data_store_access.store_common_mapped_value(self)?;
            return self.finish_data_store(data_store_access);
        }

        self.store_byte(address, value as u8)?;
        self.record_store_timing(address, Arm7tdmiMemoryAccessWidth::Byte)
    }

    fn store_byte_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store_data_byte_value(address, value)
    }

    fn store_data_halfword_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        let data_store_access = GbaMachineArm7tdmiDataStoreAccess::classify(address, Arm7tdmiMemoryAccessWidth::Halfword, value);
        if data_store_access.kind == GbaMachineArm7tdmiDataStoreAccessKind::CommonMapped {
            data_store_access.store_common_mapped_value(self)?;
            return self.finish_data_store(data_store_access);
        }

        let aligned_address = Arm7tdmiMemoryAccessWidth::Halfword.aligned_address(address);
        self.store_halfword(aligned_address, value as u16)?;
        self.record_store_timing(address, Arm7tdmiMemoryAccessWidth::Halfword)
    }

    fn store_halfword_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store_data_halfword_value(address, value)
    }

    fn store_data_word_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        let data_store_access = GbaMachineArm7tdmiDataStoreAccess::classify(address, Arm7tdmiMemoryAccessWidth::Word, value);
        if data_store_access.kind == GbaMachineArm7tdmiDataStoreAccessKind::CommonMapped {
            data_store_access.store_common_mapped_value(self)?;
            return self.finish_data_store(data_store_access);
        }

        let aligned_address = Arm7tdmiMemoryAccessWidth::Word.aligned_address(address);
        if matches!(
            local_io_register_offset(aligned_address),
            Ok(register_offset) if audio_mmio_word_register_offset(register_offset)
        ) {
            self.route_audio_mmio_word_store(aligned_address, value)?;
        } else {
            let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
            self.store_halfword(aligned_address, u16::from_le_bytes([byte_0, byte_1]))?;
            self.store_halfword(next_halfword_address(aligned_address)?, u16::from_le_bytes([byte_2, byte_3]))?;
        }

        self.record_store_timing(address, Arm7tdmiMemoryAccessWidth::Word)
    }

    fn store_word_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store_data_word_value(address, value)
    }

    fn load(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => self.load_byte_value(address),
            Arm7tdmiMemoryAccessWidth::Halfword => self.load_halfword_value(address),
            Arm7tdmiMemoryAccessWidth::Word => self.load_word_value(address),
        }
    }

    fn store(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => self.store_byte_value(address, value),
            Arm7tdmiMemoryAccessWidth::Halfword => self.store_halfword_value(address, value),
            Arm7tdmiMemoryAccessWidth::Word => self.store_word_value(address, value),
        }
    }
}

impl GbaMachineArm7tdmiMemoryView<'_> {
    fn prepare_current_load(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<Option<GbaMachineArm7tdmiCurrentInstructionFetchStream>, DolrusError> {
        let current_instruction_fetch_stream = self
            .current_instruction_fetch_stream()
            .filter(|fetch_stream| fetch_stream.matches(address, access_width));
        if let Some(fetch_stream) = current_instruction_fetch_stream {
            if matches!(fetch_stream.kind, GbaMachineArm7tdmiCurrentInstructionFetchStreamKind::Bios)
                && self.instruction_runtime_state.instruction_fetch_pending()
            {
                self.memory_map
                    .latch_bios_sequential_prefetch_word(fetch_stream.instruction_address, fetch_stream.access_width.byte_count())?;
            }
        }
        Ok(current_instruction_fetch_stream)
    }

    fn finish_current_load(
        &mut self,
        current_instruction_fetch_stream: Option<GbaMachineArm7tdmiCurrentInstructionFetchStream>,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        loaded_value: u32,
    ) -> Result<(), DolrusError> {
        if let Some(current_instruction_fetch_stream) = current_instruction_fetch_stream {
            let _ = current_instruction_fetch_stream;
            if let Some(instruction_cycle_counter) = self
                .instruction_runtime_state
                .instruction_cycle_counter
                .as_mut()
            {
                instruction_cycle_counter.record_current_instruction_fetch_with_current_timing_surface()?;
            }
        } else {
            self.record_data_load_timing(address, access_width)?;
            self.record_recent_data_load(address, access_width, loaded_value);
        }
        Ok(())
    }

    fn finish_data_load(
        &mut self,
        data_load_access: GbaMachineArm7tdmiDataLoadAccess,
        loaded_value: u32,
    ) -> Result<(), DolrusError> {
        self.record_data_load_timing(data_load_access.address, data_load_access.access_width)?;
        self.record_recent_data_load(data_load_access.address, data_load_access.access_width, loaded_value);
        Ok(())
    }

    fn finish_data_store(
        &mut self,
        data_store_access: GbaMachineArm7tdmiDataStoreAccess,
    ) -> Result<(), DolrusError> {
        self.record_recent_data_store(data_store_access.address, data_store_access.access_width, data_store_access.value);
        self.record_recent_work_ram_write(data_store_access.address, data_store_access.access_width, data_store_access.value);
        self.record_store_timing_with_current_timing_surface(data_store_access.address, data_store_access.access_width)
    }

    pub(crate) fn load_current_opcode_bits(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        prefetched_opcode_state: Option<GbaMachineArm7tdmiPrefetchedOpcodeState>,
    ) -> Result<u32, DolrusError> {
        let current_instruction_fetch_stream = self
            .current_instruction_fetch_stream()
            .filter(|fetch_stream| fetch_stream.matches_instruction_context(instruction_address, execution_mode))
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "GBA ARM7TDMI current opcode fetch at 0x{instruction_address:08X} in {:?} mode requires an active cached fetch stream",
                    execution_mode
                ))
            })?;
        current_instruction_fetch_stream.consume_opcode_bits(self, prefetched_opcode_state)
    }

    fn synthetic_no_bios_irq_handler_data_load(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<Option<u32>, DolrusError> {
        if access_width != Arm7tdmiMemoryAccessWidth::Word
            || access_width.aligned_address(address) != GBA_NO_BIOS_IRQ_HANDLER_CALLBACK_LITERAL_ADDRESS
            || !matches!(
                self.instruction_runtime_state
                    .current_instruction_execution_mode(),
                Some(ArmExecutionMode::Arm)
            )
        {
            return Ok(None);
        }

        let Some(current_instruction_address) = self.instruction_runtime_state.current_instruction_address() else {
            return Ok(None);
        };
        if !no_bios_irq_handler_window_contains(current_instruction_address) || self.memory_map.bios_loaded()? {
            return Ok(None);
        }

        let handler_pointer = self
            .memory_map
            .load(GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)?;
        if handler_pointer != GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS {
            return Ok(None);
        }

        let handler_window_is_cleared = no_bios_irq_handler_window_matches_fill_value(self.memory_map, 0x0000_0000)?;
        let handler_window_is_uninitialized = no_bios_irq_handler_window_matches_fill_value(self.memory_map, 0xFFFF_FFFF)?;
        if !handler_window_is_cleared && !handler_window_is_uninitialized {
            return Ok(None);
        }

        self.memory_map
            .load(GBA_SHARED_CALLBACK_ENTRY_WORD_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
            .map(Some)
    }

    pub(crate) fn begin_instruction_cycle_counting(
        &mut self,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    ) -> Result<(), DolrusError> {
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let current_instruction_fetch_stream = GbaMachineArm7tdmiCurrentInstructionFetchStream::build(&self.memory_map, instruction_address, execution_mode);
        self.instruction_runtime_state.current_instruction_fetch_stream = Some(current_instruction_fetch_stream);
        self.instruction_runtime_state.instruction_cycle_counter = Some(GbaMachineArm7tdmiInstructionCycleCounter::new_with_timing_surface(
            fetch_kind,
            instruction_address,
            execution_mode,
            current_instruction_fetch_stream.access_width,
            current_instruction_fetch_stream.access_region,
            game_pak_prefetch_state,
            *self.arm7tdmi_timing_surface,
        ));
        self.instruction_runtime_state
            .instruction_audio_mmio_replay_tracker = None;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn begin_materialized_instruction_cycle_counting(
        &mut self,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    ) -> Result<(), DolrusError> {
        self.begin_materialized_instruction_cycle_counting_with_fetch_facts(
            fetch_kind,
            instruction_address,
            execution_mode_access_width(execution_mode),
            GbaMachineArm7tdmiAccessRegion::from_address(instruction_address),
            execution_mode,
            game_pak_prefetch_state,
        )
    }

    pub(crate) fn begin_materialized_instruction_cycle_counting_with_fetch_facts(
        &mut self,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        instruction_address: u32,
        instruction_access_width: Arm7tdmiMemoryAccessWidth,
        instruction_access_region: GbaMachineArm7tdmiAccessRegion,
        execution_mode: ArmExecutionMode,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    ) -> Result<(), DolrusError> {
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        self.instruction_runtime_state.current_instruction_fetch_stream = None;
        self.instruction_runtime_state.instruction_cycle_counter = Some(GbaMachineArm7tdmiInstructionCycleCounter::new_with_timing_surface(
            fetch_kind,
            instruction_address,
            execution_mode,
            instruction_access_width,
            instruction_access_region,
            game_pak_prefetch_state,
            *self.arm7tdmi_timing_surface,
        ));
        self.instruction_runtime_state
            .instruction_audio_mmio_replay_tracker = None;
        Ok(())
    }

    pub(crate) fn record_materialized_current_opcode_fetch(&mut self) -> Result<(), DolrusError> {
        let Some(instruction_cycle_counter) = self
            .instruction_runtime_state
            .instruction_cycle_counter
            .as_mut()
        else {
            return Err(DolrusError::new(
                "GBA ARM7TDMI materialized opcode fetch requires active instruction cycle counting",
            ));
        };
        instruction_cycle_counter.record_current_instruction_fetch_with_current_timing_surface()
    }

    pub(crate) fn finish_instruction_cycle_counting(&mut self) -> Result<GbaMachineArm7tdmiInstructionTimingOutcome, DolrusError> {
        self.instruction_runtime_state.current_instruction_fetch_stream = None;
        let timing_outcome = self
            .instruction_runtime_state
            .instruction_cycle_counter
            .take()
            .map(GbaMachineArm7tdmiInstructionCycleCounter::finish)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle counting was not initialized"))?;
        Ok(timing_outcome)
    }

    pub(crate) fn finish_instruction_audio_mmio_replay_plan(&mut self) -> Option<GbaMachineInstructionAudioMmioReplayPlan> {
        self.instruction_runtime_state
            .instruction_audio_mmio_replay_tracker
            .take()
            .map(GbaMachineInstructionAudioMmioReplayTracker::finish)
    }

    pub(crate) fn record_control_transfer_pipeline_refill(
        &mut self,
        target_instruction_address: u32,
        target_execution_mode: ArmExecutionMode,
    ) -> Result<(), DolrusError> {
        let Some(instruction_cycle_counter) = self
            .instruction_runtime_state
            .instruction_cycle_counter
            .as_mut()
        else {
            return Ok(());
        };
        instruction_cycle_counter.record_control_transfer_pipeline_refill_with_current_timing_surface(target_instruction_address, target_execution_mode)
    }

    pub(crate) fn record_prefetchable_wait_cycles(
        &mut self,
        cycle_count: u32,
    ) -> Result<(), DolrusError> {
        let Some(instruction_cycle_counter) = self
            .instruction_runtime_state
            .instruction_cycle_counter
            .as_mut()
        else {
            return Ok(());
        };
        instruction_cycle_counter.record_prefetchable_wait_cycles_with_current_timing_surface(cycle_count)
    }

    pub(crate) fn buffer_block_transfer_prefetch_overlap(&mut self) {
        let Some(instruction_cycle_counter) = self
            .instruction_runtime_state
            .instruction_cycle_counter
            .as_mut()
        else {
            return;
        };

        instruction_cycle_counter.buffer_block_transfer_prefetch_overlap();
    }

    pub(crate) fn record_data_access_fetch_penalty(&mut self) -> Result<(), DolrusError> {
        let Some(instruction_cycle_counter) = self
            .instruction_runtime_state
            .instruction_cycle_counter
            .as_mut()
        else {
            return Ok(());
        };
        instruction_cycle_counter.record_data_access_fetch_penalty_with_current_timing_surface()
    }

    pub(crate) fn record_block_data_transfer_timing_correction(
        &mut self,
        load_operation: bool,
        transfer_word_count: u8,
    ) -> Result<(), DolrusError> {
        let Some(instruction_cycle_counter) = self
            .instruction_runtime_state
            .instruction_cycle_counter
            .as_mut()
        else {
            return Ok(());
        };
        instruction_cycle_counter.record_block_data_transfer_timing_correction_with_current_timing_surface(load_operation, transfer_word_count)
    }

    fn store_byte(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        let aligned_halfword_address = address & !1;
        if is_system_control_address(aligned_halfword_address) {
            self.block_instruction_audio_mmio_replay_if_started();
            if !self.current_instruction_executes_in_bios() {
                return Ok(());
            }

            self.memory_map.with_io_register_bank_mut(|register_bank| {
                if address & 0x1 == 0 {
                    write_post_boot_flag(register_bank, value)
                } else {
                    write_halt_control_byte(register_bank, value, self.arm7tdmi_low_power_state)
                }
            })?;
            self.record_recent_data_store(address, Arm7tdmiMemoryAccessWidth::Byte, u32::from(value));
            return Ok(());
        }

        let machine_owned_mmio_kind = machine_owned_mmio_halfword_kind(aligned_halfword_address);
        if machine_owned_mmio_kind == Some(GbaMachineOwnedMmioHalfwordKind::Audio) {
            let register_offset = local_io_register_offset(address)?;
            self.record_audio_mmio_write(GbaMachineInstructionAudioMmioWriteKind::Byte { register_offset, value })?;
            self.memory_map.with_io_register_bank_mut(|register_bank| {
                self.audio_controller
                    .write_mmio_byte(register_bank, register_offset, value)
            })?;
            self.record_recent_data_store(address, Arm7tdmiMemoryAccessWidth::Byte, u32::from(value));
            return Ok(());
        }

        if machine_owned_mmio_kind.is_none() {
            if local_io_register_offset(address).is_ok() {
                self.block_instruction_audio_mmio_replay_if_started();
            }
            return self.store_non_mmio_value(address, Arm7tdmiMemoryAccessWidth::Byte, u32::from(value));
        }

        let current_halfword = self.read_io_halfword(aligned_halfword_address)?;
        let next_halfword = if address & 0x1 == 0 {
            (current_halfword & 0xFF00) | u16::from(value)
        } else {
            (current_halfword & 0x00FF) | (u16::from(value) << 8)
        };
        if machine_owned_mmio_kind == Some(GbaMachineOwnedMmioHalfwordKind::Dma) {
            self.block_instruction_audio_mmio_replay_if_started();
            self.route_machine_owned_mmio_halfword_store(aligned_halfword_address, next_halfword)?;
            self.record_recent_data_store(address, Arm7tdmiMemoryAccessWidth::Byte, u32::from(value));
            return Ok(());
        }

        self.block_instruction_audio_mmio_replay_if_started();
        let audio_controller = &mut self.audio_controller;
        let input_controller = &mut self.input_controller;
        let ppu_controller = &mut self.ppu_controller;
        let serial_controller = &mut self.serial_controller;
        let timer_controller = &mut self.timer_controller;
        let runtime_deadline_cache = &mut self.runtime_deadline_cache;
        let irq_entry_delay_remaining_cycles = &mut self.arm7tdmi_irq_entry_delay_remaining_cycles;
        let active_game_pak_irq_entry_delay_cycles = &mut self.active_game_pak_irq_entry_delay_cycles;
        let pending_game_pak_irq_entry_delay_cycles = &mut self.pending_game_pak_irq_entry_delay_cycles;
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            store_machine_mmio_halfword(
                audio_controller,
                input_controller,
                ppu_controller,
                serial_controller,
                timer_controller,
                runtime_deadline_cache,
                irq_entry_delay_remaining_cycles,
                active_game_pak_irq_entry_delay_cycles,
                pending_game_pak_irq_entry_delay_cycles,
                register_bank,
                aligned_halfword_address,
                next_halfword,
            )
        })?;
        self.record_recent_data_store(address, Arm7tdmiMemoryAccessWidth::Byte, u32::from(value));
        Ok(())
    }

    fn store_halfword(
        &mut self,
        aligned_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        if is_system_control_address(aligned_address) {
            self.block_instruction_audio_mmio_replay_if_started();
            if !self.current_instruction_executes_in_bios() {
                return Ok(());
            }

            self.memory_map
                .with_io_register_bank_mut(|register_bank| write_system_control_halfword(register_bank, value, self.arm7tdmi_low_power_state))?;
            self.record_recent_data_store(aligned_address, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(value));
            return Ok(());
        }

        if let Ok(register_offset) = local_io_register_offset(aligned_address) {
            let register_kind = machine_owned_mmio_halfword_kind_for_register_offset(register_offset);
            if register_kind == Some(GbaMachineOwnedMmioHalfwordKind::Audio) {
                self.record_audio_mmio_write(GbaMachineInstructionAudioMmioWriteKind::Halfword { register_offset, value })?;
            } else {
                self.block_instruction_audio_mmio_replay_if_started();
            }

            if register_kind == Some(GbaMachineOwnedMmioHalfwordKind::Dma) {
                self.route_machine_owned_mmio_halfword_store(aligned_address, value)?;
                self.record_recent_data_store(aligned_address, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(value));
                return Ok(());
            }

            let audio_controller = &mut self.audio_controller;
            let input_controller = &mut self.input_controller;
            let ppu_controller = &mut self.ppu_controller;
            let serial_controller = &mut self.serial_controller;
            let timer_controller = &mut self.timer_controller;
            let runtime_deadline_cache = &mut self.runtime_deadline_cache;
            let irq_entry_delay_remaining_cycles = &mut self.arm7tdmi_irq_entry_delay_remaining_cycles;
            let active_game_pak_irq_entry_delay_cycles = &mut self.active_game_pak_irq_entry_delay_cycles;
            let pending_game_pak_irq_entry_delay_cycles = &mut self.pending_game_pak_irq_entry_delay_cycles;
            self.memory_map.with_io_register_bank_mut(|register_bank| {
                store_machine_mmio_halfword(
                    audio_controller,
                    input_controller,
                    ppu_controller,
                    serial_controller,
                    timer_controller,
                    runtime_deadline_cache,
                    irq_entry_delay_remaining_cycles,
                    active_game_pak_irq_entry_delay_cycles,
                    pending_game_pak_irq_entry_delay_cycles,
                    register_bank,
                    aligned_address,
                    value,
                )
            })?;
            self.record_recent_data_store(aligned_address, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(value));
            return Ok(());
        }

        self.store_non_mmio_value(aligned_address, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(value))
    }

    fn route_machine_owned_mmio_halfword_store(
        &mut self,
        aligned_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        let register_offset = local_io_register_offset(aligned_address)?;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| match machine_owned_mmio_halfword_kind_for_register_offset(register_offset) {
                Some(GbaMachineOwnedMmioHalfwordKind::Dma) => {
                    self.dma_controller
                        .write_mmio_halfword(register_bank, register_offset, value)?;
                    let dma_channel_id = dma_channel_id_for_register_offset(register_offset).ok_or_else(|| {
                        DolrusError::new(format!(
                            "GBA machine ARM7TDMI DMA MMIO register offset 0x{register_offset:04X} does not map to a DMA channel"
                        ))
                    })?;
                    refresh_audio_dma_binding_for_channel(register_bank, self.audio_dma_bindings, dma_channel_id)
                }
                None => Err(DolrusError::new(format!(
                    "GBA machine ARM7TDMI MMIO address 0x{aligned_address:08X} is not routed through a controller-owned halfword dispatch"
                ))),
                Some(other_kind) => Err(DolrusError::new(format!(
                    "GBA machine ARM7TDMI DMA-routed MMIO address 0x{aligned_address:08X} unexpectedly resolved to non-DMA owner {:?}",
                    other_kind
                ))),
            })?;
        self.refresh_arm7tdmi_irq_entry_delay_from_register_bank()
    }

    fn route_audio_mmio_word_store(
        &mut self,
        aligned_address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        let register_offset = local_io_register_offset(aligned_address)?;
        self.record_audio_mmio_write(GbaMachineInstructionAudioMmioWriteKind::Word { register_offset, value })?;
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            if !audio_mmio_word_register_offset(register_offset) {
                return Err(DolrusError::new(format!(
                    "GBA machine ARM7TDMI MMIO word address 0x{aligned_address:08X} is not routed through the audio controller"
                )));
            }

            self.audio_controller
                .write_mmio_word(register_bank, register_offset, value)
        })?;
        self.record_recent_data_store(aligned_address, Arm7tdmiMemoryAccessWidth::Word, value);
        Ok(())
    }

    fn read_io_halfword(
        &self,
        aligned_address: u32,
    ) -> Result<u16, DolrusError> {
        let register_offset = local_io_register_offset(aligned_address)?;
        let register_bank = self.memory_map.io_register_bank()?;
        Ok(register_bank.read_local_halfword_fast(register_offset))
    }

    fn refresh_arm7tdmi_irq_entry_delay_from_register_bank(&mut self) -> Result<(), DolrusError> {
        let irq_entry_delay_remaining_cycles = &mut *self.arm7tdmi_irq_entry_delay_remaining_cycles;
        let active_game_pak_irq_entry_delay_cycles = &mut *self.active_game_pak_irq_entry_delay_cycles;
        let pending_game_pak_irq_entry_delay_cycles = &mut *self.pending_game_pak_irq_entry_delay_cycles;
        let memory_map = &self.memory_map;
        memory_map.with_io_register_bank(|register_bank| {
            synchronize_arm7tdmi_irq_entry_delay_from_register_bank(
                register_bank,
                irq_entry_delay_remaining_cycles,
                active_game_pak_irq_entry_delay_cycles,
                pending_game_pak_irq_entry_delay_cycles,
            );
            Ok(())
        })
    }

    fn refresh_arm7tdmi_irq_entry_delay_if_interrupt_control_write(
        &mut self,
        aligned_address: u32,
    ) -> Result<(), DolrusError> {
        if !touches_interrupt_control_halfword(aligned_address) {
            return Ok(());
        }

        self.refresh_arm7tdmi_irq_entry_delay_from_register_bank()
    }

    fn refresh_arm7tdmi_timing_surface_from_register_bank_if_needed(&mut self) -> Result<(), DolrusError> {
        let register_bank = self.memory_map.io_register_bank()?;
        let waitstate_timing_generation = register_bank.waitstate_timing_generation();
        if *self.arm7tdmi_timing_surface_generation == waitstate_timing_generation {
            return Ok(());
        }

        *self.arm7tdmi_timing_surface = GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank);
        *self.arm7tdmi_timing_surface_generation = waitstate_timing_generation;
        Ok(())
    }

    fn store_non_mmio_value(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        let game_pak_interrupt_requested = self
            .memory_map
            .store_with_game_pak_interrupt_reporting(address, access_width, value)?;
        self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(address, access_width);
        self.refresh_arm7tdmi_irq_entry_delay_if_interrupt_control_write(access_width.aligned_address(address))?;
        if game_pak_interrupt_requested.requested() {
            self.request_game_pak_interrupt_from_memory_side_effect(game_pak_interrupt_requested.additional_irq_entry_delay_cycles())?;
        }
        self.record_recent_data_store(address, access_width, value);
        self.record_recent_work_ram_write(address, access_width, value);

        Ok(())
    }

    fn record_recent_work_ram_write(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) {
        let Some((instruction_address, execution_mode)) = self.instruction_runtime_state.current_instruction_context() else {
            return;
        };

        self.arm7tdmi_execution_diagnostics
            .record_work_ram_write(execution_mode, instruction_address, access_width, address, value);
    }

    fn record_recent_data_load(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) {
        let Some((instruction_address, execution_mode)) = self.instruction_runtime_state.current_instruction_context() else {
            return;
        };

        self.arm7tdmi_execution_diagnostics
            .record_data_load(execution_mode, instruction_address, access_width, address, value);
    }

    fn record_recent_data_store(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) {
        let Some((instruction_address, execution_mode)) = self.instruction_runtime_state.current_instruction_context() else {
            return;
        };

        self.arm7tdmi_execution_diagnostics
            .record_data_store(execution_mode, instruction_address, access_width, address, value);
    }

    pub(super) fn invalidate_arm7tdmi_decode_cache_for_work_ram_write(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) {
        self.invalidate_arm7tdmi_decode_cache_for_work_ram_write_range(address, access_width.byte_count());
    }

    pub(super) fn invalidate_arm7tdmi_decode_cache_for_work_ram_write_range(
        &mut self,
        address: u32,
        byte_count: u32,
    ) {
        self.arm7tdmi_block_store
            .invalidate_work_ram_write_range_and_preserve_current_active_cursor(self.arm7tdmi_active_block_cursor, address, byte_count);
        self.arm7tdmi_decode_cache
            .invalidate_work_ram_write_range(address, byte_count);
    }

    fn request_game_pak_interrupt_from_memory_side_effect(
        &mut self,
        additional_irq_entry_delay_cycles: u32,
    ) -> Result<(), DolrusError> {
        let irq_entry_delay_remaining_cycles = &mut *self.arm7tdmi_irq_entry_delay_remaining_cycles;
        let active_game_pak_irq_entry_delay_cycles = &mut *self.active_game_pak_irq_entry_delay_cycles;
        let pending_game_pak_irq_entry_delay_cycles = &mut *self.pending_game_pak_irq_entry_delay_cycles;
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            request_game_pak_interrupt_from_register_bank(
                register_bank,
                irq_entry_delay_remaining_cycles,
                active_game_pak_irq_entry_delay_cycles,
                pending_game_pak_irq_entry_delay_cycles,
                additional_irq_entry_delay_cycles,
            );
            Ok(())
        })?;
        self.runtime_deadline_cache.invalidate_irq_delay_source();
        Ok(())
    }

    fn record_data_load_timing(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        let Some(instruction_cycle_counter) = self
            .instruction_runtime_state
            .instruction_cycle_counter
            .as_mut()
        else {
            return Ok(());
        };

        instruction_cycle_counter.record_data_load_with_current_timing_surface(address, access_width)?;

        Ok(())
    }

    fn record_store_timing(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let post_store_timing_surface = *self.arm7tdmi_timing_surface;
        let Some(instruction_cycle_counter) = self
            .instruction_runtime_state
            .instruction_cycle_counter
            .as_mut()
        else {
            return Ok(());
        };
        instruction_cycle_counter.record_data_store_with_post_store_timing_surface(address, access_width, post_store_timing_surface)?;
        self.flush_audio_mmio_replay_store_timing()?;

        Ok(())
    }

    fn record_store_timing_with_current_timing_surface(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        let Some(instruction_cycle_counter) = self
            .instruction_runtime_state
            .instruction_cycle_counter
            .as_mut()
        else {
            return Ok(());
        };

        instruction_cycle_counter.record_data_store_with_current_timing_surface(address, access_width)?;
        self.flush_audio_mmio_replay_store_timing()?;

        Ok(())
    }

    fn block_instruction_audio_mmio_replay_if_started(&mut self) {
        if let Some(replay_tracker) = self
            .instruction_runtime_state
            .instruction_audio_mmio_replay_tracker
            .as_mut()
        {
            replay_tracker.block_replay();
        }
    }

    fn record_audio_mmio_write(
        &mut self,
        write_kind: GbaMachineInstructionAudioMmioWriteKind,
    ) -> Result<(), DolrusError> {
        if self
            .instruction_runtime_state
            .instruction_cycle_counter
            .is_none()
        {
            return Ok(());
        }

        if self
            .instruction_runtime_state
            .instruction_audio_mmio_replay_tracker
            .is_none()
        {
            let audio_controller_snapshot = self.audio_controller.clone();
            self.instruction_audio_mmio_snapshot_halfword_scratch.reset();
            self.instruction_audio_mmio_write_event_scratch.reset();
            let audio_mmio_snapshot = self
                .memory_map
                .with_io_register_bank(|register_bank| capture_audio_mmio_snapshot(register_bank, self.instruction_audio_mmio_snapshot_halfword_scratch))?;
            self.instruction_runtime_state
                .instruction_audio_mmio_replay_tracker = Some(GbaMachineInstructionAudioMmioReplayTracker::new(audio_controller_snapshot, audio_mmio_snapshot));
        }

        if let Some(replay_tracker) = self
            .instruction_runtime_state
            .instruction_audio_mmio_replay_tracker
            .as_mut()
        {
            replay_tracker.record_pending_write(write_kind, self.instruction_audio_mmio_write_event_scratch);
        }

        Ok(())
    }

    fn flush_audio_mmio_replay_store_timing(&mut self) -> Result<(), DolrusError> {
        let Some(replay_tracker) = self
            .instruction_runtime_state
            .instruction_audio_mmio_replay_tracker
            .as_mut()
        else {
            return Ok(());
        };
        if !replay_tracker.has_pending_writes() {
            return Ok(());
        }

        let cycle_offset = self
            .instruction_runtime_state
            .instruction_cycle_counter
            .as_ref()
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI audio MMIO replay flush requires an active instruction cycle counter"))?
            .total_cycle_count();
        replay_tracker.flush_pending_writes(cycle_offset, self.instruction_audio_mmio_write_event_scratch);
        Ok(())
    }

    fn current_instruction_fetch_stream(&self) -> Option<GbaMachineArm7tdmiCurrentInstructionFetchStream> {
        self.instruction_runtime_state.current_instruction_fetch_stream
    }

    fn current_instruction_executes_in_bios(&self) -> bool {
        matches!(
            self.instruction_runtime_state.current_instruction_address(),
            Some(instruction_address) if is_bios_address(instruction_address)
        )
    }
}

const fn execution_mode_access_width(execution_mode: ArmExecutionMode) -> Arm7tdmiMemoryAccessWidth {
    match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    }
}

const fn is_bios_address(address: u32) -> bool {
    normalized_bus_address(address) <= GBA_BIOS_END_ADDRESS
}

fn classify_data_load_access_kind(
    memory_view: &GbaMachineArm7tdmiMemoryView<'_>,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> GbaMachineArm7tdmiDataLoadAccessKind {
    if memory_view
        .instruction_runtime_state
        .current_instruction_address()
        .is_some()
        && is_bios_address(address)
    {
        return GbaMachineArm7tdmiDataLoadAccessKind::Bios {
            current_instruction_executes_in_bios: memory_view.current_instruction_executes_in_bios(),
        };
    }

    if data_load_supports_common_direct_access(address, access_width) {
        if is_common_mapped_region_address(address) {
            return GbaMachineArm7tdmiDataLoadAccessKind::CommonMapped;
        }

        if let Some(cartridge_local_address) = memory_view.memory_map.common_visible_rom_local_address(address) {
            return GbaMachineArm7tdmiDataLoadAccessKind::CommonVisibleRom { cartridge_local_address };
        }
    }

    GbaMachineArm7tdmiDataLoadAccessKind::Fallback
}

const fn classify_data_store_access_kind(
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> GbaMachineArm7tdmiDataStoreAccessKind {
    if data_store_supports_common_direct_access(address, access_width) && is_common_mapped_region_address(address) {
        return GbaMachineArm7tdmiDataStoreAccessKind::CommonMapped;
    }

    GbaMachineArm7tdmiDataStoreAccessKind::Fallback
}

const fn normalized_bus_address(address: u32) -> u32 {
    address & GBA_BUS_ADDRESS_MASK
}

const fn normalized_region_index(address: u32) -> u32 {
    (address >> 24) & 0xF
}

const fn is_common_mapped_region_address(address: u32) -> bool {
    matches!(normalized_region_index(address), 0x02 | 0x03 | 0x05 | 0x06 | 0x07)
}

const fn data_load_supports_common_direct_access(
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> bool {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => true,
        Arm7tdmiMemoryAccessWidth::Halfword => (address & 1) == 0,
        Arm7tdmiMemoryAccessWidth::Word => (address & 3) == 0,
    }
}

const fn data_store_supports_common_direct_access(
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> bool {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => true,
        Arm7tdmiMemoryAccessWidth::Halfword => (address & 1) == 0,
        Arm7tdmiMemoryAccessWidth::Word => (address & 3) == 0,
    }
}

fn no_bios_irq_handler_window_contains(instruction_address: u32) -> bool {
    instruction_address >= GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
        && instruction_address
            < GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + GBA_NO_BIOS_IRQ_HANDLER_WINDOW_WORD_COUNT * Arm7tdmiMemoryAccessWidth::Word.byte_count()
}

fn no_bios_irq_handler_window_matches_fill_value(
    memory_map: &mut GbaMemoryMap,
    expected_word: u32,
) -> Result<bool, DolrusError> {
    for window_word_index in 0..GBA_NO_BIOS_IRQ_HANDLER_WINDOW_WORD_COUNT {
        let window_word_address = GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + window_word_index * 4;
        if memory_map.load(window_word_address, Arm7tdmiMemoryAccessWidth::Word)? != expected_word {
            return Ok(false);
        }
    }

    Ok(true)
}

const fn is_system_control_address(address: u32) -> bool {
    address == GBA_IO_START_ADDRESS + GBA_IO_REGISTER_POSTFLG_OFFSET as u32
}

fn touches_interrupt_control_halfword(aligned_address: u32) -> bool {
    matches!(
        local_io_register_offset(aligned_address),
        Ok(GBA_IO_REGISTER_IE_OFFSET | GBA_IO_REGISTER_IF_OFFSET | GBA_IO_REGISTER_IME_OFFSET)
    )
}
