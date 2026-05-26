use crate::boot_smoke_frame_analysis::{BootSmokeFrameFingerprint, fingerprint_visible_frame};
use anyhow::{Context, Result, bail};
use emulation_common_effect_graph_representations::{EffectGraphExecutableSpanLoweringClass, EffectGraphMemoryEffectPattern, EffectInstructionSet};
use emulation_gba_input::GbaKey;
use emulation_gba_machine::{
    GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_IO_HALFWORD_ADDRESS_COUNT, GBA_MACHINE_ARM7TDMI_PREPARED_BLOCK_MEMORY_RUNTIME_GUARD_REASON_LABELS,
    GBA_MACHINE_ARM7TDMI_PREPARED_DIRECT_MEMORY_RUNTIME_GUARD_REASON_LABELS, GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ACTIVATION_MISS_REASON_LABELS,
    GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_LABELS, GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_FALLBACK_REASON_LABELS,
    GBA_MACHINE_ARM7TDMI_PREPARED_RUNTIME_SUPPRESSION_REASON_LABELS, GbaMachineArm7tdmiBlockFallbackReason, GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason,
    GbaMachineArm7tdmiDirectSafeMemoryPlanMissAccessWidth, GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason,
    GbaMachineArm7tdmiDirectSafeMemoryPlanMissStoreFenceClass, GbaMachineArm7tdmiDirectSafeSpanRunStopReason, GbaMachineArm7tdmiPerformanceHandlerKind,
    GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason, GbaMachineArm7tdmiRejectedProofRuntimeFlushReason,
    GbaMachineArm7tdmiRejectedProofRuntimeFlushSource, GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource, GbaMachineArm7tdmiThumbBlockDataTransferShape,
    GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket, GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket, GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket,
    GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket, GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket, GbaMachineArm7tdmiThumbLoadStoreShape,
    GbaMachineStepCollection, GbaMachineVisibleFrame,
};
use runtime_gba_session::{
    RuntimeGbaEffectGraphBuildPhaseStats, RuntimeGbaEffectGraphRefinementProjection, RuntimeGbaEffectGraphStartupSummarySample,
    RuntimeGbaEffectGraphStartupSummaryShapeSample, RuntimeGbaEffectGraphStartupSummarySource, RuntimeGbaLinkedSession,
    RuntimeGbaLinkedSessionDiagnosticsSnapshot, RuntimeGbaLinkedSessionPreparedExecutionMode, RuntimeGbaLinkedSessionStartupPhaseStats,
};
use serde::Serialize;
use std::{
    collections::HashSet,
    ffi::OsStr,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

const DEFAULT_DURATION_SECONDS: u64 = 20;
const DEFAULT_POLL_MILLISECONDS: u64 = 16;
const DEFAULT_TAP_PRESS_MILLISECONDS: u64 = 120;
const DEFAULT_TAP_RELEASE_MILLISECONDS: u64 = 240;
const DEFAULT_SAMPLE_SEED: u64 = 0xD017_05BA_2026_0425;
const GBA_RAW_WHITE_COLOR: u16 = 0x7FFF;
const DEFAULT_BOOT_SMOKE_GBA_COUNT: usize = 1;
const MIN_BOOT_SMOKE_GBA_COUNT: usize = 1;
const MAX_BOOT_SMOKE_GBA_COUNT: usize = 4;
const ARM7TDMI_ACTIVATION_MISS_THUMB_PC_SAMPLE_FLAG: u32 = 0x8000_0000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BootSmokeScenario {
    Idle,
    TapA,
    TapAStart,
    TapAStartCombo,
}

impl BootSmokeScenario {
    fn from_str(value: &str) -> Result<Self> {
        match value {
            "idle" => Ok(Self::Idle),
            "tap-a" => Ok(Self::TapA),
            "advance" | "tap-a-start" => Ok(Self::TapAStart),
            "a-start" | "z-start" | "tap-a-start-combo" => Ok(Self::TapAStartCombo),
            _ => bail!("Unsupported boot smoke scenario: {value}"),
        }
    }

    fn pressed_keys_mask(
        self,
        elapsed: Duration,
        options: &BootSmokeOptions,
    ) -> u16 {
        match self {
            Self::Idle => 0,
            Self::TapA => {
                let period_millis = options
                    .tap_press_milliseconds
                    .saturating_add(options.tap_release_milliseconds);
                if period_millis == 0 {
                    return 0;
                }

                let elapsed_period_millis = (elapsed.as_millis() as u64) % period_millis;
                if elapsed_period_millis < options.tap_press_milliseconds {
                    GbaKey::A.bit_mask()
                } else {
                    0
                }
            }
            Self::TapAStart => {
                let period_millis = options
                    .tap_press_milliseconds
                    .saturating_add(options.tap_release_milliseconds);
                if period_millis == 0 {
                    return 0;
                }

                let elapsed_millis = elapsed.as_millis() as u64;
                let elapsed_period_millis = elapsed_millis % period_millis;
                if elapsed_period_millis >= options.tap_press_milliseconds {
                    return 0;
                }

                let tap_index = elapsed_millis / period_millis;
                if tap_index % 2 == 0 { GbaKey::A.bit_mask() } else { GbaKey::Start.bit_mask() }
            }
            Self::TapAStartCombo => {
                let period_millis = options
                    .tap_press_milliseconds
                    .saturating_add(options.tap_release_milliseconds);
                if period_millis == 0 {
                    return 0;
                }

                let elapsed_period_millis = (elapsed.as_millis() as u64) % period_millis;
                if elapsed_period_millis < options.tap_press_milliseconds {
                    GbaKey::A.bit_mask() | GbaKey::Start.bit_mask()
                } else {
                    0
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct BootSmokeOptions {
    allow_visual_failures: bool,
    duration: Duration,
    final_frame_dump_directory: Option<PathBuf>,
    frame_trace_limit: usize,
    gba_count: usize,
    json_output_path: Option<PathBuf>,
    poll_interval: Duration,
    prepared_execution: BootSmokePreparedExecutionSelection,
    rom_directory: Option<PathBuf>,
    rom_paths: Vec<PathBuf>,
    sample_count: Option<usize>,
    sample_offset: usize,
    sample_seed: u64,
    scenarios: Vec<BootSmokeScenario>,
    stop_after_failures: Option<usize>,
    stop_after_worker_errors: Option<usize>,
    step_collection: BootSmokeStepCollection,
    tap_press_milliseconds: u64,
    tap_release_milliseconds: u64,
    target_frame_serial: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BootSmokeStepCollection {
    Diagnostics,
    Live,
    LiveRefinement,
    PerformanceCounters,
}

impl BootSmokeStepCollection {
    fn from_str(value: &str) -> Result<Self> {
        match value {
            "diagnostics" | "full" => Ok(Self::Diagnostics),
            "live" | "runtime-essentials" => Ok(Self::Live),
            "live-refinement" | "runtime-refinement" | "refinement" => Ok(Self::LiveRefinement),
            "performance" | "performance-counters" | "perf" | "live-performance" => Ok(Self::PerformanceCounters),
            _ => bail!("Unsupported boot smoke step collection: {value}"),
        }
    }

    const fn gba_machine_step_collection(self) -> GbaMachineStepCollection {
        match self {
            Self::Diagnostics => GbaMachineStepCollection::Full,
            Self::Live => GbaMachineStepCollection::RuntimeEssentials,
            Self::LiveRefinement => GbaMachineStepCollection::RuntimeRefinement,
            Self::PerformanceCounters => GbaMachineStepCollection::PerformanceCounters,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BootSmokePreparedExecutionSelection {
    Prepared,
    PreparedNoStatic,
    PreparedStaticAll,
    PreparedStaticBulkMemoryPlansOnly,
    PreparedStaticRegisterOnly,
    PreparedStaticBlockMemoryOnly,
    PreparedStaticControlOnly,
    Disabled,
    Compare,
    CompareNoStatic,
}

impl BootSmokePreparedExecutionSelection {
    fn from_str(value: &str) -> Result<Self> {
        match value {
            "prepared" | "enabled" | "on" => Ok(Self::Prepared),
            "prepared-no-static" | "prepared-no-static-publication" | "no-static" => Ok(Self::PreparedNoStatic),
            "prepared-static-all" | "static-all" => Ok(Self::PreparedStaticAll),
            "prepared-static-bulk-plans-only" | "static-bulk-plans-only" | "bulk-plans-only" => Ok(Self::PreparedStaticBulkMemoryPlansOnly),
            "prepared-static-register-only" | "static-register-only" | "register-only" => Ok(Self::PreparedStaticRegisterOnly),
            "prepared-static-block-memory-only" | "static-block-memory-only" | "block-memory-only" => Ok(Self::PreparedStaticBlockMemoryOnly),
            "prepared-static-control-only" | "static-control-only" | "control-only" => Ok(Self::PreparedStaticControlOnly),
            "disabled" | "off" | "scalar" | "single-instruction" => Ok(Self::Disabled),
            "compare" | "a-b" | "ab" => Ok(Self::Compare),
            "compare-no-static" | "a-b-no-static" | "ab-no-static" => Ok(Self::CompareNoStatic),
            _ => bail!("Unsupported prepared execution mode: {value}"),
        }
    }

    const fn lanes(self) -> &'static [BootSmokePreparedExecutionLane] {
        match self {
            Self::Prepared => &[BootSmokePreparedExecutionLane::Prepared],
            Self::PreparedNoStatic => &[BootSmokePreparedExecutionLane::PreparedNoStatic],
            Self::PreparedStaticAll => &[BootSmokePreparedExecutionLane::PreparedStaticAll],
            Self::PreparedStaticBulkMemoryPlansOnly => &[BootSmokePreparedExecutionLane::PreparedStaticBulkMemoryPlansOnly],
            Self::PreparedStaticRegisterOnly => &[BootSmokePreparedExecutionLane::PreparedStaticRegisterOnly],
            Self::PreparedStaticBlockMemoryOnly => &[BootSmokePreparedExecutionLane::PreparedStaticBlockMemoryOnly],
            Self::PreparedStaticControlOnly => &[BootSmokePreparedExecutionLane::PreparedStaticControlOnly],
            Self::Disabled => &[BootSmokePreparedExecutionLane::Disabled],
            Self::Compare => &[
                BootSmokePreparedExecutionLane::Prepared,
                BootSmokePreparedExecutionLane::Disabled,
            ],
            Self::CompareNoStatic => &[
                BootSmokePreparedExecutionLane::PreparedNoStatic,
                BootSmokePreparedExecutionLane::Disabled,
            ],
        }
    }

    const fn prints_compare_summary(self) -> bool {
        matches!(self, Self::Compare | Self::CompareNoStatic)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BootSmokePreparedExecutionLane {
    Prepared,
    PreparedNoStatic,
    PreparedStaticAll,
    PreparedStaticBulkMemoryPlansOnly,
    PreparedStaticRegisterOnly,
    PreparedStaticBlockMemoryOnly,
    PreparedStaticControlOnly,
    Disabled,
}

impl BootSmokePreparedExecutionLane {
    const fn runtime_mode(self) -> RuntimeGbaLinkedSessionPreparedExecutionMode {
        match self {
            Self::Prepared => RuntimeGbaLinkedSessionPreparedExecutionMode::Enabled,
            Self::PreparedNoStatic => RuntimeGbaLinkedSessionPreparedExecutionMode::EnabledWithoutStaticPublication,
            Self::PreparedStaticAll => RuntimeGbaLinkedSessionPreparedExecutionMode::EnabledWithAllStaticPublication,
            Self::PreparedStaticBulkMemoryPlansOnly => RuntimeGbaLinkedSessionPreparedExecutionMode::EnabledWithStaticBulkMemoryPlansOnly,
            Self::PreparedStaticRegisterOnly => RuntimeGbaLinkedSessionPreparedExecutionMode::EnabledWithStaticRegisterEntriesOnly,
            Self::PreparedStaticBlockMemoryOnly => RuntimeGbaLinkedSessionPreparedExecutionMode::EnabledWithStaticBlockMemoryEntriesOnly,
            Self::PreparedStaticControlOnly => RuntimeGbaLinkedSessionPreparedExecutionMode::EnabledWithStaticControlEntriesOnly,
            Self::Disabled => RuntimeGbaLinkedSessionPreparedExecutionMode::Disabled,
        }
    }

    const fn is_prepared_lane(self) -> bool {
        !matches!(self, Self::Disabled)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BootSmokeStatus {
    StartupError,
    WorkerError,
    NoFrameObserved,
    OnlyBlankFramesObserved,
    EndedOnBlankFrame,
    EndedOnSolidWhiteFrame,
    StaticVisibleFrame,
    VisibleProgress,
}

impl BootSmokeStatus {
    pub const fn is_success(self) -> bool {
        matches!(self, Self::StaticVisibleFrame | Self::VisibleProgress)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct BootSmokeCaseReport {
    duration_milliseconds: u64,
    final_status: BootSmokeStatus,
    quiet_failure_bucket: Option<String>,
    first_frame_milliseconds: Option<u64>,
    first_non_blank_frame_milliseconds: Option<u64>,
    final_captured_scanline_count: Option<u16>,
    final_frame_hash: Option<u64>,
    final_non_black_pixel_count: Option<u32>,
    final_solid_raw_color: Option<u16>,
    frame_observations: Vec<BootSmokeFrameObservation>,
    frame_serial_updates_observed: u64,
    gba_count: usize,
    max_captured_scanline_count: u16,
    max_non_black_pixel_count: u32,
    rom_path: String,
    scenario: BootSmokeScenario,
    prepared_execution: BootSmokePreparedExecutionLane,
    step_collection: BootSmokeStepCollection,
    unique_frame_fingerprint_count: usize,
    unique_non_blank_frame_fingerprint_count: usize,
    startup_phase_stats: Option<BootSmokeStartupPhaseStats>,
    effect_graph_startup_build_phase_stats: Option<BootSmokeEffectGraphBuildPhaseStats>,
    effect_graph_refinement_projection: Option<BootSmokeEffectGraphRefinementProjection>,
    performance_relevance_kpis: Option<BootSmokePerformanceRelevanceKpis>,
    runtime_diagnostics: Option<BootSmokeRuntimeDiagnostics>,
    startup_error_message: Option<String>,
    worker_error_message: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct BootSmokeFrameObservation {
    elapsed_milliseconds: u64,
    frame_serial: u64,
    captured_scanline_count: u16,
    hash: u64,
    non_black_pixel_count: u32,
    solid_raw_color: Option<u16>,
}

impl BootSmokeFrameObservation {
    const fn new(
        elapsed_milliseconds: u64,
        frame_serial: u64,
        fingerprint: BootSmokeFrameFingerprint,
    ) -> Self {
        Self {
            elapsed_milliseconds,
            frame_serial,
            captured_scanline_count: fingerprint.captured_scanline_count,
            hash: fingerprint.hash,
            non_black_pixel_count: fingerprint.non_black_pixel_count,
            solid_raw_color: fingerprint.solid_raw_color,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct BootSmokeStartupPhaseStats {
    total_elapsed_nanoseconds: u64,
    rom_load_plan_elapsed_nanoseconds: u64,
    machine_construction_elapsed_nanoseconds: u64,
    startup_analysis_load_elapsed_nanoseconds: u64,
    runtime_configuration_elapsed_nanoseconds: u64,
    frame_slot_setup_elapsed_nanoseconds: u64,
    worker_spawn_elapsed_nanoseconds: u64,
}

impl From<RuntimeGbaLinkedSessionStartupPhaseStats> for BootSmokeStartupPhaseStats {
    fn from(stats: RuntimeGbaLinkedSessionStartupPhaseStats) -> Self {
        Self {
            total_elapsed_nanoseconds: stats.total_elapsed_nanoseconds(),
            rom_load_plan_elapsed_nanoseconds: stats.rom_load_plan_elapsed_nanoseconds(),
            machine_construction_elapsed_nanoseconds: stats.machine_construction_elapsed_nanoseconds(),
            startup_analysis_load_elapsed_nanoseconds: stats.startup_analysis_load_elapsed_nanoseconds(),
            runtime_configuration_elapsed_nanoseconds: stats.runtime_configuration_elapsed_nanoseconds(),
            frame_slot_setup_elapsed_nanoseconds: stats.frame_slot_setup_elapsed_nanoseconds(),
            worker_spawn_elapsed_nanoseconds: stats.worker_spawn_elapsed_nanoseconds(),
        }
    }
}

fn format_runtime_startup_phase_timing(startup_phase_stats: &BootSmokeStartupPhaseStats) -> String {
    format!(
        "  perf: runtime startup_phase_ns=total:{},rom_load_plan:{},machine_construction:{},startup_analysis_load:{},runtime_configuration:{},frame_slots:{},worker_spawn:{}",
        startup_phase_stats.total_elapsed_nanoseconds,
        startup_phase_stats.rom_load_plan_elapsed_nanoseconds,
        startup_phase_stats.machine_construction_elapsed_nanoseconds,
        startup_phase_stats.startup_analysis_load_elapsed_nanoseconds,
        startup_phase_stats.runtime_configuration_elapsed_nanoseconds,
        startup_phase_stats.frame_slot_setup_elapsed_nanoseconds,
        startup_phase_stats.worker_spawn_elapsed_nanoseconds,
    )
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct BootSmokeEffectGraphBuildPhaseStats {
    total_elapsed_nanoseconds: u64,
    range_elapsed_nanoseconds: u64,
    instruction_fact_elapsed_nanoseconds: u64,
    flow_graph_elapsed_nanoseconds: u64,
    audit_elapsed_nanoseconds: u64,
    summary_elapsed_nanoseconds: u64,
    import_elapsed_nanoseconds: u64,
}

impl From<RuntimeGbaEffectGraphBuildPhaseStats> for BootSmokeEffectGraphBuildPhaseStats {
    fn from(stats: RuntimeGbaEffectGraphBuildPhaseStats) -> Self {
        Self {
            total_elapsed_nanoseconds: stats.total_elapsed_nanoseconds(),
            range_elapsed_nanoseconds: stats.range_elapsed_nanoseconds(),
            instruction_fact_elapsed_nanoseconds: stats.instruction_fact_elapsed_nanoseconds(),
            flow_graph_elapsed_nanoseconds: stats.flow_graph_elapsed_nanoseconds(),
            audit_elapsed_nanoseconds: stats.audit_elapsed_nanoseconds(),
            summary_elapsed_nanoseconds: stats.summary_elapsed_nanoseconds(),
            import_elapsed_nanoseconds: stats.import_elapsed_nanoseconds(),
        }
    }
}

fn format_effect_graph_startup_build_phase_timing(build_stats: &BootSmokeEffectGraphBuildPhaseStats) -> String {
    format!(
        "  perf: effect_graph startup_build_phase_ns=total:{},range_planning:{},instruction_facts:{},flow_graph:{},audit_total:{},summary_publication:{},prepared_import_selection:{}",
        build_stats.total_elapsed_nanoseconds,
        build_stats.range_elapsed_nanoseconds,
        build_stats.instruction_fact_elapsed_nanoseconds,
        build_stats.flow_graph_elapsed_nanoseconds,
        build_stats.audit_elapsed_nanoseconds,
        build_stats.summary_elapsed_nanoseconds,
        build_stats.import_elapsed_nanoseconds,
    )
}

fn format_effect_graph_startup_static_import_timing(runtime_diagnostics: &BootSmokeRuntimeDiagnostics) -> String {
    format!(
        "  perf: effect_graph startup_static_imports publication_enabled={} candidate_entries={} candidate_register_entries={} candidate_block_memory_entries={} candidate_control_entries={} selected_entries={} selected_register_entries={} selected_block_memory_entries={} selected_control_entries={} publication_budget_entries={} skipped_budget={} entry_batches={} register_entries={} block_memory_entries={} control_entries={} payload_build_shards={} payload_import_batches={} payload_arm={} payload_thumb={} payload_addr_range={}-{} payload_page_range={}-{} bulk_plan_import_ns={} payload_build_ns={} shared_image_build_ns={} shared_image_install_ns={} payload_publication_total_ns={}",
        runtime_diagnostics.effect_graph_startup_static_import_publication_enabled,
        runtime_diagnostics.effect_graph_startup_static_import_candidate_entry_count,
        runtime_diagnostics.effect_graph_startup_static_import_candidate_register_entry_count,
        runtime_diagnostics.effect_graph_startup_static_import_candidate_block_memory_entry_count,
        runtime_diagnostics.effect_graph_startup_static_import_candidate_control_entry_count,
        runtime_diagnostics.effect_graph_startup_static_import_selected_entry_count,
        runtime_diagnostics.effect_graph_startup_static_import_selected_register_entry_count,
        runtime_diagnostics.effect_graph_startup_static_import_selected_block_memory_entry_count,
        runtime_diagnostics.effect_graph_startup_static_import_selected_control_entry_count,
        runtime_diagnostics.effect_graph_startup_static_import_publication_budget_entry_count,
        runtime_diagnostics.effect_graph_startup_static_import_publication_skipped_budget,
        runtime_diagnostics.effect_graph_startup_static_import_prepared_entry_batch_count,
        runtime_diagnostics.effect_graph_startup_static_import_prepared_register_entry_import_count,
        runtime_diagnostics.effect_graph_startup_static_import_prepared_block_memory_entry_import_count,
        runtime_diagnostics.effect_graph_startup_static_import_prepared_control_entry_import_count,
        runtime_diagnostics.effect_graph_startup_static_import_payload_build_shard_count,
        runtime_diagnostics.effect_graph_startup_static_import_payload_import_batch_count,
        runtime_diagnostics.effect_graph_startup_static_import_payload_import_arm_payload_count,
        runtime_diagnostics.effect_graph_startup_static_import_payload_import_thumb_payload_count,
        format_optional_u32_hex(runtime_diagnostics.effect_graph_startup_static_import_payload_import_first_instruction_address),
        format_optional_u32_hex(runtime_diagnostics.effect_graph_startup_static_import_payload_import_last_instruction_address),
        format_optional_usize(runtime_diagnostics.effect_graph_startup_static_import_payload_import_first_page_index),
        format_optional_usize(runtime_diagnostics.effect_graph_startup_static_import_payload_import_last_page_index),
        runtime_diagnostics.effect_graph_startup_static_import_bulk_memory_plan_import_elapsed_nanoseconds,
        runtime_diagnostics.effect_graph_startup_static_import_payload_build_elapsed_nanoseconds,
        runtime_diagnostics.effect_graph_startup_static_import_payload_image_build_elapsed_nanoseconds,
        runtime_diagnostics.effect_graph_startup_static_import_payload_image_install_elapsed_nanoseconds,
        runtime_diagnostics.effect_graph_startup_static_import_payload_import_elapsed_nanoseconds,
    )
}

fn format_effect_graph_refinement_static_import_timing(runtime_diagnostics: &BootSmokeRuntimeDiagnostics) -> String {
    format!(
        "  perf: effect_graph refinement_static_imports entry_batches={} register_entries={} block_memory_entries={} control_entries={} payload_build_shards={} payload_import_batches={} payload_arm={} payload_thumb={} payload_addr_range={}-{} payload_page_range={}-{} bulk_plan_import_ns={} payload_build_ns={} shared_image_build_ns={} shared_image_install_ns={} payload_publication_total_ns={}",
        runtime_diagnostics.effect_graph_refinement_static_import_prepared_entry_batch_count,
        runtime_diagnostics.effect_graph_refinement_static_import_prepared_register_entry_import_count,
        runtime_diagnostics.effect_graph_refinement_static_import_prepared_block_memory_entry_import_count,
        runtime_diagnostics.effect_graph_refinement_static_import_prepared_control_entry_import_count,
        runtime_diagnostics.effect_graph_refinement_static_import_payload_build_shard_count,
        runtime_diagnostics.effect_graph_refinement_static_import_payload_import_batch_count,
        runtime_diagnostics.effect_graph_refinement_static_import_payload_import_arm_payload_count,
        runtime_diagnostics.effect_graph_refinement_static_import_payload_import_thumb_payload_count,
        format_optional_u32_hex(runtime_diagnostics.effect_graph_refinement_static_import_payload_import_first_instruction_address),
        format_optional_u32_hex(runtime_diagnostics.effect_graph_refinement_static_import_payload_import_last_instruction_address),
        format_optional_usize(runtime_diagnostics.effect_graph_refinement_static_import_payload_import_first_page_index),
        format_optional_usize(runtime_diagnostics.effect_graph_refinement_static_import_payload_import_last_page_index),
        runtime_diagnostics.effect_graph_refinement_static_import_bulk_memory_plan_import_elapsed_nanoseconds,
        runtime_diagnostics.effect_graph_refinement_static_import_payload_build_elapsed_nanoseconds,
        runtime_diagnostics.effect_graph_refinement_static_import_payload_image_build_elapsed_nanoseconds,
        runtime_diagnostics.effect_graph_refinement_static_import_payload_image_install_elapsed_nanoseconds,
        runtime_diagnostics.effect_graph_refinement_static_import_payload_import_elapsed_nanoseconds,
    )
}

fn format_effect_graph_startup_prepared_package_stats(runtime_diagnostics: &BootSmokeRuntimeDiagnostics) -> String {
    format!(
        "  perf: effect_graph startup_prepared_packages packages={} register_only={} memory_packages={} memory_with_local_register_producers={} memory_without_local_register_producers={} control_only={} dynamic_exit={} package_import_instrs={} memory_package_import_instrs={} max_package_import_instrs={} selection_budget_instrs={} selected={} selected_memory={} selected_control={} selected_dynamic_exit={} selected_instrs={} selected_memory_instrs={} skipped_dependency={} skipped_budget={} skipped_budget_instrs={}",
        runtime_diagnostics.effect_graph_startup_prepared_package_count,
        runtime_diagnostics.effect_graph_startup_prepared_register_only_package_count,
        runtime_diagnostics.effect_graph_startup_prepared_memory_package_count,
        runtime_diagnostics.effect_graph_startup_prepared_memory_package_with_local_register_producer_count,
        runtime_diagnostics.effect_graph_startup_prepared_memory_package_without_local_register_producer_count,
        runtime_diagnostics.effect_graph_startup_prepared_control_only_package_count,
        runtime_diagnostics.effect_graph_startup_prepared_dynamic_exit_package_count,
        runtime_diagnostics.effect_graph_startup_prepared_package_import_instruction_count,
        runtime_diagnostics.effect_graph_startup_prepared_memory_package_import_instruction_count,
        runtime_diagnostics.effect_graph_startup_prepared_max_package_import_instruction_count,
        runtime_diagnostics.effect_graph_startup_prepared_selection_instruction_budget,
        runtime_diagnostics.effect_graph_startup_prepared_selected_package_count,
        runtime_diagnostics.effect_graph_startup_prepared_selected_memory_package_count,
        runtime_diagnostics.effect_graph_startup_prepared_selected_control_package_count,
        runtime_diagnostics.effect_graph_startup_prepared_selected_dynamic_exit_package_count,
        runtime_diagnostics.effect_graph_startup_prepared_selected_package_import_instruction_count,
        runtime_diagnostics.effect_graph_startup_prepared_selected_memory_package_import_instruction_count,
        runtime_diagnostics.effect_graph_startup_prepared_skipped_dependency_package_count,
        runtime_diagnostics.effect_graph_startup_prepared_skipped_budget_package_count,
        runtime_diagnostics.effect_graph_startup_prepared_skipped_budget_import_instruction_count,
    )
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct BootSmokeEffectGraphRefinementProjection {
    unique_seed_address_count: usize,
    seeded_sample_count: u64,
    ignored_sample_count: u64,
    projected_sample_count: u64,
    projected_hit_sample_count: u64,
    projected_miss_sample_count: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct BootSmokePerformanceRelevanceKpis {
    verdict: String,
    why: String,
    prepared_payload_bytes_per_second: String,
    prepared_payload_bytes_per_frame: String,
    prepared_payload_runs_per_frame: String,
    prepared_average_payload_bytes_per_run: String,
    prepared_instruction_share_of_measured_cpu_fast_paths: String,
    prepared_payload_runs_share_of_old_path_instruction_volume: String,
    prepared_payload_bytes_per_1000_old_path_instructions: String,
    old_path_instructions_per_prepared_payload_byte: String,
    old_path_instructions_per_frame: String,
    direct_safe_instructions_per_frame: String,
    register_only_instructions_per_frame: String,
    residual_generic_instructions_per_frame: String,
    runtime_quiet_queries_per_frame: String,
    exact_runtime_boundaries_per_frame: String,
    prepared_payload_bytes: u64,
    prepared_payload_runs: u64,
    prepared_instruction_count: u64,
    old_path_instruction_count: u64,
    direct_safe_instruction_count: u64,
    register_only_instruction_count: u64,
    residual_generic_instruction_count: u64,
    runtime_quiet_query_count: u64,
    exact_runtime_boundary_count: u64,
    frame_count: u64,
    duration_milliseconds: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct BootSmokeRuntimeDiagnostics {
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
    dma_service_trigger_counts: Vec<BootSmokeNamedCounter>,
    dma_transfer_timing_counts: Vec<BootSmokeNamedCounter>,
    dma_channel_counts: Vec<BootSmokeNamedCounter>,
    dma_transfer_width_counts: Vec<BootSmokeNamedCounter>,
    dma_source_region_counts: Vec<BootSmokeNamedCounter>,
    dma_destination_region_counts: Vec<BootSmokeNamedCounter>,
    dma_remaining_transfer_unit_bucket_counts: Vec<BootSmokeNamedCounter>,
    hblank_dma_activation_count: u64,
    vblank_dma_activation_count: u64,
    special_dma_activation_count: u64,
    timer_overflow_count: u64,
    runtime_boundary_exact_cycle_count: u64,
    runtime_boundary_failed_eventless_advance_count: u64,
    runtime_boundary_hardware_chunk_count: u64,
    runtime_boundary_eventless_advance_count: u64,
    runtime_boundary_reason_counts: Vec<BootSmokeNamedCounter>,
    runtime_boundary_span_bucket_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_performance_counters_enabled: bool,
    arm7tdmi_prepared_effect_block_entry_lookup_count: u64,
    arm7tdmi_prepared_effect_block_entry_hit_count: u64,
    arm7tdmi_prepared_effect_block_entry_activation_miss_count: u64,
    arm7tdmi_prepared_effect_block_entry_activation_miss_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_effect_block_entry_activation_miss_reason_pc_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_effect_block_entry_runtime_suppression_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_effect_block_entry_execution_count: u64,
    arm7tdmi_prepared_effect_block_entry_execution_instruction_count: u64,
    arm7tdmi_prepared_effect_block_entry_execution_max_instruction_count: u64,
    arm7tdmi_prepared_effect_block_entry_execution_instruction_bucket_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_effect_block_entry_execution_class_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_effect_block_entry_execution_class_instruction_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_static_execution_block_span_run_count: u64,
    arm7tdmi_prepared_static_execution_block_span_instruction_count: u64,
    arm7tdmi_prepared_static_execution_block_span_max_instruction_count: u64,
    arm7tdmi_prepared_static_execution_block_span_block_count: u64,
    arm7tdmi_prepared_static_execution_block_span_max_block_count: u64,
    arm7tdmi_prepared_effect_block_payload_execution_count: u64,
    arm7tdmi_prepared_effect_block_payload_transfer_byte_count: u64,
    arm7tdmi_prepared_effect_block_payload_max_transfer_byte_count: u64,
    arm7tdmi_prepared_effect_block_payload_table_init_count: u64,
    arm7tdmi_prepared_effect_block_payload_table_init_transfer_byte_count: u64,
    arm7tdmi_prepared_effect_block_payload_fill_count: u64,
    arm7tdmi_prepared_effect_block_payload_fill_transfer_byte_count: u64,
    arm7tdmi_prepared_effect_block_payload_copy_count: u64,
    arm7tdmi_prepared_effect_block_payload_copy_transfer_byte_count: u64,
    arm7tdmi_prepared_effect_block_payload_block_transfer_count: u64,
    arm7tdmi_prepared_effect_block_payload_block_transfer_byte_count: u64,
    arm7tdmi_prepared_effect_block_payload_vector_lane_candidate_count: u64,
    arm7tdmi_prepared_effect_block_payload_vector_lane_commit_count: u64,
    arm7tdmi_prepared_effect_block_payload_vector_lane_fallback_count: u64,
    arm7tdmi_prepared_effect_block_payload_vector_lane_transfer_byte_count: u64,
    arm7tdmi_prepared_effect_block_payload_vector_lane_max_transfer_byte_count: u64,
    arm7tdmi_prepared_effect_block_entry_fallback_count: u64,
    arm7tdmi_prepared_effect_block_entry_fallback_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_effect_block_entry_fallback_class_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_effect_block_entry_fallback_reason_class_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_effect_block_entry_fallback_pc_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_effect_block_entry_fallback_reason_class_pc_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_block_memory_runtime_guard_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_block_memory_runtime_guard_reason_pc_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_block_memory_runtime_guard_reason_region_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_direct_memory_runtime_guard_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_direct_memory_runtime_guard_reason_pc_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_direct_memory_runtime_guard_reason_region_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_direct_memory_load_surface_runtime_eventful_io_halfword_address_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_prepared_direct_memory_store_target_unavailable_io_halfword_address_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_cached_dispatch_instruction_count: u64,
    arm7tdmi_active_block_tail_generic_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_generic_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_stitch_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_register_run_stitch_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_instruction_stitch_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_direct_safe_instruction_stitch_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_generic_instruction_stitch_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_max_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_probe_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_hit_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_fill_hit_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_copy_hit_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_transfer_byte_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_max_transfer_byte_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_guard_pass_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_max_transfer_byte_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_cursor_hit_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_cursor_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_cursor_max_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_run_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_run_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_run_max_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_cursor_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_cursor_max_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_max_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_direct_safe_span_run_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_direct_safe_span_run_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_run_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_run_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_run_max_instruction_count: u64,
    arm7tdmi_runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_register_only_cached_instruction_count: u64,
    arm7tdmi_register_only_cached_block_run_count: u64,
    arm7tdmi_register_only_cached_block_run_instruction_count: u64,
    arm7tdmi_direct_safe_memory_plan_instruction_count: u64,
    arm7tdmi_direct_safe_memory_plan_pc_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_arm_block_transfer_instruction_count: u64,
    arm7tdmi_direct_safe_arm_block_transfer_byte_count: u64,
    arm7tdmi_direct_safe_arm_block_transfer_pc_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_thumb_block_transfer_instruction_count: u64,
    arm7tdmi_direct_safe_thumb_block_transfer_byte_count: u64,
    arm7tdmi_direct_safe_thumb_block_transfer_pc_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_standard_direct_safe_preproved_memory_tail_hit_count: u64,
    arm7tdmi_standard_direct_safe_preproved_memory_tail_instruction_count: u64,
    arm7tdmi_standard_direct_safe_preproved_memory_tail_max_instruction_count: u64,
    arm7tdmi_prepared_static_runtime_batch_flush_count: u64,
    arm7tdmi_prepared_static_runtime_batch_cycle_count: u64,
    arm7tdmi_prepared_static_runtime_batch_max_cycle_count: u64,
    arm7tdmi_runtime_quiet_window_query_count: u64,
    arm7tdmi_proven_eventless_runtime_flush_count: u64,
    arm7tdmi_proven_exact_boundary_runtime_flush_count: u64,
    arm7tdmi_generic_runtime_flush_count: u64,
    arm7tdmi_generic_runtime_flush_without_proof_count: u64,
    arm7tdmi_generic_runtime_flush_after_rejected_proof_count: u64,
    arm7tdmi_generic_runtime_flush_after_post_instruction_dma_count: u64,
    arm7tdmi_generic_runtime_flush_after_post_instruction_dma_with_proof_count: u64,
    arm7tdmi_generic_runtime_flush_after_post_instruction_dma_without_proof_count: u64,
    arm7tdmi_generic_runtime_flush_after_audio_replay_unsafe_count: u64,
    arm7tdmi_generic_runtime_flush_without_proof_handler_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_after_rejected_proof_handler_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_after_rejected_proof_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_after_rejected_proof_source_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_shape_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_shape_region_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_shape_io_address_bucket_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_effective_register_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_aligned_register_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_alignment_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_pending_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_control_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_effective_register_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_aligned_register_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_alignment_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_pending_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_control_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_exact_runtime_boundary_cycle_count: u64,
    arm7tdmi_scheduler_only_runtime_boundary_count: u64,
    arm7tdmi_runtime_boundary_live_reconcile_count: u64,
    arm7tdmi_runtime_boundary_live_reconcile_source_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_decode_cache_lookup_count: u64,
    arm7tdmi_decode_cache_hit_count: u64,
    arm7tdmi_rom_decode_cache_lookup_count: u64,
    arm7tdmi_rom_decode_cache_hit_count: u64,
    arm7tdmi_shared_rom_decode_page_hit_count: u64,
    arm7tdmi_shared_rom_decode_page_publish_count: u64,
    arm7tdmi_block_cache_lookup_count: u64,
    arm7tdmi_block_cache_hit_count: u64,
    arm7tdmi_rom_block_cache_lookup_count: u64,
    arm7tdmi_rom_block_cache_hit_count: u64,
    arm7tdmi_block_compile_attempt_count: u64,
    arm7tdmi_block_compile_success_count: u64,
    arm7tdmi_block_compile_negative_count: u64,
    arm7tdmi_rom_block_compile_attempt_count: u64,
    arm7tdmi_rom_block_compile_success_count: u64,
    arm7tdmi_rom_block_compile_negative_count: u64,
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
    arm7tdmi_active_block_tail_cursor_lookup_count: u64,
    arm7tdmi_active_block_tail_cursor_hit_count: u64,
    arm7tdmi_fallback_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_cached_dispatch_handler_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_handler_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_access_width_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_address_region_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_io_address_bucket_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_io_halfword_address_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_load_io_halfword_address_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_store_io_halfword_address_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_store_fence_class_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_register_only_run_unavailable_handler_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_cached_dispatch_thumb_block_data_transfer_shape_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_region_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_register_only_run_unavailable_thumb_block_data_transfer_shape_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_generic_cached_dispatch_thumb_load_store_shape_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_thumb_load_store_shape_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_thumb_load_store_shape_reason_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_thumb_load_store_shape_region_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_direct_safe_memory_plan_missing_thumb_load_store_shape_io_address_bucket_counts: Vec<BootSmokeNamedCounter>,
    arm7tdmi_register_only_run_unavailable_thumb_load_store_shape_counts: Vec<BootSmokeNamedCounter>,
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
    effect_graph_startup_summary_hit_samples: Vec<BootSmokeNamedCounter>,
    effect_graph_startup_summary_hot_shapes: Vec<BootSmokeEffectGraphSummaryShapeCounter>,
    effect_graph_startup_summary_executable_lowering_counts: Vec<BootSmokeNamedCounter>,
    effect_graph_startup_summary_executable_lowering_instruction_counts: Vec<BootSmokeNamedCounter>,
    effect_graph_startup_summary_miss_samples: Vec<BootSmokeNamedCounter>,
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
    display_mode_sample_counts: Vec<BootSmokeNamedCounter>,
    objects_enabled_sample_count: u64,
    any_window_enabled_sample_count: u64,
    object_window_enabled_sample_count: u64,
    blend_effect_active_sample_count: u64,
    bitmap_direct_scanline_hit_sample_count: u64,
    bitmap_direct_scanline_miss_sample_count: u64,
    bitmap_direct_scanline_miss_reason_sample_counts: Vec<BootSmokeNamedCounter>,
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
    execution_mode: Option<String>,
    privilege_mode: Option<String>,
    irq_disabled: Option<bool>,
    low_power_state: Option<String>,
    pending_no_bios_intr_wait_interrupt_mask: Option<u16>,
    master_interrupt_enable: Option<u16>,
    interrupt_enable: Option<u16>,
    interrupt_request: Option<u16>,
    enabled_pending_interrupt: Option<u16>,
    post_boot_flag: Option<u8>,
    display_control: Option<u16>,
    display_status: Option<u16>,
    vertical_count: Option<u16>,
    backdrop_color: Option<u16>,
    display_mode: Option<u8>,
    frame_select: Option<bool>,
    forced_blank: Option<bool>,
    enabled_background_mask: Option<u8>,
    objects_enabled: Option<bool>,
    any_window_enabled: Option<bool>,
    bitmap_direct_scanline_path: Option<String>,
    bitmap_direct_scanline_miss_reason: Option<String>,
    eeprom_command: Option<String>,
    eeprom_busy: Option<bool>,
    eeprom_settle_remaining_cycles: Option<u32>,
    eeprom_read_bits_remaining: Option<i8>,
    eeprom_read_bit_address: Option<u32>,
    eeprom_write_bit_address: Option<u32>,
    eeprom_storage_byte_count: Option<usize>,
    snapshot_error_message: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
struct BootSmokeNamedCounter {
    label: String,
    count: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
struct BootSmokeEffectGraphSummaryShapeCounter {
    label: String,
    count: u64,
    source: String,
    lowering_class: String,
    memory_effect_pattern: String,
    instruction_set: String,
    entry_address: u64,
    end_address_exclusive: u64,
    instruction_count: u32,
    weighted_instruction_count: u64,
    has_memory_effect: bool,
    straight_line_optimizable_candidate: bool,
}

const GBA_ADDRESS_REGION_LABELS: [&str; 16] = [
    "bios",
    "unused_0x1",
    "ewram",
    "iwram",
    "io",
    "palette",
    "vram",
    "oam",
    "game_pak_wait0",
    "game_pak_wait0_mirror",
    "game_pak_wait1",
    "game_pak_wait1_mirror",
    "game_pak_wait2",
    "save_or_gpio",
    "unused_0xe",
    "unused_0xf",
];

impl From<RuntimeGbaEffectGraphRefinementProjection> for BootSmokeEffectGraphRefinementProjection {
    fn from(projection: RuntimeGbaEffectGraphRefinementProjection) -> Self {
        Self {
            unique_seed_address_count: projection.unique_seed_address_count(),
            seeded_sample_count: projection.seeded_sample_count(),
            ignored_sample_count: projection.ignored_sample_count(),
            projected_sample_count: projection.projected_sample_count(),
            projected_hit_sample_count: projection.projected_hit_sample_count(),
            projected_miss_sample_count: projection.projected_miss_sample_count(),
        }
    }
}

impl BootSmokePerformanceRelevanceKpis {
    fn from_runtime_diagnostics(
        runtime_diagnostics: &BootSmokeRuntimeDiagnostics,
        duration_milliseconds: u64,
        frame_count: u64,
    ) -> Option<Self> {
        if !runtime_diagnostics.arm7tdmi_performance_counters_enabled {
            return None;
        }

        let prepared_payload_bytes = runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_transfer_byte_count;
        let prepared_payload_runs = runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_execution_count;
        let prepared_instruction_count = runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_instruction_count;
        let direct_safe_instruction_count = runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_instruction_count;
        let register_only_instruction_count = runtime_diagnostics.arm7tdmi_register_only_cached_instruction_count;
        let residual_generic_instruction_count = runtime_diagnostics
            .arm7tdmi_generic_cached_dispatch_instruction_count
            .saturating_add(runtime_diagnostics.arm7tdmi_active_block_tail_generic_instruction_count)
            .saturating_add(runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_generic_instruction_count);
        let old_path_instruction_count = direct_safe_instruction_count
            .saturating_add(register_only_instruction_count)
            .saturating_add(residual_generic_instruction_count);
        let measured_cpu_fast_path_instruction_count = old_path_instruction_count.saturating_add(prepared_instruction_count);
        let runtime_quiet_query_count = runtime_diagnostics.arm7tdmi_runtime_quiet_window_query_count;
        let exact_runtime_boundary_count = runtime_diagnostics.arm7tdmi_exact_runtime_boundary_cycle_count;
        let safe_frame_count = frame_count.max(1);
        let safe_duration_milliseconds = duration_milliseconds.max(1);

        let prepared_payload_bytes_per_second = format_decimal_ratio(prepared_payload_bytes.saturating_mul(1000), safe_duration_milliseconds);
        let prepared_payload_bytes_per_frame = format_decimal_ratio(prepared_payload_bytes, safe_frame_count);
        let prepared_payload_runs_per_frame = format_decimal_ratio(prepared_payload_runs, safe_frame_count);
        let prepared_average_payload_bytes_per_run = format_decimal_ratio(prepared_payload_bytes, prepared_payload_runs);
        let prepared_instruction_share_of_measured_cpu_fast_paths = format_percentage(prepared_instruction_count, measured_cpu_fast_path_instruction_count);
        let prepared_payload_runs_share_of_old_path_instruction_volume =
            format_percentage(prepared_payload_runs, old_path_instruction_count.saturating_add(prepared_payload_runs));
        let prepared_payload_bytes_per_1000_old_path_instructions =
            format_decimal_ratio(prepared_payload_bytes.saturating_mul(1000), old_path_instruction_count);
        let old_path_instructions_per_prepared_payload_byte = format_decimal_ratio(old_path_instruction_count, prepared_payload_bytes);
        let old_path_instructions_per_frame = format_decimal_ratio(old_path_instruction_count, safe_frame_count);
        let direct_safe_instructions_per_frame = format_decimal_ratio(direct_safe_instruction_count, safe_frame_count);
        let register_only_instructions_per_frame = format_decimal_ratio(register_only_instruction_count, safe_frame_count);
        let residual_generic_instructions_per_frame = format_decimal_ratio(residual_generic_instruction_count, safe_frame_count);
        let runtime_quiet_queries_per_frame = format_decimal_ratio(runtime_quiet_query_count, safe_frame_count);
        let exact_runtime_boundaries_per_frame = format_decimal_ratio(exact_runtime_boundary_count, safe_frame_count);

        let verdict = if prepared_payload_bytes == 0 {
            "no_prepared_effect_payload"
        } else if prepared_payload_bytes.saturating_mul(100) < safe_frame_count.saturating_mul(16).saturating_mul(100) {
            "prepared_effect_payload_is_noise"
        } else if prepared_payload_bytes.saturating_mul(100) < safe_frame_count.saturating_mul(256).saturating_mul(100)
            || prepared_instruction_count.saturating_mul(100) < measured_cpu_fast_path_instruction_count.saturating_mul(10)
        {
            "prepared_effects_not_performance_relevant"
        } else {
            "prepared_effects_may_be_performance_relevant"
        }
        .to_string();
        let why = format!(
            "{}B/frame, {}B/s, prepared_instr_share={}, old_path_instr/frame={}, old_path_instr_per_payload_byte={}, runtime_quiet_queries/frame={}",
            prepared_payload_bytes_per_frame,
            prepared_payload_bytes_per_second,
            prepared_instruction_share_of_measured_cpu_fast_paths,
            old_path_instructions_per_frame,
            old_path_instructions_per_prepared_payload_byte,
            runtime_quiet_queries_per_frame
        );

        Some(Self {
            verdict,
            why,
            prepared_payload_bytes_per_second,
            prepared_payload_bytes_per_frame,
            prepared_payload_runs_per_frame,
            prepared_average_payload_bytes_per_run,
            prepared_instruction_share_of_measured_cpu_fast_paths,
            prepared_payload_runs_share_of_old_path_instruction_volume,
            prepared_payload_bytes_per_1000_old_path_instructions,
            old_path_instructions_per_prepared_payload_byte,
            old_path_instructions_per_frame,
            direct_safe_instructions_per_frame,
            register_only_instructions_per_frame,
            residual_generic_instructions_per_frame,
            runtime_quiet_queries_per_frame,
            exact_runtime_boundaries_per_frame,
            prepared_payload_bytes,
            prepared_payload_runs,
            prepared_instruction_count,
            old_path_instruction_count,
            direct_safe_instruction_count,
            register_only_instruction_count,
            residual_generic_instruction_count,
            runtime_quiet_query_count,
            exact_runtime_boundary_count,
            frame_count,
            duration_milliseconds,
        })
    }
}

impl BootSmokeRuntimeDiagnostics {
    fn from_snapshot(
        snapshot: RuntimeGbaLinkedSessionDiagnosticsSnapshot,
        effect_graph_startup_summary_hot_shapes: Vec<BootSmokeEffectGraphSummaryShapeCounter>,
    ) -> Self {
        let effect_graph_startup_summary_executable_lowering_counts =
            effect_graph_summary_shape_counters_to_lowering_counts(&effect_graph_startup_summary_hot_shapes, false);
        let effect_graph_startup_summary_executable_lowering_instruction_counts =
            effect_graph_summary_shape_counters_to_lowering_counts(&effect_graph_startup_summary_hot_shapes, true);
        let arm7tdmi_performance_counters = snapshot.arm7tdmi_performance_counters();
        let arm7tdmi_fallback_reason_labels = GbaMachineArm7tdmiBlockFallbackReason::ALL.map(GbaMachineArm7tdmiBlockFallbackReason::label);
        let arm7tdmi_bulk_memory_plan_guard_fail_reason_labels =
            GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::ALL.map(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::label);
        let arm7tdmi_bulk_memory_plan_group_serial_bulk_execution_reject_reason_labels =
            GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::ALL
                .map(GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::label);
        let arm7tdmi_direct_safe_miss_access_width_labels =
            GbaMachineArm7tdmiDirectSafeMemoryPlanMissAccessWidth::ALL.map(GbaMachineArm7tdmiDirectSafeMemoryPlanMissAccessWidth::label);
        let arm7tdmi_direct_safe_miss_reason_labels =
            GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::ALL.map(GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::label);
        let arm7tdmi_direct_safe_miss_store_fence_class_labels =
            GbaMachineArm7tdmiDirectSafeMemoryPlanMissStoreFenceClass::ALL.map(GbaMachineArm7tdmiDirectSafeMemoryPlanMissStoreFenceClass::label);
        let arm7tdmi_direct_safe_span_run_stop_reason_labels =
            GbaMachineArm7tdmiDirectSafeSpanRunStopReason::ALL.map(GbaMachineArm7tdmiDirectSafeSpanRunStopReason::label);
        let arm7tdmi_performance_handler_labels = GbaMachineArm7tdmiPerformanceHandlerKind::ALL.map(GbaMachineArm7tdmiPerformanceHandlerKind::label);
        let arm7tdmi_rejected_proof_runtime_flush_source_labels =
            GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::ALL.map(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::label);
        let arm7tdmi_rejected_proof_runtime_flush_reason_labels =
            GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::ALL.map(GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::label);
        let arm7tdmi_runtime_boundary_live_reconcile_source_labels =
            GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource::ALL.map(GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource::label);
        let arm7tdmi_thumb_block_data_transfer_shape_labels =
            GbaMachineArm7tdmiThumbBlockDataTransferShape::ALL.map(GbaMachineArm7tdmiThumbBlockDataTransferShape::label);
        let arm7tdmi_thumb_load_store_shape_labels = GbaMachineArm7tdmiThumbLoadStoreShape::ALL.map(GbaMachineArm7tdmiThumbLoadStoreShape::label);
        let arm7tdmi_thumb_load_store_io_address_bucket_labels =
            GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::ALL.map(GbaMachineArm7tdmiThumbLoadStoreIoAddressBucket::label);
        let arm7tdmi_thumb_load_store_dma_register_labels =
            GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::ALL.map(GbaMachineArm7tdmiThumbLoadStoreDmaRegisterBucket::label);
        let arm7tdmi_thumb_load_store_dma_alignment_labels =
            GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket::ALL.map(GbaMachineArm7tdmiThumbLoadStoreDmaAlignmentBucket::label);
        let arm7tdmi_thumb_load_store_dma_pending_labels =
            GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket::ALL.map(GbaMachineArm7tdmiThumbLoadStoreDmaPendingBucket::label);
        let arm7tdmi_thumb_load_store_dma_control_labels =
            GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::ALL.map(GbaMachineArm7tdmiThumbLoadStoreDmaControlBucket::label);
        Self {
            step_chunk_count: snapshot.step_chunk_count(),
            executed_arm7tdmi_instruction_count: snapshot.executed_arm7tdmi_instruction_count(),
            zero_instruction_step_chunk_count: snapshot.zero_instruction_step_chunk_count(),
            linked_stepper_serial_step_batch_count: snapshot.linked_stepper_serial_step_batch_count(),
            linked_stepper_serial_single_machine_step_batch_count: snapshot.linked_stepper_serial_single_machine_step_batch_count(),
            linked_stepper_serial_tiny_window_step_batch_count: snapshot.linked_stepper_serial_tiny_window_step_batch_count(),
            linked_stepper_parallel_step_batch_count: snapshot.linked_stepper_parallel_step_batch_count(),
            linked_stepper_serial_machine_step_count: snapshot.linked_stepper_serial_machine_step_count(),
            linked_stepper_parallel_machine_step_count: snapshot.linked_stepper_parallel_machine_step_count(),
            linked_stepper_parallel_worker_dispatch_count: snapshot.linked_stepper_parallel_worker_dispatch_count(),
            linked_stepper_serial_step_elapsed_nanoseconds: snapshot.linked_stepper_serial_step_elapsed_nanoseconds(),
            linked_stepper_parallel_batch_elapsed_nanoseconds: snapshot.linked_stepper_parallel_batch_elapsed_nanoseconds(),
            linked_stepper_parallel_command_dispatch_elapsed_nanoseconds: snapshot.linked_stepper_parallel_command_dispatch_elapsed_nanoseconds(),
            linked_stepper_parallel_coordinator_step_elapsed_nanoseconds: snapshot.linked_stepper_parallel_coordinator_step_elapsed_nanoseconds(),
            linked_stepper_parallel_result_wait_elapsed_nanoseconds: snapshot.linked_stepper_parallel_result_wait_elapsed_nanoseconds(),
            linked_stepper_parallel_worker_step_elapsed_nanoseconds: snapshot.linked_stepper_parallel_worker_step_elapsed_nanoseconds(),
            linked_stepper_parallel_fastest_machine_step_elapsed_nanoseconds: snapshot.linked_stepper_parallel_fastest_machine_step_elapsed_nanoseconds(),
            linked_stepper_parallel_slowest_machine_step_elapsed_nanoseconds: snapshot.linked_stepper_parallel_slowest_machine_step_elapsed_nanoseconds(),
            linked_stepper_parallel_machine_step_imbalance_elapsed_nanoseconds: snapshot.linked_stepper_parallel_machine_step_imbalance_elapsed_nanoseconds(),
            completed_frame_handoff_count: snapshot.completed_frame_handoff_count(),
            hblank_start_count: snapshot.hblank_start_count(),
            vblank_entry_count: snapshot.vblank_entry_count(),
            vblank_exit_count: snapshot.vblank_exit_count(),
            serviced_dma_transfer_count: snapshot.serviced_dma_transfer_count(),
            dma_completed_channel_transfer_count: snapshot.dma_completed_channel_transfer_count(),
            dma_audio_mmio_replay_unsafe_transfer_count: snapshot.dma_audio_mmio_replay_unsafe_transfer_count(),
            dma_service_trigger_counts: named_counter_vec(
                &[
                    "immediate_pending",
                    "post_instruction",
                    "audio_fifo",
                    "hblank",
                    "vblank",
                ],
                snapshot.dma_service_trigger_counts(),
            ),
            dma_transfer_timing_counts: named_counter_vec(&["immediate", "vblank", "hblank", "special"], snapshot.dma_transfer_timing_counts()),
            dma_channel_counts: named_counter_vec(&["dma0", "dma1", "dma2", "dma3"], snapshot.dma_channel_counts()),
            dma_transfer_width_counts: named_counter_vec(&["halfword", "word"], snapshot.dma_transfer_width_counts()),
            dma_source_region_counts: named_counter_vec(&GBA_ADDRESS_REGION_LABELS, snapshot.dma_source_region_counts()),
            dma_destination_region_counts: named_counter_vec(&GBA_ADDRESS_REGION_LABELS, snapshot.dma_destination_region_counts()),
            dma_remaining_transfer_unit_bucket_counts: named_counter_vec(
                &["0", "1", "2-4", "5-16", "17-64", "65-256", "257-1024", "1025+"],
                snapshot.dma_remaining_transfer_unit_bucket_counts(),
            ),
            hblank_dma_activation_count: snapshot.hblank_dma_activation_count(),
            vblank_dma_activation_count: snapshot.vblank_dma_activation_count(),
            special_dma_activation_count: snapshot.special_dma_activation_count(),
            timer_overflow_count: snapshot.timer_overflow_count(),
            runtime_boundary_exact_cycle_count: snapshot.runtime_boundary_exact_cycle_count(),
            runtime_boundary_failed_eventless_advance_count: snapshot.runtime_boundary_failed_eventless_advance_count(),
            runtime_boundary_hardware_chunk_count: snapshot.runtime_boundary_hardware_chunk_count(),
            runtime_boundary_eventless_advance_count: snapshot.runtime_boundary_eventless_advance_count(),
            runtime_boundary_reason_counts: named_counter_vec(
                &[
                    "ppu_phase_edge",
                    "audio_sample",
                    "timer_overflow",
                    "serial_transfer",
                    "irq_entry_deadline",
                    "low_power_wake",
                    "audio_mmio_replay_write",
                ],
                snapshot.runtime_boundary_reason_counts(),
            ),
            runtime_boundary_span_bucket_counts: named_counter_vec(
                &[
                    "0", "1", "2-8", "9-32", "33-128", "129-512", "513-2048", "2049+",
                ],
                snapshot.runtime_boundary_span_bucket_counts(),
            ),
            arm7tdmi_performance_counters_enabled: arm7tdmi_performance_counters.enabled(),
            arm7tdmi_prepared_effect_block_entry_lookup_count: arm7tdmi_performance_counters.prepared_effect_block_entry_lookup_count(),
            arm7tdmi_prepared_effect_block_entry_hit_count: arm7tdmi_performance_counters.prepared_effect_block_entry_hit_count(),
            arm7tdmi_prepared_effect_block_entry_activation_miss_count: arm7tdmi_performance_counters.prepared_effect_block_entry_activation_miss_count(),
            arm7tdmi_prepared_effect_block_entry_activation_miss_reason_counts: named_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ACTIVATION_MISS_REASON_LABELS,
                arm7tdmi_performance_counters.prepared_effect_block_entry_activation_miss_reason_counts(),
            ),
            arm7tdmi_prepared_effect_block_entry_activation_miss_reason_pc_counts: labeled_encoded_arm_thumb_pc_sample_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ACTIVATION_MISS_REASON_LABELS,
                arm7tdmi_performance_counters.prepared_effect_block_entry_activation_miss_reason_pc_addresses(),
                arm7tdmi_performance_counters.prepared_effect_block_entry_activation_miss_reason_pc_counts(),
            ),
            arm7tdmi_prepared_effect_block_entry_runtime_suppression_reason_counts: named_counter_vec_u32(
                &GBA_MACHINE_ARM7TDMI_PREPARED_RUNTIME_SUPPRESSION_REASON_LABELS,
                arm7tdmi_performance_counters.prepared_effect_block_entry_runtime_suppression_reason_counts(),
            ),
            arm7tdmi_prepared_effect_block_entry_execution_count: arm7tdmi_performance_counters.prepared_effect_block_entry_execution_count(),
            arm7tdmi_prepared_effect_block_entry_execution_instruction_count: arm7tdmi_performance_counters
                .prepared_effect_block_entry_execution_instruction_count(),
            arm7tdmi_prepared_effect_block_entry_execution_max_instruction_count: arm7tdmi_performance_counters
                .prepared_effect_block_entry_execution_max_instruction_count(),
            arm7tdmi_prepared_effect_block_entry_execution_instruction_bucket_counts: named_counter_vec(
                &["1", "2", "3-4", "5-8", "9-16", "17+"],
                arm7tdmi_performance_counters.prepared_effect_block_entry_execution_instruction_bucket_counts(),
            ),
            arm7tdmi_prepared_effect_block_entry_execution_class_counts: named_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_LABELS,
                arm7tdmi_performance_counters.prepared_effect_block_entry_execution_class_counts(),
            ),
            arm7tdmi_prepared_effect_block_entry_execution_class_instruction_counts: named_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_LABELS,
                arm7tdmi_performance_counters.prepared_effect_block_entry_execution_class_instruction_counts(),
            ),
            arm7tdmi_prepared_static_execution_block_span_run_count: arm7tdmi_performance_counters.prepared_static_execution_block_span_run_count(),
            arm7tdmi_prepared_static_execution_block_span_instruction_count: arm7tdmi_performance_counters
                .prepared_static_execution_block_span_instruction_count(),
            arm7tdmi_prepared_static_execution_block_span_max_instruction_count: arm7tdmi_performance_counters
                .prepared_static_execution_block_span_max_instruction_count(),
            arm7tdmi_prepared_static_execution_block_span_block_count: arm7tdmi_performance_counters.prepared_static_execution_block_span_block_count(),
            arm7tdmi_prepared_static_execution_block_span_max_block_count: arm7tdmi_performance_counters.prepared_static_execution_block_span_max_block_count(),
            arm7tdmi_prepared_effect_block_payload_execution_count: arm7tdmi_performance_counters.prepared_effect_block_payload_execution_count(),
            arm7tdmi_prepared_effect_block_payload_transfer_byte_count: arm7tdmi_performance_counters.prepared_effect_block_payload_transfer_byte_count(),
            arm7tdmi_prepared_effect_block_payload_max_transfer_byte_count: arm7tdmi_performance_counters
                .prepared_effect_block_payload_max_transfer_byte_count(),
            arm7tdmi_prepared_effect_block_payload_table_init_count: arm7tdmi_performance_counters.prepared_effect_block_payload_table_init_count(),
            arm7tdmi_prepared_effect_block_payload_table_init_transfer_byte_count: arm7tdmi_performance_counters
                .prepared_effect_block_payload_table_init_transfer_byte_count(),
            arm7tdmi_prepared_effect_block_payload_fill_count: arm7tdmi_performance_counters.prepared_effect_block_payload_fill_count(),
            arm7tdmi_prepared_effect_block_payload_fill_transfer_byte_count: arm7tdmi_performance_counters
                .prepared_effect_block_payload_fill_transfer_byte_count(),
            arm7tdmi_prepared_effect_block_payload_copy_count: arm7tdmi_performance_counters.prepared_effect_block_payload_copy_count(),
            arm7tdmi_prepared_effect_block_payload_copy_transfer_byte_count: arm7tdmi_performance_counters
                .prepared_effect_block_payload_copy_transfer_byte_count(),
            arm7tdmi_prepared_effect_block_payload_block_transfer_count: arm7tdmi_performance_counters.prepared_effect_block_payload_block_transfer_count(),
            arm7tdmi_prepared_effect_block_payload_block_transfer_byte_count: arm7tdmi_performance_counters
                .prepared_effect_block_payload_block_transfer_byte_count(),
            arm7tdmi_prepared_effect_block_payload_vector_lane_candidate_count: arm7tdmi_performance_counters
                .prepared_effect_block_payload_vector_lane_candidate_count(),
            arm7tdmi_prepared_effect_block_payload_vector_lane_commit_count: arm7tdmi_performance_counters
                .prepared_effect_block_payload_vector_lane_commit_count(),
            arm7tdmi_prepared_effect_block_payload_vector_lane_fallback_count: arm7tdmi_performance_counters
                .prepared_effect_block_payload_vector_lane_fallback_count(),
            arm7tdmi_prepared_effect_block_payload_vector_lane_transfer_byte_count: arm7tdmi_performance_counters
                .prepared_effect_block_payload_vector_lane_transfer_byte_count(),
            arm7tdmi_prepared_effect_block_payload_vector_lane_max_transfer_byte_count: arm7tdmi_performance_counters
                .prepared_effect_block_payload_vector_lane_max_transfer_byte_count(),
            arm7tdmi_prepared_effect_block_entry_fallback_count: arm7tdmi_performance_counters.prepared_effect_block_entry_fallback_count(),
            arm7tdmi_prepared_effect_block_entry_fallback_reason_counts: named_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_FALLBACK_REASON_LABELS,
                arm7tdmi_performance_counters.prepared_effect_block_entry_fallback_reason_counts(),
            ),
            arm7tdmi_prepared_effect_block_entry_fallback_class_counts: named_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_LABELS,
                arm7tdmi_performance_counters.prepared_effect_block_entry_fallback_class_counts(),
            ),
            arm7tdmi_prepared_effect_block_entry_fallback_reason_class_counts: nested_combined_named_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_FALLBACK_REASON_LABELS,
                &GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_LABELS,
                arm7tdmi_performance_counters.prepared_effect_block_entry_fallback_reason_class_counts(),
            ),
            arm7tdmi_prepared_effect_block_entry_fallback_pc_counts: thumb_pc_sample_counter_vec(
                &arm7tdmi_performance_counters.prepared_effect_block_entry_fallback_pc_addresses(),
                &arm7tdmi_performance_counters.prepared_effect_block_entry_fallback_pc_counts(),
            ),
            arm7tdmi_prepared_effect_block_entry_fallback_reason_class_pc_counts: nested_thumb_pc_sample_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_FALLBACK_REASON_LABELS,
                &GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_LABELS,
                arm7tdmi_performance_counters.prepared_effect_block_entry_fallback_reason_class_pc_addresses(),
                arm7tdmi_performance_counters.prepared_effect_block_entry_fallback_reason_class_pc_counts(),
            ),
            arm7tdmi_prepared_block_memory_runtime_guard_reason_counts: named_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_BLOCK_MEMORY_RUNTIME_GUARD_REASON_LABELS,
                arm7tdmi_performance_counters.prepared_block_memory_runtime_guard_reason_counts(),
            ),
            arm7tdmi_prepared_block_memory_runtime_guard_reason_pc_counts: labeled_thumb_pc_sample_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_BLOCK_MEMORY_RUNTIME_GUARD_REASON_LABELS,
                arm7tdmi_performance_counters.prepared_block_memory_runtime_guard_reason_pc_addresses(),
                arm7tdmi_performance_counters.prepared_block_memory_runtime_guard_reason_pc_counts(),
            ),
            arm7tdmi_prepared_block_memory_runtime_guard_reason_region_counts: nested_combined_named_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_BLOCK_MEMORY_RUNTIME_GUARD_REASON_LABELS,
                &GBA_ADDRESS_REGION_LABELS,
                arm7tdmi_performance_counters.prepared_block_memory_runtime_guard_reason_region_counts(),
            ),
            arm7tdmi_prepared_direct_memory_runtime_guard_reason_counts: named_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_DIRECT_MEMORY_RUNTIME_GUARD_REASON_LABELS,
                arm7tdmi_performance_counters.prepared_direct_memory_runtime_guard_reason_counts(),
            ),
            arm7tdmi_prepared_direct_memory_runtime_guard_reason_pc_counts: labeled_thumb_pc_sample_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_DIRECT_MEMORY_RUNTIME_GUARD_REASON_LABELS,
                arm7tdmi_performance_counters.prepared_direct_memory_runtime_guard_reason_pc_addresses(),
                arm7tdmi_performance_counters.prepared_direct_memory_runtime_guard_reason_pc_counts(),
            ),
            arm7tdmi_prepared_direct_memory_runtime_guard_reason_region_counts: nested_combined_named_counter_vec(
                &GBA_MACHINE_ARM7TDMI_PREPARED_DIRECT_MEMORY_RUNTIME_GUARD_REASON_LABELS,
                &GBA_ADDRESS_REGION_LABELS,
                arm7tdmi_performance_counters.prepared_direct_memory_runtime_guard_reason_region_counts(),
            ),
            arm7tdmi_prepared_direct_memory_load_surface_runtime_eventful_io_halfword_address_counts: io_halfword_address_counter_vec(
                &arm7tdmi_performance_counters.prepared_direct_memory_load_surface_runtime_eventful_io_halfword_address_counts(),
            ),
            arm7tdmi_prepared_direct_memory_store_target_unavailable_io_halfword_address_counts: io_halfword_address_counter_vec(
                &arm7tdmi_performance_counters.prepared_direct_memory_store_target_unavailable_io_halfword_address_counts(),
            ),
            arm7tdmi_generic_cached_dispatch_instruction_count: arm7tdmi_performance_counters.generic_cached_dispatch_instruction_count(),
            arm7tdmi_active_block_tail_generic_instruction_count: arm7tdmi_performance_counters.active_block_tail_generic_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_generic_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_generic_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_stitch_count: arm7tdmi_performance_counters.runtime_safe_active_block_tail_stitch_count(),
            arm7tdmi_runtime_safe_active_block_tail_register_run_stitch_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_register_run_stitch_count(),
            arm7tdmi_runtime_safe_active_block_tail_instruction_stitch_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_instruction_stitch_count(),
            arm7tdmi_runtime_safe_active_block_tail_direct_safe_instruction_stitch_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_direct_safe_instruction_stitch_count(),
            arm7tdmi_runtime_safe_active_block_tail_generic_instruction_stitch_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_generic_instruction_stitch_count(),
            arm7tdmi_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_count(),
            arm7tdmi_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_max_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_max_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_probe_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_probe_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_hit_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_hit_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_fill_hit_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_fill_hit_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_copy_hit_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_copy_hit_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_transfer_byte_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_transfer_byte_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_max_transfer_byte_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_max_transfer_byte_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_guard_pass_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_guard_pass_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_reason_counts: named_counter_vec(
                &arm7tdmi_bulk_memory_plan_guard_fail_reason_labels,
                &arm7tdmi_performance_counters.runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_reason_counts(),
            ),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_max_transfer_byte_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_max_transfer_byte_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count(),
            arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count(),
            arm7tdmi_runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count(),
            arm7tdmi_runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count(),
            arm7tdmi_runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count(),
            arm7tdmi_runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_reason_counts: named_counter_vec(
                &arm7tdmi_bulk_memory_plan_group_serial_bulk_execution_reject_reason_labels,
                &arm7tdmi_performance_counters.runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_reason_counts(),
            ),
            arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_cursor_hit_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_runtime_safe_cursor_hit_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_cursor_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_runtime_safe_cursor_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_cursor_max_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_runtime_safe_cursor_max_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_run_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_runtime_safe_run_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_run_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_runtime_safe_run_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_run_max_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_runtime_safe_run_max_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_cursor_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_direct_safe_cursor_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_cursor_max_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_direct_safe_cursor_max_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_max_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_max_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_direct_safe_span_run_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_direct_safe_span_run_count(),
            arm7tdmi_runtime_safe_active_block_tail_direct_safe_span_run_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_direct_safe_span_run_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_run_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_direct_safe_span_run_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_run_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_direct_safe_span_run_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_run_max_instruction_count: arm7tdmi_performance_counters
                .runtime_safe_active_block_tail_preproved_direct_safe_span_run_max_instruction_count(),
            arm7tdmi_runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts: named_counter_vec(
                &arm7tdmi_direct_safe_span_run_stop_reason_labels,
                &arm7tdmi_performance_counters.runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts(),
            ),
            arm7tdmi_register_only_cached_instruction_count: arm7tdmi_performance_counters.register_only_cached_instruction_count(),
            arm7tdmi_register_only_cached_block_run_count: arm7tdmi_performance_counters.register_only_cached_block_run_count(),
            arm7tdmi_register_only_cached_block_run_instruction_count: arm7tdmi_performance_counters.register_only_cached_block_run_instruction_count(),
            arm7tdmi_direct_safe_memory_plan_instruction_count: arm7tdmi_performance_counters.direct_safe_memory_plan_instruction_count(),
            arm7tdmi_direct_safe_memory_plan_pc_counts: encoded_arm_thumb_pc_sample_counter_vec(
                &arm7tdmi_performance_counters.direct_safe_memory_plan_pc_addresses(),
                &arm7tdmi_performance_counters.direct_safe_memory_plan_pc_counts(),
            ),
            arm7tdmi_direct_safe_arm_block_transfer_instruction_count: arm7tdmi_performance_counters.direct_safe_arm_block_transfer_instruction_count(),
            arm7tdmi_direct_safe_arm_block_transfer_byte_count: arm7tdmi_performance_counters.direct_safe_arm_block_transfer_byte_count(),
            arm7tdmi_direct_safe_arm_block_transfer_pc_counts: pc_sample_counter_vec(
                "arm",
                &arm7tdmi_performance_counters.direct_safe_arm_block_transfer_pc_addresses(),
                &arm7tdmi_performance_counters.direct_safe_arm_block_transfer_pc_counts(),
            ),
            arm7tdmi_direct_safe_thumb_block_transfer_instruction_count: arm7tdmi_performance_counters.direct_safe_thumb_block_transfer_instruction_count(),
            arm7tdmi_direct_safe_thumb_block_transfer_byte_count: arm7tdmi_performance_counters.direct_safe_thumb_block_transfer_byte_count(),
            arm7tdmi_direct_safe_thumb_block_transfer_pc_counts: pc_sample_counter_vec(
                "thumb",
                &arm7tdmi_performance_counters.direct_safe_thumb_block_transfer_pc_addresses(),
                &arm7tdmi_performance_counters.direct_safe_thumb_block_transfer_pc_counts(),
            ),
            arm7tdmi_standard_direct_safe_preproved_memory_tail_hit_count: arm7tdmi_performance_counters.standard_direct_safe_preproved_memory_tail_hit_count(),
            arm7tdmi_standard_direct_safe_preproved_memory_tail_instruction_count: arm7tdmi_performance_counters
                .standard_direct_safe_preproved_memory_tail_instruction_count(),
            arm7tdmi_standard_direct_safe_preproved_memory_tail_max_instruction_count: arm7tdmi_performance_counters
                .standard_direct_safe_preproved_memory_tail_max_instruction_count(),
            arm7tdmi_prepared_static_runtime_batch_flush_count: arm7tdmi_performance_counters.prepared_static_runtime_batch_flush_count(),
            arm7tdmi_prepared_static_runtime_batch_cycle_count: arm7tdmi_performance_counters.prepared_static_runtime_batch_cycle_count(),
            arm7tdmi_prepared_static_runtime_batch_max_cycle_count: arm7tdmi_performance_counters.prepared_static_runtime_batch_max_cycle_count(),
            arm7tdmi_runtime_quiet_window_query_count: arm7tdmi_performance_counters.runtime_quiet_window_query_count(),
            arm7tdmi_proven_eventless_runtime_flush_count: arm7tdmi_performance_counters.proven_eventless_runtime_flush_count(),
            arm7tdmi_proven_exact_boundary_runtime_flush_count: arm7tdmi_performance_counters.proven_exact_boundary_runtime_flush_count(),
            arm7tdmi_generic_runtime_flush_count: arm7tdmi_performance_counters.generic_runtime_flush_count(),
            arm7tdmi_generic_runtime_flush_without_proof_count: arm7tdmi_performance_counters.generic_runtime_flush_without_proof_count(),
            arm7tdmi_generic_runtime_flush_after_rejected_proof_count: arm7tdmi_performance_counters.generic_runtime_flush_after_rejected_proof_count(),
            arm7tdmi_generic_runtime_flush_after_post_instruction_dma_count: arm7tdmi_performance_counters
                .generic_runtime_flush_after_post_instruction_dma_count(),
            arm7tdmi_generic_runtime_flush_after_post_instruction_dma_with_proof_count: arm7tdmi_performance_counters
                .generic_runtime_flush_after_post_instruction_dma_with_proof_count(),
            arm7tdmi_generic_runtime_flush_after_post_instruction_dma_without_proof_count: arm7tdmi_performance_counters
                .generic_runtime_flush_after_post_instruction_dma_without_proof_count(),
            arm7tdmi_generic_runtime_flush_after_audio_replay_unsafe_count: arm7tdmi_performance_counters
                .generic_runtime_flush_after_audio_replay_unsafe_count(),
            arm7tdmi_generic_runtime_flush_without_proof_handler_counts: named_counter_vec(
                &arm7tdmi_performance_handler_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_without_proof_handler_counts(),
            ),
            arm7tdmi_generic_runtime_flush_after_rejected_proof_handler_counts: named_counter_vec(
                &arm7tdmi_performance_handler_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_after_rejected_proof_handler_counts(),
            ),
            arm7tdmi_generic_runtime_flush_after_rejected_proof_reason_counts: named_counter_vec(
                &arm7tdmi_rejected_proof_runtime_flush_reason_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_after_rejected_proof_reason_counts(),
            ),
            arm7tdmi_generic_runtime_flush_after_rejected_proof_source_counts: named_counter_vec(
                &arm7tdmi_rejected_proof_runtime_flush_source_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_after_rejected_proof_source_counts(),
            ),
            arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_shape_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_shape_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_without_proof_thumb_load_store_shape_counts(),
            ),
            arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_shape_region_counts: combined_named_counter_vec(
                &arm7tdmi_thumb_load_store_shape_labels,
                &GBA_ADDRESS_REGION_LABELS,
                &arm7tdmi_performance_counters.generic_runtime_flush_without_proof_thumb_load_store_shape_region_counts(),
            ),
            arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_shape_io_address_bucket_counts: combined_named_counter_vec(
                &arm7tdmi_thumb_load_store_shape_labels,
                &arm7tdmi_thumb_load_store_io_address_bucket_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_without_proof_thumb_load_store_shape_io_address_bucket_counts(),
            ),
            arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_effective_register_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_dma_register_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_without_proof_thumb_load_store_dma_effective_register_counts(),
            ),
            arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_aligned_register_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_dma_register_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_without_proof_thumb_load_store_dma_aligned_register_counts(),
            ),
            arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_alignment_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_dma_alignment_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_without_proof_thumb_load_store_dma_alignment_counts(),
            ),
            arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_pending_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_dma_pending_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_without_proof_thumb_load_store_dma_pending_counts(),
            ),
            arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_control_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_dma_control_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_without_proof_thumb_load_store_dma_control_counts(),
            ),
            arm7tdmi_generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts: thumb_pc_sample_counter_vec(
                &arm7tdmi_performance_counters.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_addresses(),
                &arm7tdmi_performance_counters.generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts(),
            ),
            arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_effective_register_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_dma_register_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_effective_register_counts(),
            ),
            arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_aligned_register_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_dma_register_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_aligned_register_counts(),
            ),
            arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_alignment_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_dma_alignment_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_alignment_counts(),
            ),
            arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_pending_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_dma_pending_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_pending_counts(),
            ),
            arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_control_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_dma_control_labels,
                &arm7tdmi_performance_counters.generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_control_counts(),
            ),
            arm7tdmi_exact_runtime_boundary_cycle_count: arm7tdmi_performance_counters.exact_runtime_boundary_cycle_count(),
            arm7tdmi_scheduler_only_runtime_boundary_count: arm7tdmi_performance_counters.scheduler_only_runtime_boundary_count(),
            arm7tdmi_runtime_boundary_live_reconcile_count: arm7tdmi_performance_counters.runtime_boundary_live_reconcile_count(),
            arm7tdmi_runtime_boundary_live_reconcile_source_counts: named_counter_vec(
                &arm7tdmi_runtime_boundary_live_reconcile_source_labels,
                &arm7tdmi_performance_counters.runtime_boundary_live_reconcile_source_counts(),
            ),
            arm7tdmi_decode_cache_lookup_count: arm7tdmi_performance_counters.decode_cache_lookup_count(),
            arm7tdmi_decode_cache_hit_count: arm7tdmi_performance_counters.decode_cache_hit_count(),
            arm7tdmi_rom_decode_cache_lookup_count: arm7tdmi_performance_counters.rom_decode_cache_lookup_count(),
            arm7tdmi_rom_decode_cache_hit_count: arm7tdmi_performance_counters.rom_decode_cache_hit_count(),
            arm7tdmi_shared_rom_decode_page_hit_count: arm7tdmi_performance_counters.shared_rom_decode_page_hit_count(),
            arm7tdmi_shared_rom_decode_page_publish_count: arm7tdmi_performance_counters.shared_rom_decode_page_publish_count(),
            arm7tdmi_block_cache_lookup_count: arm7tdmi_performance_counters.block_cache_lookup_count(),
            arm7tdmi_block_cache_hit_count: arm7tdmi_performance_counters.block_cache_hit_count(),
            arm7tdmi_rom_block_cache_lookup_count: arm7tdmi_performance_counters.rom_block_cache_lookup_count(),
            arm7tdmi_rom_block_cache_hit_count: arm7tdmi_performance_counters.rom_block_cache_hit_count(),
            arm7tdmi_block_compile_attempt_count: arm7tdmi_performance_counters.block_compile_attempt_count(),
            arm7tdmi_block_compile_success_count: arm7tdmi_performance_counters.block_compile_success_count(),
            arm7tdmi_block_compile_negative_count: arm7tdmi_performance_counters.block_compile_negative_count(),
            arm7tdmi_rom_block_compile_attempt_count: arm7tdmi_performance_counters.rom_block_compile_attempt_count(),
            arm7tdmi_rom_block_compile_success_count: arm7tdmi_performance_counters.rom_block_compile_success_count(),
            arm7tdmi_rom_block_compile_negative_count: arm7tdmi_performance_counters.rom_block_compile_negative_count(),
            all_machine_arm7tdmi_decode_cache_lookup_count: snapshot.all_machine_arm7tdmi_decode_cache_lookup_count(),
            all_machine_arm7tdmi_decode_cache_hit_count: snapshot.all_machine_arm7tdmi_decode_cache_hit_count(),
            all_machine_arm7tdmi_rom_decode_cache_lookup_count: snapshot.all_machine_arm7tdmi_rom_decode_cache_lookup_count(),
            all_machine_arm7tdmi_rom_decode_cache_hit_count: snapshot.all_machine_arm7tdmi_rom_decode_cache_hit_count(),
            all_machine_arm7tdmi_shared_rom_decode_page_hit_count: snapshot.all_machine_arm7tdmi_shared_rom_decode_page_hit_count(),
            all_machine_arm7tdmi_shared_rom_decode_page_publish_count: snapshot.all_machine_arm7tdmi_shared_rom_decode_page_publish_count(),
            all_machine_arm7tdmi_block_cache_lookup_count: snapshot.all_machine_arm7tdmi_block_cache_lookup_count(),
            all_machine_arm7tdmi_block_cache_hit_count: snapshot.all_machine_arm7tdmi_block_cache_hit_count(),
            all_machine_arm7tdmi_rom_block_cache_lookup_count: snapshot.all_machine_arm7tdmi_rom_block_cache_lookup_count(),
            all_machine_arm7tdmi_rom_block_cache_hit_count: snapshot.all_machine_arm7tdmi_rom_block_cache_hit_count(),
            all_machine_arm7tdmi_block_compile_attempt_count: snapshot.all_machine_arm7tdmi_block_compile_attempt_count(),
            all_machine_arm7tdmi_block_compile_success_count: snapshot.all_machine_arm7tdmi_block_compile_success_count(),
            all_machine_arm7tdmi_block_compile_negative_count: snapshot.all_machine_arm7tdmi_block_compile_negative_count(),
            all_machine_arm7tdmi_rom_block_compile_attempt_count: snapshot.all_machine_arm7tdmi_rom_block_compile_attempt_count(),
            all_machine_arm7tdmi_rom_block_compile_success_count: snapshot.all_machine_arm7tdmi_rom_block_compile_success_count(),
            all_machine_arm7tdmi_rom_block_compile_negative_count: snapshot.all_machine_arm7tdmi_rom_block_compile_negative_count(),
            arm7tdmi_active_block_tail_cursor_lookup_count: arm7tdmi_performance_counters.active_block_tail_cursor_lookup_count(),
            arm7tdmi_active_block_tail_cursor_hit_count: arm7tdmi_performance_counters.active_block_tail_cursor_hit_count(),
            arm7tdmi_fallback_reason_counts: named_counter_vec(&arm7tdmi_fallback_reason_labels, &arm7tdmi_performance_counters.fallback_reason_counts()),
            arm7tdmi_generic_cached_dispatch_handler_counts: named_counter_vec(
                &arm7tdmi_performance_handler_labels,
                &arm7tdmi_performance_counters.generic_cached_dispatch_handler_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_handler_counts: named_counter_vec(
                &arm7tdmi_performance_handler_labels,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_handler_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_access_width_counts: named_counter_vec(
                &arm7tdmi_direct_safe_miss_access_width_labels,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_access_width_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_address_region_counts: named_counter_vec(
                &GBA_ADDRESS_REGION_LABELS,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_address_region_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_io_address_bucket_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_io_address_bucket_labels,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_io_address_bucket_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_io_halfword_address_counts: io_halfword_address_counter_vec(
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_io_halfword_address_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_load_io_halfword_address_counts: io_halfword_address_counter_vec(
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_load_io_halfword_address_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_store_io_halfword_address_counts: io_halfword_address_counter_vec(
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_store_io_halfword_address_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_store_fence_class_counts: named_counter_vec(
                &arm7tdmi_direct_safe_miss_store_fence_class_labels,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_store_fence_class_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_reason_counts: named_counter_vec(
                &arm7tdmi_direct_safe_miss_reason_labels,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_reason_counts(),
            ),
            arm7tdmi_register_only_run_unavailable_handler_counts: named_counter_vec(
                &arm7tdmi_performance_handler_labels,
                &arm7tdmi_performance_counters.register_only_run_unavailable_handler_counts(),
            ),
            arm7tdmi_generic_cached_dispatch_thumb_block_data_transfer_shape_counts: named_counter_vec(
                &arm7tdmi_thumb_block_data_transfer_shape_labels,
                &arm7tdmi_performance_counters.generic_cached_dispatch_thumb_block_data_transfer_shape_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_counts: named_counter_vec(
                &arm7tdmi_thumb_block_data_transfer_shape_labels,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_reason_counts: combined_named_counter_vec(
                &arm7tdmi_thumb_block_data_transfer_shape_labels,
                &arm7tdmi_direct_safe_miss_reason_labels,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_reason_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_region_counts: combined_named_counter_vec(
                &arm7tdmi_thumb_block_data_transfer_shape_labels,
                &GBA_ADDRESS_REGION_LABELS,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_region_counts(),
            ),
            arm7tdmi_register_only_run_unavailable_thumb_block_data_transfer_shape_counts: named_counter_vec(
                &arm7tdmi_thumb_block_data_transfer_shape_labels,
                &arm7tdmi_performance_counters.register_only_run_unavailable_thumb_block_data_transfer_shape_counts(),
            ),
            arm7tdmi_generic_cached_dispatch_thumb_load_store_shape_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_shape_labels,
                &arm7tdmi_performance_counters.generic_cached_dispatch_thumb_load_store_shape_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_thumb_load_store_shape_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_shape_labels,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_thumb_load_store_shape_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_thumb_load_store_shape_reason_counts: combined_named_counter_vec(
                &arm7tdmi_thumb_load_store_shape_labels,
                &arm7tdmi_direct_safe_miss_reason_labels,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_thumb_load_store_shape_reason_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_thumb_load_store_shape_region_counts: combined_named_counter_vec(
                &arm7tdmi_thumb_load_store_shape_labels,
                &GBA_ADDRESS_REGION_LABELS,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_thumb_load_store_shape_region_counts(),
            ),
            arm7tdmi_direct_safe_memory_plan_missing_thumb_load_store_shape_io_address_bucket_counts: combined_named_counter_vec(
                &arm7tdmi_thumb_load_store_shape_labels,
                &arm7tdmi_thumb_load_store_io_address_bucket_labels,
                &arm7tdmi_performance_counters.direct_safe_memory_plan_missing_thumb_load_store_shape_io_address_bucket_counts(),
            ),
            arm7tdmi_register_only_run_unavailable_thumb_load_store_shape_counts: named_counter_vec(
                &arm7tdmi_thumb_load_store_shape_labels,
                &arm7tdmi_performance_counters.register_only_run_unavailable_thumb_load_store_shape_counts(),
            ),
            sampled_instruction_address_count: snapshot.sampled_instruction_address_count(),
            unique_sampled_instruction_address_count: snapshot.unique_sampled_instruction_address_count(),
            repeated_instruction_address_streak: snapshot.repeated_instruction_address_streak(),
            max_repeated_instruction_address_streak: snapshot.max_repeated_instruction_address_streak(),
            effect_graph_startup_summary_probe_count: snapshot.effect_graph_startup_summary_probe_count(),
            effect_graph_startup_summary_hit_count: snapshot.effect_graph_startup_summary_hit_count(),
            effect_graph_startup_summary_miss_count: snapshot.effect_graph_startup_summary_miss_count(),
            effect_graph_startup_summary_arm_hit_count: snapshot.effect_graph_startup_summary_arm_hit_count(),
            effect_graph_startup_summary_thumb_hit_count: snapshot.effect_graph_startup_summary_thumb_hit_count(),
            effect_graph_startup_summary_baseline_hit_count: snapshot.effect_graph_startup_summary_baseline_hit_count(),
            effect_graph_startup_summary_refined_hit_count: snapshot.effect_graph_startup_summary_refined_hit_count(),
            effect_graph_startup_summary_executable_candidate_hit_count: snapshot.effect_graph_startup_summary_executable_candidate_hit_count(),
            effect_graph_startup_summary_refined_executable_candidate_hit_count: snapshot.effect_graph_startup_summary_refined_executable_candidate_hit_count(),
            effect_graph_startup_summary_executable_candidate_instruction_count: snapshot.effect_graph_startup_summary_executable_candidate_instruction_count(),
            effect_graph_startup_summary_hit_samples: effect_graph_startup_summary_samples_to_named_counters(
                snapshot.effect_graph_startup_summary_hit_samples(),
            ),
            effect_graph_startup_summary_hot_shapes,
            effect_graph_startup_summary_executable_lowering_counts,
            effect_graph_startup_summary_executable_lowering_instruction_counts,
            effect_graph_startup_summary_miss_samples: effect_graph_startup_summary_samples_to_named_counters(
                snapshot.effect_graph_startup_summary_miss_samples(),
            ),
            effect_graph_startup_prewarm_candidate_count: snapshot.effect_graph_startup_prewarm_candidate_count(),
            effect_graph_startup_prewarm_candidate_instruction_count: snapshot.effect_graph_startup_prewarm_candidate_instruction_count(),
            effect_graph_startup_prewarm_memory_tail_candidate_count: snapshot.effect_graph_startup_prewarm_memory_tail_candidate_count(),
            effect_graph_startup_prewarm_success_count: snapshot.effect_graph_startup_prewarm_success_count(),
            effect_graph_startup_prewarm_memory_tail_success_count: snapshot.effect_graph_startup_prewarm_memory_tail_success_count(),
            effect_graph_startup_prewarm_memory_tail_direct_safe_success_count: snapshot.effect_graph_startup_prewarm_memory_tail_direct_safe_success_count(),
            effect_graph_startup_prewarm_memory_tail_direct_safe_instruction_count: snapshot
                .effect_graph_startup_prewarm_memory_tail_direct_safe_instruction_count(),
            effect_graph_startup_prewarm_memory_tail_direct_safe_max_instruction_count: snapshot
                .effect_graph_startup_prewarm_memory_tail_direct_safe_max_instruction_count(),
            effect_graph_startup_prepared_package_count: snapshot.effect_graph_startup_prepared_package_count(),
            effect_graph_startup_prepared_register_only_package_count: snapshot.effect_graph_startup_prepared_register_only_package_count(),
            effect_graph_startup_prepared_memory_package_count: snapshot.effect_graph_startup_prepared_memory_package_count(),
            effect_graph_startup_prepared_memory_package_with_local_register_producer_count: snapshot
                .effect_graph_startup_prepared_memory_package_with_local_register_producer_count(),
            effect_graph_startup_prepared_memory_package_without_local_register_producer_count: snapshot
                .effect_graph_startup_prepared_memory_package_without_local_register_producer_count(),
            effect_graph_startup_prepared_control_only_package_count: snapshot.effect_graph_startup_prepared_control_only_package_count(),
            effect_graph_startup_prepared_dynamic_exit_package_count: snapshot.effect_graph_startup_prepared_dynamic_exit_package_count(),
            effect_graph_startup_prepared_package_import_instruction_count: snapshot.effect_graph_startup_prepared_package_import_instruction_count(),
            effect_graph_startup_prepared_memory_package_import_instruction_count: snapshot
                .effect_graph_startup_prepared_memory_package_import_instruction_count(),
            effect_graph_startup_prepared_max_package_import_instruction_count: snapshot.effect_graph_startup_prepared_max_package_import_instruction_count(),
            effect_graph_startup_prepared_selection_instruction_budget: snapshot.effect_graph_startup_prepared_selection_instruction_budget(),
            effect_graph_startup_prepared_selected_package_count: snapshot.effect_graph_startup_prepared_selected_package_count(),
            effect_graph_startup_prepared_selected_memory_package_count: snapshot.effect_graph_startup_prepared_selected_memory_package_count(),
            effect_graph_startup_prepared_selected_control_package_count: snapshot.effect_graph_startup_prepared_selected_control_package_count(),
            effect_graph_startup_prepared_selected_dynamic_exit_package_count: snapshot.effect_graph_startup_prepared_selected_dynamic_exit_package_count(),
            effect_graph_startup_prepared_selected_package_import_instruction_count: snapshot
                .effect_graph_startup_prepared_selected_package_import_instruction_count(),
            effect_graph_startup_prepared_selected_memory_package_import_instruction_count: snapshot
                .effect_graph_startup_prepared_selected_memory_package_import_instruction_count(),
            effect_graph_startup_prepared_skipped_dependency_package_count: snapshot.effect_graph_startup_prepared_skipped_dependency_package_count(),
            effect_graph_startup_prepared_skipped_budget_package_count: snapshot.effect_graph_startup_prepared_skipped_budget_package_count(),
            effect_graph_startup_prepared_skipped_budget_import_instruction_count: snapshot
                .effect_graph_startup_prepared_skipped_budget_import_instruction_count(),
            effect_graph_startup_static_import_publication_enabled: snapshot.effect_graph_startup_static_import_publication_enabled(),
            effect_graph_startup_static_import_candidate_entry_count: snapshot.effect_graph_startup_static_import_candidate_entry_count(),
            effect_graph_startup_static_import_candidate_register_entry_count: snapshot.effect_graph_startup_static_import_candidate_register_entry_count(),
            effect_graph_startup_static_import_candidate_block_memory_entry_count: snapshot
                .effect_graph_startup_static_import_candidate_block_memory_entry_count(),
            effect_graph_startup_static_import_candidate_control_entry_count: snapshot.effect_graph_startup_static_import_candidate_control_entry_count(),
            effect_graph_startup_static_import_selected_entry_count: snapshot.effect_graph_startup_static_import_selected_entry_count(),
            effect_graph_startup_static_import_selected_register_entry_count: snapshot.effect_graph_startup_static_import_selected_register_entry_count(),
            effect_graph_startup_static_import_selected_block_memory_entry_count: snapshot
                .effect_graph_startup_static_import_selected_block_memory_entry_count(),
            effect_graph_startup_static_import_selected_control_entry_count: snapshot.effect_graph_startup_static_import_selected_control_entry_count(),
            effect_graph_startup_static_import_publication_budget_entry_count: snapshot.effect_graph_startup_static_import_publication_budget_entry_count(),
            effect_graph_startup_static_import_publication_skipped_budget: snapshot.effect_graph_startup_static_import_publication_skipped_budget(),
            effect_graph_startup_static_import_prepared_entry_batch_count: snapshot.effect_graph_startup_static_import_prepared_entry_batch_count(),
            effect_graph_startup_static_import_prepared_register_entry_import_count: snapshot
                .effect_graph_startup_static_import_prepared_register_entry_import_count(),
            effect_graph_startup_static_import_prepared_block_memory_entry_import_count: snapshot
                .effect_graph_startup_static_import_prepared_block_memory_entry_import_count(),
            effect_graph_startup_static_import_prepared_control_entry_import_count: snapshot
                .effect_graph_startup_static_import_prepared_control_entry_import_count(),
            effect_graph_startup_static_import_payload_build_shard_count: snapshot.effect_graph_startup_static_import_payload_build_shard_count(),
            effect_graph_startup_static_import_payload_import_batch_count: snapshot.effect_graph_startup_static_import_payload_import_batch_count(),
            effect_graph_startup_static_import_payload_import_arm_payload_count: snapshot.effect_graph_startup_static_import_payload_import_arm_payload_count(),
            effect_graph_startup_static_import_payload_import_thumb_payload_count: snapshot
                .effect_graph_startup_static_import_payload_import_thumb_payload_count(),
            effect_graph_startup_static_import_payload_import_first_instruction_address: snapshot
                .effect_graph_startup_static_import_payload_import_first_instruction_address(),
            effect_graph_startup_static_import_payload_import_last_instruction_address: snapshot
                .effect_graph_startup_static_import_payload_import_last_instruction_address(),
            effect_graph_startup_static_import_payload_import_first_page_index: snapshot.effect_graph_startup_static_import_payload_import_first_page_index(),
            effect_graph_startup_static_import_payload_import_last_page_index: snapshot.effect_graph_startup_static_import_payload_import_last_page_index(),
            effect_graph_startup_static_import_bulk_memory_plan_import_elapsed_nanoseconds: snapshot
                .effect_graph_startup_static_import_bulk_memory_plan_import_elapsed_nanoseconds(),
            effect_graph_startup_static_import_payload_build_elapsed_nanoseconds: snapshot
                .effect_graph_startup_static_import_payload_build_elapsed_nanoseconds(),
            effect_graph_startup_static_import_payload_image_build_elapsed_nanoseconds: snapshot
                .effect_graph_startup_static_import_payload_image_build_elapsed_nanoseconds(),
            effect_graph_startup_static_import_payload_image_install_elapsed_nanoseconds: snapshot
                .effect_graph_startup_static_import_payload_image_install_elapsed_nanoseconds(),
            effect_graph_startup_static_import_payload_import_elapsed_nanoseconds: snapshot
                .effect_graph_startup_static_import_payload_import_elapsed_nanoseconds(),
            effect_graph_refinement_publication_spawn_count: snapshot.effect_graph_refinement_publication_spawn_count(),
            effect_graph_refinement_publication_complete_count: snapshot.effect_graph_refinement_publication_complete_count(),
            effect_graph_refinement_publication_skip_count: snapshot.effect_graph_refinement_publication_skip_count(),
            effect_graph_refinement_publication_no_seed_window_count: snapshot.effect_graph_refinement_publication_no_seed_window_count(),
            effect_graph_refinement_publication_insufficient_seed_window_count: snapshot.effect_graph_refinement_publication_insufficient_seed_window_count(),
            effect_graph_refinement_publication_pending: snapshot.effect_graph_refinement_publication_pending(),
            effect_graph_refinement_publication_published: snapshot.effect_graph_refinement_publication_published(),
            effect_graph_refinement_publication_generation_count: snapshot.effect_graph_refinement_publication_generation_count(),
            effect_graph_refinement_publication_generation_limit: snapshot.effect_graph_refinement_publication_generation_limit(),
            effect_graph_refinement_publication_seed_address_count: snapshot.effect_graph_refinement_publication_seed_address_count(),
            effect_graph_refinement_publication_seeded_sample_count: snapshot.effect_graph_refinement_publication_seeded_sample_count(),
            effect_graph_refinement_publication_ignored_sample_count: snapshot.effect_graph_refinement_publication_ignored_sample_count(),
            effect_graph_refinement_publication_build_elapsed_nanoseconds: snapshot.effect_graph_refinement_publication_build_elapsed_nanoseconds(),
            effect_graph_refinement_publication_prewarm_candidate_count: snapshot.effect_graph_refinement_publication_prewarm_candidate_count(),
            effect_graph_refinement_publication_prewarm_candidate_instruction_count: snapshot
                .effect_graph_refinement_publication_prewarm_candidate_instruction_count(),
            effect_graph_refinement_publication_prewarm_memory_tail_candidate_count: snapshot
                .effect_graph_refinement_publication_prewarm_memory_tail_candidate_count(),
            effect_graph_refinement_publication_prewarm_success_count: snapshot.effect_graph_refinement_publication_prewarm_success_count(),
            effect_graph_refinement_publication_prewarm_memory_tail_success_count: snapshot
                .effect_graph_refinement_publication_prewarm_memory_tail_success_count(),
            effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_success_count: snapshot
                .effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_success_count(),
            effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_instruction_count: snapshot
                .effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_instruction_count(),
            effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_max_instruction_count: snapshot
                .effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_max_instruction_count(),
            effect_graph_refinement_static_import_prepared_entry_batch_count: snapshot.effect_graph_refinement_static_import_prepared_entry_batch_count(),
            effect_graph_refinement_static_import_prepared_register_entry_import_count: snapshot
                .effect_graph_refinement_static_import_prepared_register_entry_import_count(),
            effect_graph_refinement_static_import_prepared_block_memory_entry_import_count: snapshot
                .effect_graph_refinement_static_import_prepared_block_memory_entry_import_count(),
            effect_graph_refinement_static_import_prepared_control_entry_import_count: snapshot
                .effect_graph_refinement_static_import_prepared_control_entry_import_count(),
            effect_graph_refinement_static_import_payload_build_shard_count: snapshot.effect_graph_refinement_static_import_payload_build_shard_count(),
            effect_graph_refinement_static_import_payload_import_batch_count: snapshot.effect_graph_refinement_static_import_payload_import_batch_count(),
            effect_graph_refinement_static_import_payload_import_arm_payload_count: snapshot
                .effect_graph_refinement_static_import_payload_import_arm_payload_count(),
            effect_graph_refinement_static_import_payload_import_thumb_payload_count: snapshot
                .effect_graph_refinement_static_import_payload_import_thumb_payload_count(),
            effect_graph_refinement_static_import_payload_import_first_instruction_address: snapshot
                .effect_graph_refinement_static_import_payload_import_first_instruction_address(),
            effect_graph_refinement_static_import_payload_import_last_instruction_address: snapshot
                .effect_graph_refinement_static_import_payload_import_last_instruction_address(),
            effect_graph_refinement_static_import_payload_import_first_page_index: snapshot
                .effect_graph_refinement_static_import_payload_import_first_page_index(),
            effect_graph_refinement_static_import_payload_import_last_page_index: snapshot
                .effect_graph_refinement_static_import_payload_import_last_page_index(),
            effect_graph_refinement_static_import_bulk_memory_plan_import_elapsed_nanoseconds: snapshot
                .effect_graph_refinement_static_import_bulk_memory_plan_import_elapsed_nanoseconds(),
            effect_graph_refinement_static_import_payload_build_elapsed_nanoseconds: snapshot
                .effect_graph_refinement_static_import_payload_build_elapsed_nanoseconds(),
            effect_graph_refinement_static_import_payload_image_build_elapsed_nanoseconds: snapshot
                .effect_graph_refinement_static_import_payload_image_build_elapsed_nanoseconds(),
            effect_graph_refinement_static_import_payload_image_install_elapsed_nanoseconds: snapshot
                .effect_graph_refinement_static_import_payload_image_install_elapsed_nanoseconds(),
            effect_graph_refinement_static_import_payload_import_elapsed_nanoseconds: snapshot
                .effect_graph_refinement_static_import_payload_import_elapsed_nanoseconds(),
            display_state_sample_count: snapshot.display_state_sample_count(),
            display_mode_sample_counts: named_counter_vec(&["0", "1", "2", "3", "4", "5", "6", "7"], snapshot.display_mode_sample_counts()),
            objects_enabled_sample_count: snapshot.objects_enabled_sample_count(),
            any_window_enabled_sample_count: snapshot.any_window_enabled_sample_count(),
            object_window_enabled_sample_count: snapshot.object_window_enabled_sample_count(),
            blend_effect_active_sample_count: snapshot.blend_effect_active_sample_count(),
            bitmap_direct_scanline_hit_sample_count: snapshot.bitmap_direct_scanline_hit_sample_count(),
            bitmap_direct_scanline_miss_sample_count: snapshot.bitmap_direct_scanline_miss_sample_count(),
            bitmap_direct_scanline_miss_reason_sample_counts: named_counter_vec(
                &[
                    "unsupported_display_mode",
                    "background2_disabled",
                    "window_enabled",
                    "blending_enabled",
                    "background_mosaic_enabled",
                    "affine_transform_unsupported",
                    "subpixel_source_origin",
                ],
                snapshot.bitmap_direct_scanline_miss_reason_sample_counts(),
            ),
            frame_publication_attempted_frame_count: snapshot.frame_publication_attempted_frame_count(),
            frame_publication_written_frame_count: snapshot.frame_publication_written_frame_count(),
            frame_publication_dropped_frame_count: snapshot.frame_publication_dropped_frame_count(),
            frame_publication_lock_miss_batch_count: snapshot.frame_publication_lock_miss_batch_count(),
            frame_publication_missing_console_slot_count: snapshot.frame_publication_missing_console_slot_count(),
            frame_publication_busy_frame_slot_count: snapshot.frame_publication_busy_frame_slot_count(),
            frame_publication_borrowed_frame_slot_count: snapshot.frame_publication_borrowed_frame_slot_count(),
            execution_enabled: snapshot.execution_enabled(),
            current_instruction_address: snapshot.current_instruction_address(),
            current_effect_graph_startup_summary_hit: snapshot.current_effect_graph_startup_summary_hit(),
            execution_mode: snapshot.execution_mode_label().map(str::to_string),
            privilege_mode: snapshot.privilege_mode_label().map(str::to_string),
            irq_disabled: snapshot.irq_disabled(),
            low_power_state: snapshot.low_power_state_label().map(str::to_string),
            pending_no_bios_intr_wait_interrupt_mask: snapshot.pending_no_bios_intr_wait_interrupt_mask(),
            master_interrupt_enable: snapshot.master_interrupt_enable_raw_value(),
            interrupt_enable: snapshot.interrupt_enable_raw_value(),
            interrupt_request: snapshot.interrupt_request_raw_value(),
            enabled_pending_interrupt: snapshot.enabled_pending_interrupt_raw_value(),
            post_boot_flag: snapshot.post_boot_flag(),
            display_control: snapshot.display_control_raw_value(),
            display_status: snapshot.display_status_raw_value(),
            vertical_count: snapshot.vertical_count(),
            backdrop_color: snapshot.backdrop_color_raw_value(),
            display_mode: snapshot.display_mode(),
            frame_select: snapshot.frame_select(),
            forced_blank: snapshot.forced_blank(),
            enabled_background_mask: snapshot.enabled_background_mask(),
            objects_enabled: snapshot.objects_enabled(),
            any_window_enabled: snapshot.any_window_enabled(),
            bitmap_direct_scanline_path: snapshot.bitmap_direct_scanline_path_label().map(str::to_string),
            bitmap_direct_scanline_miss_reason: snapshot
                .bitmap_direct_scanline_miss_reason_label()
                .map(str::to_string),
            eeprom_command: snapshot.eeprom_command_label().map(str::to_string),
            eeprom_busy: snapshot.eeprom_busy(),
            eeprom_settle_remaining_cycles: snapshot.eeprom_settle_remaining_cycles(),
            eeprom_read_bits_remaining: snapshot.eeprom_read_bits_remaining(),
            eeprom_read_bit_address: snapshot.eeprom_read_bit_address(),
            eeprom_write_bit_address: snapshot.eeprom_write_bit_address(),
            eeprom_storage_byte_count: snapshot.eeprom_storage_byte_count(),
            snapshot_error_message: snapshot.snapshot_error_message().map(str::to_string),
        }
    }
}

impl From<RuntimeGbaLinkedSessionDiagnosticsSnapshot> for BootSmokeRuntimeDiagnostics {
    fn from(snapshot: RuntimeGbaLinkedSessionDiagnosticsSnapshot) -> Self {
        let effect_graph_startup_summary_hot_shapes =
            effect_graph_startup_summary_shape_samples_to_hot_shape_counters(snapshot.effect_graph_startup_summary_shape_samples());
        Self::from_snapshot(snapshot, effect_graph_startup_summary_hot_shapes)
    }
}

fn named_counter_vec(
    labels: &[&str],
    counts: &[u64],
) -> Vec<BootSmokeNamedCounter> {
    labels
        .iter()
        .copied()
        .zip(counts.iter().copied())
        .map(|(label, count)| BootSmokeNamedCounter {
            label: label.to_string(),
            count,
        })
        .collect()
}

fn named_counter_vec_u32(
    labels: &[&str],
    counts: &[u32],
) -> Vec<BootSmokeNamedCounter> {
    labels
        .iter()
        .copied()
        .zip(counts.iter().copied())
        .map(|(label, count)| BootSmokeNamedCounter {
            label: label.to_string(),
            count: u64::from(count),
        })
        .collect()
}

fn thumb_pc_sample_counter_vec<const SAMPLE_COUNT: usize>(
    addresses: &[u32; SAMPLE_COUNT],
    counts: &[u64; SAMPLE_COUNT],
) -> Vec<BootSmokeNamedCounter> {
    pc_sample_counter_vec("thumb", addresses, counts)
}

fn pc_sample_counter_vec<const SAMPLE_COUNT: usize>(
    mode_label: &str,
    addresses: &[u32; SAMPLE_COUNT],
    counts: &[u64; SAMPLE_COUNT],
) -> Vec<BootSmokeNamedCounter> {
    addresses
        .iter()
        .copied()
        .zip(counts.iter().copied())
        .filter(|(_, count)| *count != 0)
        .map(|(address, count)| BootSmokeNamedCounter {
            label: format!("{mode_label}:{address:08X}"),
            count,
        })
        .collect()
}

fn encoded_arm_thumb_pc_sample_counter_vec<const SAMPLE_COUNT: usize>(
    addresses: &[u32; SAMPLE_COUNT],
    counts: &[u64; SAMPLE_COUNT],
) -> Vec<BootSmokeNamedCounter> {
    addresses
        .iter()
        .copied()
        .zip(counts.iter().copied())
        .filter(|(_, count)| *count != 0)
        .map(|(encoded_address, count)| {
            let mode_label = if encoded_address & ARM7TDMI_ACTIVATION_MISS_THUMB_PC_SAMPLE_FLAG == 0 {
                "arm"
            } else {
                "thumb"
            };
            let address = encoded_address & !ARM7TDMI_ACTIVATION_MISS_THUMB_PC_SAMPLE_FLAG;
            BootSmokeNamedCounter {
                label: format!("{mode_label}:{address:08X}"),
                count,
            }
        })
        .collect()
}

fn combined_named_counter_vec(
    primary_labels: &[&str],
    secondary_labels: &[&str],
    counts: &[u64],
) -> Vec<BootSmokeNamedCounter> {
    primary_labels
        .iter()
        .flat_map(|primary_label| {
            secondary_labels
                .iter()
                .map(move |secondary_label| format!("{primary_label}:{secondary_label}"))
        })
        .zip(counts.iter().copied())
        .map(|(label, count)| BootSmokeNamedCounter { label, count })
        .collect()
}

fn nested_combined_named_counter_vec<const PRIMARY_COUNT: usize, const SECONDARY_COUNT: usize>(
    primary_labels: &[&str; PRIMARY_COUNT],
    secondary_labels: &[&str; SECONDARY_COUNT],
    counts: &[[u64; SECONDARY_COUNT]; PRIMARY_COUNT],
) -> Vec<BootSmokeNamedCounter> {
    primary_labels
        .iter()
        .enumerate()
        .flat_map(|(primary_index, primary_label)| {
            secondary_labels
                .iter()
                .enumerate()
                .map(move |(secondary_index, secondary_label)| BootSmokeNamedCounter {
                    label: format!("{primary_label}:{secondary_label}"),
                    count: counts[primary_index][secondary_index],
                })
        })
        .collect()
}

fn nested_thumb_pc_sample_counter_vec<const PRIMARY_COUNT: usize, const SECONDARY_COUNT: usize, const SAMPLE_COUNT: usize>(
    primary_labels: &[&str; PRIMARY_COUNT],
    secondary_labels: &[&str; SECONDARY_COUNT],
    addresses: &[[[u32; SAMPLE_COUNT]; SECONDARY_COUNT]; PRIMARY_COUNT],
    counts: &[[[u64; SAMPLE_COUNT]; SECONDARY_COUNT]; PRIMARY_COUNT],
) -> Vec<BootSmokeNamedCounter> {
    primary_labels
        .iter()
        .enumerate()
        .flat_map(|(primary_index, primary_label)| {
            secondary_labels
                .iter()
                .enumerate()
                .flat_map(move |(secondary_index, secondary_label)| {
                    addresses[primary_index][secondary_index]
                        .iter()
                        .copied()
                        .zip(counts[primary_index][secondary_index].iter().copied())
                        .filter(|(_, count)| *count != 0)
                        .map(move |(address, count)| BootSmokeNamedCounter {
                            label: format!("{primary_label}:{secondary_label}:thumb:{address:08X}"),
                            count,
                        })
                })
        })
        .collect()
}

fn labeled_thumb_pc_sample_counter_vec<const LABEL_COUNT: usize, const SAMPLE_COUNT: usize>(
    labels: &[&str; LABEL_COUNT],
    addresses: &[[u32; SAMPLE_COUNT]; LABEL_COUNT],
    counts: &[[u64; SAMPLE_COUNT]; LABEL_COUNT],
) -> Vec<BootSmokeNamedCounter> {
    labeled_pc_sample_counter_vec_with_mode("thumb", labels, addresses, counts)
}

fn labeled_encoded_arm_thumb_pc_sample_counter_vec<const LABEL_COUNT: usize, const SAMPLE_COUNT: usize>(
    labels: &[&str; LABEL_COUNT],
    addresses: &[[u32; SAMPLE_COUNT]; LABEL_COUNT],
    counts: &[[u64; SAMPLE_COUNT]; LABEL_COUNT],
) -> Vec<BootSmokeNamedCounter> {
    labels
        .iter()
        .enumerate()
        .flat_map(|(label_index, label)| {
            addresses[label_index]
                .iter()
                .copied()
                .zip(counts[label_index].iter().copied())
                .filter(|(_, count)| *count != 0)
                .map(move |(encoded_address, count)| {
                    let mode_label = if encoded_address & ARM7TDMI_ACTIVATION_MISS_THUMB_PC_SAMPLE_FLAG == 0 {
                        "arm"
                    } else {
                        "thumb"
                    };
                    let address = encoded_address & !ARM7TDMI_ACTIVATION_MISS_THUMB_PC_SAMPLE_FLAG;
                    BootSmokeNamedCounter {
                        label: format!("{label}:{mode_label}:{address:08X}"),
                        count,
                    }
                })
        })
        .collect()
}

fn labeled_pc_sample_counter_vec_with_mode<const LABEL_COUNT: usize, const SAMPLE_COUNT: usize>(
    mode_label: &str,
    labels: &[&str; LABEL_COUNT],
    addresses: &[[u32; SAMPLE_COUNT]; LABEL_COUNT],
    counts: &[[u64; SAMPLE_COUNT]; LABEL_COUNT],
) -> Vec<BootSmokeNamedCounter> {
    labels
        .iter()
        .enumerate()
        .flat_map(|(label_index, label)| {
            addresses[label_index]
                .iter()
                .copied()
                .zip(counts[label_index].iter().copied())
                .filter(|(_, count)| *count != 0)
                .map(move |(address, count)| BootSmokeNamedCounter {
                    label: format!("{label}:{mode_label}:{address:08X}"),
                    count,
                })
        })
        .collect()
}

fn io_halfword_address_counter_vec(counts: &[u64; GBA_MACHINE_ARM7TDMI_DIRECT_SAFE_MEMORY_PLAN_MISS_IO_HALFWORD_ADDRESS_COUNT]) -> Vec<BootSmokeNamedCounter> {
    counts
        .iter()
        .copied()
        .enumerate()
        .map(|(halfword_index, count)| BootSmokeNamedCounter {
            label: format!("0x{:03X}", halfword_index * 2),
            count,
        })
        .collect()
}

fn effect_graph_startup_summary_samples_to_named_counters(samples: &[RuntimeGbaEffectGraphStartupSummarySample]) -> Vec<BootSmokeNamedCounter> {
    samples
        .iter()
        .map(|sample| BootSmokeNamedCounter {
            label: format!(
                "{}:{:08X}",
                effect_graph_instruction_set_label(sample.instruction_set()),
                sample.instruction_address()
            ),
            count: sample.count(),
        })
        .collect()
}

fn effect_graph_startup_summary_shape_samples_to_hot_shape_counters(
    samples: &[RuntimeGbaEffectGraphStartupSummaryShapeSample]
) -> Vec<BootSmokeEffectGraphSummaryShapeCounter> {
    let mut counters: Vec<_> = samples
        .iter()
        .map(|sample| {
            let summary_record = sample.summary_record();
            let source = effect_graph_startup_summary_source_label(sample.source());
            let instruction_set = effect_graph_instruction_set_label(summary_record.instruction_set());
            let lowering_class = effect_graph_executable_span_lowering_class_label(summary_record.executable_span_lowering_class());
            let memory_effect_pattern = effect_graph_memory_effect_pattern_label(summary_record.memory_effect_pattern());
            let label = format!(
                "{}:{}:{:08X}-{:08X}",
                source,
                instruction_set,
                summary_record.entry_address(),
                summary_record.end_address_exclusive()
            );
            BootSmokeEffectGraphSummaryShapeCounter {
                label,
                count: sample.count(),
                source: source.to_string(),
                lowering_class: lowering_class.to_string(),
                memory_effect_pattern: memory_effect_pattern.to_string(),
                instruction_set: instruction_set.to_string(),
                entry_address: summary_record.entry_address(),
                end_address_exclusive: summary_record.end_address_exclusive(),
                instruction_count: summary_record.instruction_count(),
                weighted_instruction_count: sample
                    .count()
                    .saturating_mul(u64::from(summary_record.instruction_count())),
                has_memory_effect: summary_record.has_memory_effect(),
                straight_line_optimizable_candidate: summary_record.is_straight_line_optimizable_candidate(),
            }
        })
        .collect();
    counters.sort_by(|left, right| {
        right
            .weighted_instruction_count
            .cmp(&left.weighted_instruction_count)
            .then_with(|| right.count.cmp(&left.count))
            .then_with(|| left.label.cmp(&right.label))
    });
    counters
}

fn effect_graph_summary_shape_counters_to_lowering_counts(
    counters: &[BootSmokeEffectGraphSummaryShapeCounter],
    weighted_by_instruction_count: bool,
) -> Vec<BootSmokeNamedCounter> {
    let mut straight_line_register_only = 0u64;
    let mut straight_line_memory_effect = 0u64;
    let mut straight_line_memory_read_effect = 0u64;
    let mut straight_line_memory_write_effect = 0u64;
    let mut straight_line_memory_read_write_effect = 0u64;
    let mut straight_line_block_memory_effect = 0u64;
    let mut not_executable = 0u64;
    for counter in counters {
        let count = if weighted_by_instruction_count {
            counter.weighted_instruction_count
        } else {
            counter.count
        };
        match counter.lowering_class.as_str() {
            "straight_line_register_only" => straight_line_register_only = straight_line_register_only.saturating_add(count),
            "straight_line_memory_effect" => straight_line_memory_effect = straight_line_memory_effect.saturating_add(count),
            "straight_line_memory_read_effect" => straight_line_memory_read_effect = straight_line_memory_read_effect.saturating_add(count),
            "straight_line_memory_write_effect" => straight_line_memory_write_effect = straight_line_memory_write_effect.saturating_add(count),
            "straight_line_memory_read_write_effect" => {
                straight_line_memory_read_write_effect = straight_line_memory_read_write_effect.saturating_add(count);
            }
            "straight_line_block_memory_effect" => straight_line_block_memory_effect = straight_line_block_memory_effect.saturating_add(count),
            _ => not_executable = not_executable.saturating_add(count),
        }
    }

    vec![
        BootSmokeNamedCounter {
            label: String::from("straight_line_block_memory_effect"),
            count: straight_line_block_memory_effect,
        },
        BootSmokeNamedCounter {
            label: String::from("straight_line_memory_read_write_effect"),
            count: straight_line_memory_read_write_effect,
        },
        BootSmokeNamedCounter {
            label: String::from("straight_line_memory_write_effect"),
            count: straight_line_memory_write_effect,
        },
        BootSmokeNamedCounter {
            label: String::from("straight_line_memory_read_effect"),
            count: straight_line_memory_read_effect,
        },
        BootSmokeNamedCounter {
            label: String::from("straight_line_memory_effect"),
            count: straight_line_memory_effect,
        },
        BootSmokeNamedCounter {
            label: String::from("straight_line_register_only"),
            count: straight_line_register_only,
        },
        BootSmokeNamedCounter {
            label: String::from("not_executable"),
            count: not_executable,
        },
    ]
}

fn effect_graph_instruction_set_label(instruction_set: EffectInstructionSet) -> &'static str {
    match instruction_set {
        EffectInstructionSet::ARM7TDMI_ARM => "arm",
        EffectInstructionSet::ARM7TDMI_THUMB => "thumb",
        EffectInstructionSet::POWERPC => "powerpc",
        _ => "unknown",
    }
}

fn effect_graph_executable_span_lowering_class_label(lowering_class: Option<EffectGraphExecutableSpanLoweringClass>) -> &'static str {
    match lowering_class {
        Some(EffectGraphExecutableSpanLoweringClass::StraightLineRegisterOnly) => "straight_line_register_only",
        Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryEffect) => "straight_line_memory_effect",
        Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadEffect) => "straight_line_memory_read_effect",
        Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryWriteEffect) => "straight_line_memory_write_effect",
        Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadWriteEffect) => "straight_line_memory_read_write_effect",
        Some(EffectGraphExecutableSpanLoweringClass::StraightLineBlockMemoryEffect) => "straight_line_block_memory_effect",
        Some(EffectGraphExecutableSpanLoweringClass::FirstMemoryEffectTail) => "first_memory_effect_tail",
        None => "not_executable",
    }
}

fn effect_graph_memory_effect_pattern_label(memory_effect_pattern: EffectGraphMemoryEffectPattern) -> &'static str {
    match memory_effect_pattern {
        EffectGraphMemoryEffectPattern::None => "none",
        EffectGraphMemoryEffectPattern::GenericMemoryEffect => "generic_memory_effect",
        EffectGraphMemoryEffectPattern::FillCandidate => "fill_candidate",
        EffectGraphMemoryEffectPattern::TableInitCandidate => "table_init_candidate",
        EffectGraphMemoryEffectPattern::CopyCandidate => "copy_candidate",
        EffectGraphMemoryEffectPattern::BlockMemoryCandidate => "block_memory_candidate",
    }
}

fn effect_graph_startup_summary_source_label(source: RuntimeGbaEffectGraphStartupSummarySource) -> &'static str {
    match source {
        RuntimeGbaEffectGraphStartupSummarySource::Baseline => "baseline",
        RuntimeGbaEffectGraphStartupSummarySource::Refined => "refined",
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct BootSmokeBatchReport {
    case_reports: Vec<BootSmokeCaseReport>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct BootSmokeCaseRunPlan {
    rom_path: PathBuf,
    scenario: BootSmokeScenario,
    prepared_execution: BootSmokePreparedExecutionLane,
}

pub fn run_boot_smoke_command(arguments: impl IntoIterator<Item = String>) -> Result<()> {
    let options = parse_boot_smoke_options(arguments)?;
    let mut rom_paths = options.rom_paths.clone();

    if let Some(rom_directory) = &options.rom_directory {
        rom_paths.extend(discover_gba_roms(rom_directory)?);
    }

    if rom_paths.is_empty() {
        bail!("No ROM paths were provided. Use --rom <path> or --rom-dir <directory>.");
    }

    rom_paths.sort();
    rom_paths.dedup();
    let discovered_rom_count = rom_paths.len();
    apply_boot_smoke_rom_sampling(&mut rom_paths, options.sample_count, options.sample_offset, options.sample_seed);
    if rom_paths.len() != discovered_rom_count {
        println!(
            "Selected {} of {discovered_rom_count} ROMs using sample seed 0x{:016X} and offset {}.",
            rom_paths.len(),
            options.sample_seed,
            options.sample_offset
        );
    }

    let mut case_reports = Vec::new();
    let mut failure_count = 0usize;
    let mut worker_error_count = 0usize;
    let case_run_plan = boot_smoke_case_run_plan(&rom_paths, &options);
    'case_loop: for case_run in &case_run_plan {
        let case_report = run_boot_smoke_case(&case_run.rom_path, case_run.scenario, case_run.prepared_execution, &options)?;
        print_case_report(&case_report);
        if !case_report.final_status.is_success() {
            failure_count = failure_count.saturating_add(1);
        }
        if case_report.worker_error_message.is_some() {
            worker_error_count = worker_error_count.saturating_add(1);
        }
        case_reports.push(case_report);

        if let Some(stop_after_worker_errors) = options.stop_after_worker_errors {
            if worker_error_count >= stop_after_worker_errors {
                println!("Stopping after {worker_error_count} worker error(s).");
                break 'case_loop;
            }
        }

        if let Some(stop_after_failures) = options.stop_after_failures {
            if failure_count >= stop_after_failures {
                println!("Stopping after {failure_count} boot smoke failure(s).");
                break 'case_loop;
            }
        }
    }

    let batch_report = BootSmokeBatchReport { case_reports };
    if let Some(json_output_path) = &options.json_output_path {
        write_json_report(json_output_path, &batch_report)?;
    }
    if options.prepared_execution.prints_compare_summary() {
        print_prepared_execution_compare_summary(&batch_report.case_reports);
    }

    if batch_report
        .case_reports
        .iter()
        .all(|case_report| case_report.final_status.is_success())
    {
        return Ok(());
    }

    if options.allow_visual_failures
        && batch_report
            .case_reports
            .iter()
            .all(|case_report| case_report.worker_error_message.is_none())
    {
        return Ok(());
    }

    bail!("One or more boot smoke cases did not reach a visible bootable state.");
}

pub fn usage_text() -> &'static str {
    "Usage: app-headless gba-boot-smoke [--rom <path>]... [--rom-dir <directory>] [--scenario idle|tap-a|tap-a-start|tap-a-start-combo|advance|z-start]... [--duration-seconds <seconds>] [--target-frame-serial <count>] [--gba-count <1-4>] [--step-collection diagnostics|live|live-refinement|performance-counters] [--prepared-execution prepared|prepared-no-static|prepared-static-all|prepared-static-bulk-plans-only|prepared-static-register-only|prepared-static-block-memory-only|prepared-static-control-only|disabled|compare|compare-no-static] [--poll-ms <milliseconds>] [--frame-trace-limit <count>] [--final-frame-dump-dir <path>] [--sample-count <count>] [--sample-offset <count>] [--sample-seed <integer>] [--stop-after-failures <count>] [--stop-after-worker-errors <count>] [--allow-visual-failures] [--tap-press-ms <milliseconds>] [--tap-release-ms <milliseconds>] [--json-out <path>]"
}

fn parse_boot_smoke_options(arguments: impl IntoIterator<Item = String>) -> Result<BootSmokeOptions> {
    let mut allow_visual_failures = false;
    let mut duration = Duration::from_secs(DEFAULT_DURATION_SECONDS);
    let mut final_frame_dump_directory = None;
    let mut frame_trace_limit = 0usize;
    let mut gba_count = DEFAULT_BOOT_SMOKE_GBA_COUNT;
    let mut json_output_path = None;
    let mut poll_interval = Duration::from_millis(DEFAULT_POLL_MILLISECONDS);
    let mut prepared_execution = BootSmokePreparedExecutionSelection::Prepared;
    let mut rom_directory = None;
    let mut rom_paths = Vec::new();
    let mut sample_count = None;
    let mut sample_offset = 0usize;
    let mut sample_seed = DEFAULT_SAMPLE_SEED;
    let mut scenarios = Vec::new();
    let mut stop_after_failures = None;
    let mut stop_after_worker_errors = None;
    let mut step_collection = BootSmokeStepCollection::Diagnostics;
    let mut tap_press_milliseconds = DEFAULT_TAP_PRESS_MILLISECONDS;
    let mut tap_release_milliseconds = DEFAULT_TAP_RELEASE_MILLISECONDS;
    let mut target_frame_serial = None;

    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--allow-visual-failures" => {
                allow_visual_failures = true;
            }
            "--rom" => {
                let rom_path = arguments.next().context("Missing ROM path after --rom.")?;
                rom_paths.push(PathBuf::from(rom_path));
            }
            "--rom-dir" => {
                let directory = arguments
                    .next()
                    .context("Missing directory path after --rom-dir.")?;
                rom_directory = Some(PathBuf::from(directory));
            }
            "--scenario" => {
                let scenario = arguments
                    .next()
                    .context("Missing scenario name after --scenario.")?;
                scenarios.push(BootSmokeScenario::from_str(&scenario)?);
            }
            "--duration-seconds" => {
                let seconds = arguments
                    .next()
                    .context("Missing value after --duration-seconds.")?;
                duration = Duration::from_secs(parse_u64_argument(&seconds, "--duration-seconds")?);
            }
            "--target-frame-serial" | "--target-frames" | "--stop-after-frames" => {
                let count = arguments
                    .next()
                    .context("Missing value after --target-frame-serial.")?;
                let parsed_count = parse_u64_argument(&count, "--target-frame-serial")?;
                if parsed_count == 0 {
                    bail!("--target-frame-serial must be greater than zero.");
                }
                target_frame_serial = Some(parsed_count);
            }
            "--gba-count" | "--gba-machine-count" => {
                let count = arguments.next().context("Missing value after --gba-count.")?;
                gba_count = parse_usize_argument(&count, "--gba-count")?;
                if !(MIN_BOOT_SMOKE_GBA_COUNT..=MAX_BOOT_SMOKE_GBA_COUNT).contains(&gba_count) {
                    bail!("GBA count must be between {} and {}.", MIN_BOOT_SMOKE_GBA_COUNT, MAX_BOOT_SMOKE_GBA_COUNT);
                }
            }
            "--poll-ms" => {
                let milliseconds = arguments.next().context("Missing value after --poll-ms.")?;
                poll_interval = Duration::from_millis(parse_u64_argument(&milliseconds, "--poll-ms")?);
            }
            "--frame-trace-limit" | "--frame-timeline-limit" => {
                let count = arguments
                    .next()
                    .context("Missing value after --frame-trace-limit.")?;
                frame_trace_limit = parse_usize_argument(&count, "--frame-trace-limit")?;
            }
            "--final-frame-dump-dir" | "--frame-dump-dir" => {
                let path = arguments
                    .next()
                    .context("Missing path after --final-frame-dump-dir.")?;
                final_frame_dump_directory = Some(PathBuf::from(path));
            }
            "--step-collection" => {
                let collection = arguments
                    .next()
                    .context("Missing value after --step-collection.")?;
                step_collection = BootSmokeStepCollection::from_str(&collection)?;
            }
            "--prepared-execution" | "--prepared-mode" => {
                let mode = arguments
                    .next()
                    .context("Missing value after --prepared-execution.")?;
                prepared_execution = BootSmokePreparedExecutionSelection::from_str(&mode)?;
            }
            "--sample-count" => {
                let count = arguments
                    .next()
                    .context("Missing value after --sample-count.")?;
                sample_count = Some(parse_usize_argument(&count, "--sample-count")?);
            }
            "--sample-offset" => {
                let offset = arguments
                    .next()
                    .context("Missing value after --sample-offset.")?;
                sample_offset = parse_usize_argument(&offset, "--sample-offset")?;
            }
            "--sample-seed" => {
                let seed = arguments.next().context("Missing value after --sample-seed.")?;
                sample_seed = parse_u64_argument(&seed, "--sample-seed")?;
            }
            "--stop-after-failures" => {
                let count = arguments
                    .next()
                    .context("Missing value after --stop-after-failures.")?;
                let parsed_count = parse_usize_argument(&count, "--stop-after-failures")?;
                if parsed_count == 0 {
                    bail!("--stop-after-failures must be greater than zero.");
                }
                stop_after_failures = Some(parsed_count);
            }
            "--stop-after-worker-errors" => {
                let count = arguments
                    .next()
                    .context("Missing value after --stop-after-worker-errors.")?;
                let parsed_count = parse_usize_argument(&count, "--stop-after-worker-errors")?;
                if parsed_count == 0 {
                    bail!("--stop-after-worker-errors must be greater than zero.");
                }
                stop_after_worker_errors = Some(parsed_count);
            }
            "--tap-press-ms" => {
                let milliseconds = arguments
                    .next()
                    .context("Missing value after --tap-press-ms.")?;
                tap_press_milliseconds = parse_u64_argument(&milliseconds, "--tap-press-ms")?;
            }
            "--tap-release-ms" => {
                let milliseconds = arguments
                    .next()
                    .context("Missing value after --tap-release-ms.")?;
                tap_release_milliseconds = parse_u64_argument(&milliseconds, "--tap-release-ms")?;
            }
            "--json-out" => {
                let path = arguments.next().context("Missing path after --json-out.")?;
                json_output_path = Some(PathBuf::from(path));
            }
            "--help" | "-h" => {
                println!("{}", usage_text());
                std::process::exit(0);
            }
            other => bail!("Unsupported argument: {other}\n{}", usage_text()),
        }
    }

    if scenarios.is_empty() {
        scenarios.push(BootSmokeScenario::Idle);
        scenarios.push(BootSmokeScenario::TapAStart);
    }

    Ok(BootSmokeOptions {
        allow_visual_failures,
        duration,
        final_frame_dump_directory,
        frame_trace_limit,
        gba_count,
        json_output_path,
        poll_interval,
        prepared_execution,
        rom_directory,
        rom_paths,
        sample_count,
        sample_offset,
        sample_seed,
        scenarios,
        stop_after_failures,
        stop_after_worker_errors,
        step_collection,
        tap_press_milliseconds,
        tap_release_milliseconds,
        target_frame_serial,
    })
}

fn boot_smoke_case_run_plan(
    rom_paths: &[PathBuf],
    options: &BootSmokeOptions,
) -> Vec<BootSmokeCaseRunPlan> {
    let mut case_run_plan = Vec::with_capacity(
        rom_paths
            .len()
            .saturating_mul(options.scenarios.len())
            .saturating_mul(options.prepared_execution.lanes().len()),
    );
    for rom_path in rom_paths {
        for &scenario in &options.scenarios {
            for &prepared_execution in options.prepared_execution.lanes() {
                case_run_plan.push(BootSmokeCaseRunPlan {
                    rom_path: rom_path.clone(),
                    scenario,
                    prepared_execution,
                });
            }
        }
    }
    case_run_plan
}

fn run_boot_smoke_case(
    rom_path: &Path,
    scenario: BootSmokeScenario,
    prepared_execution: BootSmokePreparedExecutionLane,
    options: &BootSmokeOptions,
) -> Result<BootSmokeCaseReport> {
    let mut session = match RuntimeGbaLinkedSession::load_repeated_rom_path_with_step_collection_and_prepared_execution_mode(
        rom_path,
        options.gba_count,
        Arc::new(|| {}),
        options.step_collection.gba_machine_step_collection(),
        prepared_execution.runtime_mode(),
    ) {
        Ok(session) => session,
        Err(error) => {
            return Ok(startup_error_boot_smoke_case_report(
                rom_path,
                scenario,
                prepared_execution,
                options.step_collection,
                format!("Failed to start headless GBA session for {}: {}", rom_path.display(), error.message()),
            ));
        }
    };
    let start_instant = Instant::now();
    let mut first_frame_milliseconds = None;
    let mut first_non_blank_frame_milliseconds = None;
    let mut frame_serial_updates_observed = 0u64;
    let mut last_observed_frame_serial = None;
    let mut max_captured_scanline_count = 0u16;
    let mut max_non_black_pixel_count = 0u32;
    let mut final_observed_frame = None;
    let mut final_observed_frame_fingerprint = None;
    let mut frame_observations = Vec::new();
    let mut unique_frame_fingerprints = HashSet::<BootSmokeFrameFingerprint>::new();
    let mut unique_non_blank_frame_fingerprints = HashSet::<BootSmokeFrameFingerprint>::new();
    let mut worker_error_message = None;

    while start_instant.elapsed() < options.duration {
        let elapsed = start_instant.elapsed();
        session.set_pressed_keys_mask_for_all(scenario.pressed_keys_mask(elapsed, options));

        if let Some(next_worker_error_message) = session.take_error_message() {
            worker_error_message = Some(next_worker_error_message);
            break;
        }

        if let Some(frame_stats) = session
            .with_frame_state(|frame_serial, published_frames| {
                let first_frame = published_frames.first()?;
                let visible_frame = first_frame.visible_frame();
                Some((frame_serial, visible_frame.clone(), fingerprint_visible_frame(visible_frame)))
            })
            .flatten()
        {
            let (frame_serial, visible_frame, fingerprint) = frame_stats;
            if last_observed_frame_serial != Some(frame_serial) {
                frame_serial_updates_observed = frame_serial_updates_observed.saturating_add(1);
                last_observed_frame_serial = Some(frame_serial);
                if frame_observations.len() < options.frame_trace_limit {
                    frame_observations.push(BootSmokeFrameObservation::new(elapsed.as_millis() as u64, frame_serial, fingerprint));
                }
            }

            if first_frame_milliseconds.is_none() {
                first_frame_milliseconds = Some(elapsed.as_millis() as u64);
            }

            max_captured_scanline_count = max_captured_scanline_count.max(fingerprint.captured_scanline_count);
            max_non_black_pixel_count = max_non_black_pixel_count.max(fingerprint.non_black_pixel_count);
            final_observed_frame = Some(visible_frame);
            final_observed_frame_fingerprint = Some(fingerprint);
            unique_frame_fingerprints.insert(fingerprint);
            if fingerprint.non_black_pixel_count != 0 {
                unique_non_blank_frame_fingerprints.insert(fingerprint);
                if first_non_blank_frame_milliseconds.is_none() {
                    first_non_blank_frame_milliseconds = Some(elapsed.as_millis() as u64);
                }
            }

            if options
                .target_frame_serial
                .is_some_and(|target_frame_serial| frame_serial >= target_frame_serial)
            {
                break;
            }
        }

        thread::sleep(options.poll_interval);
    }

    session.set_pressed_keys_mask_for_all(0);
    if worker_error_message.is_none() {
        worker_error_message = session.stop_worker_and_take_error_message();
    } else {
        let _ = session.stop_worker_and_take_error_message();
    }

    if let (Some(final_frame_dump_directory), Some(final_observed_frame), Some(final_frame_serial)) =
        (&options.final_frame_dump_directory, final_observed_frame.as_ref(), last_observed_frame_serial)
    {
        let dump_path = boot_smoke_final_frame_dump_path(final_frame_dump_directory, rom_path, scenario, prepared_execution, final_frame_serial);
        write_visible_frame_ppm(&dump_path, final_observed_frame)?;
    }

    let diagnostics_snapshot = session.diagnostics_snapshot();
    let effect_graph_startup_build_phase_stats = Some(BootSmokeEffectGraphBuildPhaseStats::from(
        session.startup_effect_graph_analysis().build_phase_stats(),
    ));
    let runtime_diagnostics = diagnostics_snapshot
        .as_ref()
        .map(|diagnostics_snapshot| BootSmokeRuntimeDiagnostics::from(diagnostics_snapshot.clone()));
    let performance_relevance_kpis = runtime_diagnostics.as_ref().and_then(|runtime_diagnostics| {
        BootSmokePerformanceRelevanceKpis::from_runtime_diagnostics(runtime_diagnostics, options.duration.as_millis() as u64, frame_serial_updates_observed)
    });
    let effect_graph_refinement_projection = diagnostics_snapshot
        .as_ref()
        .and_then(|diagnostics_snapshot| session.publish_effect_graph_refinement_from_diagnostics_snapshot(diagnostics_snapshot))
        .map(BootSmokeEffectGraphRefinementProjection::from);
    let quiet_failure_runtime_diagnostics = runtime_diagnostics
        .as_ref()
        .filter(|runtime_diagnostics| runtime_diagnostics.arm7tdmi_performance_counters_enabled);
    let final_status = classify_boot_smoke_status(
        worker_error_message.is_some(),
        final_observed_frame_fingerprint,
        unique_frame_fingerprints.len(),
        unique_non_blank_frame_fingerprints.len(),
    );
    let quiet_failure_bucket = classify_boot_smoke_quiet_failure_bucket(
        final_status,
        final_observed_frame_fingerprint,
        max_non_black_pixel_count,
        unique_non_blank_frame_fingerprints.len(),
        quiet_failure_runtime_diagnostics,
    );

    Ok(BootSmokeCaseReport {
        duration_milliseconds: options.duration.as_millis() as u64,
        final_status,
        quiet_failure_bucket,
        first_frame_milliseconds,
        first_non_blank_frame_milliseconds,
        final_captured_scanline_count: final_observed_frame_fingerprint.map(|fingerprint| fingerprint.captured_scanline_count),
        final_frame_hash: final_observed_frame_fingerprint.map(|fingerprint| fingerprint.hash),
        final_non_black_pixel_count: final_observed_frame_fingerprint.map(|fingerprint| fingerprint.non_black_pixel_count),
        final_solid_raw_color: final_observed_frame_fingerprint.and_then(|fingerprint| fingerprint.solid_raw_color),
        frame_observations,
        frame_serial_updates_observed,
        gba_count: options.gba_count,
        max_captured_scanline_count,
        max_non_black_pixel_count,
        rom_path: rom_path.display().to_string(),
        scenario,
        prepared_execution,
        step_collection: options.step_collection,
        unique_frame_fingerprint_count: unique_frame_fingerprints.len(),
        unique_non_blank_frame_fingerprint_count: unique_non_blank_frame_fingerprints.len(),
        startup_phase_stats: Some(BootSmokeStartupPhaseStats::from(session.startup_phase_stats())),
        effect_graph_startup_build_phase_stats,
        effect_graph_refinement_projection,
        performance_relevance_kpis,
        runtime_diagnostics,
        startup_error_message: None,
        worker_error_message,
    })
}

fn startup_error_boot_smoke_case_report(
    rom_path: &Path,
    scenario: BootSmokeScenario,
    prepared_execution: BootSmokePreparedExecutionLane,
    step_collection: BootSmokeStepCollection,
    startup_error_message: String,
) -> BootSmokeCaseReport {
    BootSmokeCaseReport {
        duration_milliseconds: 0,
        final_status: BootSmokeStatus::StartupError,
        quiet_failure_bucket: None,
        first_frame_milliseconds: None,
        first_non_blank_frame_milliseconds: None,
        final_captured_scanline_count: None,
        final_frame_hash: None,
        final_non_black_pixel_count: None,
        final_solid_raw_color: None,
        frame_observations: Vec::new(),
        frame_serial_updates_observed: 0,
        gba_count: 0,
        max_captured_scanline_count: 0,
        max_non_black_pixel_count: 0,
        rom_path: rom_path.display().to_string(),
        scenario,
        prepared_execution,
        step_collection,
        unique_frame_fingerprint_count: 0,
        unique_non_blank_frame_fingerprint_count: 0,
        startup_phase_stats: None,
        effect_graph_startup_build_phase_stats: None,
        effect_graph_refinement_projection: None,
        performance_relevance_kpis: None,
        runtime_diagnostics: None,
        startup_error_message: Some(startup_error_message),
        worker_error_message: None,
    }
}

fn classify_boot_smoke_status(
    worker_error_observed: bool,
    final_observed_frame_fingerprint: Option<BootSmokeFrameFingerprint>,
    unique_frame_fingerprint_count: usize,
    unique_non_blank_frame_fingerprint_count: usize,
) -> BootSmokeStatus {
    if worker_error_observed {
        return BootSmokeStatus::WorkerError;
    }
    let Some(final_observed_frame_fingerprint) = final_observed_frame_fingerprint else {
        return BootSmokeStatus::NoFrameObserved;
    };
    if unique_non_blank_frame_fingerprint_count == 0 {
        return BootSmokeStatus::OnlyBlankFramesObserved;
    }
    if final_observed_frame_fingerprint.non_black_pixel_count == 0 {
        return BootSmokeStatus::EndedOnBlankFrame;
    }
    if final_observed_frame_fingerprint.solid_raw_color == Some(GBA_RAW_WHITE_COLOR) {
        return BootSmokeStatus::EndedOnSolidWhiteFrame;
    }
    if unique_frame_fingerprint_count == 0 || unique_non_blank_frame_fingerprint_count == 1 {
        return BootSmokeStatus::StaticVisibleFrame;
    }

    BootSmokeStatus::VisibleProgress
}

fn classify_boot_smoke_quiet_failure_bucket(
    final_status: BootSmokeStatus,
    final_observed_frame_fingerprint: Option<BootSmokeFrameFingerprint>,
    max_non_black_pixel_count: u32,
    unique_non_blank_frame_fingerprint_count: usize,
    runtime_diagnostics: Option<&BootSmokeRuntimeDiagnostics>,
) -> Option<String> {
    if final_status.is_success() || matches!(final_status, BootSmokeStatus::StartupError | BootSmokeStatus::WorkerError) {
        return None;
    }

    let ended_quiet_after_visible_progress =
        matches!(final_status, BootSmokeStatus::EndedOnBlankFrame | BootSmokeStatus::EndedOnSolidWhiteFrame) && unique_non_blank_frame_fingerprint_count > 1;

    let Some(runtime_diagnostics) = runtime_diagnostics else {
        if ended_quiet_after_visible_progress {
            return Some("ended-quiet-after-visible-progress".to_string());
        }
        return Some("quiet-no-runtime-diagnostics".to_string());
    };

    if runtime_diagnostics.eeprom_busy == Some(true) {
        return Some("eeprom-busy-poll".to_string());
    }

    if runtime_diagnostics
        .eeprom_command
        .as_deref()
        .is_some_and(|command| command != "None")
    {
        return Some("eeprom-command-active".to_string());
    }

    if runtime_diagnostics.forced_blank == Some(true) {
        return Some("display-forced-blank".to_string());
    }

    if runtime_diagnostics.low_power_state.is_some() {
        let enabled_pending_interrupt = runtime_diagnostics.enabled_pending_interrupt.unwrap_or(0);
        if enabled_pending_interrupt == 0 {
            return Some("low-power-waiting-for-interrupt".to_string());
        }
        if runtime_diagnostics
            .pending_no_bios_intr_wait_interrupt_mask
            .is_some()
        {
            return Some("no-bios-intr-wait-pending-interrupt".to_string());
        }
        if runtime_diagnostics.master_interrupt_enable == Some(0) || runtime_diagnostics.irq_disabled == Some(true) {
            return Some("low-power-pending-interrupt-masked".to_string());
        }
        return Some("low-power-pending-interrupt-unserviced".to_string());
    }

    if runtime_diagnostics.executed_arm7tdmi_instruction_count == 0 {
        return Some("cpu-no-instruction-progress".to_string());
    }

    if runtime_diagnostics.enabled_pending_interrupt.unwrap_or(0) != 0
        && (runtime_diagnostics.master_interrupt_enable == Some(0) || runtime_diagnostics.irq_disabled == Some(true))
    {
        return Some("pending-interrupt-masked".to_string());
    }

    if runtime_diagnostics.unique_sampled_instruction_address_count <= 4 && runtime_diagnostics.max_repeated_instruction_address_streak >= 64 {
        return Some("cpu-tight-pc-loop".to_string());
    }

    if max_non_black_pixel_count == 0 && runtime_diagnostics.enabled_background_mask == Some(0) && runtime_diagnostics.objects_enabled == Some(false) {
        return Some("display-no-visible-layers-enabled".to_string());
    }

    if final_observed_frame_fingerprint.is_none() && runtime_diagnostics.completed_frame_handoff_count == 0 {
        return Some("ppu-no-frame-handoff".to_string());
    }

    if runtime_diagnostics.vblank_entry_count == 0 {
        return Some("ppu-no-vblank-observed".to_string());
    }

    if final_observed_frame_fingerprint.is_some_and(|fingerprint| fingerprint.non_black_pixel_count == 0) && runtime_diagnostics.backdrop_color == Some(0) {
        return Some("display-rendered-black-backdrop".to_string());
    }

    if ended_quiet_after_visible_progress {
        return Some("ended-quiet-after-visible-progress".to_string());
    }

    Some("quiet-unknown".to_string())
}

fn print_prepared_execution_compare_summary(case_reports: &[BootSmokeCaseReport]) {
    for line in prepared_execution_compare_summary_lines(case_reports) {
        println!("{line}");
    }
}

fn prepared_execution_compare_summary_lines(case_reports: &[BootSmokeCaseReport]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut prepared_report = None;
    for case_report in case_reports {
        if case_report.prepared_execution.is_prepared_lane() {
            prepared_report = Some(case_report);
            continue;
        }
        if case_report.prepared_execution == BootSmokePreparedExecutionLane::Disabled {
            let Some(prepared_case_report) = prepared_report.take() else {
                continue;
            };
            if prepared_case_report.rom_path != case_report.rom_path || prepared_case_report.scenario != case_report.scenario {
                continue;
            }
            lines.push(prepared_execution_compare_summary_line(prepared_case_report, case_report));
        }
    }
    lines
}

fn prepared_execution_compare_summary_line(
    prepared_report: &BootSmokeCaseReport,
    disabled_report: &BootSmokeCaseReport,
) -> String {
    format!(
        "[PreparedCompare] {} [{}] status_match={} hash_match={} prepared_status={:?} disabled_status={:?} prepared_first_nonblank_ms={} disabled_first_nonblank_ms={} prepared_final_hash={} disabled_final_hash={}",
        prepared_report.rom_path,
        scenario_label(prepared_report.scenario),
        prepared_report.final_status == disabled_report.final_status,
        prepared_report.final_frame_hash == disabled_report.final_frame_hash,
        prepared_report.final_status,
        disabled_report.final_status,
        format_optional_u64_decimal(prepared_report.first_non_blank_frame_milliseconds),
        format_optional_u64_decimal(disabled_report.first_non_blank_frame_milliseconds),
        format_optional_u64_hex(prepared_report.final_frame_hash),
        format_optional_u64_hex(disabled_report.final_frame_hash),
    )
}

fn discover_gba_roms(rom_directory: &Path) -> Result<Vec<PathBuf>> {
    let mut discovered_rom_paths = Vec::new();
    let mut pending_directories = vec![rom_directory.to_path_buf()];

    while let Some(directory_path) = pending_directories.pop() {
        let directory_entries = fs::read_dir(&directory_path).with_context(|| format!("Failed to read ROM directory {}", directory_path.display()))?;
        for directory_entry in directory_entries {
            let directory_entry = directory_entry.with_context(|| format!("Failed to read an entry under {}", directory_path.display()))?;
            let entry_path = directory_entry.path();
            let file_type = directory_entry
                .file_type()
                .with_context(|| format!("Failed to read file type for {}", entry_path.display()))?;
            if file_type.is_dir() {
                pending_directories.push(entry_path);
                continue;
            }

            if file_type.is_file() && entry_path.extension() == Some(OsStr::new("gba")) {
                discovered_rom_paths.push(entry_path);
            }
        }
    }

    Ok(discovered_rom_paths)
}

fn apply_boot_smoke_rom_sampling(
    rom_paths: &mut Vec<PathBuf>,
    sample_count: Option<usize>,
    sample_offset: usize,
    sample_seed: u64,
) {
    if sample_count.is_none() && sample_offset == 0 {
        return;
    }

    shuffle_rom_paths(rom_paths, sample_seed);
    if sample_offset >= rom_paths.len() {
        rom_paths.clear();
        return;
    }

    let sample_end = sample_count
        .and_then(|count| sample_offset.checked_add(count))
        .unwrap_or(rom_paths.len())
        .min(rom_paths.len());
    rom_paths.drain(sample_end..);
    rom_paths.drain(..sample_offset);
}

fn shuffle_rom_paths(
    rom_paths: &mut [PathBuf],
    sample_seed: u64,
) {
    let mut random_state = sample_seed;
    let mut remaining_path_count = rom_paths.len();
    while remaining_path_count > 1 {
        let random_value = next_sample_random_value(&mut random_state);
        let swap_with_index = (random_value as usize) % remaining_path_count;
        rom_paths.swap(remaining_path_count - 1, swap_with_index);
        remaining_path_count -= 1;
    }
}

fn next_sample_random_value(random_state: &mut u64) -> u64 {
    *random_state = random_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut mixed_value = *random_state;
    mixed_value = (mixed_value ^ (mixed_value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed_value = (mixed_value ^ (mixed_value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed_value ^ (mixed_value >> 31)
}

fn write_json_report(
    output_path: &Path,
    batch_report: &BootSmokeBatchReport,
) -> Result<()> {
    let serialized_report = serde_json::to_string_pretty(batch_report).context("Failed to serialize boot smoke report to JSON.")?;
    let parent_directory = output_path
        .parent()
        .filter(|parent_directory| !parent_directory.as_os_str().is_empty())
        .map(Path::to_path_buf);
    if let Some(parent_directory) = parent_directory {
        fs::create_dir_all(&parent_directory).with_context(|| format!("Failed to create JSON report directory {}", parent_directory.display()))?;
    }

    let mut output_file = fs::File::create(output_path).with_context(|| format!("Failed to create JSON report file {}", output_path.display()))?;
    output_file
        .write_all(serialized_report.as_bytes())
        .with_context(|| format!("Failed to write JSON report file {}", output_path.display()))?;
    println!("Wrote boot smoke report to {}", output_path.display());
    Ok(())
}

fn print_case_report(case_report: &BootSmokeCaseReport) {
    println!(
        "[{:?}] {} [{}] prepared={} collection={} frames={} unique={} nonblank_unique={} first_frame_ms={} first_nonblank_ms={} final_scanlines={} final_hash={} final_nonblack_pixels={} final_solid_color={} max_scanlines={} max_nonblack_pixels={} quiet_bucket={}",
        case_report.final_status,
        case_report.rom_path,
        scenario_label(case_report.scenario),
        prepared_execution_label(case_report.prepared_execution),
        step_collection_label(case_report.step_collection),
        case_report.frame_serial_updates_observed,
        case_report.unique_frame_fingerprint_count,
        case_report.unique_non_blank_frame_fingerprint_count,
        case_report
            .first_frame_milliseconds
            .map(|milliseconds| milliseconds.to_string())
            .unwrap_or_else(|| "-".to_string()),
        case_report
            .first_non_blank_frame_milliseconds
            .map(|milliseconds| milliseconds.to_string())
            .unwrap_or_else(|| "-".to_string()),
        case_report
            .final_captured_scanline_count
            .map(|scanline_count| scanline_count.to_string())
            .unwrap_or_else(|| "-".to_string()),
        format_optional_u64_hex(case_report.final_frame_hash),
        case_report
            .final_non_black_pixel_count
            .map(|pixel_count| pixel_count.to_string())
            .unwrap_or_else(|| "-".to_string()),
        format_optional_raw_color(case_report.final_solid_raw_color),
        case_report.max_captured_scanline_count,
        case_report.max_non_black_pixel_count,
        case_report.quiet_failure_bucket.as_deref().unwrap_or("-"),
    );

    if let Some(startup_phase_stats) = &case_report.startup_phase_stats {
        println!("{}", format_runtime_startup_phase_timing(startup_phase_stats));
    }

    if let Some(runtime_diagnostics) = &case_report.runtime_diagnostics {
        if !runtime_diagnostics.arm7tdmi_performance_counters_enabled {
            println!("  perf: public diagnostics disabled for this step collection");
            println!(
                "  perf: effect_graph startup_summary={}/{} misses={} baseline_hits={} refined_hits={} exec_candidates={} refined_exec_candidates={} current_hit={} hit_pcs=[{}] miss_pcs=[{}]",
                runtime_diagnostics.effect_graph_startup_summary_hit_count,
                runtime_diagnostics.effect_graph_startup_summary_probe_count,
                runtime_diagnostics.effect_graph_startup_summary_miss_count,
                runtime_diagnostics.effect_graph_startup_summary_baseline_hit_count,
                runtime_diagnostics.effect_graph_startup_summary_refined_hit_count,
                runtime_diagnostics.effect_graph_startup_summary_executable_candidate_hit_count,
                runtime_diagnostics.effect_graph_startup_summary_refined_executable_candidate_hit_count,
                format_optional_bool(runtime_diagnostics.current_effect_graph_startup_summary_hit),
                top_named_counter_summary(&runtime_diagnostics.effect_graph_startup_summary_hit_samples, 6),
                top_named_counter_summary(&runtime_diagnostics.effect_graph_startup_summary_miss_samples, 6),
            );
            println!(
                "  perf: effect_graph hot_summary_shapes=[{}]",
                top_effect_graph_summary_shape_summary(&runtime_diagnostics.effect_graph_startup_summary_hot_shapes, 6),
            );
            if let Some(projection) = &case_report.effect_graph_refinement_projection {
                println!(
                    "  perf: effect_graph refined_projection seeds={} seeded_samples={} ignored_samples={} projected_hits={}/{} projected_misses={}",
                    projection.unique_seed_address_count,
                    projection.seeded_sample_count,
                    projection.ignored_sample_count,
                    projection.projected_hit_sample_count,
                    projection.projected_sample_count,
                    projection.projected_miss_sample_count,
                );
            }
            println!(
                "  perf: effect_graph refinement_publication spawned={} completed={} skipped={} no_seed_windows={} insufficient_seed_windows={} pending={} published={} generations={}/{} seeds={} seeded_samples={} ignored_samples={} build_ns={} prewarm={}/{} memory_tail_prewarm={}/{} memory_tail_direct_safe={}/{}/max{} memory_tail_direct_safe_instructions={} prewarm_instructions={}",
                runtime_diagnostics.effect_graph_refinement_publication_spawn_count,
                runtime_diagnostics.effect_graph_refinement_publication_complete_count,
                runtime_diagnostics.effect_graph_refinement_publication_skip_count,
                runtime_diagnostics.effect_graph_refinement_publication_no_seed_window_count,
                runtime_diagnostics.effect_graph_refinement_publication_insufficient_seed_window_count,
                runtime_diagnostics.effect_graph_refinement_publication_pending,
                runtime_diagnostics.effect_graph_refinement_publication_published,
                runtime_diagnostics.effect_graph_refinement_publication_generation_count,
                runtime_diagnostics.effect_graph_refinement_publication_generation_limit,
                runtime_diagnostics.effect_graph_refinement_publication_seed_address_count,
                runtime_diagnostics.effect_graph_refinement_publication_seeded_sample_count,
                runtime_diagnostics.effect_graph_refinement_publication_ignored_sample_count,
                runtime_diagnostics.effect_graph_refinement_publication_build_elapsed_nanoseconds,
                runtime_diagnostics.effect_graph_refinement_publication_prewarm_success_count,
                runtime_diagnostics.effect_graph_refinement_publication_prewarm_candidate_count,
                runtime_diagnostics.effect_graph_refinement_publication_prewarm_memory_tail_success_count,
                runtime_diagnostics.effect_graph_refinement_publication_prewarm_memory_tail_candidate_count,
                runtime_diagnostics.effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_success_count,
                runtime_diagnostics.effect_graph_refinement_publication_prewarm_memory_tail_success_count,
                runtime_diagnostics.effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_max_instruction_count,
                runtime_diagnostics.effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_instruction_count,
                runtime_diagnostics.effect_graph_refinement_publication_prewarm_candidate_instruction_count,
            );
            return;
        }

        if let Some(kpis) = &case_report.performance_relevance_kpis {
            println!("  perf_relevance:");
            println!("    verdict: {}", kpis.verdict);
            println!("    why: {}", kpis.why);
            println!(
                "    prepared_payload: {}B/s, {}B/frame, {}runs/frame, avg={}B/run",
                kpis.prepared_payload_bytes_per_second,
                kpis.prepared_payload_bytes_per_frame,
                kpis.prepared_payload_runs_per_frame,
                kpis.prepared_average_payload_bytes_per_run,
            );
            println!(
                "    relevance_ratios: prepared_instr_share={}, payload_runs_vs_old_path_instr={}, payload_bytes_per_1000_old_path_instr={}, old_path_instr_per_payload_byte={}",
                kpis.prepared_instruction_share_of_measured_cpu_fast_paths,
                kpis.prepared_payload_runs_share_of_old_path_instruction_volume,
                kpis.prepared_payload_bytes_per_1000_old_path_instructions,
                kpis.old_path_instructions_per_prepared_payload_byte,
            );
            println!(
                "    old_path: {}instr/frame total, {}register_only/frame, {}direct_safe/frame, {}residual_generic/frame",
                kpis.old_path_instructions_per_frame,
                kpis.register_only_instructions_per_frame,
                kpis.direct_safe_instructions_per_frame,
                kpis.residual_generic_instructions_per_frame,
            );
            println!(
                "    runtime_tax: {}quiet_queries/frame, {}exact_runtime_boundaries/frame",
                kpis.runtime_quiet_queries_per_frame, kpis.exact_runtime_boundaries_per_frame,
            );
            println!("    copy_paste_begin");
            println!("PERF_RELEVANCE verdict={}", kpis.verdict);
            println!("PERF_RELEVANCE why={}", kpis.why);
            println!(
                "PERF_RELEVANCE prepared_payload bytes_per_second={} bytes_per_frame={} runs_per_frame={} average_bytes_per_run={}",
                kpis.prepared_payload_bytes_per_second,
                kpis.prepared_payload_bytes_per_frame,
                kpis.prepared_payload_runs_per_frame,
                kpis.prepared_average_payload_bytes_per_run,
            );
            println!(
                "PERF_RELEVANCE ratios prepared_instruction_share={} payload_runs_vs_old_path_instruction_volume={} payload_bytes_per_1000_old_path_instructions={} old_path_instructions_per_prepared_payload_byte={}",
                kpis.prepared_instruction_share_of_measured_cpu_fast_paths,
                kpis.prepared_payload_runs_share_of_old_path_instruction_volume,
                kpis.prepared_payload_bytes_per_1000_old_path_instructions,
                kpis.old_path_instructions_per_prepared_payload_byte,
            );
            println!(
                "PERF_RELEVANCE old_path instructions_per_frame={} register_only_per_frame={} direct_safe_per_frame={} residual_generic_per_frame={}",
                kpis.old_path_instructions_per_frame,
                kpis.register_only_instructions_per_frame,
                kpis.direct_safe_instructions_per_frame,
                kpis.residual_generic_instructions_per_frame,
            );
            println!(
                "PERF_RELEVANCE runtime_tax quiet_queries_per_frame={} exact_runtime_boundaries_per_frame={}",
                kpis.runtime_quiet_queries_per_frame, kpis.exact_runtime_boundaries_per_frame,
            );
            println!("    copy_paste_end");
            println!(
                "    copy_paste: verdict={} why=\"{}\" prepared_payload={}B/s,{}B/frame prepared_instr_share={} old_path_instr_per_payload_byte={} old_path_instr_frame={} runtime_tax_frame=quiet:{},exact:{}",
                kpis.verdict,
                kpis.why,
                kpis.prepared_payload_bytes_per_second,
                kpis.prepared_payload_bytes_per_frame,
                kpis.prepared_instruction_share_of_measured_cpu_fast_paths,
                kpis.old_path_instructions_per_prepared_payload_byte,
                kpis.old_path_instructions_per_frame,
                kpis.runtime_quiet_queries_per_frame,
                kpis.exact_runtime_boundaries_per_frame,
            );
        }

        let prepared_one_to_one_run_count = named_counter_count(
            &runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_instruction_bucket_counts,
            "1",
        );
        let prepared_saved_dispatches = runtime_diagnostics
            .arm7tdmi_prepared_effect_block_entry_execution_instruction_count
            .saturating_sub(runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_count);
        let prepared_plus_generic_instruction_count = runtime_diagnostics
            .arm7tdmi_prepared_effect_block_entry_execution_instruction_count
            .saturating_add(runtime_diagnostics.arm7tdmi_generic_cached_dispatch_instruction_count);
        println!(
            "  perf: headline prepared_payload_bytes={} prepared_payload_runs={} prepared_payload_max_bytes={} payload_breakdown=table_init:{}/{},fill:{}/{},copy:{}/{},block:{}/{} dispatch_avoided={} residual_scalar_dispatch={} avoided_vs_residual={} prepared_dispatch_reduction={} prepared_vs_generic_instr={} direct_safe_instr={} bulk_executor_bytes={} prepared_fallback_rate={}",
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_execution_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_max_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_table_init_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_table_init_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_fill_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_fill_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_copy_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_copy_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_block_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_block_transfer_count,
            prepared_saved_dispatches,
            runtime_diagnostics.arm7tdmi_generic_cached_dispatch_instruction_count,
            format_decimal_ratio(
                prepared_saved_dispatches,
                runtime_diagnostics.arm7tdmi_generic_cached_dispatch_instruction_count
            ),
            format_percentage(
                prepared_saved_dispatches,
                runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_instruction_count,
            ),
            format_percentage(
                runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_instruction_count,
                prepared_plus_generic_instruction_count,
            ),
            runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count,
            format_percentage(
                runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_count,
                runtime_diagnostics
                    .arm7tdmi_prepared_effect_block_entry_execution_count
                    .saturating_add(runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_count),
            ),
        );
        println!(
            "  perf: effect_block_kpis payload_bytes={} payload_runs={} payload_max_bytes={} table_init={}/{} fill={}/{} copy={}/{} block={}/{} prepared_instr={} prepared_runs={} prepared_runtime_batches={}/{}/max{} useful_runs={}/{} one_to_one_runs={} run_lengths=[{}] class_runs=[{}] class_instr=[{}]",
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_execution_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_max_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_table_init_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_table_init_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_fill_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_fill_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_copy_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_copy_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_block_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_block_transfer_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_instruction_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_count,
            runtime_diagnostics.arm7tdmi_prepared_static_runtime_batch_cycle_count,
            runtime_diagnostics.arm7tdmi_prepared_static_runtime_batch_flush_count,
            runtime_diagnostics.arm7tdmi_prepared_static_runtime_batch_max_cycle_count,
            runtime_diagnostics
                .arm7tdmi_prepared_effect_block_entry_execution_count
                .saturating_sub(prepared_one_to_one_run_count),
            runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_count,
            prepared_one_to_one_run_count,
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_instruction_bucket_counts, 6,),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_class_counts, 8,),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_class_instruction_counts, 8,),
        );
        println!(
            "  perf: prepared_static_execution_block_spans runs={} instr={}/max{} blocks={}/max{} avg_instr_per_span={} avg_blocks_per_span={}",
            runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_run_count,
            runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_instruction_count,
            runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_max_instruction_count,
            runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_block_count,
            runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_max_block_count,
            format_decimal_ratio(
                runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_instruction_count,
                runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_run_count,
            ),
            format_decimal_ratio(
                runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_block_count,
                runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_run_count,
            ),
        );
        println!(
            "  perf: direct_safe_block_transfers direct_safe_pcs=[{}] arm_instr={} arm_bytes={} thumb_instr={} thumb_bytes={} thumb_share_of_direct_safe={}",
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_pc_counts, 8),
            runtime_diagnostics.arm7tdmi_direct_safe_arm_block_transfer_instruction_count,
            runtime_diagnostics.arm7tdmi_direct_safe_arm_block_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_direct_safe_thumb_block_transfer_instruction_count,
            runtime_diagnostics.arm7tdmi_direct_safe_thumb_block_transfer_byte_count,
            format_percentage(
                runtime_diagnostics.arm7tdmi_direct_safe_thumb_block_transfer_instruction_count,
                runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_instruction_count,
            ),
        );
        println!(
            "  perf: runtime exact={} failed_eventless={} hw_chunks={} eventless={} reasons=[{}] spans=[{}] stepper serial_batches={} serial_single_machine_batches={} serial_tiny_window_batches={} parallel_batches={} serial_machines={} parallel_machines={} worker_dispatches={} timing_ns=serial:{},parallel_batch:{},dispatch:{},coordinator:{},wait:{},workers:{},fastest_machine:{},slowest_machine:{},imbalance:{}",
            runtime_diagnostics.runtime_boundary_exact_cycle_count,
            runtime_diagnostics.runtime_boundary_failed_eventless_advance_count,
            runtime_diagnostics.runtime_boundary_hardware_chunk_count,
            runtime_diagnostics.runtime_boundary_eventless_advance_count,
            top_named_counter_summary(&runtime_diagnostics.runtime_boundary_reason_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.runtime_boundary_span_bucket_counts, 4),
            runtime_diagnostics.linked_stepper_serial_step_batch_count,
            runtime_diagnostics.linked_stepper_serial_single_machine_step_batch_count,
            runtime_diagnostics.linked_stepper_serial_tiny_window_step_batch_count,
            runtime_diagnostics.linked_stepper_parallel_step_batch_count,
            runtime_diagnostics.linked_stepper_serial_machine_step_count,
            runtime_diagnostics.linked_stepper_parallel_machine_step_count,
            runtime_diagnostics.linked_stepper_parallel_worker_dispatch_count,
            runtime_diagnostics.linked_stepper_serial_step_elapsed_nanoseconds,
            runtime_diagnostics.linked_stepper_parallel_batch_elapsed_nanoseconds,
            runtime_diagnostics.linked_stepper_parallel_command_dispatch_elapsed_nanoseconds,
            runtime_diagnostics.linked_stepper_parallel_coordinator_step_elapsed_nanoseconds,
            runtime_diagnostics.linked_stepper_parallel_result_wait_elapsed_nanoseconds,
            runtime_diagnostics.linked_stepper_parallel_worker_step_elapsed_nanoseconds,
            runtime_diagnostics.linked_stepper_parallel_fastest_machine_step_elapsed_nanoseconds,
            runtime_diagnostics.linked_stepper_parallel_slowest_machine_step_elapsed_nanoseconds,
            runtime_diagnostics.linked_stepper_parallel_machine_step_imbalance_elapsed_nanoseconds,
        );
        println!(
            "  perf: effect_graph startup_summary={}/{} misses={} arm_hits={} thumb_hits={} baseline_hits={} refined_hits={} exec_candidates={} refined_exec_candidates={} exec_candidate_instructions={} executable_lowerings=[{}] executable_lowering_instructions=[{}] startup_prewarm={}/{} memory_tail_prewarm={}/{} memory_tail_direct_safe={}/{}/max{} memory_tail_direct_safe_instructions={} startup_prewarm_instructions={} current_hit={} hit_pcs=[{}] miss_pcs=[{}]",
            runtime_diagnostics.effect_graph_startup_summary_hit_count,
            runtime_diagnostics.effect_graph_startup_summary_probe_count,
            runtime_diagnostics.effect_graph_startup_summary_miss_count,
            runtime_diagnostics.effect_graph_startup_summary_arm_hit_count,
            runtime_diagnostics.effect_graph_startup_summary_thumb_hit_count,
            runtime_diagnostics.effect_graph_startup_summary_baseline_hit_count,
            runtime_diagnostics.effect_graph_startup_summary_refined_hit_count,
            runtime_diagnostics.effect_graph_startup_summary_executable_candidate_hit_count,
            runtime_diagnostics.effect_graph_startup_summary_refined_executable_candidate_hit_count,
            runtime_diagnostics.effect_graph_startup_summary_executable_candidate_instruction_count,
            top_named_counter_summary(&runtime_diagnostics.effect_graph_startup_summary_executable_lowering_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.effect_graph_startup_summary_executable_lowering_instruction_counts, 4),
            runtime_diagnostics.effect_graph_startup_prewarm_success_count,
            runtime_diagnostics.effect_graph_startup_prewarm_candidate_count,
            runtime_diagnostics.effect_graph_startup_prewarm_memory_tail_success_count,
            runtime_diagnostics.effect_graph_startup_prewarm_memory_tail_candidate_count,
            runtime_diagnostics.effect_graph_startup_prewarm_memory_tail_direct_safe_success_count,
            runtime_diagnostics.effect_graph_startup_prewarm_memory_tail_success_count,
            runtime_diagnostics.effect_graph_startup_prewarm_memory_tail_direct_safe_max_instruction_count,
            runtime_diagnostics.effect_graph_startup_prewarm_memory_tail_direct_safe_instruction_count,
            runtime_diagnostics.effect_graph_startup_prewarm_candidate_instruction_count,
            format_optional_bool(runtime_diagnostics.current_effect_graph_startup_summary_hit),
            top_named_counter_summary(&runtime_diagnostics.effect_graph_startup_summary_hit_samples, 6),
            top_named_counter_summary(&runtime_diagnostics.effect_graph_startup_summary_miss_samples, 6),
        );
        if let Some(build_stats) = &case_report.effect_graph_startup_build_phase_stats {
            println!("{}", format_effect_graph_startup_build_phase_timing(build_stats));
        }
        println!("{}", format_effect_graph_startup_prepared_package_stats(runtime_diagnostics));
        println!("{}", format_effect_graph_startup_static_import_timing(runtime_diagnostics));
        println!(
            "  perf: effect_graph hot_summary_shapes=[{}]",
            top_effect_graph_summary_shape_summary(&runtime_diagnostics.effect_graph_startup_summary_hot_shapes, 6),
        );
        if let Some(projection) = &case_report.effect_graph_refinement_projection {
            println!(
                "  perf: effect_graph refined_projection seeds={} seeded_samples={} ignored_samples={} projected_hits={}/{} projected_misses={}",
                projection.unique_seed_address_count,
                projection.seeded_sample_count,
                projection.ignored_sample_count,
                projection.projected_hit_sample_count,
                projection.projected_sample_count,
                projection.projected_miss_sample_count,
            );
        }
        println!(
            "  perf: effect_graph refinement_publication spawned={} completed={} skipped={} no_seed_windows={} insufficient_seed_windows={} pending={} published={} generations={}/{} seeds={} seeded_samples={} ignored_samples={} build_ns={} prewarm={}/{} memory_tail_prewarm={}/{} memory_tail_direct_safe={}/{}/max{} memory_tail_direct_safe_instructions={} prewarm_instructions={}",
            runtime_diagnostics.effect_graph_refinement_publication_spawn_count,
            runtime_diagnostics.effect_graph_refinement_publication_complete_count,
            runtime_diagnostics.effect_graph_refinement_publication_skip_count,
            runtime_diagnostics.effect_graph_refinement_publication_no_seed_window_count,
            runtime_diagnostics.effect_graph_refinement_publication_insufficient_seed_window_count,
            runtime_diagnostics.effect_graph_refinement_publication_pending,
            runtime_diagnostics.effect_graph_refinement_publication_published,
            runtime_diagnostics.effect_graph_refinement_publication_generation_count,
            runtime_diagnostics.effect_graph_refinement_publication_generation_limit,
            runtime_diagnostics.effect_graph_refinement_publication_seed_address_count,
            runtime_diagnostics.effect_graph_refinement_publication_seeded_sample_count,
            runtime_diagnostics.effect_graph_refinement_publication_ignored_sample_count,
            runtime_diagnostics.effect_graph_refinement_publication_build_elapsed_nanoseconds,
            runtime_diagnostics.effect_graph_refinement_publication_prewarm_success_count,
            runtime_diagnostics.effect_graph_refinement_publication_prewarm_candidate_count,
            runtime_diagnostics.effect_graph_refinement_publication_prewarm_memory_tail_success_count,
            runtime_diagnostics.effect_graph_refinement_publication_prewarm_memory_tail_candidate_count,
            runtime_diagnostics.effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_success_count,
            runtime_diagnostics.effect_graph_refinement_publication_prewarm_memory_tail_success_count,
            runtime_diagnostics.effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_max_instruction_count,
            runtime_diagnostics.effect_graph_refinement_publication_prewarm_memory_tail_direct_safe_instruction_count,
            runtime_diagnostics.effect_graph_refinement_publication_prewarm_candidate_instruction_count,
        );
        println!("{}", format_effect_graph_refinement_static_import_timing(runtime_diagnostics));
        println!(
            "  perf: arm7tdmi_counters={} prepared_entries=lookups:{},hits:{},activation_misses:{} activation_miss_reasons=[{}] activation_miss_pcs=[{}] prepared_exec={}/{}/max{} prepared_payload={}/{}/max{} table_init={}/{} fill={}/{} copy={}/{} block={}/{} vector_lanes={}/{}/{} bytes:{}/max{} prepared_fallbacks={} prepared_fallback_reasons=[{}] prepared_fallback_classes=[{}] prepared_fallback_pcs=[{}] generic={} generic_handlers=[{}] thumb_load_store_shapes=[{}] thumb_block_shapes=[{}] active_tail_generic={} runtime_safe_generic={} runtime_safe_stitches={} (register_run={}, instruction={}, direct_safe_instruction={}, generic_instruction={}) direct_safe_run_candidates={}/{}/max{} bulk_plan_probes={}/{} fill:{} copy:{} bytes:{}/max{} guards=pass:{},fail:{} guard_fails=[{}] exec_candidates={}/{}/max{} exec_prepared_fill={} exec_prepared_copy={} exec_fallbacks={} preproved_runtime_safe_cursors={}/{}/max{} preproved_runtime_safe_runs={}/{}/max{} preproved_direct_safe_cursors={}/{}/max{} proof_miss={} preproved_direct_safe_candidates={}/{}/max{} direct_safe_span_runs={}/{}/max{} preproved_direct_safe_span_runs={}/{}/max{} stops=[{}] register_only={} register_only_runs={}/{} register_only_miss_handlers=[{}] register_only_tls_miss_shapes=[{}] register_only_tbdt_miss_shapes=[{}] direct_safe={} standard_preproved_tail={}/{}/max{} direct_safe_missing_handlers=[{}] direct_safe_tls_missing_shapes=[{}] direct_safe_tls_shape_reasons=[{}] direct_safe_tls_shape_regions=[{}] direct_safe_tls_io=[{}] direct_safe_tbdt_missing_shapes=[{}] direct_safe_tbdt_shape_reasons=[{}] direct_safe_tbdt_shape_regions=[{}] direct_safe_miss_reasons=[{}] direct_safe_miss_regions=[{}] direct_safe_miss_io=[{}] direct_safe_miss_io_offsets=[{}] direct_safe_miss_io_offsets_load=[{}] direct_safe_miss_io_offsets_store=[{}] direct_safe_store_fences=[{}] direct_safe_miss_widths=[{}] quiet_queries={} proven_flushes={}/{} generic_runtime={} generic_sources=no_proof:{},rejected_proof:{},post_dma:{},audio_unsafe:{} post_dma_proof=with:{},without:{} post_dma_dma_effective=[{}] post_dma_dma_aligned=[{}] post_dma_dma_alignment=[{}] post_dma_dma_pending=[{}] post_dma_dma_control=[{}] no_proof_handlers=[{}] no_proof_tls_shapes=[{}] no_proof_tls_shape_regions=[{}] no_proof_tls_io=[{}] no_proof_dma_effective=[{}] no_proof_dma_aligned=[{}] no_proof_dma_alignment=[{}] no_proof_dma_pending=[{}] no_proof_dma_control=[{}] rejected_proof_handlers=[{}] rejected_proof_reasons=[{}] rejected_proof_sources=[{}] exact_runtime={} scheduler_only={} live_reconcile={} live_sources=[{}] decode_cache={}/{} rom_decode_cache={}/{} shared_rom_decode_pages=hit:{},publish:{} block_cache={}/{} rom_block_cache={}/{} block_compile={}/{}/{} rom_block_compile={}/{}/{} tail_cursor={}/{} fallbacks=[{}]",
            runtime_diagnostics.arm7tdmi_performance_counters_enabled,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_lookup_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_hit_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_activation_miss_count,
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_activation_miss_reason_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_activation_miss_reason_pc_counts, 12),
            runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_instruction_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_max_instruction_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_execution_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_max_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_table_init_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_table_init_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_fill_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_fill_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_copy_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_copy_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_block_transfer_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_block_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_vector_lane_candidate_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_vector_lane_commit_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_vector_lane_fallback_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_vector_lane_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_vector_lane_max_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_count,
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_reason_counts, 6),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_class_counts, 6),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_pc_counts, 8),
            runtime_diagnostics.arm7tdmi_generic_cached_dispatch_instruction_count,
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_generic_cached_dispatch_handler_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_generic_cached_dispatch_thumb_load_store_shape_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_generic_cached_dispatch_thumb_block_data_transfer_shape_counts, 4,),
            runtime_diagnostics.arm7tdmi_active_block_tail_generic_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_generic_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_stitch_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_register_run_stitch_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_instruction_stitch_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_direct_safe_instruction_stitch_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_generic_instruction_stitch_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate_max_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_probe_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_hit_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_fill_hit_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_copy_hit_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_max_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_guard_pass_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_count,
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_guard_fail_reason_counts,
                4,
            ),
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_max_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_cursor_hit_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_cursor_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_cursor_max_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_run_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_run_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_runtime_safe_run_max_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_cursor_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_cursor_max_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_candidate_max_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_direct_safe_span_run_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_direct_safe_span_run_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_direct_safe_span_run_max_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_run_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_run_instruction_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_preproved_direct_safe_span_run_max_instruction_count,
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_direct_safe_span_run_stop_reason_counts,
                4,
            ),
            runtime_diagnostics.arm7tdmi_register_only_cached_instruction_count,
            runtime_diagnostics.arm7tdmi_register_only_cached_block_run_count,
            runtime_diagnostics.arm7tdmi_register_only_cached_block_run_instruction_count,
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_register_only_run_unavailable_handler_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_register_only_run_unavailable_thumb_load_store_shape_counts, 4),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_register_only_run_unavailable_thumb_block_data_transfer_shape_counts,
                4,
            ),
            runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_instruction_count,
            runtime_diagnostics.arm7tdmi_standard_direct_safe_preproved_memory_tail_hit_count,
            runtime_diagnostics.arm7tdmi_standard_direct_safe_preproved_memory_tail_instruction_count,
            runtime_diagnostics.arm7tdmi_standard_direct_safe_preproved_memory_tail_max_instruction_count,
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_handler_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_thumb_load_store_shape_counts, 4),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_thumb_load_store_shape_reason_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_thumb_load_store_shape_region_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_thumb_load_store_shape_io_address_bucket_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_reason_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_region_counts,
                4,
            ),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_reason_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_address_region_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_io_address_bucket_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_io_halfword_address_counts, 6,),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_load_io_halfword_address_counts, 6,),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_store_io_halfword_address_counts,
                6,
            ),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_store_fence_class_counts, 6,),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_missing_access_width_counts, 4),
            runtime_diagnostics.arm7tdmi_runtime_quiet_window_query_count,
            runtime_diagnostics.arm7tdmi_proven_eventless_runtime_flush_count,
            runtime_diagnostics.arm7tdmi_proven_exact_boundary_runtime_flush_count,
            runtime_diagnostics.arm7tdmi_generic_runtime_flush_count,
            runtime_diagnostics.arm7tdmi_generic_runtime_flush_without_proof_count,
            runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_rejected_proof_count,
            runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_post_instruction_dma_count,
            runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_audio_replay_unsafe_count,
            runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_post_instruction_dma_with_proof_count,
            runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_post_instruction_dma_without_proof_count,
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_effective_register_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_aligned_register_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_alignment_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_pending_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_dma_control_counts,
                4,
            ),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_generic_runtime_flush_without_proof_handler_counts, 4,),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_shape_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_shape_region_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_shape_io_address_bucket_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_effective_register_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_aligned_register_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_alignment_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_pending_counts,
                4,
            ),
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_without_proof_thumb_load_store_dma_control_counts,
                4,
            ),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_rejected_proof_handler_counts, 4,),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_rejected_proof_reason_counts, 4,),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_generic_runtime_flush_after_rejected_proof_source_counts, 4,),
            runtime_diagnostics.arm7tdmi_exact_runtime_boundary_cycle_count,
            runtime_diagnostics.arm7tdmi_scheduler_only_runtime_boundary_count,
            runtime_diagnostics.arm7tdmi_runtime_boundary_live_reconcile_count,
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_runtime_boundary_live_reconcile_source_counts, 4,),
            runtime_diagnostics.arm7tdmi_decode_cache_hit_count,
            runtime_diagnostics.arm7tdmi_decode_cache_lookup_count,
            runtime_diagnostics.arm7tdmi_rom_decode_cache_hit_count,
            runtime_diagnostics.arm7tdmi_rom_decode_cache_lookup_count,
            runtime_diagnostics.arm7tdmi_shared_rom_decode_page_hit_count,
            runtime_diagnostics.arm7tdmi_shared_rom_decode_page_publish_count,
            runtime_diagnostics.arm7tdmi_block_cache_hit_count,
            runtime_diagnostics.arm7tdmi_block_cache_lookup_count,
            runtime_diagnostics.arm7tdmi_rom_block_cache_hit_count,
            runtime_diagnostics.arm7tdmi_rom_block_cache_lookup_count,
            runtime_diagnostics.arm7tdmi_block_compile_success_count,
            runtime_diagnostics.arm7tdmi_block_compile_negative_count,
            runtime_diagnostics.arm7tdmi_block_compile_attempt_count,
            runtime_diagnostics.arm7tdmi_rom_block_compile_success_count,
            runtime_diagnostics.arm7tdmi_rom_block_compile_negative_count,
            runtime_diagnostics.arm7tdmi_rom_block_compile_attempt_count,
            runtime_diagnostics.arm7tdmi_active_block_tail_cursor_hit_count,
            runtime_diagnostics.arm7tdmi_active_block_tail_cursor_lookup_count,
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_fallback_reason_counts, 5),
        );
        println!(
            "  perf: arm7tdmi_prepared_fallback_reason_classes=[{}]",
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_reason_class_counts, 8),
        );
        println!(
            "  perf: arm7tdmi_prepared_runtime_suppression_reasons=[{}]",
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_runtime_suppression_reason_counts, 8,),
        );
        println!(
            "  perf: arm7tdmi_prepared_fallback_reason_class_pcs=[{}]",
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_reason_class_pc_counts, 16),
        );
        println!(
            "  perf: arm7tdmi_prepared_block_memory_runtime_guard_reasons=[{}]",
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_block_memory_runtime_guard_reason_counts, 8,),
        );
        println!(
            "  perf: arm7tdmi_prepared_block_memory_runtime_guard_pcs=[{}]",
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_block_memory_runtime_guard_reason_pc_counts, 16,),
        );
        println!(
            "  perf: arm7tdmi_prepared_block_memory_runtime_guard_regions=[{}]",
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_block_memory_runtime_guard_reason_region_counts, 12,),
        );
        println!(
            "  perf: arm7tdmi_prepared_direct_memory_runtime_guard_reasons=[{}]",
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_direct_memory_runtime_guard_reason_counts, 8,),
        );
        println!(
            "  perf: arm7tdmi_prepared_direct_memory_runtime_guard_pcs=[{}]",
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_direct_memory_runtime_guard_reason_pc_counts, 16,),
        );
        println!(
            "  perf: arm7tdmi_prepared_direct_memory_runtime_guard_regions=[{}]",
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_direct_memory_runtime_guard_reason_region_counts, 12,),
        );
        println!(
            "  perf: arm7tdmi_prepared_direct_memory_load_surface_runtime_eventful_io_offsets=[{}]",
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_prepared_direct_memory_load_surface_runtime_eventful_io_halfword_address_counts,
                8,
            ),
        );
        println!(
            "  perf: arm7tdmi_prepared_direct_memory_store_target_unavailable_io_offsets=[{}]",
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_prepared_direct_memory_store_target_unavailable_io_halfword_address_counts,
                8,
            ),
        );
        println!(
            "  perf: arm7tdmi_prepared_unsupported_pcs=[{}]",
            top_named_counter_summary_with_prefix(
                &runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_reason_class_pc_counts,
                "unsupported_instruction:",
                8,
            ),
        );
        println!(
            "  perf: arm7tdmi_prepared_unsupported_register_pcs=[{}]",
            top_named_counter_summary_with_prefix(
                &runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_reason_class_pc_counts,
                "unsupported_instruction:register_payload:",
                8,
            ),
        );
        println!(
            "  perf: arm7tdmi_prepared_runtime_guard_block_memory_pcs=[{}]",
            top_named_counter_summary_with_prefix(
                &runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_reason_class_pc_counts,
                "runtime_guard:block_memory:",
                8,
            ),
        );
        println!(
            "  perf: arm7tdmi_prepared_cycle_budget_block_memory_pcs=[{}]",
            top_named_counter_summary_with_prefix(
                &runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_reason_class_pc_counts,
                "cycle_budget:block_memory:",
                8,
            ),
        );
        println!(
            "  perf: arm7tdmi_prepared_runtime_guard_register_pcs=[{}]",
            top_named_counter_summary_with_prefix(
                &runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_reason_class_pc_counts,
                "runtime_guard:register_payload:",
                8,
            ),
        );
        println!(
            "  perf: arm7tdmi_prepared_cycle_budget_register_pcs=[{}]",
            top_named_counter_summary_with_prefix(
                &runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_reason_class_pc_counts,
                "cycle_budget:register_payload:",
                8,
            ),
        );
        println!(
            "  perf: arm7tdmi_prepared_pending_direct_pcs=[{}]",
            top_named_counter_summary_with_prefix(
                &runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_fallback_reason_class_pc_counts,
                "pending_dma:direct_memory:",
                8,
            ),
        );
        println!(
            "  perf: arm7tdmi_serial_bulk_commit active_tail={}/{}/reject:{} reject_reasons=[{}]",
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count,
            runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count,
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_reason_counts,
                4,
            ),
        );
        println!(
            "  perf: arm7tdmi_no_proof_tbdt_pcs=[{}]",
            top_named_counter_summary(
                &runtime_diagnostics.arm7tdmi_generic_runtime_flush_without_proof_thumb_block_data_transfer_pc_counts,
                8,
            ),
        );
        println!(
            "  perf: prepared_compression payload_bytes={} payload_runs={} fill_bytes={} copy_bytes={} block_bytes={} avg_instr_per_run={} useful_runs={}/{} one_to_one_runs={} saved_dispatches={} run_lengths=[{}] class_runs=[{}] class_instr=[{}]",
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_execution_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_fill_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_copy_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_block_transfer_byte_count,
            format_decimal_ratio(
                runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_instruction_count,
                runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_count,
            ),
            runtime_diagnostics
                .arm7tdmi_prepared_effect_block_entry_execution_count
                .saturating_sub(prepared_one_to_one_run_count),
            runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_count,
            prepared_one_to_one_run_count,
            prepared_saved_dispatches,
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_instruction_bucket_counts, 6,),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_class_counts, 8,),
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_prepared_effect_block_entry_execution_class_instruction_counts, 8,),
        );
        println!(
            "  perf: prepared_span_compression runs={} instr={}/max{} blocks={}/max{} avg_instr_per_span={} avg_blocks_per_span={}",
            runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_run_count,
            runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_instruction_count,
            runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_max_instruction_count,
            runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_block_count,
            runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_max_block_count,
            format_decimal_ratio(
                runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_instruction_count,
                runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_run_count,
            ),
            format_decimal_ratio(
                runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_block_count,
                runtime_diagnostics.arm7tdmi_prepared_static_execution_block_span_run_count,
            ),
        );
        println!(
            "  perf: direct_safe_block_transfer_compression_gap direct_safe_pcs=[{}] arm_instr={} arm_bytes={} arm_pcs=[{}] thumb_instr={} thumb_bytes={} thumb_pcs=[{}] thumb_share_of_direct_safe={} prepared_block_bytes={} prepared_block_runs={}",
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_pc_counts, 8),
            runtime_diagnostics.arm7tdmi_direct_safe_arm_block_transfer_instruction_count,
            runtime_diagnostics.arm7tdmi_direct_safe_arm_block_transfer_byte_count,
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_arm_block_transfer_pc_counts, 8),
            runtime_diagnostics.arm7tdmi_direct_safe_thumb_block_transfer_instruction_count,
            runtime_diagnostics.arm7tdmi_direct_safe_thumb_block_transfer_byte_count,
            top_named_counter_summary(&runtime_diagnostics.arm7tdmi_direct_safe_thumb_block_transfer_pc_counts, 8),
            format_percentage(
                runtime_diagnostics.arm7tdmi_direct_safe_thumb_block_transfer_instruction_count,
                runtime_diagnostics.arm7tdmi_direct_safe_memory_plan_instruction_count,
            ),
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_block_transfer_byte_count,
            runtime_diagnostics.arm7tdmi_prepared_effect_block_payload_block_transfer_count,
        );
        println!(
            "  perf: all_machine_cache decode={}/{} rom_decode={}/{} shared_rom_decode_pages=hit:{},publish:{} block={}/{} rom_block={}/{} block_compile={}/{}/{} rom_block_compile={}/{}/{}",
            runtime_diagnostics.all_machine_arm7tdmi_decode_cache_hit_count,
            runtime_diagnostics.all_machine_arm7tdmi_decode_cache_lookup_count,
            runtime_diagnostics.all_machine_arm7tdmi_rom_decode_cache_hit_count,
            runtime_diagnostics.all_machine_arm7tdmi_rom_decode_cache_lookup_count,
            runtime_diagnostics.all_machine_arm7tdmi_shared_rom_decode_page_hit_count,
            runtime_diagnostics.all_machine_arm7tdmi_shared_rom_decode_page_publish_count,
            runtime_diagnostics.all_machine_arm7tdmi_block_cache_hit_count,
            runtime_diagnostics.all_machine_arm7tdmi_block_cache_lookup_count,
            runtime_diagnostics.all_machine_arm7tdmi_rom_block_cache_hit_count,
            runtime_diagnostics.all_machine_arm7tdmi_rom_block_cache_lookup_count,
            runtime_diagnostics.all_machine_arm7tdmi_block_compile_success_count,
            runtime_diagnostics.all_machine_arm7tdmi_block_compile_negative_count,
            runtime_diagnostics.all_machine_arm7tdmi_block_compile_attempt_count,
            runtime_diagnostics.all_machine_arm7tdmi_rom_block_compile_success_count,
            runtime_diagnostics.all_machine_arm7tdmi_rom_block_compile_negative_count,
            runtime_diagnostics.all_machine_arm7tdmi_rom_block_compile_attempt_count,
        );
        println!(
            "  perf: ppu samples={} modes=[{}] mode4={} bitmap_direct={}/{} bitmap_miss=[{}] obj={} window={} obj_window={} blend={} publication attempted={} written={} dropped={} drops lock/missing/busy/borrowed={}/{}/{}/{}",
            runtime_diagnostics.display_state_sample_count,
            top_named_counter_summary(&runtime_diagnostics.display_mode_sample_counts, 4),
            named_counter_count(&runtime_diagnostics.display_mode_sample_counts, "4"),
            runtime_diagnostics.bitmap_direct_scanline_hit_sample_count,
            runtime_diagnostics
                .bitmap_direct_scanline_hit_sample_count
                .saturating_add(runtime_diagnostics.bitmap_direct_scanline_miss_sample_count),
            top_named_counter_summary(&runtime_diagnostics.bitmap_direct_scanline_miss_reason_sample_counts, 4),
            runtime_diagnostics.objects_enabled_sample_count,
            runtime_diagnostics.any_window_enabled_sample_count,
            runtime_diagnostics.object_window_enabled_sample_count,
            runtime_diagnostics.blend_effect_active_sample_count,
            runtime_diagnostics.frame_publication_attempted_frame_count,
            runtime_diagnostics.frame_publication_written_frame_count,
            runtime_diagnostics.frame_publication_dropped_frame_count,
            runtime_diagnostics.frame_publication_lock_miss_batch_count,
            runtime_diagnostics.frame_publication_missing_console_slot_count,
            runtime_diagnostics.frame_publication_busy_frame_slot_count,
            runtime_diagnostics.frame_publication_borrowed_frame_slot_count,
        );
        println!(
            "  perf: dma transfers={} completed={} replay_unsafe={} triggers=[{}] timings=[{}] channels=[{}] widths=[{}] src=[{}] dst=[{}] remaining=[{}]",
            runtime_diagnostics.serviced_dma_transfer_count,
            runtime_diagnostics.dma_completed_channel_transfer_count,
            runtime_diagnostics.dma_audio_mmio_replay_unsafe_transfer_count,
            top_named_counter_summary(&runtime_diagnostics.dma_service_trigger_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.dma_transfer_timing_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.dma_channel_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.dma_transfer_width_counts, 2),
            top_named_counter_summary(&runtime_diagnostics.dma_source_region_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.dma_destination_region_counts, 4),
            top_named_counter_summary(&runtime_diagnostics.dma_remaining_transfer_unit_bucket_counts, 4),
        );

        if case_report.quiet_failure_bucket.is_some() {
            println!(
                "  diag: pc={} mode={} low_power={} ime={} ie={} if={} enabled_pending={} cpsr_irq_disabled={} forced_blank={} dispcnt={} bg_mask={} obj={} eeprom={} busy={} settle={} read_bits={} read_addr={} write_addr={} save_bytes={} vblank={} hblank={} dma={} instr={} unique_pc={} max_pc_streak={}",
                format_optional_u32_hex(runtime_diagnostics.current_instruction_address),
                runtime_diagnostics.execution_mode.as_deref().unwrap_or("-"),
                runtime_diagnostics.low_power_state.as_deref().unwrap_or("-"),
                format_optional_u16_hex(runtime_diagnostics.master_interrupt_enable),
                format_optional_u16_hex(runtime_diagnostics.interrupt_enable),
                format_optional_u16_hex(runtime_diagnostics.interrupt_request),
                format_optional_u16_hex(runtime_diagnostics.enabled_pending_interrupt),
                format_optional_bool(runtime_diagnostics.irq_disabled),
                format_optional_bool(runtime_diagnostics.forced_blank),
                format_optional_u16_hex(runtime_diagnostics.display_control),
                runtime_diagnostics
                    .enabled_background_mask
                    .map(|mask| format!("0x{mask:X}"))
                    .unwrap_or_else(|| "-".to_string()),
                format_optional_bool(runtime_diagnostics.objects_enabled),
                runtime_diagnostics.eeprom_command.as_deref().unwrap_or("-"),
                format_optional_bool(runtime_diagnostics.eeprom_busy),
                runtime_diagnostics
                    .eeprom_settle_remaining_cycles
                    .map(|cycles| cycles.to_string())
                    .unwrap_or_else(|| "-".to_string()),
                runtime_diagnostics
                    .eeprom_read_bits_remaining
                    .map(|bits| bits.to_string())
                    .unwrap_or_else(|| "-".to_string()),
                format_optional_u32_hex(runtime_diagnostics.eeprom_read_bit_address),
                format_optional_u32_hex(runtime_diagnostics.eeprom_write_bit_address),
                runtime_diagnostics
                    .eeprom_storage_byte_count
                    .map(|byte_count| byte_count.to_string())
                    .unwrap_or_else(|| "-".to_string()),
                runtime_diagnostics.vblank_entry_count,
                runtime_diagnostics.hblank_start_count,
                runtime_diagnostics.serviced_dma_transfer_count,
                runtime_diagnostics.executed_arm7tdmi_instruction_count,
                runtime_diagnostics.unique_sampled_instruction_address_count,
                runtime_diagnostics.max_repeated_instruction_address_streak,
            );
        }
    }

    if let Some(worker_error_message) = &case_report.worker_error_message {
        println!("  worker error: {worker_error_message}");
    }
    if let Some(startup_error_message) = &case_report.startup_error_message {
        println!("  startup error: {startup_error_message}");
    }
}

fn top_named_counter_summary(
    counters: &[BootSmokeNamedCounter],
    max_counter_count: usize,
) -> String {
    let mut non_zero_counters: Vec<_> = counters.iter().filter(|counter| counter.count != 0).collect();
    non_zero_counters.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| left.label.cmp(&right.label))
    });
    if non_zero_counters.is_empty() {
        return "none".to_string();
    }

    non_zero_counters
        .into_iter()
        .take(max_counter_count)
        .map(|counter| format!("{}={}", counter.label, counter.count))
        .collect::<Vec<_>>()
        .join(",")
}

fn top_named_counter_summary_with_prefix(
    counters: &[BootSmokeNamedCounter],
    prefix: &str,
    max_counter_count: usize,
) -> String {
    let mut non_zero_counters: Vec<_> = counters
        .iter()
        .filter(|counter| counter.count != 0 && counter.label.starts_with(prefix))
        .collect();
    non_zero_counters.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| left.label.cmp(&right.label))
    });
    if non_zero_counters.is_empty() {
        return "none".to_string();
    }

    non_zero_counters
        .into_iter()
        .take(max_counter_count)
        .map(|counter| {
            let label = counter.label.strip_prefix(prefix).unwrap_or(&counter.label);
            format!("{}={}", label, counter.count)
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn top_effect_graph_summary_shape_summary(
    counters: &[BootSmokeEffectGraphSummaryShapeCounter],
    max_counter_count: usize,
) -> String {
    if counters.is_empty() {
        return "none".to_string();
    }

    counters
        .iter()
        .filter(|counter| counter.count != 0)
        .take(max_counter_count)
        .map(|counter| {
            format!(
                "{} hits={} instr={} weight={} lowering={} pattern={} mem={} straight={}",
                counter.label,
                counter.count,
                counter.instruction_count,
                counter.weighted_instruction_count,
                counter.lowering_class,
                counter.memory_effect_pattern,
                counter.has_memory_effect,
                counter.straight_line_optimizable_candidate
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn named_counter_count(
    counters: &[BootSmokeNamedCounter],
    label: &str,
) -> u64 {
    counters
        .iter()
        .find(|counter| counter.label == label)
        .map(|counter| counter.count)
        .unwrap_or(0)
}

fn format_decimal_ratio(
    numerator: u64,
    denominator: u64,
) -> String {
    if denominator == 0 {
        return "0.00".to_string();
    }

    let scaled = numerator.saturating_mul(100) / denominator;
    format!("{}.{:02}", scaled / 100, scaled % 100)
}

fn format_percentage(
    numerator: u64,
    denominator: u64,
) -> String {
    format!("{}%", format_decimal_ratio(numerator.saturating_mul(100), denominator))
}

fn parse_u64_argument(
    raw_value: &str,
    argument_name: &str,
) -> Result<u64> {
    raw_value
        .parse::<u64>()
        .with_context(|| format!("Failed to parse {argument_name} value '{raw_value}' as an unsigned integer."))
}

fn parse_usize_argument(
    raw_value: &str,
    argument_name: &str,
) -> Result<usize> {
    raw_value
        .parse::<usize>()
        .with_context(|| format!("Failed to parse {argument_name} value '{raw_value}' as an unsigned integer."))
}

fn scenario_label(scenario: BootSmokeScenario) -> &'static str {
    match scenario {
        BootSmokeScenario::Idle => "idle",
        BootSmokeScenario::TapA => "tap-a",
        BootSmokeScenario::TapAStart => "tap-a-start",
        BootSmokeScenario::TapAStartCombo => "tap-a-start-combo",
    }
}

fn step_collection_label(step_collection: BootSmokeStepCollection) -> &'static str {
    match step_collection {
        BootSmokeStepCollection::Diagnostics => "diagnostics",
        BootSmokeStepCollection::Live => "live",
        BootSmokeStepCollection::LiveRefinement => "live-refinement",
        BootSmokeStepCollection::PerformanceCounters => "performance-counters",
    }
}

fn prepared_execution_label(prepared_execution: BootSmokePreparedExecutionLane) -> &'static str {
    match prepared_execution {
        BootSmokePreparedExecutionLane::Prepared => "prepared",
        BootSmokePreparedExecutionLane::PreparedNoStatic => "prepared-no-static",
        BootSmokePreparedExecutionLane::PreparedStaticAll => "prepared-static-all",
        BootSmokePreparedExecutionLane::PreparedStaticBulkMemoryPlansOnly => "prepared-static-bulk-plans-only",
        BootSmokePreparedExecutionLane::PreparedStaticRegisterOnly => "prepared-static-register-only",
        BootSmokePreparedExecutionLane::PreparedStaticBlockMemoryOnly => "prepared-static-block-memory-only",
        BootSmokePreparedExecutionLane::PreparedStaticControlOnly => "prepared-static-control-only",
        BootSmokePreparedExecutionLane::Disabled => "disabled",
    }
}

fn format_optional_raw_color(raw_color: Option<u16>) -> String {
    raw_color
        .map(|raw_color| format!("0x{raw_color:04X}"))
        .unwrap_or_else(|| "-".to_string())
}

fn format_optional_u16_hex(raw_value: Option<u16>) -> String {
    raw_value
        .map(|raw_value| format!("0x{raw_value:04X}"))
        .unwrap_or_else(|| "-".to_string())
}

fn format_optional_u32_hex(raw_value: Option<u32>) -> String {
    raw_value
        .map(|raw_value| format!("0x{raw_value:08X}"))
        .unwrap_or_else(|| "-".to_string())
}

fn format_optional_u64_hex(raw_value: Option<u64>) -> String {
    raw_value
        .map(|raw_value| format!("0x{raw_value:016X}"))
        .unwrap_or_else(|| "-".to_string())
}

fn format_optional_u64_decimal(raw_value: Option<u64>) -> String {
    raw_value
        .map(|raw_value| raw_value.to_string())
        .unwrap_or_else(|| "-".to_string())
}

fn format_optional_usize(raw_value: Option<usize>) -> String {
    raw_value
        .map(|raw_value| raw_value.to_string())
        .unwrap_or_else(|| "-".to_string())
}

fn format_optional_bool(raw_value: Option<bool>) -> String {
    raw_value
        .map(|raw_value| raw_value.to_string())
        .unwrap_or_else(|| "-".to_string())
}

fn boot_smoke_final_frame_dump_path(
    final_frame_dump_directory: &Path,
    rom_path: &Path,
    scenario: BootSmokeScenario,
    prepared_execution: BootSmokePreparedExecutionLane,
    frame_serial: u64,
) -> PathBuf {
    let rom_stem = rom_path.file_stem().and_then(OsStr::to_str).unwrap_or("rom");
    let file_name = format!(
        "{}-{}-{}-frame-{}.ppm",
        sanitize_frame_dump_name_part(rom_stem),
        scenario_label(scenario),
        prepared_execution_label(prepared_execution),
        frame_serial,
    );
    final_frame_dump_directory.join(file_name)
}

fn sanitize_frame_dump_name_part(raw_value: &str) -> String {
    let mut sanitized = String::with_capacity(raw_value.len());
    for character in raw_value.chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
            sanitized.push(character);
        } else if !sanitized.ends_with('-') {
            sanitized.push('-');
        }
    }

    let trimmed = sanitized.trim_matches('-');
    if trimmed.is_empty() { "rom".to_string() } else { trimmed.to_string() }
}

fn write_visible_frame_ppm(
    output_path: &Path,
    frame: &GbaMachineVisibleFrame,
) -> Result<()> {
    let parent_directory = output_path
        .parent()
        .filter(|parent_directory| !parent_directory.as_os_str().is_empty());
    if let Some(parent_directory) = parent_directory {
        fs::create_dir_all(parent_directory).with_context(|| format!("Failed to create final frame dump directory {}.", parent_directory.display()))?;
    }

    let mut output_file = fs::File::create(output_path).with_context(|| format!("Failed to create final frame dump file {}.", output_path.display()))?;
    write!(
        output_file,
        "P6\n{} {}\n255\n",
        GbaMachineVisibleFrame::VISIBLE_HORIZONTAL_PIXEL_COUNT,
        GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT
    )
    .with_context(|| format!("Failed to write final frame dump header {}.", output_path.display()))?;

    let mut rgb_row = [0u8; GbaMachineVisibleFrame::VISIBLE_HORIZONTAL_PIXEL_COUNT * 3];
    for scanline_index in 0..GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT {
        for pixel_index in 0..GbaMachineVisibleFrame::VISIBLE_HORIZONTAL_PIXEL_COUNT {
            let raw_color = frame
                .color(scanline_index as u16, pixel_index as u16)
                .map(|color| color.raw_value())
                .unwrap_or(0);
            let [red, green, blue] = gba_bgr555_to_rgb8(raw_color);
            let rgb_byte_index = pixel_index * 3;
            rgb_row[rgb_byte_index] = red;
            rgb_row[rgb_byte_index + 1] = green;
            rgb_row[rgb_byte_index + 2] = blue;
        }
        output_file
            .write_all(&rgb_row)
            .with_context(|| format!("Failed to write final frame dump pixels {}.", output_path.display()))?;
    }

    Ok(())
}

fn gba_bgr555_to_rgb8(raw_color: u16) -> [u8; 3] {
    let red_5 = (raw_color & 0x001F) as u8;
    let green_5 = ((raw_color >> 5) & 0x001F) as u8;
    let blue_5 = ((raw_color >> 10) & 0x001F) as u8;
    [
        expand_5_bit_color_to_8_bit(red_5),
        expand_5_bit_color_to_8_bit(green_5),
        expand_5_bit_color_to_8_bit(blue_5),
    ]
}

const fn expand_5_bit_color_to_8_bit(value: u8) -> u8 {
    (value << 3) | (value >> 2)
}

#[cfg(test)]
mod tests {
    use crate::boot_smoke_frame_analysis::BootSmokeFrameFingerprint;

    use super::{
        BootSmokeEffectGraphBuildPhaseStats, BootSmokeNamedCounter, BootSmokeOptions, BootSmokePerformanceRelevanceKpis, BootSmokePreparedExecutionLane,
        BootSmokePreparedExecutionSelection, BootSmokeRuntimeDiagnostics, BootSmokeScenario, BootSmokeStartupPhaseStats, BootSmokeStatus,
        BootSmokeStepCollection, DEFAULT_BOOT_SMOKE_GBA_COUNT, DEFAULT_TAP_PRESS_MILLISECONDS, DEFAULT_TAP_RELEASE_MILLISECONDS, GBA_RAW_WHITE_COLOR,
        apply_boot_smoke_rom_sampling, boot_smoke_case_run_plan, classify_boot_smoke_quiet_failure_bucket, classify_boot_smoke_status, format_decimal_ratio,
        format_effect_graph_refinement_static_import_timing, format_effect_graph_startup_build_phase_timing,
        format_effect_graph_startup_prepared_package_stats, format_effect_graph_startup_static_import_timing, format_percentage,
        format_runtime_startup_phase_timing, named_counter_count, parse_boot_smoke_options, prepared_execution_compare_summary_lines,
        startup_error_boot_smoke_case_report, top_named_counter_summary, top_named_counter_summary_with_prefix,
    };
    use emulation_gba_input::GbaKey;
    use std::{path::PathBuf, time::Duration};

    #[test]
    fn parse_boot_smoke_options_defaults_to_idle_and_tap_a_start() {
        let options = parse_boot_smoke_options(["--rom".to_string(), "test.gba".to_string()]).unwrap();

        assert_eq!(options.scenarios, vec![BootSmokeScenario::Idle, BootSmokeScenario::TapAStart]);
        assert_eq!(options.rom_paths.len(), 1);
        assert_eq!(options.gba_count, DEFAULT_BOOT_SMOKE_GBA_COUNT);
        assert_eq!(options.step_collection, BootSmokeStepCollection::Diagnostics);
        assert_eq!(options.prepared_execution, BootSmokePreparedExecutionSelection::Prepared);
        assert_eq!(options.frame_trace_limit, 0);
    }

    #[test]
    fn parse_boot_smoke_options_accepts_explicit_scenarios() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--scenario".to_string(),
            "idle".to_string(),
        ])
        .unwrap();

        assert_eq!(options.scenarios, vec![BootSmokeScenario::Idle]);
    }

    #[test]
    fn parse_boot_smoke_options_accepts_sampling_controls() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--sample-count".to_string(),
            "25".to_string(),
            "--sample-offset".to_string(),
            "50".to_string(),
            "--sample-seed".to_string(),
            "1234".to_string(),
            "--stop-after-failures".to_string(),
            "2".to_string(),
            "--stop-after-worker-errors".to_string(),
            "1".to_string(),
            "--allow-visual-failures".to_string(),
        ])
        .expect("boot smoke sampling options should parse");

        assert!(options.allow_visual_failures);
        assert_eq!(options.sample_count, Some(25));
        assert_eq!(options.sample_offset, 50);
        assert_eq!(options.sample_seed, 1234);
        assert_eq!(options.stop_after_failures, Some(2));
        assert_eq!(options.stop_after_worker_errors, Some(1));
    }

    #[test]
    fn parse_boot_smoke_options_accepts_gba_count() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--gba-count".to_string(),
            "4".to_string(),
        ])
        .expect("boot smoke GBA count should parse");

        assert_eq!(options.gba_count, 4);
    }

    #[test]
    fn parse_boot_smoke_options_accepts_frame_trace_limit() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--frame-trace-limit".to_string(),
            "12".to_string(),
        ])
        .expect("boot smoke frame trace limit should parse");

        assert_eq!(options.frame_trace_limit, 12);
    }

    #[test]
    fn parse_boot_smoke_options_accepts_target_frame_serial_and_frame_dump_dir() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--target-frame-serial".to_string(),
            "180".to_string(),
            "--final-frame-dump-dir".to_string(),
            "captures/frames".to_string(),
        ])
        .expect("boot smoke frame-target diagnostics should parse");

        assert_eq!(options.target_frame_serial, Some(180));
        assert_eq!(options.final_frame_dump_directory, Some(PathBuf::from("captures/frames")));
    }

    #[test]
    fn parse_boot_smoke_options_accepts_live_step_collection() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--step-collection".to_string(),
            "live".to_string(),
        ])
        .expect("boot smoke step collection should parse");

        assert_eq!(options.step_collection, BootSmokeStepCollection::Live);
    }

    #[test]
    fn parse_boot_smoke_options_accepts_live_refinement_step_collection() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--step-collection".to_string(),
            "live-refinement".to_string(),
        ])
        .expect("boot smoke live-refinement step collection should parse");

        assert_eq!(options.step_collection, BootSmokeStepCollection::LiveRefinement);
    }

    #[test]
    fn parse_boot_smoke_options_accepts_performance_counter_step_collection() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--step-collection".to_string(),
            "performance-counters".to_string(),
        ])
        .expect("boot smoke performance-counter step collection should parse");

        assert_eq!(options.step_collection, BootSmokeStepCollection::PerformanceCounters);
    }

    #[test]
    fn parse_boot_smoke_options_accepts_prepared_execution_compare() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--prepared-execution".to_string(),
            "compare".to_string(),
        ])
        .expect("boot smoke prepared execution mode should parse");

        assert_eq!(options.prepared_execution, BootSmokePreparedExecutionSelection::Compare);
    }

    #[test]
    fn parse_boot_smoke_options_accepts_prepared_execution_compare_no_static() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--prepared-execution".to_string(),
            "compare-no-static".to_string(),
        ])
        .expect("boot smoke prepared execution no-static compare mode should parse");

        assert_eq!(options.prepared_execution, BootSmokePreparedExecutionSelection::CompareNoStatic);
        assert_eq!(
            options.prepared_execution.lanes(),
            &[
                BootSmokePreparedExecutionLane::PreparedNoStatic,
                BootSmokePreparedExecutionLane::Disabled
            ]
        );
    }

    #[test]
    fn parse_boot_smoke_options_accepts_static_prepared_publication_filters() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--prepared-execution".to_string(),
            "prepared-static-block-memory-only".to_string(),
        ])
        .expect("boot smoke static prepared publication filter should parse");

        assert_eq!(options.prepared_execution, BootSmokePreparedExecutionSelection::PreparedStaticBlockMemoryOnly);
        assert_eq!(
            options.prepared_execution.lanes(),
            &[BootSmokePreparedExecutionLane::PreparedStaticBlockMemoryOnly]
        );
    }

    #[test]
    fn prepared_execution_compare_summary_pairs_prepared_and_disabled_lanes() {
        let rom_path = std::path::Path::new("game.gba");
        let prepared_report = startup_error_boot_smoke_case_report(
            rom_path,
            BootSmokeScenario::TapAStartCombo,
            BootSmokePreparedExecutionLane::Prepared,
            BootSmokeStepCollection::PerformanceCounters,
            "prepared failed".to_string(),
        );
        let disabled_report = startup_error_boot_smoke_case_report(
            rom_path,
            BootSmokeScenario::TapAStartCombo,
            BootSmokePreparedExecutionLane::Disabled,
            BootSmokeStepCollection::PerformanceCounters,
            "disabled failed".to_string(),
        );

        assert_eq!(
            prepared_execution_compare_summary_lines(&[prepared_report, disabled_report]),
            vec![
                "[PreparedCompare] game.gba [tap-a-start-combo] status_match=true hash_match=true prepared_status=StartupError disabled_status=StartupError prepared_first_nonblank_ms=- disabled_first_nonblank_ms=- prepared_final_hash=- disabled_final_hash=-".to_string(),
            ]
        );
    }

    #[test]
    fn prepared_execution_compare_summary_pairs_no_static_prepared_and_disabled_lanes() {
        let rom_path = std::path::Path::new("game.gba");
        let prepared_report = startup_error_boot_smoke_case_report(
            rom_path,
            BootSmokeScenario::TapAStartCombo,
            BootSmokePreparedExecutionLane::PreparedNoStatic,
            BootSmokeStepCollection::PerformanceCounters,
            "prepared failed".to_string(),
        );
        let disabled_report = startup_error_boot_smoke_case_report(
            rom_path,
            BootSmokeScenario::TapAStartCombo,
            BootSmokePreparedExecutionLane::Disabled,
            BootSmokeStepCollection::PerformanceCounters,
            "disabled failed".to_string(),
        );

        assert_eq!(
            prepared_execution_compare_summary_lines(&[prepared_report, disabled_report]),
            vec![
                "[PreparedCompare] game.gba [tap-a-start-combo] status_match=true hash_match=true prepared_status=StartupError disabled_status=StartupError prepared_first_nonblank_ms=- disabled_first_nonblank_ms=- prepared_final_hash=- disabled_final_hash=-".to_string(),
            ]
        );
    }

    #[test]
    fn prepared_execution_compare_summary_reports_hash_mismatch_separately_from_status() {
        let rom_path = std::path::Path::new("game.gba");
        let mut prepared_report = startup_error_boot_smoke_case_report(
            rom_path,
            BootSmokeScenario::Idle,
            BootSmokePreparedExecutionLane::Prepared,
            BootSmokeStepCollection::PerformanceCounters,
            "prepared failed".to_string(),
        );
        let mut disabled_report = startup_error_boot_smoke_case_report(
            rom_path,
            BootSmokeScenario::Idle,
            BootSmokePreparedExecutionLane::Disabled,
            BootSmokeStepCollection::PerformanceCounters,
            "disabled failed".to_string(),
        );
        prepared_report.final_status = BootSmokeStatus::VisibleProgress;
        prepared_report.final_frame_hash = Some(0x1234);
        disabled_report.final_status = BootSmokeStatus::VisibleProgress;
        disabled_report.final_frame_hash = Some(0x5678);

        assert_eq!(
            prepared_execution_compare_summary_lines(&[prepared_report, disabled_report]),
            vec![
                "[PreparedCompare] game.gba [idle] status_match=true hash_match=false prepared_status=VisibleProgress disabled_status=VisibleProgress prepared_first_nonblank_ms=- disabled_first_nonblank_ms=- prepared_final_hash=0x0000000000001234 disabled_final_hash=0x0000000000005678".to_string(),
            ]
        );
    }

    #[test]
    fn parse_boot_smoke_options_rejects_unsupported_gba_count() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "test.gba".to_string(),
            "--gba-count".to_string(),
            "5".to_string(),
        ]);

        assert!(options.is_err());
    }

    #[test]
    fn boot_smoke_case_run_plan_keeps_combined_scenarios_adjacent_per_rom() {
        let options = parse_boot_smoke_options([
            "--rom".to_string(),
            "first.gba".to_string(),
            "--rom".to_string(),
            "second.gba".to_string(),
            "--scenario".to_string(),
            "idle".to_string(),
            "--scenario".to_string(),
            "tap-a-start".to_string(),
            "--prepared-execution".to_string(),
            "compare".to_string(),
        ])
        .expect("combined boot smoke case plan should parse");

        let case_run_plan = boot_smoke_case_run_plan(&options.rom_paths, &options);
        let planned_cases: Vec<_> = case_run_plan
            .iter()
            .map(|case_run| {
                (
                    case_run
                        .rom_path
                        .file_name()
                        .and_then(|file_name| file_name.to_str())
                        .unwrap_or(""),
                    case_run.scenario,
                    case_run.prepared_execution,
                )
            })
            .collect();

        assert_eq!(
            planned_cases,
            vec![
                ("first.gba", BootSmokeScenario::Idle, BootSmokePreparedExecutionLane::Prepared),
                ("first.gba", BootSmokeScenario::Idle, BootSmokePreparedExecutionLane::Disabled),
                ("first.gba", BootSmokeScenario::TapAStart, BootSmokePreparedExecutionLane::Prepared,),
                ("first.gba", BootSmokeScenario::TapAStart, BootSmokePreparedExecutionLane::Disabled,),
                ("second.gba", BootSmokeScenario::Idle, BootSmokePreparedExecutionLane::Prepared),
                ("second.gba", BootSmokeScenario::Idle, BootSmokePreparedExecutionLane::Disabled),
                ("second.gba", BootSmokeScenario::TapAStart, BootSmokePreparedExecutionLane::Prepared,),
                ("second.gba", BootSmokeScenario::TapAStart, BootSmokePreparedExecutionLane::Disabled,),
            ]
        );
    }

    #[test]
    fn boot_smoke_rom_sampling_is_seeded_and_bounded() {
        let mut first_rom_paths = sample_test_rom_paths();
        let mut second_rom_paths = sample_test_rom_paths();

        apply_boot_smoke_rom_sampling(&mut first_rom_paths, Some(3), 0, 44);
        apply_boot_smoke_rom_sampling(&mut second_rom_paths, Some(3), 0, 44);

        assert_eq!(first_rom_paths.len(), 3);
        assert_eq!(first_rom_paths, second_rom_paths);
        assert_ne!(first_rom_paths, sample_test_rom_paths()[..3]);
    }

    #[test]
    fn boot_smoke_rom_sampling_can_select_a_seeded_offset_window() {
        let mut full_sample = sample_test_rom_paths();
        let mut offset_sample = sample_test_rom_paths();

        apply_boot_smoke_rom_sampling(&mut full_sample, Some(5), 0, 44);
        apply_boot_smoke_rom_sampling(&mut offset_sample, Some(3), 2, 44);

        assert_eq!(offset_sample, full_sample[2..5]);
    }

    #[test]
    fn boot_smoke_rom_sampling_allows_offset_without_count() {
        let mut full_sample = sample_test_rom_paths();
        let mut offset_sample = sample_test_rom_paths();

        apply_boot_smoke_rom_sampling(&mut full_sample, Some(5), 0, 44);
        apply_boot_smoke_rom_sampling(&mut offset_sample, None, 2, 44);

        assert_eq!(offset_sample, full_sample[2..]);
    }

    #[test]
    fn boot_smoke_rom_sampling_clears_when_offset_passes_the_end() {
        let mut rom_paths = sample_test_rom_paths();

        apply_boot_smoke_rom_sampling(&mut rom_paths, Some(3), 999, 44);

        assert!(rom_paths.is_empty());
    }

    #[test]
    fn tap_a_start_scenario_alternates_a_and_start_taps() {
        let options = test_options();
        let period_milliseconds = DEFAULT_TAP_PRESS_MILLISECONDS + DEFAULT_TAP_RELEASE_MILLISECONDS;

        assert_eq!(
            BootSmokeScenario::TapAStart.pressed_keys_mask(Duration::from_millis(0), &options),
            GbaKey::A.bit_mask()
        );
        assert_eq!(
            BootSmokeScenario::TapAStart.pressed_keys_mask(Duration::from_millis(DEFAULT_TAP_PRESS_MILLISECONDS), &options),
            0
        );
        assert_eq!(
            BootSmokeScenario::TapAStart.pressed_keys_mask(Duration::from_millis(period_milliseconds), &options),
            GbaKey::Start.bit_mask()
        );
        assert_eq!(
            BootSmokeScenario::TapAStart.pressed_keys_mask(Duration::from_millis(period_milliseconds * 2), &options),
            GbaKey::A.bit_mask()
        );
    }

    #[test]
    fn tap_a_start_combo_scenario_taps_a_and_start_together() {
        let options = test_options();
        let combo_mask = GbaKey::A.bit_mask() | GbaKey::Start.bit_mask();

        assert_eq!(
            BootSmokeScenario::TapAStartCombo.pressed_keys_mask(Duration::from_millis(0), &options),
            combo_mask
        );
        assert_eq!(
            BootSmokeScenario::TapAStartCombo.pressed_keys_mask(Duration::from_millis(DEFAULT_TAP_PRESS_MILLISECONDS), &options),
            0
        );
        assert_eq!(
            BootSmokeScenario::TapAStartCombo.pressed_keys_mask(
                Duration::from_millis(DEFAULT_TAP_PRESS_MILLISECONDS + DEFAULT_TAP_RELEASE_MILLISECONDS),
                &options
            ),
            combo_mask
        );
    }

    #[test]
    fn top_named_counter_summary_reports_largest_nonzero_counters() {
        let counters = vec![
            BootSmokeNamedCounter {
                label: "small".to_string(),
                count: 1,
            },
            BootSmokeNamedCounter {
                label: "none".to_string(),
                count: 0,
            },
            BootSmokeNamedCounter {
                label: "large".to_string(),
                count: 4,
            },
            BootSmokeNamedCounter {
                label: "medium".to_string(),
                count: 2,
            },
        ];

        assert_eq!(top_named_counter_summary(&counters, 2), "large=4,medium=2");
    }

    #[test]
    fn top_named_counter_summary_reports_none_when_all_counters_are_zero() {
        let counters = vec![BootSmokeNamedCounter {
            label: "empty".to_string(),
            count: 0,
        }];

        assert_eq!(top_named_counter_summary(&counters, 4), "none");
    }

    #[test]
    fn top_named_counter_summary_with_prefix_strips_prefix_and_sorts() {
        let counters = vec![
            BootSmokeNamedCounter {
                label: "unsupported_instruction:register_payload:thumb:08000004".to_string(),
                count: 2,
            },
            BootSmokeNamedCounter {
                label: "runtime_guard:block_memory:thumb:08000000".to_string(),
                count: 9,
            },
            BootSmokeNamedCounter {
                label: "unsupported_instruction:register_payload:thumb:08000002".to_string(),
                count: 4,
            },
        ];

        assert_eq!(
            top_named_counter_summary_with_prefix(&counters, "unsupported_instruction:register_payload:", 2),
            "thumb:08000002=4,thumb:08000004=2"
        );
    }

    #[test]
    fn named_counter_count_returns_matching_counter_count_or_zero() {
        let counters = vec![
            BootSmokeNamedCounter {
                label: "3".to_string(),
                count: 7,
            },
            BootSmokeNamedCounter {
                label: "4".to_string(),
                count: 11,
            },
        ];

        assert_eq!(named_counter_count(&counters, "4"), 11);
        assert_eq!(named_counter_count(&counters, "5"), 0);
    }

    #[test]
    fn format_decimal_ratio_reports_two_places_without_floating_point() {
        assert_eq!(format_decimal_ratio(7136287, 895104), "7.97");
        assert_eq!(format_decimal_ratio(0, 0), "0.00");
    }

    #[test]
    fn startup_build_phase_timing_labels_match_diagnostic_plan() {
        let build_stats = BootSmokeEffectGraphBuildPhaseStats {
            total_elapsed_nanoseconds: 1,
            range_elapsed_nanoseconds: 2,
            instruction_fact_elapsed_nanoseconds: 3,
            flow_graph_elapsed_nanoseconds: 4,
            audit_elapsed_nanoseconds: 5,
            summary_elapsed_nanoseconds: 6,
            import_elapsed_nanoseconds: 7,
        };

        assert_eq!(
            format_effect_graph_startup_build_phase_timing(&build_stats),
            "  perf: effect_graph startup_build_phase_ns=total:1,range_planning:2,instruction_facts:3,flow_graph:4,audit_total:5,summary_publication:6,prepared_import_selection:7"
        );
    }

    #[test]
    fn runtime_startup_phase_timing_labels_match_diagnostic_plan() {
        let startup_phase_stats = BootSmokeStartupPhaseStats {
            total_elapsed_nanoseconds: 1,
            rom_load_plan_elapsed_nanoseconds: 2,
            machine_construction_elapsed_nanoseconds: 3,
            startup_analysis_load_elapsed_nanoseconds: 4,
            runtime_configuration_elapsed_nanoseconds: 5,
            frame_slot_setup_elapsed_nanoseconds: 6,
            worker_spawn_elapsed_nanoseconds: 7,
        };

        assert_eq!(
            format_runtime_startup_phase_timing(&startup_phase_stats),
            "  perf: runtime startup_phase_ns=total:1,rom_load_plan:2,machine_construction:3,startup_analysis_load:4,runtime_configuration:5,frame_slots:6,worker_spawn:7"
        );
    }

    #[test]
    fn startup_static_import_timing_labels_include_bulk_plan_import() {
        let runtime_diagnostics = BootSmokeRuntimeDiagnostics {
            effect_graph_startup_static_import_publication_enabled: true,
            effect_graph_startup_static_import_candidate_entry_count: 10,
            effect_graph_startup_static_import_candidate_register_entry_count: 2,
            effect_graph_startup_static_import_candidate_block_memory_entry_count: 3,
            effect_graph_startup_static_import_candidate_control_entry_count: 5,
            effect_graph_startup_static_import_selected_entry_count: 8,
            effect_graph_startup_static_import_selected_register_entry_count: 1,
            effect_graph_startup_static_import_selected_block_memory_entry_count: 2,
            effect_graph_startup_static_import_selected_control_entry_count: 5,
            effect_graph_startup_static_import_publication_budget_entry_count: 262_144,
            effect_graph_startup_static_import_publication_skipped_budget: true,
            effect_graph_startup_static_import_prepared_entry_batch_count: 1,
            effect_graph_startup_static_import_prepared_register_entry_import_count: 2,
            effect_graph_startup_static_import_prepared_block_memory_entry_import_count: 3,
            effect_graph_startup_static_import_prepared_control_entry_import_count: 4,
            effect_graph_startup_static_import_payload_build_shard_count: 5,
            effect_graph_startup_static_import_payload_import_batch_count: 6,
            effect_graph_startup_static_import_payload_import_arm_payload_count: 7,
            effect_graph_startup_static_import_payload_import_thumb_payload_count: 8,
            effect_graph_startup_static_import_payload_import_first_instruction_address: Some(0x0800_0000),
            effect_graph_startup_static_import_payload_import_last_instruction_address: Some(0x0800_0004),
            effect_graph_startup_static_import_payload_import_first_page_index: Some(9),
            effect_graph_startup_static_import_payload_import_last_page_index: Some(10),
            effect_graph_startup_static_import_bulk_memory_plan_import_elapsed_nanoseconds: 11,
            effect_graph_startup_static_import_payload_build_elapsed_nanoseconds: 12,
            effect_graph_startup_static_import_payload_image_build_elapsed_nanoseconds: 13,
            effect_graph_startup_static_import_payload_image_install_elapsed_nanoseconds: 14,
            effect_graph_startup_static_import_payload_import_elapsed_nanoseconds: 15,
            ..BootSmokeRuntimeDiagnostics::default()
        };

        assert_eq!(
            format_effect_graph_startup_static_import_timing(&runtime_diagnostics),
            "  perf: effect_graph startup_static_imports publication_enabled=true candidate_entries=10 candidate_register_entries=2 candidate_block_memory_entries=3 candidate_control_entries=5 selected_entries=8 selected_register_entries=1 selected_block_memory_entries=2 selected_control_entries=5 publication_budget_entries=262144 skipped_budget=true entry_batches=1 register_entries=2 block_memory_entries=3 control_entries=4 payload_build_shards=5 payload_import_batches=6 payload_arm=7 payload_thumb=8 payload_addr_range=0x08000000-0x08000004 payload_page_range=9-10 bulk_plan_import_ns=11 payload_build_ns=12 shared_image_build_ns=13 shared_image_install_ns=14 payload_publication_total_ns=15"
        );
    }

    #[test]
    fn refinement_static_import_timing_labels_include_payload_counts() {
        let runtime_diagnostics = BootSmokeRuntimeDiagnostics {
            effect_graph_refinement_static_import_prepared_entry_batch_count: 1,
            effect_graph_refinement_static_import_prepared_register_entry_import_count: 2,
            effect_graph_refinement_static_import_prepared_block_memory_entry_import_count: 3,
            effect_graph_refinement_static_import_prepared_control_entry_import_count: 4,
            effect_graph_refinement_static_import_payload_build_shard_count: 5,
            effect_graph_refinement_static_import_payload_import_batch_count: 6,
            effect_graph_refinement_static_import_payload_import_arm_payload_count: 7,
            effect_graph_refinement_static_import_payload_import_thumb_payload_count: 8,
            effect_graph_refinement_static_import_payload_import_first_instruction_address: Some(0x0800_0010),
            effect_graph_refinement_static_import_payload_import_last_instruction_address: Some(0x0800_0020),
            effect_graph_refinement_static_import_payload_import_first_page_index: Some(9),
            effect_graph_refinement_static_import_payload_import_last_page_index: Some(10),
            effect_graph_refinement_static_import_bulk_memory_plan_import_elapsed_nanoseconds: 11,
            effect_graph_refinement_static_import_payload_build_elapsed_nanoseconds: 12,
            effect_graph_refinement_static_import_payload_image_build_elapsed_nanoseconds: 13,
            effect_graph_refinement_static_import_payload_image_install_elapsed_nanoseconds: 14,
            effect_graph_refinement_static_import_payload_import_elapsed_nanoseconds: 15,
            ..BootSmokeRuntimeDiagnostics::default()
        };

        assert_eq!(
            format_effect_graph_refinement_static_import_timing(&runtime_diagnostics),
            "  perf: effect_graph refinement_static_imports entry_batches=1 register_entries=2 block_memory_entries=3 control_entries=4 payload_build_shards=5 payload_import_batches=6 payload_arm=7 payload_thumb=8 payload_addr_range=0x08000010-0x08000020 payload_page_range=9-10 bulk_plan_import_ns=11 payload_build_ns=12 shared_image_build_ns=13 shared_image_install_ns=14 payload_publication_total_ns=15"
        );
    }

    #[test]
    fn startup_prepared_package_stats_labels_include_local_producer_counts() {
        let runtime_diagnostics = BootSmokeRuntimeDiagnostics {
            effect_graph_startup_prepared_package_count: 1,
            effect_graph_startup_prepared_register_only_package_count: 2,
            effect_graph_startup_prepared_memory_package_count: 3,
            effect_graph_startup_prepared_memory_package_with_local_register_producer_count: 4,
            effect_graph_startup_prepared_memory_package_without_local_register_producer_count: 5,
            effect_graph_startup_prepared_control_only_package_count: 6,
            effect_graph_startup_prepared_dynamic_exit_package_count: 7,
            effect_graph_startup_prepared_package_import_instruction_count: 8,
            effect_graph_startup_prepared_memory_package_import_instruction_count: 9,
            effect_graph_startup_prepared_max_package_import_instruction_count: 10,
            effect_graph_startup_prepared_selection_instruction_budget: 11,
            effect_graph_startup_prepared_selected_package_count: 12,
            effect_graph_startup_prepared_selected_memory_package_count: 13,
            effect_graph_startup_prepared_selected_control_package_count: 14,
            effect_graph_startup_prepared_selected_dynamic_exit_package_count: 15,
            effect_graph_startup_prepared_selected_package_import_instruction_count: 16,
            effect_graph_startup_prepared_selected_memory_package_import_instruction_count: 17,
            effect_graph_startup_prepared_skipped_dependency_package_count: 18,
            effect_graph_startup_prepared_skipped_budget_package_count: 19,
            effect_graph_startup_prepared_skipped_budget_import_instruction_count: 20,
            ..BootSmokeRuntimeDiagnostics::default()
        };

        assert_eq!(
            format_effect_graph_startup_prepared_package_stats(&runtime_diagnostics),
            "  perf: effect_graph startup_prepared_packages packages=1 register_only=2 memory_packages=3 memory_with_local_register_producers=4 memory_without_local_register_producers=5 control_only=6 dynamic_exit=7 package_import_instrs=8 memory_package_import_instrs=9 max_package_import_instrs=10 selection_budget_instrs=11 selected=12 selected_memory=13 selected_control=14 selected_dynamic_exit=15 selected_instrs=16 selected_memory_instrs=17 skipped_dependency=18 skipped_budget=19 skipped_budget_instrs=20"
        );
    }

    #[test]
    fn format_percentage_reports_two_decimal_places() {
        assert_eq!(format_percentage(6183075, 8790596), "70.33%");
        assert_eq!(format_percentage(0, 0), "0.00%");
    }

    #[test]
    fn performance_relevance_kpis_call_out_noise_payload() {
        let runtime_diagnostics = BootSmokeRuntimeDiagnostics {
            arm7tdmi_performance_counters_enabled: true,
            arm7tdmi_prepared_effect_block_payload_transfer_byte_count: 194,
            arm7tdmi_prepared_effect_block_payload_execution_count: 94,
            arm7tdmi_prepared_effect_block_entry_execution_instruction_count: 19_733,
            arm7tdmi_direct_safe_memory_plan_instruction_count: 587_589,
            arm7tdmi_register_only_cached_instruction_count: 1_367_698,
            arm7tdmi_generic_cached_dispatch_instruction_count: 1_854,
            arm7tdmi_active_block_tail_generic_instruction_count: 3_699,
            arm7tdmi_runtime_safe_active_block_tail_generic_instruction_count: 2,
            arm7tdmi_runtime_quiet_window_query_count: 610_288,
            arm7tdmi_exact_runtime_boundary_cycle_count: 263_351,
            ..Default::default()
        };

        let kpis = BootSmokePerformanceRelevanceKpis::from_runtime_diagnostics(&runtime_diagnostics, 3_000, 151)
            .expect("performance counters should produce relevance kpis");

        assert_eq!(kpis.verdict, "prepared_effect_payload_is_noise");
        assert_eq!(kpis.prepared_payload_bytes_per_second, "64.66");
        assert_eq!(kpis.prepared_payload_bytes_per_frame, "1.28");
        assert_eq!(kpis.prepared_payload_runs_per_frame, "0.62");
        assert_eq!(kpis.prepared_instruction_share_of_measured_cpu_fast_paths, "0.99%");
        assert_eq!(kpis.old_path_instructions_per_prepared_payload_byte, "10107.43");
        assert_eq!(kpis.old_path_instructions_per_frame, "12985.70");
        assert_eq!(kpis.runtime_quiet_queries_per_frame, "4041.64");
    }

    #[test]
    fn classify_boot_smoke_status_flags_runs_that_end_on_blank_after_visible_frames() {
        let final_blank_frame = BootSmokeFrameFingerprint {
            captured_scanline_count: 160,
            hash: 0x1234,
            non_black_pixel_count: 0,
            solid_raw_color: Some(0),
        };

        assert_eq!(
            classify_boot_smoke_status(false, Some(final_blank_frame), 2, 1),
            BootSmokeStatus::EndedOnBlankFrame
        );
    }

    #[test]
    fn classify_boot_smoke_status_keeps_static_non_blank_frames_bootable() {
        let final_visible_frame = BootSmokeFrameFingerprint {
            captured_scanline_count: 160,
            hash: 0x5678,
            non_black_pixel_count: 12,
            solid_raw_color: None,
        };

        assert_eq!(
            classify_boot_smoke_status(false, Some(final_visible_frame), 1, 1),
            BootSmokeStatus::StaticVisibleFrame
        );
    }

    #[test]
    fn classify_boot_smoke_status_flags_runs_that_end_on_solid_white() {
        let final_white_frame = BootSmokeFrameFingerprint {
            captured_scanline_count: 160,
            hash: 0x9ABC,
            non_black_pixel_count: 240 * 160,
            solid_raw_color: Some(GBA_RAW_WHITE_COLOR),
        };

        assert_eq!(
            classify_boot_smoke_status(false, Some(final_white_frame), 1, 1),
            BootSmokeStatus::EndedOnSolidWhiteFrame
        );
    }

    #[test]
    fn classify_quiet_failure_bucket_detects_low_power_waits_without_pending_interrupts() {
        let runtime_diagnostics = BootSmokeRuntimeDiagnostics {
            low_power_state: Some("halt".to_string()),
            enabled_pending_interrupt: Some(0),
            ..BootSmokeRuntimeDiagnostics::default()
        };

        assert_eq!(
            classify_boot_smoke_quiet_failure_bucket(BootSmokeStatus::OnlyBlankFramesObserved, None, 0, 0, Some(&runtime_diagnostics)),
            Some("low-power-waiting-for-interrupt".to_string())
        );
    }

    #[test]
    fn classify_quiet_failure_bucket_separates_no_bios_intr_wait_pending_interrupts() {
        let runtime_diagnostics = BootSmokeRuntimeDiagnostics {
            low_power_state: Some("halt".to_string()),
            pending_no_bios_intr_wait_interrupt_mask: Some(0x0001),
            master_interrupt_enable: Some(1),
            irq_disabled: Some(false),
            enabled_pending_interrupt: Some(0x0001),
            ..BootSmokeRuntimeDiagnostics::default()
        };

        assert_eq!(
            classify_boot_smoke_quiet_failure_bucket(BootSmokeStatus::EndedOnBlankFrame, None, 0, 0, Some(&runtime_diagnostics)),
            Some("no-bios-intr-wait-pending-interrupt".to_string())
        );
    }

    #[test]
    fn classify_quiet_failure_bucket_detects_eeprom_busy_poll_before_display_surface() {
        let runtime_diagnostics = BootSmokeRuntimeDiagnostics {
            forced_blank: Some(true),
            eeprom_command: Some("None".to_string()),
            eeprom_busy: Some(true),
            ..BootSmokeRuntimeDiagnostics::default()
        };

        assert_eq!(
            classify_boot_smoke_quiet_failure_bucket(BootSmokeStatus::EndedOnSolidWhiteFrame, None, 240 * 160, 0, Some(&runtime_diagnostics)),
            Some("eeprom-busy-poll".to_string())
        );
    }

    #[test]
    fn classify_quiet_failure_bucket_detects_active_eeprom_commands_before_display_surface() {
        let runtime_diagnostics = BootSmokeRuntimeDiagnostics {
            forced_blank: Some(true),
            eeprom_command: Some("Read".to_string()),
            eeprom_busy: Some(false),
            ..BootSmokeRuntimeDiagnostics::default()
        };

        assert_eq!(
            classify_boot_smoke_quiet_failure_bucket(BootSmokeStatus::EndedOnSolidWhiteFrame, None, 240 * 160, 0, Some(&runtime_diagnostics)),
            Some("eeprom-command-active".to_string())
        );
    }

    #[test]
    fn classify_quiet_failure_bucket_prefers_specific_diagnostics_after_visible_progress() {
        let runtime_diagnostics = BootSmokeRuntimeDiagnostics {
            forced_blank: Some(true),
            enabled_pending_interrupt: Some(0x0001),
            ..BootSmokeRuntimeDiagnostics::default()
        };

        assert_eq!(
            classify_boot_smoke_quiet_failure_bucket(
                BootSmokeStatus::EndedOnSolidWhiteFrame,
                Some(BootSmokeFrameFingerprint {
                    captured_scanline_count: 160,
                    hash: 0,
                    non_black_pixel_count: 240 * 160,
                    solid_raw_color: Some(GBA_RAW_WHITE_COLOR),
                }),
                240 * 160,
                3,
                Some(&runtime_diagnostics)
            ),
            Some("display-forced-blank".to_string())
        );
    }

    #[test]
    fn classify_quiet_failure_bucket_keeps_visible_progress_fallback_without_specific_diagnostics() {
        let runtime_diagnostics = BootSmokeRuntimeDiagnostics {
            executed_arm7tdmi_instruction_count: 20_000,
            unique_sampled_instruction_address_count: 12,
            vblank_entry_count: 4,
            ..BootSmokeRuntimeDiagnostics::default()
        };

        assert_eq!(
            classify_boot_smoke_quiet_failure_bucket(
                BootSmokeStatus::EndedOnSolidWhiteFrame,
                Some(BootSmokeFrameFingerprint {
                    captured_scanline_count: 160,
                    hash: 0,
                    non_black_pixel_count: 240 * 160,
                    solid_raw_color: Some(GBA_RAW_WHITE_COLOR),
                }),
                240 * 160,
                3,
                Some(&runtime_diagnostics)
            ),
            Some("ended-quiet-after-visible-progress".to_string())
        );
    }

    #[test]
    fn classify_quiet_failure_bucket_detects_tight_pc_loops() {
        let runtime_diagnostics = BootSmokeRuntimeDiagnostics {
            executed_arm7tdmi_instruction_count: 20_000,
            unique_sampled_instruction_address_count: 2,
            max_repeated_instruction_address_streak: 90,
            ..BootSmokeRuntimeDiagnostics::default()
        };

        assert_eq!(
            classify_boot_smoke_quiet_failure_bucket(
                BootSmokeStatus::EndedOnBlankFrame,
                Some(BootSmokeFrameFingerprint {
                    captured_scanline_count: 160,
                    hash: 0,
                    non_black_pixel_count: 0,
                    solid_raw_color: Some(0),
                }),
                4,
                0,
                Some(&runtime_diagnostics)
            ),
            Some("cpu-tight-pc-loop".to_string())
        );
    }

    #[test]
    fn classify_quiet_failure_bucket_detects_masked_pending_interrupts() {
        let runtime_diagnostics = BootSmokeRuntimeDiagnostics {
            executed_arm7tdmi_instruction_count: 20_000,
            master_interrupt_enable: Some(1),
            irq_disabled: Some(true),
            enabled_pending_interrupt: Some(0x0001),
            ..BootSmokeRuntimeDiagnostics::default()
        };

        assert_eq!(
            classify_boot_smoke_quiet_failure_bucket(BootSmokeStatus::EndedOnBlankFrame, None, 0, 0, Some(&runtime_diagnostics)),
            Some("pending-interrupt-masked".to_string())
        );
    }

    fn test_options() -> BootSmokeOptions {
        BootSmokeOptions {
            allow_visual_failures: false,
            duration: Duration::from_secs(1),
            final_frame_dump_directory: None,
            frame_trace_limit: 0,
            gba_count: DEFAULT_BOOT_SMOKE_GBA_COUNT,
            json_output_path: None,
            poll_interval: Duration::from_millis(16),
            prepared_execution: BootSmokePreparedExecutionSelection::Prepared,
            rom_directory: None,
            rom_paths: vec![PathBuf::from("test.gba")],
            sample_count: None,
            sample_offset: 0,
            sample_seed: 0,
            scenarios: vec![BootSmokeScenario::TapAStart],
            stop_after_failures: None,
            stop_after_worker_errors: None,
            step_collection: BootSmokeStepCollection::Diagnostics,
            tap_press_milliseconds: DEFAULT_TAP_PRESS_MILLISECONDS,
            tap_release_milliseconds: DEFAULT_TAP_RELEASE_MILLISECONDS,
            target_frame_serial: None,
        }
    }

    fn sample_test_rom_paths() -> Vec<PathBuf> {
        vec![
            PathBuf::from("alpha.gba"),
            PathBuf::from("bravo.gba"),
            PathBuf::from("charlie.gba"),
            PathBuf::from("delta.gba"),
            PathBuf::from("echo.gba"),
        ]
    }
}
