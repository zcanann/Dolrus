use std::collections::{HashMap, HashSet};

use crate::runtime_gba_linked_machine_stepper::RuntimeGbaLinkedMachineStepperDiagnostics;
use crate::{RuntimeGbaEffectGraphPreparedPackageStats, RuntimeGbaEffectGraphStartupSummaryPublication, RuntimeGbaEffectGraphStartupSummarySource};
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::{EffectGraphSummaryRecord, EffectInstructionSet};
use emulation_gba_machine::{
    GBA_MACHINE_DMA_ADDRESS_REGION_COUNT, GBA_MACHINE_DMA_CHANNEL_COUNT, GBA_MACHINE_DMA_REMAINING_UNIT_BUCKET_COUNT, GBA_MACHINE_DMA_SERVICE_TRIGGER_COUNT,
    GBA_MACHINE_DMA_TRANSFER_TIMING_COUNT, GBA_MACHINE_DMA_TRANSFER_WIDTH_COUNT, GBA_MACHINE_RUNTIME_BOUNDARY_DIAGNOSTIC_REASON_COUNT,
    GBA_MACHINE_RUNTIME_BOUNDARY_SPAN_BUCKET_COUNT, GbaMachine, GbaMachineArm7tdmiPerformanceCounters, GbaMachineDisplayState,
    GbaMachineEffectGraphRefinementSample, GbaMachineLowPowerState, GbaMachineRuntimeState, GbaMachineStepOutcome,
};
use emulation_session_orchestrator::GbaLinkedSessionStaticPreparedPayloadPublicationStats;

const GBA_DISPLAY_MODE_DIAGNOSTIC_BUCKET_COUNT: usize = 8;
const GBA_BITMAP_DIRECT_SCANLINE_MISS_REASON_DIAGNOSTIC_BUCKET_COUNT: usize = 7;
const EFFECT_GRAPH_STARTUP_SUMMARY_TOP_SAMPLE_COUNT: usize = 16;
const EFFECT_GRAPH_STARTUP_SUMMARY_TOP_SHAPE_SAMPLE_COUNT: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
struct RuntimeGbaEffectGraphStartupSummarySampleKey {
    instruction_address: u32,
    instruction_set: EffectInstructionSet,
}

impl RuntimeGbaEffectGraphStartupSummarySampleKey {
    const fn new(
        instruction_address: u32,
        instruction_set: EffectInstructionSet,
    ) -> Self {
        Self {
            instruction_address,
            instruction_set,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphStartupSummarySample {
    instruction_address: u32,
    instruction_set: EffectInstructionSet,
    count: u64,
}

impl RuntimeGbaEffectGraphStartupSummarySample {
    const fn new(
        key: RuntimeGbaEffectGraphStartupSummarySampleKey,
        count: u64,
    ) -> Self {
        Self {
            instruction_address: key.instruction_address,
            instruction_set: key.instruction_set,
            count,
        }
    }

    pub const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub const fn instruction_set(self) -> EffectInstructionSet {
        self.instruction_set
    }

    pub const fn count(self) -> u64 {
        self.count
    }

    #[cfg(test)]
    pub(crate) const fn new_for_test(
        instruction_address: u32,
        instruction_set: EffectInstructionSet,
        count: u64,
    ) -> Self {
        Self {
            instruction_address,
            instruction_set,
            count,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
struct RuntimeGbaEffectGraphStartupSummaryShapeSampleKey {
    source: RuntimeGbaEffectGraphStartupSummarySource,
    entry_address: u64,
    instruction_set: EffectInstructionSet,
}

impl RuntimeGbaEffectGraphStartupSummaryShapeSampleKey {
    const fn new(
        source: RuntimeGbaEffectGraphStartupSummarySource,
        summary_record: EffectGraphSummaryRecord,
    ) -> Self {
        Self {
            source,
            entry_address: summary_record.entry_address(),
            instruction_set: summary_record.instruction_set(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphStartupSummaryShapeSample {
    source: RuntimeGbaEffectGraphStartupSummarySource,
    summary_record: EffectGraphSummaryRecord,
    count: u64,
}

impl RuntimeGbaEffectGraphStartupSummaryShapeSample {
    const fn new(
        source: RuntimeGbaEffectGraphStartupSummarySource,
        summary_record: EffectGraphSummaryRecord,
        count: u64,
    ) -> Self {
        Self { source, summary_record, count }
    }

    pub const fn source(self) -> RuntimeGbaEffectGraphStartupSummarySource {
        self.source
    }

    pub const fn summary_record(self) -> EffectGraphSummaryRecord {
        self.summary_record
    }

    pub const fn count(self) -> u64 {
        self.count
    }

    #[cfg(test)]
    pub(crate) const fn new_for_test(
        source: RuntimeGbaEffectGraphStartupSummarySource,
        summary_record: EffectGraphSummaryRecord,
        count: u64,
    ) -> Self {
        Self { source, summary_record, count }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaLinkedSessionDiagnosticsSnapshot {
    step_chunk_count: u64,
    executed_arm7tdmi_instruction_count: u64,
    zero_instruction_step_chunk_count: u64,
    linked_stepper_serial_step_batch_count: u64,
    linked_stepper_serial_single_machine_step_batch_count: u64,
    linked_stepper_serial_tiny_window_step_batch_count: u64,
    linked_stepper_parallel_step_batch_count: u64,
    linked_stepper_serial_machine_step_count: u64,
    linked_stepper_parallel_machine_step_count: u64,
    linked_stepper_parallel_worker_dispatch_count: u64,
    linked_stepper_serial_step_elapsed_nanoseconds: u64,
    linked_stepper_parallel_batch_elapsed_nanoseconds: u64,
    linked_stepper_parallel_command_dispatch_elapsed_nanoseconds: u64,
    linked_stepper_parallel_coordinator_step_elapsed_nanoseconds: u64,
    linked_stepper_parallel_result_wait_elapsed_nanoseconds: u64,
    linked_stepper_parallel_worker_step_elapsed_nanoseconds: u64,
    linked_stepper_parallel_fastest_machine_step_elapsed_nanoseconds: u64,
    linked_stepper_parallel_slowest_machine_step_elapsed_nanoseconds: u64,
    linked_stepper_parallel_machine_step_imbalance_elapsed_nanoseconds: u64,
    completed_frame_handoff_count: u64,
    hblank_start_count: u64,
    vblank_entry_count: u64,
    vblank_exit_count: u64,
    serviced_dma_transfer_count: u64,
    dma_completed_channel_transfer_count: u64,
    dma_audio_mmio_replay_unsafe_transfer_count: u64,
    dma_service_trigger_counts: [u64; GBA_MACHINE_DMA_SERVICE_TRIGGER_COUNT],
    dma_transfer_timing_counts: [u64; GBA_MACHINE_DMA_TRANSFER_TIMING_COUNT],
    dma_channel_counts: [u64; GBA_MACHINE_DMA_CHANNEL_COUNT],
    dma_transfer_width_counts: [u64; GBA_MACHINE_DMA_TRANSFER_WIDTH_COUNT],
    dma_source_region_counts: [u64; GBA_MACHINE_DMA_ADDRESS_REGION_COUNT],
    dma_destination_region_counts: [u64; GBA_MACHINE_DMA_ADDRESS_REGION_COUNT],
    dma_remaining_transfer_unit_bucket_counts: [u64; GBA_MACHINE_DMA_REMAINING_UNIT_BUCKET_COUNT],
    hblank_dma_activation_count: u64,
    vblank_dma_activation_count: u64,
    special_dma_activation_count: u64,
    timer_overflow_count: u64,
    runtime_boundary_exact_cycle_count: u64,
    runtime_boundary_failed_eventless_advance_count: u64,
    runtime_boundary_hardware_chunk_count: u64,
    runtime_boundary_eventless_advance_count: u64,
    runtime_boundary_reason_counts: [u64; GBA_MACHINE_RUNTIME_BOUNDARY_DIAGNOSTIC_REASON_COUNT],
    runtime_boundary_span_bucket_counts: [u64; GBA_MACHINE_RUNTIME_BOUNDARY_SPAN_BUCKET_COUNT],
    arm7tdmi_performance_counters: GbaMachineArm7tdmiPerformanceCounters,
    all_machine_arm7tdmi_decode_cache_lookup_count: u64,
    all_machine_arm7tdmi_decode_cache_hit_count: u64,
    all_machine_arm7tdmi_rom_decode_cache_lookup_count: u64,
    all_machine_arm7tdmi_rom_decode_cache_hit_count: u64,
    all_machine_arm7tdmi_shared_rom_decode_page_hit_count: u64,
    all_machine_arm7tdmi_shared_rom_decode_page_publish_count: u64,
    all_machine_arm7tdmi_block_cache_lookup_count: u64,
    all_machine_arm7tdmi_block_cache_hit_count: u64,
    all_machine_arm7tdmi_rom_block_cache_lookup_count: u64,
    all_machine_arm7tdmi_rom_block_cache_hit_count: u64,
    all_machine_arm7tdmi_block_compile_attempt_count: u64,
    all_machine_arm7tdmi_block_compile_success_count: u64,
    all_machine_arm7tdmi_block_compile_negative_count: u64,
    all_machine_arm7tdmi_rom_block_compile_attempt_count: u64,
    all_machine_arm7tdmi_rom_block_compile_success_count: u64,
    all_machine_arm7tdmi_rom_block_compile_negative_count: u64,
    sampled_instruction_address_count: u64,
    unique_sampled_instruction_address_count: usize,
    repeated_instruction_address_streak: u64,
    max_repeated_instruction_address_streak: u64,
    effect_graph_startup_summary_probe_count: u64,
    effect_graph_startup_summary_hit_count: u64,
    effect_graph_startup_summary_miss_count: u64,
    effect_graph_startup_summary_arm_hit_count: u64,
    effect_graph_startup_summary_thumb_hit_count: u64,
    effect_graph_startup_summary_baseline_hit_count: u64,
    effect_graph_startup_summary_refined_hit_count: u64,
    effect_graph_startup_summary_executable_candidate_hit_count: u64,
    effect_graph_startup_summary_refined_executable_candidate_hit_count: u64,
    effect_graph_startup_summary_executable_candidate_instruction_count: u64,
    effect_graph_startup_summary_hit_samples: Vec<RuntimeGbaEffectGraphStartupSummarySample>,
    effect_graph_startup_summary_shape_samples: Vec<RuntimeGbaEffectGraphStartupSummaryShapeSample>,
    effect_graph_startup_summary_miss_samples: Vec<RuntimeGbaEffectGraphStartupSummarySample>,
    effect_graph_startup_prewarm_candidate_count: usize,
    effect_graph_startup_prewarm_candidate_instruction_count: u64,
    effect_graph_startup_prewarm_memory_tail_candidate_count: usize,
    effect_graph_startup_prewarm_success_count: usize,
    effect_graph_startup_prewarm_memory_tail_success_count: usize,
    effect_graph_startup_prewarm_memory_tail_direct_safe_success_count: usize,
    effect_graph_startup_prewarm_memory_tail_direct_safe_instruction_count: u64,
    effect_graph_startup_prewarm_memory_tail_direct_safe_max_instruction_count: u16,
    effect_graph_startup_prepared_package_count: usize,
    effect_graph_startup_prepared_register_only_package_count: usize,
    effect_graph_startup_prepared_memory_package_count: usize,
    effect_graph_startup_prepared_memory_package_with_local_register_producer_count: usize,
    effect_graph_startup_prepared_memory_package_without_local_register_producer_count: usize,
    effect_graph_startup_prepared_control_only_package_count: usize,
    effect_graph_startup_prepared_dynamic_exit_package_count: usize,
    effect_graph_startup_prepared_package_import_instruction_count: u64,
    effect_graph_startup_prepared_memory_package_import_instruction_count: u64,
    effect_graph_startup_prepared_max_package_import_instruction_count: u64,
    effect_graph_startup_prepared_selection_instruction_budget: u64,
    effect_graph_startup_prepared_selected_package_count: usize,
    effect_graph_startup_prepared_selected_memory_package_count: usize,
    effect_graph_startup_prepared_selected_control_package_count: usize,
    effect_graph_startup_prepared_selected_dynamic_exit_package_count: usize,
    effect_graph_startup_prepared_selected_package_import_instruction_count: u64,
    effect_graph_startup_prepared_selected_memory_package_import_instruction_count: u64,
    effect_graph_startup_prepared_skipped_dependency_package_count: usize,
    effect_graph_startup_prepared_skipped_budget_package_count: usize,
    effect_graph_startup_prepared_skipped_budget_import_instruction_count: u64,
    effect_graph_startup_static_import_publication_enabled: bool,
    effect_graph_startup_static_import_candidate_entry_count: usize,
    effect_graph_startup_static_import_candidate_register_entry_count: usize,
    effect_graph_startup_static_import_candidate_block_memory_entry_count: usize,
    effect_graph_startup_static_import_candidate_control_entry_count: usize,
    effect_graph_startup_static_import_selected_entry_count: usize,
    effect_graph_startup_static_import_selected_register_entry_count: usize,
    effect_graph_startup_static_import_selected_block_memory_entry_count: usize,
    effect_graph_startup_static_import_selected_control_entry_count: usize,
    effect_graph_startup_static_import_publication_budget_entry_count: usize,
    effect_graph_startup_static_import_publication_skipped_budget: bool,
    effect_graph_startup_static_import_prepared_entry_batch_count: usize,
    effect_graph_startup_static_import_prepared_register_entry_import_count: usize,
    effect_graph_startup_static_import_prepared_block_memory_entry_import_count: usize,
    effect_graph_startup_static_import_prepared_control_entry_import_count: usize,
    effect_graph_startup_static_import_payload_build_shard_count: usize,
    effect_graph_startup_static_import_payload_import_batch_count: usize,
    effect_graph_startup_static_import_payload_import_arm_payload_count: usize,
    effect_graph_startup_static_import_payload_import_thumb_payload_count: usize,
    effect_graph_startup_static_import_payload_import_first_instruction_address: Option<u32>,
    effect_graph_startup_static_import_payload_import_last_instruction_address: Option<u32>,
    effect_graph_startup_static_import_payload_import_first_page_index: Option<usize>,
    effect_graph_startup_static_import_payload_import_last_page_index: Option<usize>,
    effect_graph_startup_static_import_bulk_memory_plan_import_elapsed_nanoseconds: u64,
    effect_graph_startup_static_import_payload_build_elapsed_nanoseconds: u64,
    effect_graph_startup_static_import_payload_image_build_elapsed_nanoseconds: u64,
    effect_graph_startup_static_import_payload_image_install_elapsed_nanoseconds: u64,
    effect_graph_startup_static_import_payload_import_elapsed_nanoseconds: u64,
    effect_graph_refinement_publication_spawn_count: u64,
    effect_graph_refinement_publication_complete_count: u64,
    effect_graph_refinement_publication_skip_count: u64,
    effect_graph_refinement_publication_no_seed_window_count: u64,
    effect_graph_refinement_publication_insufficient_seed_window_count: u64,
    effect_graph_refinement_publication_pending: bool,
    effect_graph_refinement_publication_published: bool,
    effect_graph_refinement_publication_generation_count: usize,
    effect_graph_refinement_publication_generation_limit: usize,
    effect_graph_refinement_publication_seed_address_count: usize,
    effect_graph_refinement_publication_seeded_sample_count: u64,
    effect_graph_refinement_publication_ignored_sample_count: u64,
    effect_graph_refinement_publication_build_elapsed_nanoseconds: u64,
    effect_graph_refinement_publication_prewarm_candidate_count: usize,
    effect_graph_refinement_publication_prewarm_candidate_instruction_count: u64,
    effect_graph_refinement_publication_prewarm_memory_tail_candidate_count: usize,
    effect_graph_refinement_publication_prewarm_success_count: usize,
    effect_graph_refinement_publication_prewarm_memory_tail_success_count: usize,
    effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_success_count: usize,
    effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_instruction_count: u64,
    effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_max_instruction_count: u16,
    effect_graph_refinement_static_import_prepared_entry_batch_count: usize,
    effect_graph_refinement_static_import_prepared_register_entry_import_count: usize,
    effect_graph_refinement_static_import_prepared_block_memory_entry_import_count: usize,
    effect_graph_refinement_static_import_prepared_control_entry_import_count: usize,
    effect_graph_refinement_static_import_payload_build_shard_count: usize,
    effect_graph_refinement_static_import_payload_import_batch_count: usize,
    effect_graph_refinement_static_import_payload_import_arm_payload_count: usize,
    effect_graph_refinement_static_import_payload_import_thumb_payload_count: usize,
    effect_graph_refinement_static_import_payload_import_first_instruction_address: Option<u32>,
    effect_graph_refinement_static_import_payload_import_last_instruction_address: Option<u32>,
    effect_graph_refinement_static_import_payload_import_first_page_index: Option<usize>,
    effect_graph_refinement_static_import_payload_import_last_page_index: Option<usize>,
    effect_graph_refinement_static_import_bulk_memory_plan_import_elapsed_nanoseconds: u64,
    effect_graph_refinement_static_import_payload_build_elapsed_nanoseconds: u64,
    effect_graph_refinement_static_import_payload_image_build_elapsed_nanoseconds: u64,
    effect_graph_refinement_static_import_payload_image_install_elapsed_nanoseconds: u64,
    effect_graph_refinement_static_import_payload_import_elapsed_nanoseconds: u64,
    display_state_sample_count: u64,
    display_mode_sample_counts: [u64; GBA_DISPLAY_MODE_DIAGNOSTIC_BUCKET_COUNT],
    objects_enabled_sample_count: u64,
    any_window_enabled_sample_count: u64,
    object_window_enabled_sample_count: u64,
    blend_effect_active_sample_count: u64,
    bitmap_direct_scanline_hit_sample_count: u64,
    bitmap_direct_scanline_miss_sample_count: u64,
    bitmap_direct_scanline_miss_reason_sample_counts: [u64; GBA_BITMAP_DIRECT_SCANLINE_MISS_REASON_DIAGNOSTIC_BUCKET_COUNT],
    frame_publication_attempted_frame_count: u64,
    frame_publication_written_frame_count: u64,
    frame_publication_dropped_frame_count: u64,
    frame_publication_lock_miss_batch_count: u64,
    frame_publication_missing_console_slot_count: u64,
    frame_publication_busy_frame_slot_count: u64,
    frame_publication_borrowed_frame_slot_count: u64,
    execution_enabled: Option<bool>,
    current_instruction_address: Option<u32>,
    current_effect_graph_startup_summary_hit: Option<bool>,
    execution_mode_label: Option<String>,
    privilege_mode_label: Option<String>,
    irq_disabled: Option<bool>,
    low_power_state_label: Option<String>,
    pending_no_bios_intr_wait_interrupt_mask: Option<u16>,
    master_interrupt_enable_raw_value: Option<u16>,
    interrupt_enable_raw_value: Option<u16>,
    interrupt_request_raw_value: Option<u16>,
    enabled_pending_interrupt_raw_value: Option<u16>,
    post_boot_flag: Option<u8>,
    display_control_raw_value: Option<u16>,
    display_status_raw_value: Option<u16>,
    vertical_count: Option<u16>,
    backdrop_color_raw_value: Option<u16>,
    display_mode: Option<u8>,
    frame_select: Option<bool>,
    forced_blank: Option<bool>,
    enabled_background_mask: Option<u8>,
    objects_enabled: Option<bool>,
    any_window_enabled: Option<bool>,
    bitmap_direct_scanline_path_label: Option<String>,
    bitmap_direct_scanline_miss_reason_label: Option<String>,
    eeprom_command_label: Option<String>,
    eeprom_busy: Option<bool>,
    eeprom_settle_remaining_cycles: Option<u32>,
    eeprom_read_bits_remaining: Option<i8>,
    eeprom_read_bit_address: Option<u32>,
    eeprom_write_bit_address: Option<u32>,
    eeprom_storage_byte_count: Option<usize>,
    snapshot_error_message: Option<String>,
}

impl RuntimeGbaLinkedSessionDiagnosticsSnapshot {
    pub const fn step_chunk_count(&self) -> u64 {
        self.step_chunk_count
    }

    pub const fn executed_arm7tdmi_instruction_count(&self) -> u64 {
        self.executed_arm7tdmi_instruction_count
    }

    pub const fn zero_instruction_step_chunk_count(&self) -> u64 {
        self.zero_instruction_step_chunk_count
    }

    pub const fn linked_stepper_serial_step_batch_count(&self) -> u64 {
        self.linked_stepper_serial_step_batch_count
    }

    pub const fn linked_stepper_serial_single_machine_step_batch_count(&self) -> u64 {
        self.linked_stepper_serial_single_machine_step_batch_count
    }

    pub const fn linked_stepper_serial_tiny_window_step_batch_count(&self) -> u64 {
        self.linked_stepper_serial_tiny_window_step_batch_count
    }

    pub const fn linked_stepper_parallel_step_batch_count(&self) -> u64 {
        self.linked_stepper_parallel_step_batch_count
    }

    pub const fn linked_stepper_serial_machine_step_count(&self) -> u64 {
        self.linked_stepper_serial_machine_step_count
    }

    pub const fn linked_stepper_parallel_machine_step_count(&self) -> u64 {
        self.linked_stepper_parallel_machine_step_count
    }

    pub const fn linked_stepper_parallel_worker_dispatch_count(&self) -> u64 {
        self.linked_stepper_parallel_worker_dispatch_count
    }

    pub const fn linked_stepper_serial_step_elapsed_nanoseconds(&self) -> u64 {
        self.linked_stepper_serial_step_elapsed_nanoseconds
    }

    pub const fn linked_stepper_parallel_batch_elapsed_nanoseconds(&self) -> u64 {
        self.linked_stepper_parallel_batch_elapsed_nanoseconds
    }

    pub const fn linked_stepper_parallel_command_dispatch_elapsed_nanoseconds(&self) -> u64 {
        self.linked_stepper_parallel_command_dispatch_elapsed_nanoseconds
    }

    pub const fn linked_stepper_parallel_coordinator_step_elapsed_nanoseconds(&self) -> u64 {
        self.linked_stepper_parallel_coordinator_step_elapsed_nanoseconds
    }

    pub const fn linked_stepper_parallel_result_wait_elapsed_nanoseconds(&self) -> u64 {
        self.linked_stepper_parallel_result_wait_elapsed_nanoseconds
    }

    pub const fn linked_stepper_parallel_worker_step_elapsed_nanoseconds(&self) -> u64 {
        self.linked_stepper_parallel_worker_step_elapsed_nanoseconds
    }

    pub const fn linked_stepper_parallel_fastest_machine_step_elapsed_nanoseconds(&self) -> u64 {
        self.linked_stepper_parallel_fastest_machine_step_elapsed_nanoseconds
    }

    pub const fn linked_stepper_parallel_slowest_machine_step_elapsed_nanoseconds(&self) -> u64 {
        self.linked_stepper_parallel_slowest_machine_step_elapsed_nanoseconds
    }

    pub const fn linked_stepper_parallel_machine_step_imbalance_elapsed_nanoseconds(&self) -> u64 {
        self.linked_stepper_parallel_machine_step_imbalance_elapsed_nanoseconds
    }

    pub const fn completed_frame_handoff_count(&self) -> u64 {
        self.completed_frame_handoff_count
    }

    pub const fn hblank_start_count(&self) -> u64 {
        self.hblank_start_count
    }

    pub const fn vblank_entry_count(&self) -> u64 {
        self.vblank_entry_count
    }

    pub const fn vblank_exit_count(&self) -> u64 {
        self.vblank_exit_count
    }

    pub const fn serviced_dma_transfer_count(&self) -> u64 {
        self.serviced_dma_transfer_count
    }

    pub const fn dma_completed_channel_transfer_count(&self) -> u64 {
        self.dma_completed_channel_transfer_count
    }

    pub const fn dma_audio_mmio_replay_unsafe_transfer_count(&self) -> u64 {
        self.dma_audio_mmio_replay_unsafe_transfer_count
    }

    pub const fn dma_service_trigger_counts(&self) -> &[u64; GBA_MACHINE_DMA_SERVICE_TRIGGER_COUNT] {
        &self.dma_service_trigger_counts
    }

    pub const fn dma_transfer_timing_counts(&self) -> &[u64; GBA_MACHINE_DMA_TRANSFER_TIMING_COUNT] {
        &self.dma_transfer_timing_counts
    }

    pub const fn dma_channel_counts(&self) -> &[u64; GBA_MACHINE_DMA_CHANNEL_COUNT] {
        &self.dma_channel_counts
    }

    pub const fn dma_transfer_width_counts(&self) -> &[u64; GBA_MACHINE_DMA_TRANSFER_WIDTH_COUNT] {
        &self.dma_transfer_width_counts
    }

    pub const fn dma_source_region_counts(&self) -> &[u64; GBA_MACHINE_DMA_ADDRESS_REGION_COUNT] {
        &self.dma_source_region_counts
    }

    pub const fn dma_destination_region_counts(&self) -> &[u64; GBA_MACHINE_DMA_ADDRESS_REGION_COUNT] {
        &self.dma_destination_region_counts
    }

    pub const fn dma_remaining_transfer_unit_bucket_counts(&self) -> &[u64; GBA_MACHINE_DMA_REMAINING_UNIT_BUCKET_COUNT] {
        &self.dma_remaining_transfer_unit_bucket_counts
    }

    pub const fn hblank_dma_activation_count(&self) -> u64 {
        self.hblank_dma_activation_count
    }

    pub const fn vblank_dma_activation_count(&self) -> u64 {
        self.vblank_dma_activation_count
    }

    pub const fn special_dma_activation_count(&self) -> u64 {
        self.special_dma_activation_count
    }

    pub const fn timer_overflow_count(&self) -> u64 {
        self.timer_overflow_count
    }

    pub const fn runtime_boundary_exact_cycle_count(&self) -> u64 {
        self.runtime_boundary_exact_cycle_count
    }

    pub const fn runtime_boundary_failed_eventless_advance_count(&self) -> u64 {
        self.runtime_boundary_failed_eventless_advance_count
    }

    pub const fn runtime_boundary_hardware_chunk_count(&self) -> u64 {
        self.runtime_boundary_hardware_chunk_count
    }

    pub const fn runtime_boundary_eventless_advance_count(&self) -> u64 {
        self.runtime_boundary_eventless_advance_count
    }

    pub const fn runtime_boundary_reason_counts(&self) -> &[u64; GBA_MACHINE_RUNTIME_BOUNDARY_DIAGNOSTIC_REASON_COUNT] {
        &self.runtime_boundary_reason_counts
    }

    pub const fn runtime_boundary_span_bucket_counts(&self) -> &[u64; GBA_MACHINE_RUNTIME_BOUNDARY_SPAN_BUCKET_COUNT] {
        &self.runtime_boundary_span_bucket_counts
    }

    pub const fn arm7tdmi_performance_counters(&self) -> GbaMachineArm7tdmiPerformanceCounters {
        self.arm7tdmi_performance_counters
    }

    pub const fn all_machine_arm7tdmi_decode_cache_lookup_count(&self) -> u64 {
        self.all_machine_arm7tdmi_decode_cache_lookup_count
    }

    pub const fn all_machine_arm7tdmi_decode_cache_hit_count(&self) -> u64 {
        self.all_machine_arm7tdmi_decode_cache_hit_count
    }

    pub const fn all_machine_arm7tdmi_rom_decode_cache_lookup_count(&self) -> u64 {
        self.all_machine_arm7tdmi_rom_decode_cache_lookup_count
    }

    pub const fn all_machine_arm7tdmi_rom_decode_cache_hit_count(&self) -> u64 {
        self.all_machine_arm7tdmi_rom_decode_cache_hit_count
    }

    pub const fn all_machine_arm7tdmi_shared_rom_decode_page_hit_count(&self) -> u64 {
        self.all_machine_arm7tdmi_shared_rom_decode_page_hit_count
    }

    pub const fn all_machine_arm7tdmi_shared_rom_decode_page_publish_count(&self) -> u64 {
        self.all_machine_arm7tdmi_shared_rom_decode_page_publish_count
    }

    pub const fn all_machine_arm7tdmi_block_cache_lookup_count(&self) -> u64 {
        self.all_machine_arm7tdmi_block_cache_lookup_count
    }

    pub const fn all_machine_arm7tdmi_block_cache_hit_count(&self) -> u64 {
        self.all_machine_arm7tdmi_block_cache_hit_count
    }

    pub const fn all_machine_arm7tdmi_rom_block_cache_lookup_count(&self) -> u64 {
        self.all_machine_arm7tdmi_rom_block_cache_lookup_count
    }

    pub const fn all_machine_arm7tdmi_rom_block_cache_hit_count(&self) -> u64 {
        self.all_machine_arm7tdmi_rom_block_cache_hit_count
    }

    pub const fn all_machine_arm7tdmi_block_compile_attempt_count(&self) -> u64 {
        self.all_machine_arm7tdmi_block_compile_attempt_count
    }

    pub const fn all_machine_arm7tdmi_block_compile_success_count(&self) -> u64 {
        self.all_machine_arm7tdmi_block_compile_success_count
    }

    pub const fn all_machine_arm7tdmi_block_compile_negative_count(&self) -> u64 {
        self.all_machine_arm7tdmi_block_compile_negative_count
    }

    pub const fn all_machine_arm7tdmi_rom_block_compile_attempt_count(&self) -> u64 {
        self.all_machine_arm7tdmi_rom_block_compile_attempt_count
    }

    pub const fn all_machine_arm7tdmi_rom_block_compile_success_count(&self) -> u64 {
        self.all_machine_arm7tdmi_rom_block_compile_success_count
    }

    pub const fn all_machine_arm7tdmi_rom_block_compile_negative_count(&self) -> u64 {
        self.all_machine_arm7tdmi_rom_block_compile_negative_count
    }

    pub const fn sampled_instruction_address_count(&self) -> u64 {
        self.sampled_instruction_address_count
    }

    pub const fn unique_sampled_instruction_address_count(&self) -> usize {
        self.unique_sampled_instruction_address_count
    }

    pub const fn repeated_instruction_address_streak(&self) -> u64 {
        self.repeated_instruction_address_streak
    }

    pub const fn max_repeated_instruction_address_streak(&self) -> u64 {
        self.max_repeated_instruction_address_streak
    }

    pub const fn effect_graph_startup_summary_probe_count(&self) -> u64 {
        self.effect_graph_startup_summary_probe_count
    }

    pub const fn effect_graph_startup_summary_hit_count(&self) -> u64 {
        self.effect_graph_startup_summary_hit_count
    }

    pub const fn effect_graph_startup_summary_miss_count(&self) -> u64 {
        self.effect_graph_startup_summary_miss_count
    }

    pub const fn effect_graph_startup_summary_arm_hit_count(&self) -> u64 {
        self.effect_graph_startup_summary_arm_hit_count
    }

    pub const fn effect_graph_startup_summary_thumb_hit_count(&self) -> u64 {
        self.effect_graph_startup_summary_thumb_hit_count
    }

    pub const fn effect_graph_startup_summary_baseline_hit_count(&self) -> u64 {
        self.effect_graph_startup_summary_baseline_hit_count
    }

    pub const fn effect_graph_startup_summary_refined_hit_count(&self) -> u64 {
        self.effect_graph_startup_summary_refined_hit_count
    }

    pub const fn effect_graph_startup_summary_executable_candidate_hit_count(&self) -> u64 {
        self.effect_graph_startup_summary_executable_candidate_hit_count
    }

    pub const fn effect_graph_startup_summary_refined_executable_candidate_hit_count(&self) -> u64 {
        self.effect_graph_startup_summary_refined_executable_candidate_hit_count
    }

    pub const fn effect_graph_startup_summary_executable_candidate_instruction_count(&self) -> u64 {
        self.effect_graph_startup_summary_executable_candidate_instruction_count
    }

    pub fn effect_graph_startup_summary_hit_samples(&self) -> &[RuntimeGbaEffectGraphStartupSummarySample] {
        &self.effect_graph_startup_summary_hit_samples
    }

    pub fn effect_graph_startup_summary_shape_samples(&self) -> &[RuntimeGbaEffectGraphStartupSummaryShapeSample] {
        &self.effect_graph_startup_summary_shape_samples
    }

    pub fn effect_graph_startup_summary_miss_samples(&self) -> &[RuntimeGbaEffectGraphStartupSummarySample] {
        &self.effect_graph_startup_summary_miss_samples
    }

    pub const fn effect_graph_startup_prewarm_candidate_count(&self) -> usize {
        self.effect_graph_startup_prewarm_candidate_count
    }

    pub const fn effect_graph_startup_prewarm_candidate_instruction_count(&self) -> u64 {
        self.effect_graph_startup_prewarm_candidate_instruction_count
    }

    pub const fn effect_graph_startup_prewarm_memory_tail_candidate_count(&self) -> usize {
        self.effect_graph_startup_prewarm_memory_tail_candidate_count
    }

    pub const fn effect_graph_startup_prewarm_success_count(&self) -> usize {
        self.effect_graph_startup_prewarm_success_count
    }

    pub const fn effect_graph_startup_prewarm_memory_tail_success_count(&self) -> usize {
        self.effect_graph_startup_prewarm_memory_tail_success_count
    }

    pub const fn effect_graph_startup_prewarm_memory_tail_direct_safe_success_count(&self) -> usize {
        self.effect_graph_startup_prewarm_memory_tail_direct_safe_success_count
    }

    pub const fn effect_graph_startup_prewarm_memory_tail_direct_safe_instruction_count(&self) -> u64 {
        self.effect_graph_startup_prewarm_memory_tail_direct_safe_instruction_count
    }

    pub const fn effect_graph_startup_prewarm_memory_tail_direct_safe_max_instruction_count(&self) -> u16 {
        self.effect_graph_startup_prewarm_memory_tail_direct_safe_max_instruction_count
    }

    pub const fn effect_graph_startup_prepared_package_count(&self) -> usize {
        self.effect_graph_startup_prepared_package_count
    }

    pub const fn effect_graph_startup_prepared_register_only_package_count(&self) -> usize {
        self.effect_graph_startup_prepared_register_only_package_count
    }

    pub const fn effect_graph_startup_prepared_memory_package_count(&self) -> usize {
        self.effect_graph_startup_prepared_memory_package_count
    }

    pub const fn effect_graph_startup_prepared_memory_package_with_local_register_producer_count(&self) -> usize {
        self.effect_graph_startup_prepared_memory_package_with_local_register_producer_count
    }

    pub const fn effect_graph_startup_prepared_memory_package_without_local_register_producer_count(&self) -> usize {
        self.effect_graph_startup_prepared_memory_package_without_local_register_producer_count
    }

    pub const fn effect_graph_startup_prepared_control_only_package_count(&self) -> usize {
        self.effect_graph_startup_prepared_control_only_package_count
    }

    pub const fn effect_graph_startup_prepared_dynamic_exit_package_count(&self) -> usize {
        self.effect_graph_startup_prepared_dynamic_exit_package_count
    }

    pub const fn effect_graph_startup_prepared_package_import_instruction_count(&self) -> u64 {
        self.effect_graph_startup_prepared_package_import_instruction_count
    }

    pub const fn effect_graph_startup_prepared_memory_package_import_instruction_count(&self) -> u64 {
        self.effect_graph_startup_prepared_memory_package_import_instruction_count
    }

    pub const fn effect_graph_startup_prepared_max_package_import_instruction_count(&self) -> u64 {
        self.effect_graph_startup_prepared_max_package_import_instruction_count
    }

    pub const fn effect_graph_startup_prepared_selection_instruction_budget(&self) -> u64 {
        self.effect_graph_startup_prepared_selection_instruction_budget
    }

    pub const fn effect_graph_startup_prepared_selected_package_count(&self) -> usize {
        self.effect_graph_startup_prepared_selected_package_count
    }

    pub const fn effect_graph_startup_prepared_selected_memory_package_count(&self) -> usize {
        self.effect_graph_startup_prepared_selected_memory_package_count
    }

    pub const fn effect_graph_startup_prepared_selected_control_package_count(&self) -> usize {
        self.effect_graph_startup_prepared_selected_control_package_count
    }

    pub const fn effect_graph_startup_prepared_selected_dynamic_exit_package_count(&self) -> usize {
        self.effect_graph_startup_prepared_selected_dynamic_exit_package_count
    }

    pub const fn effect_graph_startup_prepared_selected_package_import_instruction_count(&self) -> u64 {
        self.effect_graph_startup_prepared_selected_package_import_instruction_count
    }

    pub const fn effect_graph_startup_prepared_selected_memory_package_import_instruction_count(&self) -> u64 {
        self.effect_graph_startup_prepared_selected_memory_package_import_instruction_count
    }

    pub const fn effect_graph_startup_prepared_skipped_dependency_package_count(&self) -> usize {
        self.effect_graph_startup_prepared_skipped_dependency_package_count
    }

    pub const fn effect_graph_startup_prepared_skipped_budget_package_count(&self) -> usize {
        self.effect_graph_startup_prepared_skipped_budget_package_count
    }

    pub const fn effect_graph_startup_prepared_skipped_budget_import_instruction_count(&self) -> u64 {
        self.effect_graph_startup_prepared_skipped_budget_import_instruction_count
    }

    pub const fn effect_graph_startup_static_import_publication_enabled(&self) -> bool {
        self.effect_graph_startup_static_import_publication_enabled
    }

    pub const fn effect_graph_startup_static_import_candidate_entry_count(&self) -> usize {
        self.effect_graph_startup_static_import_candidate_entry_count
    }

    pub const fn effect_graph_startup_static_import_candidate_register_entry_count(&self) -> usize {
        self.effect_graph_startup_static_import_candidate_register_entry_count
    }

    pub const fn effect_graph_startup_static_import_candidate_block_memory_entry_count(&self) -> usize {
        self.effect_graph_startup_static_import_candidate_block_memory_entry_count
    }

    pub const fn effect_graph_startup_static_import_candidate_control_entry_count(&self) -> usize {
        self.effect_graph_startup_static_import_candidate_control_entry_count
    }

    pub const fn effect_graph_startup_static_import_selected_entry_count(&self) -> usize {
        self.effect_graph_startup_static_import_selected_entry_count
    }

    pub const fn effect_graph_startup_static_import_selected_register_entry_count(&self) -> usize {
        self.effect_graph_startup_static_import_selected_register_entry_count
    }

    pub const fn effect_graph_startup_static_import_selected_block_memory_entry_count(&self) -> usize {
        self.effect_graph_startup_static_import_selected_block_memory_entry_count
    }

    pub const fn effect_graph_startup_static_import_selected_control_entry_count(&self) -> usize {
        self.effect_graph_startup_static_import_selected_control_entry_count
    }

    pub const fn effect_graph_startup_static_import_publication_budget_entry_count(&self) -> usize {
        self.effect_graph_startup_static_import_publication_budget_entry_count
    }

    pub const fn effect_graph_startup_static_import_publication_skipped_budget(&self) -> bool {
        self.effect_graph_startup_static_import_publication_skipped_budget
    }

    pub const fn effect_graph_startup_static_import_prepared_entry_batch_count(&self) -> usize {
        self.effect_graph_startup_static_import_prepared_entry_batch_count
    }

    pub const fn effect_graph_startup_static_import_prepared_register_entry_import_count(&self) -> usize {
        self.effect_graph_startup_static_import_prepared_register_entry_import_count
    }

    pub const fn effect_graph_startup_static_import_prepared_block_memory_entry_import_count(&self) -> usize {
        self.effect_graph_startup_static_import_prepared_block_memory_entry_import_count
    }

    pub const fn effect_graph_startup_static_import_prepared_control_entry_import_count(&self) -> usize {
        self.effect_graph_startup_static_import_prepared_control_entry_import_count
    }

    pub const fn effect_graph_startup_static_import_payload_build_shard_count(&self) -> usize {
        self.effect_graph_startup_static_import_payload_build_shard_count
    }

    pub const fn effect_graph_startup_static_import_payload_import_batch_count(&self) -> usize {
        self.effect_graph_startup_static_import_payload_import_batch_count
    }

    pub const fn effect_graph_startup_static_import_payload_import_arm_payload_count(&self) -> usize {
        self.effect_graph_startup_static_import_payload_import_arm_payload_count
    }

    pub const fn effect_graph_startup_static_import_payload_import_thumb_payload_count(&self) -> usize {
        self.effect_graph_startup_static_import_payload_import_thumb_payload_count
    }

    pub const fn effect_graph_startup_static_import_payload_import_first_instruction_address(&self) -> Option<u32> {
        self.effect_graph_startup_static_import_payload_import_first_instruction_address
    }

    pub const fn effect_graph_startup_static_import_payload_import_last_instruction_address(&self) -> Option<u32> {
        self.effect_graph_startup_static_import_payload_import_last_instruction_address
    }

    pub const fn effect_graph_startup_static_import_payload_import_first_page_index(&self) -> Option<usize> {
        self.effect_graph_startup_static_import_payload_import_first_page_index
    }

    pub const fn effect_graph_startup_static_import_payload_import_last_page_index(&self) -> Option<usize> {
        self.effect_graph_startup_static_import_payload_import_last_page_index
    }

    pub const fn effect_graph_startup_static_import_bulk_memory_plan_import_elapsed_nanoseconds(&self) -> u64 {
        self.effect_graph_startup_static_import_bulk_memory_plan_import_elapsed_nanoseconds
    }

    pub const fn effect_graph_startup_static_import_payload_build_elapsed_nanoseconds(&self) -> u64 {
        self.effect_graph_startup_static_import_payload_build_elapsed_nanoseconds
    }

    pub const fn effect_graph_startup_static_import_payload_image_build_elapsed_nanoseconds(&self) -> u64 {
        self.effect_graph_startup_static_import_payload_image_build_elapsed_nanoseconds
    }

    pub const fn effect_graph_startup_static_import_payload_image_install_elapsed_nanoseconds(&self) -> u64 {
        self.effect_graph_startup_static_import_payload_image_install_elapsed_nanoseconds
    }

    pub const fn effect_graph_startup_static_import_payload_import_elapsed_nanoseconds(&self) -> u64 {
        self.effect_graph_startup_static_import_payload_import_elapsed_nanoseconds
    }

    pub const fn effect_graph_refinement_publication_spawn_count(&self) -> u64 {
        self.effect_graph_refinement_publication_spawn_count
    }

    pub const fn effect_graph_refinement_publication_complete_count(&self) -> u64 {
        self.effect_graph_refinement_publication_complete_count
    }

    pub const fn effect_graph_refinement_publication_skip_count(&self) -> u64 {
        self.effect_graph_refinement_publication_skip_count
    }

    pub const fn effect_graph_refinement_publication_no_seed_window_count(&self) -> u64 {
        self.effect_graph_refinement_publication_no_seed_window_count
    }

    pub const fn effect_graph_refinement_publication_insufficient_seed_window_count(&self) -> u64 {
        self.effect_graph_refinement_publication_insufficient_seed_window_count
    }

    pub const fn effect_graph_refinement_publication_pending(&self) -> bool {
        self.effect_graph_refinement_publication_pending
    }

    pub const fn effect_graph_refinement_publication_published(&self) -> bool {
        self.effect_graph_refinement_publication_published
    }

    pub const fn effect_graph_refinement_publication_generation_count(&self) -> usize {
        self.effect_graph_refinement_publication_generation_count
    }

    pub const fn effect_graph_refinement_publication_generation_limit(&self) -> usize {
        self.effect_graph_refinement_publication_generation_limit
    }

    pub const fn effect_graph_refinement_publication_seed_address_count(&self) -> usize {
        self.effect_graph_refinement_publication_seed_address_count
    }

    pub const fn effect_graph_refinement_publication_seeded_sample_count(&self) -> u64 {
        self.effect_graph_refinement_publication_seeded_sample_count
    }

    pub const fn effect_graph_refinement_publication_ignored_sample_count(&self) -> u64 {
        self.effect_graph_refinement_publication_ignored_sample_count
    }

    pub const fn effect_graph_refinement_publication_build_elapsed_nanoseconds(&self) -> u64 {
        self.effect_graph_refinement_publication_build_elapsed_nanoseconds
    }

    pub const fn effect_graph_refinement_publication_prewarm_candidate_count(&self) -> usize {
        self.effect_graph_refinement_publication_prewarm_candidate_count
    }

    pub const fn effect_graph_refinement_publication_prewarm_candidate_instruction_count(&self) -> u64 {
        self.effect_graph_refinement_publication_prewarm_candidate_instruction_count
    }

    pub const fn effect_graph_refinement_publication_prewarm_memory_tail_candidate_count(&self) -> usize {
        self.effect_graph_refinement_publication_prewarm_memory_tail_candidate_count
    }

    pub const fn effect_graph_refinement_publication_prewarm_success_count(&self) -> usize {
        self.effect_graph_refinement_publication_prewarm_success_count
    }

    pub const fn effect_graph_refinement_publication_prewarm_memory_tail_success_count(&self) -> usize {
        self.effect_graph_refinement_publication_prewarm_memory_tail_success_count
    }

    pub const fn effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_success_count(&self) -> usize {
        self.effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_success_count
    }

    pub const fn effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_instruction_count(&self) -> u64 {
        self.effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_instruction_count
    }

    pub const fn effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_max_instruction_count(&self) -> u16 {
        self.effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_max_instruction_count
    }

    pub const fn effect_graph_refinement_static_import_prepared_entry_batch_count(&self) -> usize {
        self.effect_graph_refinement_static_import_prepared_entry_batch_count
    }

    pub const fn effect_graph_refinement_static_import_prepared_register_entry_import_count(&self) -> usize {
        self.effect_graph_refinement_static_import_prepared_register_entry_import_count
    }

    pub const fn effect_graph_refinement_static_import_prepared_block_memory_entry_import_count(&self) -> usize {
        self.effect_graph_refinement_static_import_prepared_block_memory_entry_import_count
    }

    pub const fn effect_graph_refinement_static_import_prepared_control_entry_import_count(&self) -> usize {
        self.effect_graph_refinement_static_import_prepared_control_entry_import_count
    }

    pub const fn effect_graph_refinement_static_import_payload_build_shard_count(&self) -> usize {
        self.effect_graph_refinement_static_import_payload_build_shard_count
    }

    pub const fn effect_graph_refinement_static_import_payload_import_batch_count(&self) -> usize {
        self.effect_graph_refinement_static_import_payload_import_batch_count
    }

    pub const fn effect_graph_refinement_static_import_payload_import_arm_payload_count(&self) -> usize {
        self.effect_graph_refinement_static_import_payload_import_arm_payload_count
    }

    pub const fn effect_graph_refinement_static_import_payload_import_thumb_payload_count(&self) -> usize {
        self.effect_graph_refinement_static_import_payload_import_thumb_payload_count
    }

    pub const fn effect_graph_refinement_static_import_payload_import_first_instruction_address(&self) -> Option<u32> {
        self.effect_graph_refinement_static_import_payload_import_first_instruction_address
    }

    pub const fn effect_graph_refinement_static_import_payload_import_last_instruction_address(&self) -> Option<u32> {
        self.effect_graph_refinement_static_import_payload_import_last_instruction_address
    }

    pub const fn effect_graph_refinement_static_import_payload_import_first_page_index(&self) -> Option<usize> {
        self.effect_graph_refinement_static_import_payload_import_first_page_index
    }

    pub const fn effect_graph_refinement_static_import_payload_import_last_page_index(&self) -> Option<usize> {
        self.effect_graph_refinement_static_import_payload_import_last_page_index
    }

    pub const fn effect_graph_refinement_static_import_bulk_memory_plan_import_elapsed_nanoseconds(&self) -> u64 {
        self.effect_graph_refinement_static_import_bulk_memory_plan_import_elapsed_nanoseconds
    }

    pub const fn effect_graph_refinement_static_import_payload_build_elapsed_nanoseconds(&self) -> u64 {
        self.effect_graph_refinement_static_import_payload_build_elapsed_nanoseconds
    }

    pub const fn effect_graph_refinement_static_import_payload_image_build_elapsed_nanoseconds(&self) -> u64 {
        self.effect_graph_refinement_static_import_payload_image_build_elapsed_nanoseconds
    }

    pub const fn effect_graph_refinement_static_import_payload_image_install_elapsed_nanoseconds(&self) -> u64 {
        self.effect_graph_refinement_static_import_payload_image_install_elapsed_nanoseconds
    }

    pub const fn effect_graph_refinement_static_import_payload_import_elapsed_nanoseconds(&self) -> u64 {
        self.effect_graph_refinement_static_import_payload_import_elapsed_nanoseconds
    }

    pub const fn display_state_sample_count(&self) -> u64 {
        self.display_state_sample_count
    }

    pub const fn display_mode_sample_counts(&self) -> &[u64; GBA_DISPLAY_MODE_DIAGNOSTIC_BUCKET_COUNT] {
        &self.display_mode_sample_counts
    }

    pub const fn objects_enabled_sample_count(&self) -> u64 {
        self.objects_enabled_sample_count
    }

    pub const fn any_window_enabled_sample_count(&self) -> u64 {
        self.any_window_enabled_sample_count
    }

    pub const fn object_window_enabled_sample_count(&self) -> u64 {
        self.object_window_enabled_sample_count
    }

    pub const fn blend_effect_active_sample_count(&self) -> u64 {
        self.blend_effect_active_sample_count
    }

    pub const fn bitmap_direct_scanline_hit_sample_count(&self) -> u64 {
        self.bitmap_direct_scanline_hit_sample_count
    }

    pub const fn bitmap_direct_scanline_miss_sample_count(&self) -> u64 {
        self.bitmap_direct_scanline_miss_sample_count
    }

    pub const fn bitmap_direct_scanline_miss_reason_sample_counts(&self) -> &[u64; GBA_BITMAP_DIRECT_SCANLINE_MISS_REASON_DIAGNOSTIC_BUCKET_COUNT] {
        &self.bitmap_direct_scanline_miss_reason_sample_counts
    }

    pub const fn frame_publication_attempted_frame_count(&self) -> u64 {
        self.frame_publication_attempted_frame_count
    }

    pub const fn frame_publication_written_frame_count(&self) -> u64 {
        self.frame_publication_written_frame_count
    }

    pub const fn frame_publication_dropped_frame_count(&self) -> u64 {
        self.frame_publication_dropped_frame_count
    }

    pub const fn frame_publication_lock_miss_batch_count(&self) -> u64 {
        self.frame_publication_lock_miss_batch_count
    }

    pub const fn frame_publication_missing_console_slot_count(&self) -> u64 {
        self.frame_publication_missing_console_slot_count
    }

    pub const fn frame_publication_busy_frame_slot_count(&self) -> u64 {
        self.frame_publication_busy_frame_slot_count
    }

    pub const fn frame_publication_borrowed_frame_slot_count(&self) -> u64 {
        self.frame_publication_borrowed_frame_slot_count
    }

    pub const fn execution_enabled(&self) -> Option<bool> {
        self.execution_enabled
    }

    pub const fn current_instruction_address(&self) -> Option<u32> {
        self.current_instruction_address
    }

    pub const fn current_effect_graph_startup_summary_hit(&self) -> Option<bool> {
        self.current_effect_graph_startup_summary_hit
    }

    pub fn execution_mode_label(&self) -> Option<&str> {
        self.execution_mode_label.as_deref()
    }

    pub fn privilege_mode_label(&self) -> Option<&str> {
        self.privilege_mode_label.as_deref()
    }

    pub const fn irq_disabled(&self) -> Option<bool> {
        self.irq_disabled
    }

    pub fn low_power_state_label(&self) -> Option<&str> {
        self.low_power_state_label.as_deref()
    }

    pub const fn pending_no_bios_intr_wait_interrupt_mask(&self) -> Option<u16> {
        self.pending_no_bios_intr_wait_interrupt_mask
    }

    pub const fn master_interrupt_enable_raw_value(&self) -> Option<u16> {
        self.master_interrupt_enable_raw_value
    }

    pub const fn interrupt_enable_raw_value(&self) -> Option<u16> {
        self.interrupt_enable_raw_value
    }

    pub const fn interrupt_request_raw_value(&self) -> Option<u16> {
        self.interrupt_request_raw_value
    }

    pub const fn enabled_pending_interrupt_raw_value(&self) -> Option<u16> {
        self.enabled_pending_interrupt_raw_value
    }

    pub const fn post_boot_flag(&self) -> Option<u8> {
        self.post_boot_flag
    }

    pub const fn display_control_raw_value(&self) -> Option<u16> {
        self.display_control_raw_value
    }

    pub const fn display_status_raw_value(&self) -> Option<u16> {
        self.display_status_raw_value
    }

    pub const fn vertical_count(&self) -> Option<u16> {
        self.vertical_count
    }

    pub const fn backdrop_color_raw_value(&self) -> Option<u16> {
        self.backdrop_color_raw_value
    }

    pub const fn display_mode(&self) -> Option<u8> {
        self.display_mode
    }

    pub const fn frame_select(&self) -> Option<bool> {
        self.frame_select
    }

    pub const fn forced_blank(&self) -> Option<bool> {
        self.forced_blank
    }

    pub const fn enabled_background_mask(&self) -> Option<u8> {
        self.enabled_background_mask
    }

    pub const fn objects_enabled(&self) -> Option<bool> {
        self.objects_enabled
    }

    pub const fn any_window_enabled(&self) -> Option<bool> {
        self.any_window_enabled
    }

    pub fn bitmap_direct_scanline_path_label(&self) -> Option<&str> {
        self.bitmap_direct_scanline_path_label.as_deref()
    }

    pub fn bitmap_direct_scanline_miss_reason_label(&self) -> Option<&str> {
        self.bitmap_direct_scanline_miss_reason_label.as_deref()
    }

    pub fn eeprom_command_label(&self) -> Option<&str> {
        self.eeprom_command_label.as_deref()
    }

    pub const fn eeprom_busy(&self) -> Option<bool> {
        self.eeprom_busy
    }

    pub const fn eeprom_settle_remaining_cycles(&self) -> Option<u32> {
        self.eeprom_settle_remaining_cycles
    }

    pub const fn eeprom_read_bits_remaining(&self) -> Option<i8> {
        self.eeprom_read_bits_remaining
    }

    pub const fn eeprom_read_bit_address(&self) -> Option<u32> {
        self.eeprom_read_bit_address
    }

    pub const fn eeprom_write_bit_address(&self) -> Option<u32> {
        self.eeprom_write_bit_address
    }

    pub const fn eeprom_storage_byte_count(&self) -> Option<usize> {
        self.eeprom_storage_byte_count
    }

    pub fn snapshot_error_message(&self) -> Option<&str> {
        self.snapshot_error_message.as_deref()
    }
}

pub(crate) struct RuntimeGbaLinkedSessionDiagnosticsAccumulator {
    startup_effect_graph_publication: RuntimeGbaEffectGraphStartupSummaryPublication,
    snapshot: RuntimeGbaLinkedSessionDiagnosticsSnapshot,
    sampled_instruction_addresses: HashSet<u32>,
    effect_graph_startup_summary_hit_samples: HashMap<RuntimeGbaEffectGraphStartupSummarySampleKey, u64>,
    effect_graph_startup_summary_shape_samples: HashMap<RuntimeGbaEffectGraphStartupSummaryShapeSampleKey, RuntimeGbaEffectGraphStartupSummaryShapeSample>,
    effect_graph_startup_summary_miss_samples: HashMap<RuntimeGbaEffectGraphStartupSummarySampleKey, u64>,
    previous_instruction_address: Option<u32>,
}

impl RuntimeGbaLinkedSessionDiagnosticsAccumulator {
    pub(crate) fn new(startup_effect_graph_publication: RuntimeGbaEffectGraphStartupSummaryPublication) -> Self {
        Self {
            startup_effect_graph_publication,
            snapshot: RuntimeGbaLinkedSessionDiagnosticsSnapshot::default(),
            sampled_instruction_addresses: HashSet::new(),
            effect_graph_startup_summary_hit_samples: HashMap::new(),
            effect_graph_startup_summary_shape_samples: HashMap::new(),
            effect_graph_startup_summary_miss_samples: HashMap::new(),
            previous_instruction_address: None,
        }
    }

    pub(crate) fn record_step(
        &mut self,
        machine: &GbaMachine,
        step_outcome: &GbaMachineStepOutcome,
    ) {
        self.snapshot.step_chunk_count = self.snapshot.step_chunk_count.saturating_add(1);
        self.snapshot.executed_arm7tdmi_instruction_count = self
            .snapshot
            .executed_arm7tdmi_instruction_count
            .saturating_add(u64::from(step_outcome.executed_arm7tdmi_instruction_count()));
        if step_outcome.executed_arm7tdmi_instruction_count() == 0 {
            self.snapshot.zero_instruction_step_chunk_count = self
                .snapshot
                .zero_instruction_step_chunk_count
                .saturating_add(1);
        }

        self.snapshot.completed_frame_handoff_count = self
            .snapshot
            .completed_frame_handoff_count
            .saturating_add(u64::from(step_outcome.completed_frame_handoff_count()));
        self.snapshot.serviced_dma_transfer_count = self
            .snapshot
            .serviced_dma_transfer_count
            .saturating_add(u64::from(step_outcome.serviced_dma_transfer_count()));
        let dma_service_diagnostics = step_outcome.dma_service_diagnostics();
        self.snapshot.dma_completed_channel_transfer_count = self
            .snapshot
            .dma_completed_channel_transfer_count
            .saturating_add(u64::from(dma_service_diagnostics.completed_channel_transfer_count()));
        self.snapshot.dma_audio_mmio_replay_unsafe_transfer_count = self
            .snapshot
            .dma_audio_mmio_replay_unsafe_transfer_count
            .saturating_add(u64::from(dma_service_diagnostics.audio_mmio_replay_unsafe_transfer_count()));
        add_u32_counts_to_u64_counts(&mut self.snapshot.dma_service_trigger_counts, dma_service_diagnostics.trigger_counts());
        add_u32_counts_to_u64_counts(&mut self.snapshot.dma_transfer_timing_counts, dma_service_diagnostics.transfer_timing_counts());
        add_u32_counts_to_u64_counts(&mut self.snapshot.dma_channel_counts, dma_service_diagnostics.channel_counts());
        add_u32_counts_to_u64_counts(&mut self.snapshot.dma_transfer_width_counts, dma_service_diagnostics.transfer_width_counts());
        add_u32_counts_to_u64_counts(&mut self.snapshot.dma_source_region_counts, dma_service_diagnostics.source_region_counts());
        add_u32_counts_to_u64_counts(
            &mut self.snapshot.dma_destination_region_counts,
            dma_service_diagnostics.destination_region_counts(),
        );
        add_u32_counts_to_u64_counts(
            &mut self.snapshot.dma_remaining_transfer_unit_bucket_counts,
            dma_service_diagnostics.remaining_transfer_unit_bucket_counts(),
        );
        self.snapshot.hblank_dma_activation_count = self
            .snapshot
            .hblank_dma_activation_count
            .saturating_add(u64::from(step_outcome.hblank_dma_activation_count()));
        self.snapshot.vblank_dma_activation_count = self
            .snapshot
            .vblank_dma_activation_count
            .saturating_add(u64::from(step_outcome.vblank_dma_activation_count()));
        self.snapshot.special_dma_activation_count = self
            .snapshot
            .special_dma_activation_count
            .saturating_add(u64::from(step_outcome.special_dma_activation_count()));

        let ppu_step_outcome = step_outcome.ppu_step_outcome();
        self.snapshot.hblank_start_count = self
            .snapshot
            .hblank_start_count
            .saturating_add(u64::from(ppu_step_outcome.hblank_start_count()));
        self.snapshot.vblank_entry_count = self
            .snapshot
            .vblank_entry_count
            .saturating_add(u64::from(ppu_step_outcome.vblank_entry_count()));
        self.snapshot.vblank_exit_count = self
            .snapshot
            .vblank_exit_count
            .saturating_add(u64::from(ppu_step_outcome.vblank_exit_count()));

        let timer_step_outcome = step_outcome.timer_step_outcome();
        self.snapshot.timer_overflow_count = self
            .snapshot
            .timer_overflow_count
            .saturating_add(u64::from(timer_step_outcome.total_overflow_count()));

        let runtime_boundary_diagnostics = step_outcome.runtime_boundary_diagnostics();
        self.snapshot.runtime_boundary_exact_cycle_count = self
            .snapshot
            .runtime_boundary_exact_cycle_count
            .saturating_add(u64::from(runtime_boundary_diagnostics.exact_boundary_cycle_count()));
        self.snapshot.runtime_boundary_failed_eventless_advance_count = self
            .snapshot
            .runtime_boundary_failed_eventless_advance_count
            .saturating_add(u64::from(runtime_boundary_diagnostics.failed_eventless_advance_count()));
        self.snapshot.runtime_boundary_hardware_chunk_count = self
            .snapshot
            .runtime_boundary_hardware_chunk_count
            .saturating_add(u64::from(runtime_boundary_diagnostics.hardware_chunk_count()));
        self.snapshot.runtime_boundary_eventless_advance_count = self
            .snapshot
            .runtime_boundary_eventless_advance_count
            .saturating_add(u64::from(runtime_boundary_diagnostics.eventless_advance_count()));
        let runtime_boundary_reason_counts = runtime_boundary_diagnostics.reason_counts();
        for (reason_index, reason_count) in runtime_boundary_reason_counts.iter().enumerate() {
            self.snapshot.runtime_boundary_reason_counts[reason_index] =
                self.snapshot.runtime_boundary_reason_counts[reason_index].saturating_add(u64::from(*reason_count));
        }
        let runtime_boundary_span_bucket_counts = runtime_boundary_diagnostics.span_bucket_counts();
        for (span_bucket_index, span_bucket_count) in runtime_boundary_span_bucket_counts.iter().enumerate() {
            self.snapshot.runtime_boundary_span_bucket_counts[span_bucket_index] =
                self.snapshot.runtime_boundary_span_bucket_counts[span_bucket_index].saturating_add(u64::from(*span_bucket_count));
        }
        self.snapshot.arm7tdmi_performance_counters = machine.arm7tdmi_performance_counters();

        match machine.runtime_state() {
            Ok(runtime_state) => self.record_runtime_state(runtime_state),
            Err(error) => {
                self.snapshot.snapshot_error_message = Some(format!("Failed to capture GBA runtime state: {}", error.message()));
            }
        }

        match machine.display_state() {
            Ok(display_state) => self.record_display_state(display_state),
            Err(error) => {
                self.snapshot.snapshot_error_message = Some(format!("Failed to capture GBA display state: {}", error.message()));
            }
        }

        match machine.cartridge_hardware_state() {
            Ok(cartridge_hardware_state) => {
                if let Some(cartridge_hardware_state) = cartridge_hardware_state {
                    if let Some(eeprom_state) = cartridge_hardware_state.eeprom_state() {
                        self.snapshot.eeprom_command_label = Some(format!("{:?}", eeprom_state.command()));
                        self.snapshot.eeprom_busy = Some(eeprom_state.busy());
                        self.snapshot.eeprom_settle_remaining_cycles = Some(eeprom_state.settle_remaining_cycles());
                        self.snapshot.eeprom_read_bits_remaining = Some(eeprom_state.read_bits_remaining());
                        self.snapshot.eeprom_read_bit_address = Some(eeprom_state.read_bit_address());
                        self.snapshot.eeprom_write_bit_address = Some(eeprom_state.write_bit_address());
                        self.snapshot.eeprom_storage_byte_count = Some(eeprom_state.storage_byte_count());
                    }
                }
            }
            Err(error) => {
                self.snapshot.snapshot_error_message = Some(format!("Failed to capture GBA cartridge hardware state: {}", error.message()));
            }
        }
    }

    pub(crate) fn reset_all_machine_arm7tdmi_performance_counters(&mut self) {
        self.snapshot.all_machine_arm7tdmi_decode_cache_lookup_count = 0;
        self.snapshot.all_machine_arm7tdmi_decode_cache_hit_count = 0;
        self.snapshot.all_machine_arm7tdmi_rom_decode_cache_lookup_count = 0;
        self.snapshot.all_machine_arm7tdmi_rom_decode_cache_hit_count = 0;
        self.snapshot
            .all_machine_arm7tdmi_shared_rom_decode_page_hit_count = 0;
        self.snapshot
            .all_machine_arm7tdmi_shared_rom_decode_page_publish_count = 0;
        self.snapshot.all_machine_arm7tdmi_block_cache_lookup_count = 0;
        self.snapshot.all_machine_arm7tdmi_block_cache_hit_count = 0;
        self.snapshot.all_machine_arm7tdmi_rom_block_cache_lookup_count = 0;
        self.snapshot.all_machine_arm7tdmi_rom_block_cache_hit_count = 0;
        self.snapshot.all_machine_arm7tdmi_block_compile_attempt_count = 0;
        self.snapshot.all_machine_arm7tdmi_block_compile_success_count = 0;
        self.snapshot.all_machine_arm7tdmi_block_compile_negative_count = 0;
        self.snapshot
            .all_machine_arm7tdmi_rom_block_compile_attempt_count = 0;
        self.snapshot
            .all_machine_arm7tdmi_rom_block_compile_success_count = 0;
        self.snapshot
            .all_machine_arm7tdmi_rom_block_compile_negative_count = 0;
    }

    pub(crate) fn accumulate_all_machine_arm7tdmi_performance_counters(
        &mut self,
        counters: GbaMachineArm7tdmiPerformanceCounters,
    ) {
        self.snapshot.all_machine_arm7tdmi_decode_cache_lookup_count = self
            .snapshot
            .all_machine_arm7tdmi_decode_cache_lookup_count
            .saturating_add(counters.decode_cache_lookup_count());
        self.snapshot.all_machine_arm7tdmi_decode_cache_hit_count = self
            .snapshot
            .all_machine_arm7tdmi_decode_cache_hit_count
            .saturating_add(counters.decode_cache_hit_count());
        self.snapshot.all_machine_arm7tdmi_rom_decode_cache_lookup_count = self
            .snapshot
            .all_machine_arm7tdmi_rom_decode_cache_lookup_count
            .saturating_add(counters.rom_decode_cache_lookup_count());
        self.snapshot.all_machine_arm7tdmi_rom_decode_cache_hit_count = self
            .snapshot
            .all_machine_arm7tdmi_rom_decode_cache_hit_count
            .saturating_add(counters.rom_decode_cache_hit_count());
        self.snapshot
            .all_machine_arm7tdmi_shared_rom_decode_page_hit_count = self
            .snapshot
            .all_machine_arm7tdmi_shared_rom_decode_page_hit_count
            .saturating_add(counters.shared_rom_decode_page_hit_count());
        self.snapshot
            .all_machine_arm7tdmi_shared_rom_decode_page_publish_count = self
            .snapshot
            .all_machine_arm7tdmi_shared_rom_decode_page_publish_count
            .saturating_add(counters.shared_rom_decode_page_publish_count());
        self.snapshot.all_machine_arm7tdmi_block_cache_lookup_count = self
            .snapshot
            .all_machine_arm7tdmi_block_cache_lookup_count
            .saturating_add(counters.block_cache_lookup_count());
        self.snapshot.all_machine_arm7tdmi_block_cache_hit_count = self
            .snapshot
            .all_machine_arm7tdmi_block_cache_hit_count
            .saturating_add(counters.block_cache_hit_count());
        self.snapshot.all_machine_arm7tdmi_rom_block_cache_lookup_count = self
            .snapshot
            .all_machine_arm7tdmi_rom_block_cache_lookup_count
            .saturating_add(counters.rom_block_cache_lookup_count());
        self.snapshot.all_machine_arm7tdmi_rom_block_cache_hit_count = self
            .snapshot
            .all_machine_arm7tdmi_rom_block_cache_hit_count
            .saturating_add(counters.rom_block_cache_hit_count());
        self.snapshot.all_machine_arm7tdmi_block_compile_attempt_count = self
            .snapshot
            .all_machine_arm7tdmi_block_compile_attempt_count
            .saturating_add(counters.block_compile_attempt_count());
        self.snapshot.all_machine_arm7tdmi_block_compile_success_count = self
            .snapshot
            .all_machine_arm7tdmi_block_compile_success_count
            .saturating_add(counters.block_compile_success_count());
        self.snapshot.all_machine_arm7tdmi_block_compile_negative_count = self
            .snapshot
            .all_machine_arm7tdmi_block_compile_negative_count
            .saturating_add(counters.block_compile_negative_count());
        self.snapshot
            .all_machine_arm7tdmi_rom_block_compile_attempt_count = self
            .snapshot
            .all_machine_arm7tdmi_rom_block_compile_attempt_count
            .saturating_add(counters.rom_block_compile_attempt_count());
        self.snapshot
            .all_machine_arm7tdmi_rom_block_compile_success_count = self
            .snapshot
            .all_machine_arm7tdmi_rom_block_compile_success_count
            .saturating_add(counters.rom_block_compile_success_count());
        self.snapshot
            .all_machine_arm7tdmi_rom_block_compile_negative_count = self
            .snapshot
            .all_machine_arm7tdmi_rom_block_compile_negative_count
            .saturating_add(counters.rom_block_compile_negative_count());
    }

    pub(crate) fn record_primary_machine_arm7tdmi_performance_counters(
        &mut self,
        counters: GbaMachineArm7tdmiPerformanceCounters,
    ) {
        self.snapshot.arm7tdmi_performance_counters = counters;
    }

    pub(crate) fn record_effect_graph_runtime_sample(
        &mut self,
        machine: &GbaMachine,
    ) {
        match machine.runtime_state() {
            Ok(runtime_state) => self.record_runtime_state(runtime_state),
            Err(error) => {
                self.snapshot.snapshot_error_message = Some(format!("Failed to capture GBA runtime state: {}", error.message()));
            }
        }
    }

    pub(crate) fn record_effect_graph_refinement_samples(
        &mut self,
        samples: &[GbaMachineEffectGraphRefinementSample],
    ) {
        for sample in samples.iter().copied().filter(|sample| !sample.is_empty()) {
            self.record_effect_graph_startup_summary_probe_with_count(sample.instruction_address(), sample.execution_mode(), u64::from(sample.count()));
        }
    }

    pub(crate) fn snapshot(&self) -> RuntimeGbaLinkedSessionDiagnosticsSnapshot {
        let mut snapshot = self.snapshot.clone();
        snapshot.effect_graph_startup_summary_hit_samples = top_effect_graph_startup_summary_samples(&self.effect_graph_startup_summary_hit_samples);
        snapshot.effect_graph_startup_summary_shape_samples = top_effect_graph_startup_summary_shape_samples(&self.effect_graph_startup_summary_shape_samples);
        snapshot.effect_graph_startup_summary_miss_samples = top_effect_graph_startup_summary_samples(&self.effect_graph_startup_summary_miss_samples);
        snapshot
    }

    pub(crate) fn record_linked_stepper(
        &mut self,
        diagnostics: RuntimeGbaLinkedMachineStepperDiagnostics,
    ) {
        self.snapshot.linked_stepper_serial_step_batch_count = self
            .snapshot
            .linked_stepper_serial_step_batch_count
            .saturating_add(diagnostics.serial_step_batch_count());
        self.snapshot
            .linked_stepper_serial_single_machine_step_batch_count = self
            .snapshot
            .linked_stepper_serial_single_machine_step_batch_count
            .saturating_add(diagnostics.serial_single_machine_step_batch_count());
        self.snapshot.linked_stepper_serial_tiny_window_step_batch_count = self
            .snapshot
            .linked_stepper_serial_tiny_window_step_batch_count
            .saturating_add(diagnostics.serial_tiny_window_step_batch_count());
        self.snapshot.linked_stepper_parallel_step_batch_count = self
            .snapshot
            .linked_stepper_parallel_step_batch_count
            .saturating_add(diagnostics.parallel_step_batch_count());
        self.snapshot.linked_stepper_serial_machine_step_count = self
            .snapshot
            .linked_stepper_serial_machine_step_count
            .saturating_add(diagnostics.serial_machine_step_count());
        self.snapshot.linked_stepper_parallel_machine_step_count = self
            .snapshot
            .linked_stepper_parallel_machine_step_count
            .saturating_add(diagnostics.parallel_machine_step_count());
        self.snapshot.linked_stepper_parallel_worker_dispatch_count = self
            .snapshot
            .linked_stepper_parallel_worker_dispatch_count
            .saturating_add(diagnostics.parallel_worker_dispatch_count());
        self.snapshot.linked_stepper_serial_step_elapsed_nanoseconds = self
            .snapshot
            .linked_stepper_serial_step_elapsed_nanoseconds
            .saturating_add(diagnostics.serial_step_elapsed_nanoseconds());
        self.snapshot.linked_stepper_parallel_batch_elapsed_nanoseconds = self
            .snapshot
            .linked_stepper_parallel_batch_elapsed_nanoseconds
            .saturating_add(diagnostics.parallel_batch_elapsed_nanoseconds());
        self.snapshot
            .linked_stepper_parallel_command_dispatch_elapsed_nanoseconds = self
            .snapshot
            .linked_stepper_parallel_command_dispatch_elapsed_nanoseconds
            .saturating_add(diagnostics.parallel_command_dispatch_elapsed_nanoseconds());
        self.snapshot
            .linked_stepper_parallel_coordinator_step_elapsed_nanoseconds = self
            .snapshot
            .linked_stepper_parallel_coordinator_step_elapsed_nanoseconds
            .saturating_add(diagnostics.parallel_coordinator_step_elapsed_nanoseconds());
        self.snapshot
            .linked_stepper_parallel_result_wait_elapsed_nanoseconds = self
            .snapshot
            .linked_stepper_parallel_result_wait_elapsed_nanoseconds
            .saturating_add(diagnostics.parallel_result_wait_elapsed_nanoseconds());
        self.snapshot
            .linked_stepper_parallel_worker_step_elapsed_nanoseconds = self
            .snapshot
            .linked_stepper_parallel_worker_step_elapsed_nanoseconds
            .saturating_add(diagnostics.parallel_worker_step_elapsed_nanoseconds());
        self.snapshot
            .linked_stepper_parallel_fastest_machine_step_elapsed_nanoseconds = self
            .snapshot
            .linked_stepper_parallel_fastest_machine_step_elapsed_nanoseconds
            .saturating_add(diagnostics.parallel_fastest_machine_step_elapsed_nanoseconds());
        self.snapshot
            .linked_stepper_parallel_slowest_machine_step_elapsed_nanoseconds = self
            .snapshot
            .linked_stepper_parallel_slowest_machine_step_elapsed_nanoseconds
            .saturating_add(diagnostics.parallel_slowest_machine_step_elapsed_nanoseconds());
        self.snapshot
            .linked_stepper_parallel_machine_step_imbalance_elapsed_nanoseconds = self
            .snapshot
            .linked_stepper_parallel_machine_step_imbalance_elapsed_nanoseconds
            .saturating_add(diagnostics.parallel_machine_step_imbalance_elapsed_nanoseconds());
    }

    pub(crate) fn record_frame_publication(
        &mut self,
        attempted_frame_count: u64,
        written_frame_count: u64,
        lock_miss_batch_count: u64,
        missing_console_slot_count: u64,
        busy_frame_slot_count: u64,
        borrowed_frame_slot_count: u64,
    ) {
        self.snapshot.frame_publication_attempted_frame_count = self
            .snapshot
            .frame_publication_attempted_frame_count
            .saturating_add(attempted_frame_count);
        self.snapshot.frame_publication_written_frame_count = self
            .snapshot
            .frame_publication_written_frame_count
            .saturating_add(written_frame_count);
        self.snapshot.frame_publication_dropped_frame_count = self
            .snapshot
            .frame_publication_dropped_frame_count
            .saturating_add(attempted_frame_count.saturating_sub(written_frame_count));
        self.snapshot.frame_publication_lock_miss_batch_count = self
            .snapshot
            .frame_publication_lock_miss_batch_count
            .saturating_add(lock_miss_batch_count);
        self.snapshot.frame_publication_missing_console_slot_count = self
            .snapshot
            .frame_publication_missing_console_slot_count
            .saturating_add(missing_console_slot_count);
        self.snapshot.frame_publication_busy_frame_slot_count = self
            .snapshot
            .frame_publication_busy_frame_slot_count
            .saturating_add(busy_frame_slot_count);
        self.snapshot.frame_publication_borrowed_frame_slot_count = self
            .snapshot
            .frame_publication_borrowed_frame_slot_count
            .saturating_add(borrowed_frame_slot_count);
    }

    pub(crate) fn record_effect_graph_refinement_publication_spawn(
        &mut self,
        seed_address_count: usize,
        seeded_sample_count: u64,
        ignored_sample_count: u64,
    ) {
        self.snapshot.effect_graph_refinement_publication_spawn_count = self
            .snapshot
            .effect_graph_refinement_publication_spawn_count
            .saturating_add(1);
        self.snapshot.effect_graph_refinement_publication_pending = true;
        self.record_effect_graph_refinement_publication_seed_summary(seed_address_count, seeded_sample_count, ignored_sample_count);
    }

    pub(crate) fn record_effect_graph_startup_prepared_package_stats(
        &mut self,
        stats: RuntimeGbaEffectGraphPreparedPackageStats,
    ) {
        self.snapshot.effect_graph_startup_prepared_package_count = stats.package_count();
        self.snapshot
            .effect_graph_startup_prepared_register_only_package_count = stats.register_only_package_count();
        self.snapshot.effect_graph_startup_prepared_memory_package_count = stats.memory_package_count();
        self.snapshot
            .effect_graph_startup_prepared_memory_package_with_local_register_producer_count = stats.memory_package_with_local_register_producer_count();
        self.snapshot
            .effect_graph_startup_prepared_memory_package_without_local_register_producer_count = stats.memory_package_without_local_register_producer_count();
        self.snapshot
            .effect_graph_startup_prepared_control_only_package_count = stats.control_only_package_count();
        self.snapshot
            .effect_graph_startup_prepared_dynamic_exit_package_count = stats.dynamic_exit_package_count();
        self.snapshot
            .effect_graph_startup_prepared_package_import_instruction_count = stats.import_instruction_count();
        self.snapshot
            .effect_graph_startup_prepared_memory_package_import_instruction_count = stats.memory_package_import_instruction_count();
        self.snapshot
            .effect_graph_startup_prepared_max_package_import_instruction_count = stats.max_package_import_instruction_count();
        self.snapshot
            .effect_graph_startup_prepared_selection_instruction_budget = stats.selection_instruction_budget();
        self.snapshot
            .effect_graph_startup_prepared_selected_package_count = stats.selected_package_count();
        self.snapshot
            .effect_graph_startup_prepared_selected_memory_package_count = stats.selected_memory_package_count();
        self.snapshot
            .effect_graph_startup_prepared_selected_control_package_count = stats.selected_control_package_count();
        self.snapshot
            .effect_graph_startup_prepared_selected_dynamic_exit_package_count = stats.selected_dynamic_exit_package_count();
        self.snapshot
            .effect_graph_startup_prepared_selected_package_import_instruction_count = stats.selected_package_import_instruction_count();
        self.snapshot
            .effect_graph_startup_prepared_selected_memory_package_import_instruction_count = stats.selected_memory_package_import_instruction_count();
        self.snapshot
            .effect_graph_startup_prepared_skipped_dependency_package_count = stats.skipped_dependency_package_count();
        self.snapshot
            .effect_graph_startup_prepared_skipped_budget_package_count = stats.skipped_budget_package_count();
        self.snapshot
            .effect_graph_startup_prepared_skipped_budget_import_instruction_count = stats.skipped_budget_import_instruction_count();
    }

    pub(crate) fn record_effect_graph_startup_static_import_plan(
        &mut self,
        publication_enabled: bool,
        candidate_register_entry_count: usize,
        candidate_block_memory_entry_count: usize,
        candidate_control_entry_count: usize,
        selected_register_entry_count: usize,
        selected_block_memory_entry_count: usize,
        selected_control_entry_count: usize,
        publication_budget_entry_count: usize,
        publication_skipped_budget: bool,
    ) {
        self.snapshot
            .effect_graph_startup_static_import_publication_enabled = publication_enabled;
        self.snapshot
            .effect_graph_startup_static_import_candidate_register_entry_count = candidate_register_entry_count;
        self.snapshot
            .effect_graph_startup_static_import_candidate_block_memory_entry_count = candidate_block_memory_entry_count;
        self.snapshot
            .effect_graph_startup_static_import_candidate_control_entry_count = candidate_control_entry_count;
        self.snapshot
            .effect_graph_startup_static_import_candidate_entry_count = candidate_register_entry_count
            .saturating_add(candidate_block_memory_entry_count)
            .saturating_add(candidate_control_entry_count);
        self.snapshot
            .effect_graph_startup_static_import_selected_register_entry_count = selected_register_entry_count;
        self.snapshot
            .effect_graph_startup_static_import_selected_block_memory_entry_count = selected_block_memory_entry_count;
        self.snapshot
            .effect_graph_startup_static_import_selected_control_entry_count = selected_control_entry_count;
        self.snapshot
            .effect_graph_startup_static_import_selected_entry_count = selected_register_entry_count
            .saturating_add(selected_block_memory_entry_count)
            .saturating_add(selected_control_entry_count);
        self.snapshot
            .effect_graph_startup_static_import_publication_budget_entry_count = publication_budget_entry_count;
        self.snapshot
            .effect_graph_startup_static_import_publication_skipped_budget = publication_skipped_budget;
    }

    pub(crate) fn record_effect_graph_startup_static_import_publication(
        &mut self,
        stats: GbaLinkedSessionStaticPreparedPayloadPublicationStats,
    ) {
        self.snapshot
            .effect_graph_startup_static_import_prepared_entry_batch_count = stats.prepared_entry_batch_count();
        self.snapshot
            .effect_graph_startup_static_import_prepared_register_entry_import_count = stats.prepared_register_entry_import_count();
        self.snapshot
            .effect_graph_startup_static_import_prepared_block_memory_entry_import_count = stats.prepared_block_memory_entry_import_count();
        self.snapshot
            .effect_graph_startup_static_import_prepared_control_entry_import_count = stats.prepared_control_entry_import_count();
        self.snapshot
            .effect_graph_startup_static_import_payload_build_shard_count = stats.payload_build_shard_count();
        self.snapshot
            .effect_graph_startup_static_import_payload_import_batch_count = stats.payload_import_batch_count();
        self.snapshot
            .effect_graph_startup_static_import_payload_import_arm_payload_count = stats.payload_import_arm_payload_count();
        self.snapshot
            .effect_graph_startup_static_import_payload_import_thumb_payload_count = stats.payload_import_thumb_payload_count();
        self.snapshot
            .effect_graph_startup_static_import_payload_import_first_instruction_address = stats.payload_import_first_instruction_address();
        self.snapshot
            .effect_graph_startup_static_import_payload_import_last_instruction_address = stats.payload_import_last_instruction_address();
        self.snapshot
            .effect_graph_startup_static_import_payload_import_first_page_index = stats.payload_import_first_page_index();
        self.snapshot
            .effect_graph_startup_static_import_payload_import_last_page_index = stats.payload_import_last_page_index();
        self.snapshot
            .effect_graph_startup_static_import_bulk_memory_plan_import_elapsed_nanoseconds = stats.bulk_memory_plan_import_elapsed_nanoseconds();
        self.snapshot
            .effect_graph_startup_static_import_payload_build_elapsed_nanoseconds = stats.payload_build_elapsed_nanoseconds();
        self.snapshot
            .effect_graph_startup_static_import_payload_image_build_elapsed_nanoseconds = stats.payload_image_build_elapsed_nanoseconds();
        self.snapshot
            .effect_graph_startup_static_import_payload_image_install_elapsed_nanoseconds = stats.payload_image_install_elapsed_nanoseconds();
        self.snapshot
            .effect_graph_startup_static_import_payload_import_elapsed_nanoseconds = stats.payload_import_elapsed_nanoseconds();
    }

    pub(crate) fn record_effect_graph_refinement_static_import_publication(
        &mut self,
        stats: GbaLinkedSessionStaticPreparedPayloadPublicationStats,
    ) {
        self.snapshot
            .effect_graph_refinement_static_import_prepared_entry_batch_count = stats.prepared_entry_batch_count();
        self.snapshot
            .effect_graph_refinement_static_import_prepared_register_entry_import_count = stats.prepared_register_entry_import_count();
        self.snapshot
            .effect_graph_refinement_static_import_prepared_block_memory_entry_import_count = stats.prepared_block_memory_entry_import_count();
        self.snapshot
            .effect_graph_refinement_static_import_prepared_control_entry_import_count = stats.prepared_control_entry_import_count();
        self.snapshot
            .effect_graph_refinement_static_import_payload_build_shard_count = stats.payload_build_shard_count();
        self.snapshot
            .effect_graph_refinement_static_import_payload_import_batch_count = stats.payload_import_batch_count();
        self.snapshot
            .effect_graph_refinement_static_import_payload_import_arm_payload_count = stats.payload_import_arm_payload_count();
        self.snapshot
            .effect_graph_refinement_static_import_payload_import_thumb_payload_count = stats.payload_import_thumb_payload_count();
        self.snapshot
            .effect_graph_refinement_static_import_payload_import_first_instruction_address = stats.payload_import_first_instruction_address();
        self.snapshot
            .effect_graph_refinement_static_import_payload_import_last_instruction_address = stats.payload_import_last_instruction_address();
        self.snapshot
            .effect_graph_refinement_static_import_payload_import_first_page_index = stats.payload_import_first_page_index();
        self.snapshot
            .effect_graph_refinement_static_import_payload_import_last_page_index = stats.payload_import_last_page_index();
        self.snapshot
            .effect_graph_refinement_static_import_bulk_memory_plan_import_elapsed_nanoseconds = stats.bulk_memory_plan_import_elapsed_nanoseconds();
        self.snapshot
            .effect_graph_refinement_static_import_payload_build_elapsed_nanoseconds = stats.payload_build_elapsed_nanoseconds();
        self.snapshot
            .effect_graph_refinement_static_import_payload_image_build_elapsed_nanoseconds = stats.payload_image_build_elapsed_nanoseconds();
        self.snapshot
            .effect_graph_refinement_static_import_payload_image_install_elapsed_nanoseconds = stats.payload_image_install_elapsed_nanoseconds();
        self.snapshot
            .effect_graph_refinement_static_import_payload_import_elapsed_nanoseconds = stats.payload_import_elapsed_nanoseconds();
    }

    pub(crate) fn record_effect_graph_refinement_publication_complete(
        &mut self,
        seed_address_count: usize,
        seeded_sample_count: u64,
        ignored_sample_count: u64,
        build_elapsed_nanoseconds: u64,
        published: bool,
        skipped: bool,
    ) {
        self.snapshot.effect_graph_refinement_publication_complete_count = self
            .snapshot
            .effect_graph_refinement_publication_complete_count
            .saturating_add(1);
        if skipped {
            self.snapshot.effect_graph_refinement_publication_skip_count = self
                .snapshot
                .effect_graph_refinement_publication_skip_count
                .saturating_add(1);
        }
        self.snapshot.effect_graph_refinement_publication_pending = false;
        self.snapshot.effect_graph_refinement_publication_published = published
            || self
                .startup_effect_graph_publication
                .refined_analysis_is_published();
        self.snapshot
            .effect_graph_refinement_publication_build_elapsed_nanoseconds = build_elapsed_nanoseconds;
        self.record_effect_graph_refinement_publication_seed_summary(seed_address_count, seeded_sample_count, ignored_sample_count);
    }

    pub(crate) fn record_effect_graph_refinement_publication_no_seed_window(&mut self) {
        self.snapshot
            .effect_graph_refinement_publication_no_seed_window_count = self
            .snapshot
            .effect_graph_refinement_publication_no_seed_window_count
            .saturating_add(1);
    }

    pub(crate) fn record_effect_graph_refinement_publication_insufficient_seed_window(&mut self) {
        self.snapshot
            .effect_graph_refinement_publication_insufficient_seed_window_count = self
            .snapshot
            .effect_graph_refinement_publication_insufficient_seed_window_count
            .saturating_add(1);
    }

    pub(crate) fn refresh_effect_graph_refinement_publication_state(
        &mut self,
        pending: bool,
    ) {
        self.snapshot.effect_graph_refinement_publication_pending = pending;
        self.snapshot.effect_graph_refinement_publication_published = self
            .startup_effect_graph_publication
            .refined_analysis_is_published();
        self.snapshot
            .effect_graph_refinement_publication_generation_count = self.startup_effect_graph_publication.refined_analysis_count();
        self.snapshot
            .effect_graph_refinement_publication_generation_limit = self.startup_effect_graph_publication.refined_analysis_limit();
    }

    pub(crate) fn clear_effect_graph_startup_summary_miss_samples(&mut self) {
        self.effect_graph_startup_summary_miss_samples.clear();
    }

    fn record_effect_graph_refinement_publication_seed_summary(
        &mut self,
        seed_address_count: usize,
        seeded_sample_count: u64,
        ignored_sample_count: u64,
    ) {
        self.snapshot
            .effect_graph_refinement_publication_seed_address_count = seed_address_count;
        self.snapshot
            .effect_graph_refinement_publication_seeded_sample_count = seeded_sample_count;
        self.snapshot
            .effect_graph_refinement_publication_ignored_sample_count = ignored_sample_count;
    }

    fn record_runtime_state(
        &mut self,
        runtime_state: GbaMachineRuntimeState,
    ) {
        self.snapshot.execution_enabled = Some(runtime_state.execution_enabled());
        self.snapshot.current_instruction_address = runtime_state.current_instruction_address();
        self.snapshot.current_effect_graph_startup_summary_hit = None;
        self.snapshot.execution_mode_label = Some(format!("{:?}", runtime_state.execution_mode()));
        self.snapshot.privilege_mode_label = Some(format!("{:?}", runtime_state.privilege_mode()));
        self.snapshot.irq_disabled = Some(runtime_state.irq_disabled());
        self.snapshot.low_power_state_label = runtime_state
            .low_power_state()
            .map(low_power_state_label)
            .map(str::to_string);
        self.snapshot.pending_no_bios_intr_wait_interrupt_mask = runtime_state.pending_no_bios_intr_wait_interrupt_mask();
        self.snapshot.master_interrupt_enable_raw_value = Some(runtime_state.master_interrupt_enable_raw_value());
        self.snapshot.interrupt_enable_raw_value = Some(runtime_state.interrupt_enable_raw_value());
        self.snapshot.interrupt_request_raw_value = Some(runtime_state.interrupt_request_raw_value());
        self.snapshot.enabled_pending_interrupt_raw_value = Some(runtime_state.interrupt_enable_raw_value() & runtime_state.interrupt_request_raw_value());
        self.snapshot.post_boot_flag = Some(runtime_state.post_boot_flag());

        if let Some(current_instruction_address) = runtime_state.current_instruction_address() {
            self.record_effect_graph_startup_summary_probe(current_instruction_address, runtime_state.execution_mode());
            self.sampled_instruction_addresses
                .insert(current_instruction_address);
            self.snapshot.sampled_instruction_address_count = self
                .snapshot
                .sampled_instruction_address_count
                .saturating_add(1);
            self.snapshot.unique_sampled_instruction_address_count = self.sampled_instruction_addresses.len();
            if self.previous_instruction_address == Some(current_instruction_address) {
                self.snapshot.repeated_instruction_address_streak = self
                    .snapshot
                    .repeated_instruction_address_streak
                    .saturating_add(1);
            } else {
                self.snapshot.repeated_instruction_address_streak = 1;
                self.previous_instruction_address = Some(current_instruction_address);
            }
            self.snapshot.max_repeated_instruction_address_streak = self
                .snapshot
                .max_repeated_instruction_address_streak
                .max(self.snapshot.repeated_instruction_address_streak);
        }
    }

    fn record_effect_graph_startup_summary_probe(
        &mut self,
        current_instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) {
        self.record_effect_graph_startup_summary_probe_with_count(current_instruction_address, execution_mode, 1);
    }

    fn record_effect_graph_startup_summary_probe_with_count(
        &mut self,
        current_instruction_address: u32,
        execution_mode: ArmExecutionMode,
        count: u64,
    ) {
        if count == 0 {
            return;
        }

        let instruction_set = match execution_mode {
            ArmExecutionMode::Arm => EffectInstructionSet::ARM7TDMI_ARM,
            ArmExecutionMode::Thumb => EffectInstructionSet::ARM7TDMI_THUMB,
        };
        let sample_key = RuntimeGbaEffectGraphStartupSummarySampleKey::new(current_instruction_address, instruction_set);

        self.snapshot.effect_graph_startup_summary_probe_count = self
            .snapshot
            .effect_graph_startup_summary_probe_count
            .saturating_add(count);
        if let Some(publication_hit) = self
            .startup_effect_graph_publication
            .summary_containing_address_publication_hit(u64::from(current_instruction_address), instruction_set)
        {
            let summary_source = publication_hit.source();
            let summary_hit = publication_hit.summary_hit();
            increment_effect_graph_startup_summary_sample_count_by(&mut self.effect_graph_startup_summary_hit_samples, sample_key, count);
            increment_effect_graph_startup_summary_shape_sample_count_by(
                &mut self.effect_graph_startup_summary_shape_samples,
                summary_source,
                summary_hit.summary_record(),
                count,
            );
            self.snapshot.effect_graph_startup_summary_hit_count = self
                .snapshot
                .effect_graph_startup_summary_hit_count
                .saturating_add(count);
            self.snapshot.current_effect_graph_startup_summary_hit = Some(true);
            match instruction_set {
                EffectInstructionSet::ARM7TDMI_ARM => {
                    self.snapshot.effect_graph_startup_summary_arm_hit_count = self
                        .snapshot
                        .effect_graph_startup_summary_arm_hit_count
                        .saturating_add(count);
                }
                EffectInstructionSet::ARM7TDMI_THUMB => {
                    self.snapshot.effect_graph_startup_summary_thumb_hit_count = self
                        .snapshot
                        .effect_graph_startup_summary_thumb_hit_count
                        .saturating_add(count);
                }
                _ => {}
            }
            match summary_source {
                RuntimeGbaEffectGraphStartupSummarySource::Baseline => {
                    self.snapshot.effect_graph_startup_summary_baseline_hit_count = self
                        .snapshot
                        .effect_graph_startup_summary_baseline_hit_count
                        .saturating_add(count);
                }
                RuntimeGbaEffectGraphStartupSummarySource::Refined => {
                    self.snapshot.effect_graph_startup_summary_refined_hit_count = self
                        .snapshot
                        .effect_graph_startup_summary_refined_hit_count
                        .saturating_add(count);
                }
            }
            if summary_hit.is_straight_line_optimizable_candidate() {
                self.snapshot
                    .effect_graph_startup_summary_executable_candidate_hit_count = self
                    .snapshot
                    .effect_graph_startup_summary_executable_candidate_hit_count
                    .saturating_add(count);
                self.snapshot
                    .effect_graph_startup_summary_executable_candidate_instruction_count = self
                    .snapshot
                    .effect_graph_startup_summary_executable_candidate_instruction_count
                    .saturating_add(u64::from(summary_hit.instruction_count()).saturating_mul(count));
                if matches!(summary_source, RuntimeGbaEffectGraphStartupSummarySource::Refined) {
                    self.snapshot
                        .effect_graph_startup_summary_refined_executable_candidate_hit_count = self
                        .snapshot
                        .effect_graph_startup_summary_refined_executable_candidate_hit_count
                        .saturating_add(count);
                }
            }
        } else {
            increment_effect_graph_startup_summary_sample_count_by(&mut self.effect_graph_startup_summary_miss_samples, sample_key, count);
            self.snapshot.effect_graph_startup_summary_miss_count = self
                .snapshot
                .effect_graph_startup_summary_miss_count
                .saturating_add(count);
            self.snapshot.current_effect_graph_startup_summary_hit = Some(false);
        }
    }

    fn record_display_state(
        &mut self,
        display_state: GbaMachineDisplayState,
    ) {
        self.snapshot.display_control_raw_value = Some(display_state.display_control_raw_value());
        self.snapshot.display_status_raw_value = Some(display_state.display_status_raw_value());
        self.snapshot.vertical_count = Some(display_state.vertical_count());
        self.snapshot.backdrop_color_raw_value = Some(display_state.backdrop_color_raw_value());
        self.snapshot.display_mode = Some(display_state.display_mode());
        self.snapshot.frame_select = Some(display_state.frame_select());
        self.snapshot.forced_blank = Some(display_state.forced_blank());
        self.snapshot.enabled_background_mask = Some(enabled_background_mask(display_state));
        self.snapshot.objects_enabled = Some(display_state.objects_enabled());
        self.snapshot.any_window_enabled = Some(display_state.window_0_enabled() || display_state.window_1_enabled() || display_state.object_window_enabled());
        self.snapshot.bitmap_direct_scanline_path_label = Some(display_state.bitmap_direct_scanline_path_label().to_string());
        self.snapshot.bitmap_direct_scanline_miss_reason_label = display_state
            .bitmap_direct_scanline_miss_reason_label()
            .map(str::to_string);
        self.record_display_profile_sample(display_state);
    }

    fn record_display_profile_sample(
        &mut self,
        display_state: GbaMachineDisplayState,
    ) {
        self.snapshot.display_state_sample_count = self.snapshot.display_state_sample_count.saturating_add(1);
        let display_mode_index = usize::from(display_state.display_mode());
        if let Some(display_mode_sample_count) = self
            .snapshot
            .display_mode_sample_counts
            .get_mut(display_mode_index)
        {
            *display_mode_sample_count = display_mode_sample_count.saturating_add(1);
        }

        if display_state.objects_enabled() {
            self.snapshot.objects_enabled_sample_count = self.snapshot.objects_enabled_sample_count.saturating_add(1);
        }
        if display_state.window_0_enabled() || display_state.window_1_enabled() || display_state.object_window_enabled() {
            self.snapshot.any_window_enabled_sample_count = self.snapshot.any_window_enabled_sample_count.saturating_add(1);
        }
        if display_state.object_window_enabled() {
            self.snapshot.object_window_enabled_sample_count = self
                .snapshot
                .object_window_enabled_sample_count
                .saturating_add(1);
        }
        if display_state.blend_effect_active() {
            self.snapshot.blend_effect_active_sample_count = self.snapshot.blend_effect_active_sample_count.saturating_add(1);
        }

        if display_state.bitmap_direct_scanline_path_is_hit() {
            self.snapshot.bitmap_direct_scanline_hit_sample_count = self
                .snapshot
                .bitmap_direct_scanline_hit_sample_count
                .saturating_add(1);
        } else {
            self.snapshot.bitmap_direct_scanline_miss_sample_count = self
                .snapshot
                .bitmap_direct_scanline_miss_sample_count
                .saturating_add(1);
            if let Some(miss_reason_index) = bitmap_direct_scanline_miss_reason_index(display_state) {
                self.snapshot.bitmap_direct_scanline_miss_reason_sample_counts[miss_reason_index] =
                    self.snapshot.bitmap_direct_scanline_miss_reason_sample_counts[miss_reason_index].saturating_add(1);
            }
        }
    }
}

fn add_u32_counts_to_u64_counts<const N: usize>(
    target: &mut [u64; N],
    other: [u32; N],
) {
    for (target_count, other_count) in target.iter_mut().zip(other) {
        *target_count = target_count.saturating_add(u64::from(other_count));
    }
}

fn increment_effect_graph_startup_summary_sample_count_by(
    samples: &mut HashMap<RuntimeGbaEffectGraphStartupSummarySampleKey, u64>,
    key: RuntimeGbaEffectGraphStartupSummarySampleKey,
    count: u64,
) {
    let sample_count = samples.entry(key).or_default();
    *sample_count = sample_count.saturating_add(count);
}

fn increment_effect_graph_startup_summary_shape_sample_count_by(
    samples: &mut HashMap<RuntimeGbaEffectGraphStartupSummaryShapeSampleKey, RuntimeGbaEffectGraphStartupSummaryShapeSample>,
    source: RuntimeGbaEffectGraphStartupSummarySource,
    summary_record: EffectGraphSummaryRecord,
    count: u64,
) {
    let sample_key = RuntimeGbaEffectGraphStartupSummaryShapeSampleKey::new(source, summary_record);
    let sample = samples
        .entry(sample_key)
        .or_insert_with(|| RuntimeGbaEffectGraphStartupSummaryShapeSample::new(source, summary_record, 0));
    sample.count = sample.count.saturating_add(count);
}

fn top_effect_graph_startup_summary_samples(
    samples: &HashMap<RuntimeGbaEffectGraphStartupSummarySampleKey, u64>
) -> Vec<RuntimeGbaEffectGraphStartupSummarySample> {
    let mut top_samples: Vec<_> = samples
        .iter()
        .map(|(key, count)| RuntimeGbaEffectGraphStartupSummarySample::new(*key, *count))
        .collect();
    top_samples.sort_by(|left, right| {
        right
            .count()
            .cmp(&left.count())
            .then_with(|| left.instruction_address().cmp(&right.instruction_address()))
            .then_with(|| left.instruction_set().id().cmp(&right.instruction_set().id()))
    });
    top_samples.truncate(EFFECT_GRAPH_STARTUP_SUMMARY_TOP_SAMPLE_COUNT);
    top_samples
}

fn top_effect_graph_startup_summary_shape_samples(
    samples: &HashMap<RuntimeGbaEffectGraphStartupSummaryShapeSampleKey, RuntimeGbaEffectGraphStartupSummaryShapeSample>
) -> Vec<RuntimeGbaEffectGraphStartupSummaryShapeSample> {
    let mut top_samples: Vec<_> = samples.values().copied().collect();
    top_samples.sort_by(|left, right| {
        let left_weighted_instruction_count = left
            .count()
            .saturating_mul(u64::from(left.summary_record().instruction_count()));
        let right_weighted_instruction_count = right
            .count()
            .saturating_mul(u64::from(right.summary_record().instruction_count()));
        right_weighted_instruction_count
            .cmp(&left_weighted_instruction_count)
            .then_with(|| right.count().cmp(&left.count()))
            .then_with(|| {
                left.summary_record()
                    .entry_address()
                    .cmp(&right.summary_record().entry_address())
            })
            .then_with(|| {
                left.summary_record()
                    .instruction_set()
                    .id()
                    .cmp(&right.summary_record().instruction_set().id())
            })
    });
    top_samples.truncate(EFFECT_GRAPH_STARTUP_SUMMARY_TOP_SHAPE_SAMPLE_COUNT);
    top_samples
}

fn low_power_state_label(low_power_state: GbaMachineLowPowerState) -> &'static str {
    match low_power_state {
        GbaMachineLowPowerState::Halt => "halt",
        GbaMachineLowPowerState::Stop => "stop",
    }
}

const fn enabled_background_mask(display_state: GbaMachineDisplayState) -> u8 {
    (display_state.background_0_enabled() as u8)
        | ((display_state.background_1_enabled() as u8) << 1)
        | ((display_state.background_2_enabled() as u8) << 2)
        | ((display_state.background_3_enabled() as u8) << 3)
}

fn bitmap_direct_scanline_miss_reason_index(display_state: GbaMachineDisplayState) -> Option<usize> {
    match display_state.bitmap_direct_scanline_miss_reason_label()? {
        "unsupported_display_mode" => Some(0),
        "background2_disabled" => Some(1),
        "window_enabled" => Some(2),
        "blending_enabled" => Some(3),
        "background_mosaic_enabled" => Some(4),
        "affine_transform_unsupported" => Some(5),
        "subpixel_source_origin" => Some(6),
        _ => None,
    }
}
