mod arm7tdmi_active_block_tail;
mod arm7tdmi_active_tail_current_execution;
mod arm7tdmi_bios_synthesis;
mod arm7tdmi_block_execution_region;
mod arm7tdmi_block_lookup_lane;
mod arm7tdmi_block_memory_plan;
mod arm7tdmi_block_store;
mod arm7tdmi_block_transfer_address;
mod arm7tdmi_block_transfer_execution_plan;
mod arm7tdmi_block_transfer_surface_set;
mod arm7tdmi_bulk_memory_plan;
mod arm7tdmi_bulk_memory_plan_execution;
mod arm7tdmi_bulk_memory_plan_guard;
mod arm7tdmi_condition_failed_branch;
mod arm7tdmi_condition_failed_memory_plan;
mod arm7tdmi_decode_cache;
mod arm7tdmi_direct_safe_arm_block_transfer;
mod arm7tdmi_direct_safe_load_value;
mod arm7tdmi_direct_safe_memory_execution;
mod arm7tdmi_direct_safe_memory_operation;
mod arm7tdmi_direct_safe_memory_plan_miss;
mod arm7tdmi_direct_safe_memory_plan_miss_diagnostic;
mod arm7tdmi_direct_safe_thumb_block_transfer;
mod arm7tdmi_dma_store_target;
mod arm7tdmi_effect_block;
mod arm7tdmi_executable_span;
mod arm7tdmi_execution;
mod arm7tdmi_execution_diagnostics;
mod arm7tdmi_execution_region_facts;
mod arm7tdmi_instruction_addressing;
mod arm7tdmi_irq_delivery;
mod arm7tdmi_low_power_state;
mod arm7tdmi_memory;
mod arm7tdmi_performance_handler_kind;
mod arm7tdmi_prepared_block_memory_backend;
mod arm7tdmi_prepared_bulk_active_tail_backend;
mod arm7tdmi_prepared_bulk_execution;
mod arm7tdmi_prepared_bulk_runtime_contract;
mod arm7tdmi_prepared_bulk_static_backend;
mod arm7tdmi_prepared_dense_memory_backend;
mod arm7tdmi_prepared_direct_memory_backend;
mod arm7tdmi_prepared_effect_entry_backend;
pub(crate) mod arm7tdmi_prepared_effect_group_payload;
mod arm7tdmi_prepared_effect_group_serial_bulk_commit_bridge;
mod arm7tdmi_prepared_effect_group_serial_bulk_memory_commit;
pub(crate) mod arm7tdmi_prepared_execution_exit;
pub(crate) mod arm7tdmi_prepared_execution_image_entry;
mod arm7tdmi_prepared_register_backend;
pub(crate) mod arm7tdmi_prepared_runtime_window_lease;
mod arm7tdmi_prepared_static_entry_contract;
mod arm7tdmi_prepared_static_execution_block_trusted_exit;
mod arm7tdmi_prepared_terminal_branch_backend;
mod arm7tdmi_register_only_cached_instruction;
mod arm7tdmi_register_only_cached_run;
mod arm7tdmi_rom_block_warmup;
mod arm7tdmi_safe_io_store;
mod arm7tdmi_sequential_fetch_queue;
mod arm7tdmi_standard_execution_source;
mod arm7tdmi_store_value;
mod arm7tdmi_timing;
mod audio_dma_request;
pub(crate) mod audio_mmio_replay;
mod boot;
mod cartridge_hardware_state;
mod display_state;
mod dma_audio_binding;
mod dma_destination_store;
mod dma_service;
mod dma_source_memory;
mod execution_diagnostic_configuration;
mod execution_diagnostic_report;
mod frame_store;
mod game_pak;
mod hle_software_interrupt;
mod keypad;
mod machine_work_ram_write_helpers;
mod mmio_addressing;
mod mmio_ownership;
mod mmio_store;
mod no_bios_interrupt_wait;
mod recent_hle_software_interrupt_state;
mod runtime_deadline_cache;
mod runtime_scratch;
mod runtime_state;
mod scanline_output;
mod serial;
mod step;
mod system_control;
mod visible_frame;

#[cfg(test)]
mod arm7tdmi_boot_tests;
#[cfg(test)]
mod arm7tdmi_execution_tests;
#[cfg(test)]
mod arm7tdmi_memory_tests;
#[cfg(test)]
mod machine_integration_tests;

use common_errors::DolrusError;
use common_types::Arena;
use emulation_arm_core::{ArmExecutionMode, ArmProgramStatusRegister, ArmRegisterFile};
use emulation_gba_audio::GbaAudioController;
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaController};
use emulation_gba_firmware::GbaFirmwareImageKind;
use emulation_gba_input::GbaInputController;
use emulation_gba_memory::GbaMemoryMap;
use emulation_gba_ppu::GbaPpuController;
use emulation_gba_serial::GbaSerialController;
use emulation_gba_timers::GbaTimerController;

use self::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockCursor;
use self::arm7tdmi_block_store::GbaMachineArm7tdmiBlockStore;
pub use self::arm7tdmi_block_store::{
    GbaMachineArm7tdmiSharedRomBlockCache, GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShard, GbaMachineArm7tdmiStaticPreparedPayloadSource,
};
pub use self::arm7tdmi_bulk_memory_plan::{GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiBulkMemoryPlanImportSummary};
use self::arm7tdmi_decode_cache::GbaMachineArm7tdmiDecodeCache;
pub use self::arm7tdmi_decode_cache::GbaMachineArm7tdmiSharedRomDecodeCache;
pub use self::arm7tdmi_effect_block::{
    GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT, GbaMachineArm7tdmiImportedStaticPreparedImage, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
    GbaMachineArm7tdmiPreparedControlEntryImport, GbaMachineArm7tdmiPreparedMemoryEntryKind, GbaMachineArm7tdmiPreparedPayloadImportBatchGroup,
    GbaMachineArm7tdmiPreparedPayloadImportSummary, GbaMachineArm7tdmiPreparedPayloadImports, GbaMachineArm7tdmiPreparedRegisterEntryImport,
    GbaMachineArm7tdmiStaticPreparedImageIdentity,
};
use self::arm7tdmi_execution_diagnostics::GbaMachineArm7tdmiExecutionDiagnostics;
use self::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use self::arm7tdmi_memory::GbaMachineArm7tdmiInstructionRuntimeState;
use self::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload,
};
use self::arm7tdmi_sequential_fetch_queue::GbaMachineArm7tdmiSequentialFetchQueue;
use self::arm7tdmi_timing::{GbaMachineArm7tdmiGamePakPrefetchState, GbaMachineArm7tdmiTimingSurface};
use self::audio_mmio_replay::GbaMachinePendingInstructionAudioMmioReplay;
use self::frame_store::GbaMachineFrameStore;
use self::runtime_deadline_cache::GbaMachineRuntimeDeadlineCache;
use self::runtime_scratch::GbaMachineRuntimeScratch;
use self::step::prepared_static_block_memory_execution_block::GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockPayload;
use self::step::prepared_static_control_execution_block::GbaMachineArm7tdmiPreparedStaticControlExecutionBlockPayload;
use self::step::prepared_static_direct_memory_execution_block::GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockPayload;
use self::step::prepared_static_register_execution_block::GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload;
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiPerformanceCounters;

#[derive(Debug)]
pub struct GbaMachine {
    audio_controller: GbaAudioController,
    audio_dma_bindings: [Option<GbaDmaChannelId>; 2],
    arm7tdmi_audio_mmio_replay_overrun: Option<GbaMachinePendingInstructionAudioMmioReplay>,
    #[cfg(test)]
    arm7tdmi_active_block_burst_execution_count: u32,
    #[cfg(test)]
    arm7tdmi_runtime_safe_active_block_fast_execution_count: u32,
    #[cfg(test)]
    arm7tdmi_register_only_cached_execution_count: u32,
    #[cfg(test)]
    arm7tdmi_prepared_register_payload_execution_count: u32,
    #[cfg(test)]
    arm7tdmi_prepared_static_runtime_quiet_window_reuse_count: u32,
    #[cfg(test)]
    arm7tdmi_prepared_static_scalar_runtime_quiet_window_reuse_count: u32,
    #[cfg(test)]
    arm7tdmi_instruction_prepared_static_runtime_quiet_window_reuse_count: u32,
    #[cfg(test)]
    arm7tdmi_runtime_safe_active_block_loop_instruction_count: u32,
    #[cfg(test)]
    arm7tdmi_runtime_safe_active_block_active_cycle_flush_count: u32,
    #[cfg(test)]
    arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count: u32,
    #[cfg(test)]
    arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count: u32,
    #[cfg(test)]
    arm7tdmi_register_only_cached_block_run_count: u32,
    #[cfg(test)]
    arm7tdmi_register_only_cached_block_run_instruction_count: u32,
    #[cfg(test)]
    arm7tdmi_register_only_cached_block_run_fetch_queue_refresh_count: u32,
    #[cfg(test)]
    arm7tdmi_direct_safe_memory_plan_execution_count: u32,
    arm7tdmi_performance_counters: GbaMachineArm7tdmiPerformanceCounters,
    arm7tdmi_cycle_overrun: u32,
    arm7tdmi_execution_enabled: bool,
    arm7tdmi_irq_entry_delay_remaining_cycles: Option<u32>,
    arm7tdmi_execution_diagnostics: GbaMachineArm7tdmiExecutionDiagnostics,
    arm7tdmi_block_store: GbaMachineArm7tdmiBlockStore,
    arm7tdmi_prepared_static_register_execution_block_payload_arena: Box<Arena<GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockPayload>>,
    arm7tdmi_prepared_static_direct_memory_execution_block_payload_arena: Box<Arena<GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockPayload>>,
    arm7tdmi_prepared_static_control_execution_block_payload_arena: Box<Arena<GbaMachineArm7tdmiPreparedStaticControlExecutionBlockPayload>>,
    arm7tdmi_prepared_static_block_memory_execution_block_payload_arena: Box<Arena<GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockPayload>>,
    arm7tdmi_prepared_static_span_execution_block_payload_arena: Box<Arena<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload>>,
    arm7tdmi_static_prepared_image_identity: Option<GbaMachineArm7tdmiStaticPreparedImageIdentity>,
    arm7tdmi_cached_prepared_static_source: Box<GbaMachineArm7tdmiPreparedStaticBlockEntrySource>,
    arm7tdmi_active_block_cursor: GbaMachineArm7tdmiActiveBlockCursor,
    arm7tdmi_decode_cache: GbaMachineArm7tdmiDecodeCache,
    arm7tdmi_low_power_state: Option<GbaMachineArm7tdmiLowPowerState>,
    pending_no_bios_intr_wait_interrupt_mask: Option<u16>,
    pending_no_bios_intr_wait_return_state: Option<GbaMachineNoBiosIntrWaitReturnState>,
    arm7tdmi_sequential_fetch_queue: GbaMachineArm7tdmiSequentialFetchQueue,
    active_game_pak_irq_entry_delay_cycles: Option<u32>,
    pending_game_pak_irq_entry_delay_cycles: Option<u32>,
    arm7tdmi_cached_interrupt_control_generation: u32,
    arm7tdmi_cached_interrupt_enable: u16,
    arm7tdmi_cached_interrupt_request: u16,
    arm7tdmi_cached_master_interrupt_enable: u16,
    no_bios_irq_handler_active: bool,
    arm7tdmi_game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    arm7tdmi_next_instruction_fetch_is_sequential: bool,
    arm7tdmi_register_file: ArmRegisterFile,
    arm7tdmi_instruction_runtime_state: GbaMachineArm7tdmiInstructionRuntimeState,
    arm7tdmi_timing_surface: GbaMachineArm7tdmiTimingSurface,
    arm7tdmi_timing_surface_generation: u32,
    dma_controller: GbaDmaController,
    input_controller: GbaInputController,
    memory_map: GbaMemoryMap,
    staged_multiboot_payload_byte_count: usize,
    ppu_controller: GbaPpuController,
    serial_controller: GbaSerialController,
    timer_controller: GbaTimerController,
    frame_store: Box<GbaMachineFrameStore>,
    hle_fixed_return_timing_cache: Option<GbaMachineHleFixedReturnTimingCacheEntry>,
    sound_driver_get_jump_list_timing_cache: Option<GbaMachineSoundDriverGetJumpListTimingCacheEntry>,
    runtime_deadline_cache: GbaMachineRuntimeDeadlineCache,
    runtime_scratch: GbaMachineRuntimeScratch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineHleFixedReturnTimingCacheKey {
    execution_mode: ArmExecutionMode,
    instruction_region_index: u8,
    waitstate_control_raw: u16,
    ewram_halfword_waitstate_cycles: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineHleFixedReturnTimingCacheEntry {
    cycle_count: u32,
    key: GbaMachineHleFixedReturnTimingCacheKey,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineSoundDriverGetJumpListTimingCacheKey {
    fixed_return_key: GbaMachineHleFixedReturnTimingCacheKey,
    stack_pointer_region_index: u8,
    destination_region_index: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineSoundDriverGetJumpListTimingCacheEntry {
    cycle_count: u32,
    key: GbaMachineSoundDriverGetJumpListTimingCacheKey,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineNoBiosIntrWaitReturnState {
    saved_program_status_register: ArmProgramStatusRegister,
    link_register_value: u32,
}

impl GbaMachineNoBiosIntrWaitReturnState {
    pub(super) const fn new(
        saved_program_status_register: ArmProgramStatusRegister,
        link_register_value: u32,
    ) -> Self {
        Self {
            saved_program_status_register,
            link_register_value,
        }
    }

    pub(super) const fn saved_program_status_register(self) -> ArmProgramStatusRegister {
        self.saved_program_status_register
    }

    pub(super) const fn link_register_value(self) -> u32 {
        self.link_register_value
    }
}

impl GbaMachine {
    pub fn new() -> Result<Self, DolrusError> {
        let memory_map = GbaMemoryMap::new()?;
        let arm7tdmi_timing_surface = GbaMachineArm7tdmiTimingSurface::from_register_bank(memory_map.io_register_bank()?);
        let arm7tdmi_timing_surface_generation = memory_map.io_register_bank()?.waitstate_timing_generation();
        Ok(Self {
            audio_controller: GbaAudioController::new(),
            audio_dma_bindings: [None, None],
            arm7tdmi_audio_mmio_replay_overrun: None,
            #[cfg(test)]
            arm7tdmi_active_block_burst_execution_count: 0,
            #[cfg(test)]
            arm7tdmi_runtime_safe_active_block_fast_execution_count: 0,
            #[cfg(test)]
            arm7tdmi_register_only_cached_execution_count: 0,
            #[cfg(test)]
            arm7tdmi_prepared_register_payload_execution_count: 0,
            #[cfg(test)]
            arm7tdmi_prepared_static_runtime_quiet_window_reuse_count: 0,
            #[cfg(test)]
            arm7tdmi_prepared_static_scalar_runtime_quiet_window_reuse_count: 0,
            #[cfg(test)]
            arm7tdmi_instruction_prepared_static_runtime_quiet_window_reuse_count: 0,
            #[cfg(test)]
            arm7tdmi_runtime_safe_active_block_loop_instruction_count: 0,
            #[cfg(test)]
            arm7tdmi_runtime_safe_active_block_active_cycle_flush_count: 0,
            #[cfg(test)]
            arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count: 0,
            #[cfg(test)]
            arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count: 0,
            #[cfg(test)]
            arm7tdmi_register_only_cached_block_run_count: 0,
            #[cfg(test)]
            arm7tdmi_register_only_cached_block_run_instruction_count: 0,
            #[cfg(test)]
            arm7tdmi_register_only_cached_block_run_fetch_queue_refresh_count: 0,
            #[cfg(test)]
            arm7tdmi_direct_safe_memory_plan_execution_count: 0,
            arm7tdmi_performance_counters: GbaMachineArm7tdmiPerformanceCounters::default(),
            arm7tdmi_cycle_overrun: 0,
            arm7tdmi_execution_enabled: false,
            arm7tdmi_irq_entry_delay_remaining_cycles: None,
            arm7tdmi_execution_diagnostics: GbaMachineArm7tdmiExecutionDiagnostics::new(),
            arm7tdmi_block_store: GbaMachineArm7tdmiBlockStore::new(),
            arm7tdmi_prepared_static_register_execution_block_payload_arena: Box::new(Arena::new()),
            arm7tdmi_prepared_static_direct_memory_execution_block_payload_arena: Box::new(Arena::new()),
            arm7tdmi_prepared_static_control_execution_block_payload_arena: Box::new(Arena::new()),
            arm7tdmi_prepared_static_block_memory_execution_block_payload_arena: Box::new(Arena::new()),
            arm7tdmi_prepared_static_span_execution_block_payload_arena: Box::new(Arena::new()),
            arm7tdmi_static_prepared_image_identity: None,
            arm7tdmi_cached_prepared_static_source: Box::new(GbaMachineArm7tdmiPreparedStaticBlockEntrySource::default()),
            arm7tdmi_active_block_cursor: GbaMachineArm7tdmiActiveBlockCursor::default(),
            arm7tdmi_decode_cache: GbaMachineArm7tdmiDecodeCache::new(),
            arm7tdmi_low_power_state: None,
            pending_no_bios_intr_wait_interrupt_mask: None,
            pending_no_bios_intr_wait_return_state: None,
            arm7tdmi_sequential_fetch_queue: GbaMachineArm7tdmiSequentialFetchQueue::new(),
            active_game_pak_irq_entry_delay_cycles: None,
            pending_game_pak_irq_entry_delay_cycles: None,
            arm7tdmi_cached_interrupt_control_generation: 0,
            arm7tdmi_cached_interrupt_enable: 0,
            arm7tdmi_cached_interrupt_request: 0,
            arm7tdmi_cached_master_interrupt_enable: 0,
            no_bios_irq_handler_active: false,
            arm7tdmi_game_pak_prefetch_state: None,
            arm7tdmi_next_instruction_fetch_is_sequential: false,
            arm7tdmi_register_file: ArmRegisterFile::default(),
            arm7tdmi_instruction_runtime_state: GbaMachineArm7tdmiInstructionRuntimeState::new(),
            arm7tdmi_timing_surface,
            arm7tdmi_timing_surface_generation,
            dma_controller: GbaDmaController::new(),
            input_controller: GbaInputController::new(),
            memory_map,
            staged_multiboot_payload_byte_count: 0,
            ppu_controller: GbaPpuController::new(),
            serial_controller: GbaSerialController::new(),
            timer_controller: GbaTimerController::new(),
            frame_store: Box::new(GbaMachineFrameStore::new()),
            hle_fixed_return_timing_cache: None,
            sound_driver_get_jump_list_timing_cache: None,
            runtime_deadline_cache: GbaMachineRuntimeDeadlineCache::default(),
            runtime_scratch: GbaMachineRuntimeScratch::default(),
        })
    }

    #[cfg(test)]
    pub(crate) fn audio_mmio_replay_write_events<'scratch>(
        &'scratch self,
        replay_plan: &'scratch self::audio_mmio_replay::GbaMachineInstructionAudioMmioReplayPlan,
    ) -> &'scratch [self::audio_mmio_replay::GbaMachineInstructionAudioMmioWriteEvent] {
        replay_plan.write_events(self.runtime_scratch.instruction_audio_mmio_write_events())
    }

    pub fn load_bios_bytes(
        &mut self,
        bios_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.memory_map.load_bios_bytes(bios_bytes)
    }

    pub fn bios_checksum(&self) -> Result<Option<u32>, DolrusError> {
        self.memory_map.bios_checksum()
    }

    pub fn bios_image_kind(&self) -> Result<Option<GbaFirmwareImageKind>, DolrusError> {
        self.memory_map.bios_image_kind()
    }

    pub fn set_arm7tdmi_performance_counters_enabled(
        &mut self,
        enabled: bool,
    ) {
        self.arm7tdmi_performance_counters.set_enabled(enabled);
        self.arm7tdmi_decode_cache
            .set_performance_counters_enabled(enabled);
    }

    pub fn reset_arm7tdmi_performance_counters(&mut self) {
        self.arm7tdmi_performance_counters.reset_counts();
        self.arm7tdmi_decode_cache.reset_performance_counters();
    }

    pub fn arm7tdmi_performance_counters(&self) -> GbaMachineArm7tdmiPerformanceCounters {
        let mut performance_counters = self.arm7tdmi_performance_counters;
        let (shared_rom_decode_page_hit_count, shared_rom_decode_page_publish_count) = self.arm7tdmi_decode_cache.shared_rom_decode_page_counts();
        performance_counters.set_shared_rom_decode_page_counts(shared_rom_decode_page_hit_count, shared_rom_decode_page_publish_count);
        performance_counters
    }
}
