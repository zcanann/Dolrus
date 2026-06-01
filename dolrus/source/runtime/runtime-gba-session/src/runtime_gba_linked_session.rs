use crate::RuntimeGbaLinkedSessionPublishedFrame;
use crate::runtime_gba_linked_machine_stepper::RuntimeGbaLinkedMachineStepper;
use crate::runtime_gba_linked_session_diagnostics::{
    RuntimeGbaEffectGraphStartupSummarySample, RuntimeGbaEffectGraphStartupSummaryShapeSample, RuntimeGbaLinkedSessionDiagnosticsAccumulator,
    RuntimeGbaLinkedSessionDiagnosticsSnapshot,
};
use crate::runtime_gba_linked_session_step_window::{RuntimeGbaLinkedSessionStepBoundaryState, RuntimeGbaLinkedSessionStepWindowPolicy};
use crate::runtime_gba_rom_load_plan_cache::{
    RuntimeGbaCachedRomLoadPlan, load_cached_rom_load_plan_from_path, load_cached_rom_startup_effect_graph_analysis_for_load_plan,
};
use crate::{
    RuntimeGbaEffectGraphRefinementProjection, RuntimeGbaEffectGraphSeedAddresses, RuntimeGbaEffectGraphStartupAnalysis,
    RuntimeGbaEffectGraphStartupSummaryPublication, RuntimeGbaEffectGraphStartupSummarySource,
    runtime_gba_effect_graph_refinement::build_runtime_gba_effect_graph_seeded_refined_startup_analysis_from_seed_addresses,
    runtime_gba_effect_graph_startup_analysis::empty_runtime_gba_effect_graph_startup_analysis,
    runtime_gba_effect_graph_startup_analysis::{
        RuntimeGbaEffectGraphPreparedPublicationImportView, RuntimeGbaEffectGraphPreparedPublicationImports,
        RuntimeGbaEffectGraphStartupPreparedPublicationImports,
    },
};
use common_errors::DolrusError;
use emulation_common_effect_graph_representations::EffectInstructionSet;
use emulation_gba_audio::GbaAudioStereoSample;
use emulation_gba_machine::{
    GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiBulkMemoryPlanImportSummary, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
    GbaMachineArm7tdmiPreparedControlEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport, GbaMachineArm7tdmiSharedRomBlockCache,
    GbaMachineArm7tdmiSharedRomDecodeCache, GbaMachineStepCollection,
};
use emulation_session_orchestrator::{GbaLinkedSession, GbaLinkedSessionStepOutcome};
use emulation_session_types::SessionId;
use std::{
    backtrace::Backtrace,
    env,
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const GBA_KEY_MASK_NONE_PRESSED: u16 = 0;
const GBA_CPU_CYCLES_PER_SECOND: f64 = 16_777_216.0;
const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;
const GBA_VISIBLE_FRAME_CYCLE_COUNT: u32 = GBA_PPU_SCANLINE_CYCLE_COUNT * 160;
const GBA_FRAME_CYCLE_COUNT: f64 = (GBA_PPU_SCANLINE_CYCLE_COUNT * 228) as f64;
const MAX_SESSION_CATCH_UP: Duration = Duration::from_millis(33);
const SESSION_IDLE_SLEEP: Duration = Duration::from_millis(1);
const FRAME_BUFFER_SLOT_COUNT: usize = 3;
const LINKED_GBA_SESSION_WORKER_THREAD_STACK_SIZE: usize = 32 * 1024 * 1024;
const EFFECT_GRAPH_REFINEMENT_WORKER_THREAD_STACK_SIZE: usize = 32 * 1024 * 1024;
const EFFECT_GRAPH_REFINEMENT_MIN_MISS_SAMPLE_COUNT: u64 = 1_024;
const EFFECT_GRAPH_REFINEMENT_MIN_UNIQUE_MISS_SAMPLE_COUNT: usize = 8;
const EFFECT_GRAPH_REFINEMENT_MIN_SEEDED_SAMPLE_COUNT: u64 = 64;
const EFFECT_GRAPH_REFINEMENT_MIN_HOT_MISS_SEEDED_SAMPLE_COUNT: u64 = 256;
const EFFECT_GRAPH_REFINEMENT_MIN_HOT_HIT_SEEDED_SAMPLE_COUNT: u64 = 256;
const EFFECT_GRAPH_REFINEMENT_MIN_HOT_SHAPE_SEEDED_SAMPLE_COUNT: u64 = 256;
const STARTUP_STATIC_PREPARED_ENTRY_PUBLICATION_BUDGET: usize = 256 * 1024;
const STARTUP_STATIC_PREPARED_ENTRY_PUBLICATION_INSTRUCTION_BUDGET: u64 = 4 * 1024;

pub type RuntimeGbaLinkedSessionAudioCallback = Arc<dyn Fn(&[GbaAudioStereoSample]) + Send + Sync>;

static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);
const GBA_EXECUTION_DIAGNOSTICS_ENV_VAR: &str = "DOLRUS_GBA_EXEC_DIAGNOSTICS";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeGbaLinkedSessionPreparedExecutionMode {
    Enabled,
    EnabledWithoutStaticPublication,
    EnabledWithAllStaticPublication,
    EnabledWithStaticBulkMemoryPlansOnly,
    EnabledWithStaticRegisterEntriesOnly,
    EnabledWithStaticBlockMemoryEntriesOnly,
    EnabledWithStaticControlEntriesOnly,
    Disabled,
}

impl RuntimeGbaLinkedSessionPreparedExecutionMode {
    pub const fn startup_analysis_enabled(self) -> bool {
        self.static_publication_enabled()
    }

    pub const fn static_publication_enabled(self) -> bool {
        !matches!(self.static_publication_filter(), RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::None)
    }

    const fn static_publication_filter(self) -> RuntimeGbaLinkedSessionStaticPreparedPublicationFilter {
        match self {
            Self::Enabled => RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::All,
            Self::EnabledWithAllStaticPublication => RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::All,
            Self::EnabledWithStaticBulkMemoryPlansOnly => RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::BulkMemoryPlansOnly,
            Self::EnabledWithStaticRegisterEntriesOnly => RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::RegisterEntriesOnly,
            Self::EnabledWithStaticBlockMemoryEntriesOnly => RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::BlockMemoryEntriesOnly,
            Self::EnabledWithStaticControlEntriesOnly => RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::ControlEntriesOnly,
            Self::EnabledWithoutStaticPublication | Self::Disabled => RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::None,
        }
    }

    const fn live_startup_static_publication_filter(
        self,
        _console_count: usize,
    ) -> RuntimeGbaLinkedSessionStaticPreparedPublicationFilter {
        self.static_publication_filter()
    }

    pub const fn effective_step_collection(
        self,
        requested_step_collection: GbaMachineStepCollection,
    ) -> GbaMachineStepCollection {
        match self {
            Self::Enabled
            | Self::EnabledWithoutStaticPublication
            | Self::EnabledWithAllStaticPublication
            | Self::EnabledWithStaticBulkMemoryPlansOnly
            | Self::EnabledWithStaticRegisterEntriesOnly
            | Self::EnabledWithStaticBlockMemoryEntriesOnly
            | Self::EnabledWithStaticControlEntriesOnly => requested_step_collection,
            Self::Disabled => GbaMachineStepCollection::SingleInstruction,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RuntimeGbaLinkedSessionStaticPreparedPublicationFilter {
    None,
    All,
    BulkMemoryPlansOnly,
    RegisterEntriesOnly,
    BlockMemoryEntriesOnly,
    ControlEntriesOnly,
}

impl RuntimeGbaLinkedSessionStaticPreparedPublicationFilter {
    const fn includes_bulk_memory_plans(self) -> bool {
        matches!(self, Self::BulkMemoryPlansOnly)
    }

    const fn includes_register_entries(self) -> bool {
        matches!(self, Self::All | Self::RegisterEntriesOnly)
    }

    const fn includes_block_memory_entries(self) -> bool {
        matches!(self, Self::All | Self::BlockMemoryEntriesOnly)
    }

    const fn includes_control_entries(self) -> bool {
        matches!(self, Self::All | Self::ControlEntriesOnly)
    }
}

impl Default for RuntimeGbaLinkedSessionPreparedExecutionMode {
    fn default() -> Self {
        Self::Enabled
    }
}

struct RuntimeGbaLinkedConsoleFrameSlots {
    published_frames: [Arc<RuntimeGbaLinkedSessionPublishedFrame>; FRAME_BUFFER_SLOT_COUNT],
    published_frame_slot_index: usize,
}

struct RuntimeGbaLinkedSessionRawFrameState {
    console_frame_slots: Vec<RuntimeGbaLinkedConsoleFrameSlots>,
    diagnostics_snapshot: RuntimeGbaLinkedSessionDiagnosticsSnapshot,
    published_frames: Vec<Arc<RuntimeGbaLinkedSessionPublishedFrame>>,
    frame_serial: u64,
    worker_error_message: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct RuntimeGbaLinkedSessionFramePublicationOutcome {
    attempted_frame_count: u64,
    written_frame_count: u64,
    lock_miss_batch_count: u64,
    missing_console_slot_count: u64,
    busy_frame_slot_count: u64,
    borrowed_frame_slot_count: u64,
}

impl RuntimeGbaLinkedSessionFramePublicationOutcome {
    const fn wrote_any_frame(self) -> bool {
        self.written_frame_count != 0
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome {
    seed_address_count: usize,
    seeded_sample_count: u64,
    ignored_sample_count: u64,
    build_elapsed_nanoseconds: u64,
    prepared_publication_imports: RuntimeGbaEffectGraphPreparedPublicationImports,
    published: bool,
    skipped: bool,
}

pub struct RuntimeGbaLinkedSession {
    primary_rom_path: PathBuf,
    rom_load_plan: Arc<RuntimeGbaCachedRomLoadPlan>,
    prepared_execution_mode: RuntimeGbaLinkedSessionPreparedExecutionMode,
    startup_effect_graph_publication: RuntimeGbaEffectGraphStartupSummaryPublication,
    startup_phase_stats: RuntimeGbaLinkedSessionStartupPhaseStats,
    raw_frame_state: Arc<RwLock<RuntimeGbaLinkedSessionRawFrameState>>,
    pressed_keys_mask: Arc<AtomicU16>,
    stop_requested: Arc<AtomicBool>,
    worker_thread: Option<JoinHandle<()>>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaLinkedSessionStartupPhaseStats {
    total_elapsed_nanoseconds: u64,
    rom_load_plan_elapsed_nanoseconds: u64,
    machine_construction_elapsed_nanoseconds: u64,
    startup_analysis_load_elapsed_nanoseconds: u64,
    runtime_configuration_elapsed_nanoseconds: u64,
    frame_slot_setup_elapsed_nanoseconds: u64,
    worker_spawn_elapsed_nanoseconds: u64,
}

impl RuntimeGbaLinkedSessionStartupPhaseStats {
    pub const fn total_elapsed_nanoseconds(self) -> u64 {
        self.total_elapsed_nanoseconds
    }

    pub const fn rom_load_plan_elapsed_nanoseconds(self) -> u64 {
        self.rom_load_plan_elapsed_nanoseconds
    }

    pub const fn machine_construction_elapsed_nanoseconds(self) -> u64 {
        self.machine_construction_elapsed_nanoseconds
    }

    pub const fn startup_analysis_load_elapsed_nanoseconds(self) -> u64 {
        self.startup_analysis_load_elapsed_nanoseconds
    }

    pub const fn runtime_configuration_elapsed_nanoseconds(self) -> u64 {
        self.runtime_configuration_elapsed_nanoseconds
    }

    pub const fn frame_slot_setup_elapsed_nanoseconds(self) -> u64 {
        self.frame_slot_setup_elapsed_nanoseconds
    }

    pub const fn worker_spawn_elapsed_nanoseconds(self) -> u64 {
        self.worker_spawn_elapsed_nanoseconds
    }
}

impl RuntimeGbaLinkedSession {
    pub fn load_repeated_rom_path(
        rom_path: &Path,
        machine_count: usize,
        request_repaint: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, DolrusError> {
        Self::load_repeated_rom_path_with_step_collection(
            rom_path,
            machine_count,
            request_repaint,
            GbaMachineStepCollection::live_playback_with_refinement(),
        )
    }

    pub fn load_repeated_rom_path_with_step_collection(
        rom_path: &Path,
        machine_count: usize,
        request_repaint: Arc<dyn Fn() + Send + Sync>,
        step_collection: GbaMachineStepCollection,
    ) -> Result<Self, DolrusError> {
        Self::load_repeated_rom_path_with_step_collection_and_audio_callback(rom_path, machine_count, request_repaint, step_collection, None)
    }

    pub fn load_repeated_rom_path_with_step_collection_and_prepared_execution_mode(
        rom_path: &Path,
        machine_count: usize,
        request_repaint: Arc<dyn Fn() + Send + Sync>,
        step_collection: GbaMachineStepCollection,
        prepared_execution_mode: RuntimeGbaLinkedSessionPreparedExecutionMode,
    ) -> Result<Self, DolrusError> {
        Self::load_repeated_rom_path_with_step_collection_prepared_execution_mode_and_audio_callback(
            rom_path,
            machine_count,
            request_repaint,
            step_collection,
            prepared_execution_mode,
            None,
        )
    }

    pub fn load_repeated_rom_path_with_step_collection_and_audio_callback(
        rom_path: &Path,
        machine_count: usize,
        request_repaint: Arc<dyn Fn() + Send + Sync>,
        step_collection: GbaMachineStepCollection,
        audio_callback: Option<RuntimeGbaLinkedSessionAudioCallback>,
    ) -> Result<Self, DolrusError> {
        Self::load_repeated_rom_path_with_step_collection_prepared_execution_mode_and_audio_callback(
            rom_path,
            machine_count,
            request_repaint,
            step_collection,
            RuntimeGbaLinkedSessionPreparedExecutionMode::Enabled,
            audio_callback,
        )
    }

    pub fn load_repeated_rom_path_with_step_collection_prepared_execution_mode_and_audio_callback(
        rom_path: &Path,
        machine_count: usize,
        request_repaint: Arc<dyn Fn() + Send + Sync>,
        step_collection: GbaMachineStepCollection,
        prepared_execution_mode: RuntimeGbaLinkedSessionPreparedExecutionMode,
        audio_callback: Option<RuntimeGbaLinkedSessionAudioCallback>,
    ) -> Result<Self, DolrusError> {
        let startup_started_at = Instant::now();
        let rom_load_plan_started_at = Instant::now();
        let rom_load_plan = load_cached_rom_load_plan_from_path(rom_path)?;
        let rom_load_plan_elapsed_nanoseconds = saturating_nanoseconds(rom_load_plan_started_at.elapsed());
        let startup_rom_load_plan = Arc::clone(&rom_load_plan);
        let startup_analysis_enabled = prepared_execution_mode.startup_analysis_enabled();
        let (linked_session_result, startup_effect_graph_analysis_result) = rayon::join(
            || {
                let machine_construction_started_at = Instant::now();
                let session_id = SessionId(NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed));
                let machine_load_request = emulation_gba_loader::GbaProgramLoadRequest::new().with_cartridge_rom_load_plan_and_static_prepared_image_identity(
                    rom_load_plan.rom_load_plan(),
                    rom_load_plan.static_prepared_image_identity(),
                );
                let linked_session_result = GbaLinkedSession::from_repeated_program_load_request(session_id, machine_count, machine_load_request);
                (linked_session_result, saturating_nanoseconds(machine_construction_started_at.elapsed()))
            },
            || {
                let startup_analysis_load_started_at = Instant::now();
                let startup_analysis_result = if startup_analysis_enabled {
                    load_cached_rom_startup_effect_graph_analysis_for_load_plan(&startup_rom_load_plan)
                } else {
                    Ok(Arc::new(empty_runtime_gba_effect_graph_startup_analysis(
                        startup_rom_load_plan.visible_rom_bytes().len(),
                    )))
                };
                (startup_analysis_result, saturating_nanoseconds(startup_analysis_load_started_at.elapsed()))
            },
        );
        let (linked_session_result, machine_construction_elapsed_nanoseconds) = linked_session_result;
        let (startup_effect_graph_analysis_result, startup_analysis_load_elapsed_nanoseconds) = startup_effect_graph_analysis_result;
        let mut linked_session = linked_session_result?;
        let startup_effect_graph_analysis = startup_effect_graph_analysis_result?;
        let startup_effect_graph_publication = RuntimeGbaEffectGraphStartupSummaryPublication::new(startup_effect_graph_analysis);
        let runtime_configuration_started_at = Instant::now();
        linked_session.configure_arm7tdmi_runtime_for_all_machines(
            Arc::new(GbaMachineArm7tdmiSharedRomDecodeCache::new()),
            Arc::new(GbaMachineArm7tdmiSharedRomBlockCache::new()),
            execution_diagnostics_requested(),
            prepared_execution_mode
                .effective_step_collection(step_collection)
                .collect_arm7tdmi_performance_counters(),
        )?;
        let runtime_configuration_elapsed_nanoseconds = saturating_nanoseconds(runtime_configuration_started_at.elapsed());

        let frame_slot_setup_started_at = Instant::now();
        let console_count = linked_session.topology_summary().console_handles().len();
        let mut console_frame_slots = Vec::with_capacity(console_count);
        let mut published_frames = Vec::with_capacity(console_count);
        for _console_index in 0..console_count {
            let published_frames_for_console = std::array::from_fn(|_| Arc::new(RuntimeGbaLinkedSessionPublishedFrame::new()));
            published_frames.push(Arc::clone(&published_frames_for_console[0]));
            console_frame_slots.push(RuntimeGbaLinkedConsoleFrameSlots {
                published_frames: published_frames_for_console,
                published_frame_slot_index: 0,
            });
        }

        let raw_frame_state = Arc::new(RwLock::new(RuntimeGbaLinkedSessionRawFrameState {
            console_frame_slots,
            diagnostics_snapshot: RuntimeGbaLinkedSessionDiagnosticsSnapshot::default(),
            published_frames,
            frame_serial: 0,
            worker_error_message: None,
        }));
        let pressed_keys_mask = Arc::new(AtomicU16::new(GBA_KEY_MASK_NONE_PRESSED));
        let stop_requested = Arc::new(AtomicBool::new(false));
        let frame_slot_setup_elapsed_nanoseconds = saturating_nanoseconds(frame_slot_setup_started_at.elapsed());
        let worker_spawn_started_at = Instant::now();
        let worker_thread = Some(spawn_linked_session_worker(
            linked_session,
            startup_effect_graph_publication.clone(),
            rom_load_plan.clone(),
            request_repaint,
            raw_frame_state.clone(),
            pressed_keys_mask.clone(),
            stop_requested.clone(),
            step_collection,
            prepared_execution_mode,
            audio_callback,
        )?);
        let worker_spawn_elapsed_nanoseconds = saturating_nanoseconds(worker_spawn_started_at.elapsed());
        let startup_phase_stats = RuntimeGbaLinkedSessionStartupPhaseStats {
            total_elapsed_nanoseconds: saturating_nanoseconds(startup_started_at.elapsed()),
            rom_load_plan_elapsed_nanoseconds,
            machine_construction_elapsed_nanoseconds,
            startup_analysis_load_elapsed_nanoseconds,
            runtime_configuration_elapsed_nanoseconds,
            frame_slot_setup_elapsed_nanoseconds,
            worker_spawn_elapsed_nanoseconds,
        };

        Ok(Self {
            primary_rom_path: rom_path.to_path_buf(),
            rom_load_plan,
            prepared_execution_mode,
            startup_effect_graph_publication,
            startup_phase_stats,
            raw_frame_state,
            pressed_keys_mask,
            stop_requested,
            worker_thread,
        })
    }

    pub fn primary_rom_path(&self) -> &Path {
        &self.primary_rom_path
    }

    pub fn startup_effect_graph_analysis(&self) -> &RuntimeGbaEffectGraphStartupAnalysis {
        self.startup_effect_graph_publication.current_analysis()
    }

    pub const fn startup_phase_stats(&self) -> RuntimeGbaLinkedSessionStartupPhaseStats {
        self.startup_phase_stats
    }

    pub fn startup_effect_graph_refinement_is_published(&self) -> bool {
        self.startup_effect_graph_publication
            .refined_analysis_is_published()
    }

    pub fn effect_graph_refinement_projection_from_diagnostics_snapshot(
        &self,
        diagnostics_snapshot: &RuntimeGbaLinkedSessionDiagnosticsSnapshot,
    ) -> Option<RuntimeGbaEffectGraphRefinementProjection> {
        let seed_addresses = self.effect_graph_refinement_seed_addresses_from_diagnostics_snapshot(diagnostics_snapshot);
        if seed_addresses.unique_seed_address_count() == 0 {
            return None;
        }
        let miss_samples = diagnostics_snapshot.effect_graph_startup_summary_miss_samples();
        if self.startup_effect_graph_refinement_is_published() {
            return Some(self.effect_graph_refinement_projection_for_current_analysis(seed_addresses, miss_samples));
        }

        let refined_analysis =
            build_runtime_gba_effect_graph_seeded_refined_startup_analysis_from_seed_addresses(self.rom_load_plan.visible_rom_bytes(), None, seed_addresses);
        Some(refined_analysis.project_startup_summary_samples(miss_samples))
    }

    pub fn publish_effect_graph_refinement_from_diagnostics_snapshot(
        &self,
        diagnostics_snapshot: &RuntimeGbaLinkedSessionDiagnosticsSnapshot,
    ) -> Option<RuntimeGbaEffectGraphRefinementProjection> {
        if !self.prepared_execution_mode.static_publication_enabled() {
            return None;
        }

        let seed_addresses = self.effect_graph_refinement_seed_addresses_from_diagnostics_snapshot(diagnostics_snapshot);
        if seed_addresses.unique_seed_address_count() == 0 {
            return None;
        }
        let miss_samples = diagnostics_snapshot.effect_graph_startup_summary_miss_samples();
        if self.startup_effect_graph_refinement_is_published() {
            return Some(self.effect_graph_refinement_projection_for_current_analysis(seed_addresses, miss_samples));
        }

        let refined_analysis =
            build_runtime_gba_effect_graph_seeded_refined_startup_analysis_from_seed_addresses(self.rom_load_plan.visible_rom_bytes(), None, seed_addresses);
        let projection = refined_analysis.project_startup_summary_samples(miss_samples);
        self.startup_effect_graph_publication
            .publish_refined_analysis(refined_analysis.into_startup_analysis());
        Some(projection)
    }

    fn effect_graph_refinement_seed_addresses_from_diagnostics_snapshot(
        &self,
        diagnostics_snapshot: &RuntimeGbaLinkedSessionDiagnosticsSnapshot,
    ) -> RuntimeGbaEffectGraphSeedAddresses {
        RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_sample_groups_and_shape_samples(
            &[
                diagnostics_snapshot.effect_graph_startup_summary_miss_samples(),
                diagnostics_snapshot.effect_graph_startup_summary_hit_samples(),
            ],
            diagnostics_snapshot.effect_graph_startup_summary_shape_samples(),
            self.rom_load_plan.visible_rom_bytes().len(),
        )
    }

    fn effect_graph_refinement_projection_for_current_analysis(
        &self,
        seed_addresses: RuntimeGbaEffectGraphSeedAddresses,
        miss_samples: &[RuntimeGbaEffectGraphStartupSummarySample],
    ) -> RuntimeGbaEffectGraphRefinementProjection {
        RuntimeGbaEffectGraphRefinementProjection::from_summary_lookup_and_samples(&seed_addresses, miss_samples, |instruction_address, instruction_set| {
            self.startup_effect_graph_publication
                .summary_containing_address(u64::from(instruction_address), instruction_set)
        })
    }

    pub fn console_count(&self) -> usize {
        self.raw_frame_state
            .read()
            .map(|frame_state| frame_state.published_frames.len())
            .unwrap_or(0)
    }

    pub fn with_frame_state<ResultValue>(
        &self,
        callback: impl FnOnce(u64, &[Arc<RuntimeGbaLinkedSessionPublishedFrame>]) -> ResultValue,
    ) -> Option<ResultValue> {
        let frame_state = self.raw_frame_state.read().ok()?;
        if frame_state.frame_serial == 0 {
            return None;
        }

        Some(callback(frame_state.frame_serial, &frame_state.published_frames))
    }

    pub fn set_pressed_keys_mask_for_all(
        &self,
        pressed_keys_mask: u16,
    ) {
        self.pressed_keys_mask
            .store(pressed_keys_mask, Ordering::Relaxed);
    }

    pub fn take_error_message(&self) -> Option<String> {
        let mut frame_state = self.raw_frame_state.write().ok()?;
        frame_state.worker_error_message.take()
    }

    pub fn stop_worker_and_take_error_message(&mut self) -> Option<String> {
        self.stop_requested.store(true, Ordering::Relaxed);

        if let Some(worker_thread) = self.worker_thread.take() {
            let _ = worker_thread.join();
        }

        self.take_error_message()
    }

    pub fn diagnostics_snapshot(&self) -> Option<RuntimeGbaLinkedSessionDiagnosticsSnapshot> {
        self.raw_frame_state
            .read()
            .ok()
            .map(|frame_state| frame_state.diagnostics_snapshot.clone())
    }
}

fn execution_diagnostics_requested() -> bool {
    env::var_os(GBA_EXECUTION_DIAGNOSTICS_ENV_VAR).is_some_and(|value| value != "0")
}

impl Drop for RuntimeGbaLinkedSession {
    fn drop(&mut self) {
        self.stop_requested.store(true, Ordering::Relaxed);

        if let Some(worker_thread) = self.worker_thread.take() {
            let _ = worker_thread.join();
        }
    }
}

fn spawn_linked_session_worker(
    mut linked_session: GbaLinkedSession,
    startup_effect_graph_publication: RuntimeGbaEffectGraphStartupSummaryPublication,
    rom_load_plan: Arc<RuntimeGbaCachedRomLoadPlan>,
    request_repaint: Arc<dyn Fn() + Send + Sync>,
    frame_state: Arc<RwLock<RuntimeGbaLinkedSessionRawFrameState>>,
    pressed_keys_mask: Arc<AtomicU16>,
    stop_requested: Arc<AtomicBool>,
    step_collection: GbaMachineStepCollection,
    prepared_execution_mode: RuntimeGbaLinkedSessionPreparedExecutionMode,
    audio_callback: Option<RuntimeGbaLinkedSessionAudioCallback>,
) -> Result<JoinHandle<()>, DolrusError> {
    thread::Builder::new()
        .name("gba-linked-session".to_string())
        .stack_size(LINKED_GBA_SESSION_WORKER_THREAD_STACK_SIZE)
        .spawn(move || {
            let worker_result = panic::catch_unwind(AssertUnwindSafe(|| {
                run_linked_session_worker(
                    &mut linked_session,
                    &startup_effect_graph_publication,
                    &rom_load_plan,
                    &request_repaint,
                    &frame_state,
                    &pressed_keys_mask,
                    &stop_requested,
                    step_collection,
                    prepared_execution_mode,
                    audio_callback.as_ref(),
                )
            }));

            match worker_result {
                Ok(Ok(())) => {}
                Ok(Err(error)) => {
                    write_worker_error(&frame_state, &request_repaint, error);
                }
                Err(panic_payload) => {
                    let panic_message = panic_payload
                        .downcast_ref::<&str>()
                        .map(|message| (*message).to_string())
                        .or_else(|| panic_payload.downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| "unknown panic payload".to_string());
                    let backtrace = Backtrace::force_capture();
                    write_worker_error(
                        &frame_state,
                        &request_repaint,
                        format!("Live linked GBA session panicked: {panic_message}\nBacktrace:\n{backtrace}"),
                    );
                }
            }
        })
        .map_err(|error| DolrusError::new(format!("Failed to spawn live linked GBA session worker: {error}")))
}

fn run_linked_session_worker(
    linked_session: &mut GbaLinkedSession,
    startup_effect_graph_publication: &RuntimeGbaEffectGraphStartupSummaryPublication,
    rom_load_plan: &Arc<RuntimeGbaCachedRomLoadPlan>,
    request_repaint: &Arc<dyn Fn() + Send + Sync>,
    frame_state: &Arc<RwLock<RuntimeGbaLinkedSessionRawFrameState>>,
    pressed_keys_mask: &Arc<AtomicU16>,
    stop_requested: &Arc<AtomicBool>,
    step_collection: GbaMachineStepCollection,
    prepared_execution_mode: RuntimeGbaLinkedSessionPreparedExecutionMode,
    audio_callback: Option<&RuntimeGbaLinkedSessionAudioCallback>,
) -> Result<(), String> {
    let console_count = linked_session.topology_summary().console_handles().len();
    let step_window_policy = RuntimeGbaLinkedSessionStepWindowPolicy::live_desktop(console_count);
    let mut accumulated_cycles = f64::from(GBA_VISIBLE_FRAME_CYCLE_COUNT);
    let mut diagnostics_accumulator = RuntimeGbaLinkedSessionDiagnosticsAccumulator::new(startup_effect_graph_publication.clone());
    diagnostics_accumulator.record_effect_graph_startup_prepared_package_stats(
        startup_effect_graph_publication
            .current_analysis()
            .static_prepared_package_stats(),
    );
    let startup_analysis = startup_effect_graph_publication.current_analysis();
    let startup_static_candidate_register_entry_count = startup_analysis.static_prepared_register_entry_imports().len();
    let startup_static_candidate_block_memory_entry_count = startup_analysis
        .static_prepared_block_memory_entry_imports()
        .len();
    let startup_static_candidate_control_entry_count = startup_analysis.static_prepared_control_entry_imports().len();
    let (startup_static_selected_register_entry_count, startup_static_selected_block_memory_entry_count, startup_static_selected_control_entry_count) =
        prepared_entry_import_batch_entry_counts(
            startup_analysis
                .static_prepared_entry_imports()
                .selected_package_batches(),
        );
    let startup_static_publication_skipped_budget = startup_static_prepared_entry_publication_exceeds_budget(
        startup_static_candidate_register_entry_count,
        startup_static_candidate_block_memory_entry_count,
        startup_static_candidate_control_entry_count,
    );
    let startup_static_publication_imports = startup_static_prepared_publication_imports(startup_analysis);
    diagnostics_accumulator.record_effect_graph_startup_static_import_plan(
        prepared_execution_mode.static_publication_enabled(),
        startup_static_candidate_register_entry_count,
        startup_static_candidate_block_memory_entry_count,
        startup_static_candidate_control_entry_count,
        startup_static_selected_register_entry_count,
        startup_static_selected_block_memory_entry_count,
        startup_static_selected_control_entry_count,
        STARTUP_STATIC_PREPARED_ENTRY_PUBLICATION_BUDGET,
        prepared_execution_mode.static_publication_enabled() && startup_static_publication_skipped_budget,
    );
    let mut mixed_audio_samples = Vec::new();
    let mut last_step_instant = Instant::now();
    let mut last_pressed_keys_mask = GBA_KEY_MASK_NONE_PRESSED;
    let mut step_outcome = GbaLinkedSessionStepOutcome::default();
    let effective_step_collection = prepared_execution_mode.effective_step_collection(step_collection);
    let collect_public_step_diagnostics = effective_step_collection.collect_public_step_diagnostics();
    let collect_stepper_timing_diagnostics = effective_step_collection.collect_stepper_timing_diagnostics();
    let collect_arm7tdmi_performance_counters = effective_step_collection.collect_arm7tdmi_performance_counters();
    let mut effect_graph_refinement_worker = None;
    let mut last_effect_graph_refinement_seed_addresses = None;
    let static_publication_filter = prepared_execution_mode.live_startup_static_publication_filter(console_count);
    let startup_static_import_stats = if prepared_execution_mode.static_publication_enabled() {
        record_effect_graph_startup_static_imports(linked_session, startup_analysis, static_publication_filter)?
    } else {
        emulation_session_orchestrator::GbaLinkedSessionStaticPreparedPayloadPublicationStats::default()
    };
    let collect_effect_graph_refinement_samples = effective_step_collection.collect_effect_graph_refinement_samples()
        && prepared_execution_mode.static_publication_enabled()
        && startup_static_import_stats.prepared_entry_batch_count() != 0;
    diagnostics_accumulator.record_effect_graph_startup_static_import_publication(startup_static_import_stats);
    let mut machine_stepper =
        RuntimeGbaLinkedMachineStepper::new(console_count).map_err(|error| format!("Failed to create live linked GBA machine stepper: {}", error.message()))?;

    while !stop_requested.load(Ordering::Relaxed) {
        let next_pressed_keys_mask = pressed_keys_mask.load(Ordering::Relaxed);
        if next_pressed_keys_mask != last_pressed_keys_mask {
            for console_index in 0..console_count {
                linked_session
                    .set_pressed_keys(console_index, next_pressed_keys_mask)
                    .map_err(|error| format!("Live linked GBA session input failed for console {console_index}: {}", error.message()))?;
            }

            last_pressed_keys_mask = next_pressed_keys_mask;
        }

        let now = Instant::now();
        let elapsed = now
            .saturating_duration_since(last_step_instant)
            .min(MAX_SESSION_CATCH_UP);
        last_step_instant = now;

        accumulated_cycles = (accumulated_cycles + (elapsed.as_secs_f64() * GBA_CPU_CYCLES_PER_SECOND)).min(GBA_FRAME_CYCLE_COUNT);

        let elapsed_cycles = accumulated_cycles.floor() as u32;
        if elapsed_cycles == 0 {
            thread::sleep(SESSION_IDLE_SLEEP);
            continue;
        }

        accumulated_cycles -= f64::from(elapsed_cycles);

        let mut remaining_elapsed_cycles = elapsed_cycles;
        let mut published_completed_frame = false;
        while remaining_elapsed_cycles != 0 {
            let boundary_state = if step_window_policy.requires_boundary_state() {
                let quiet_step_window_cycle_limit = if step_window_policy.requires_cross_machine_boundary_state_for_observation(collect_public_step_diagnostics)
                {
                    linked_session
                        .quiet_step_window_cycle_limit()
                        .map_err(|error| format!("Live linked GBA session step-window boundary lookup failed: {}", error.message()))?
                } else {
                    Some(u32::MAX)
                };
                RuntimeGbaLinkedSessionStepBoundaryState::new()
                    .with_cross_machine_quiet_cycle_limit(quiet_step_window_cycle_limit)
                    .with_deterministic_observation_pending(collect_public_step_diagnostics)
            } else {
                RuntimeGbaLinkedSessionStepBoundaryState::new()
            };
            let step_cycle_count = step_window_policy.next_step_cycle_count(remaining_elapsed_cycles, boundary_state);
            remaining_elapsed_cycles -= step_cycle_count;

            linked_session
                .step_into_with_machine_stepper_and_collection(step_cycle_count, &mut step_outcome, &mut machine_stepper, effective_step_collection)
                .map_err(|error| format!("Live linked GBA session stepping failed: {}", error.message()))?;
            if collect_stepper_timing_diagnostics {
                diagnostics_accumulator.record_linked_stepper(machine_stepper.drain_diagnostics());
            }
            if collect_public_step_diagnostics {
                if let Some(machine_step_outcome) = step_outcome.machine_step_outcome(0) {
                    let machine = linked_session
                        .machine(0)
                        .map_err(|error| format!("Live linked GBA session diagnostic machine lookup failed: {}", error.message()))?;
                    diagnostics_accumulator.record_step(machine, machine_step_outcome);
                    diagnostics_accumulator.record_effect_graph_refinement_samples(machine_step_outcome.effect_graph_refinement_samples());
                }
            } else if collect_effect_graph_refinement_samples {
                let machine = linked_session
                    .machine(0)
                    .map_err(|error| format!("Live linked GBA session effect graph sampler machine lookup failed: {}", error.message()))?;
                diagnostics_accumulator.record_effect_graph_runtime_sample(machine);
                if let Some(machine_step_outcome) = step_outcome.machine_step_outcome(0) {
                    diagnostics_accumulator.record_effect_graph_refinement_samples(machine_step_outcome.effect_graph_refinement_samples());
                }
            }
            if collect_arm7tdmi_performance_counters {
                diagnostics_accumulator.reset_all_machine_arm7tdmi_performance_counters();
                for machine_index in 0..console_count {
                    let machine = linked_session
                        .machine(machine_index)
                        .map_err(|error| format!("Live linked GBA session diagnostic machine {machine_index} lookup failed: {}", error.message()))?;
                    let arm7tdmi_performance_counters = machine.arm7tdmi_performance_counters();
                    if machine_index == 0 {
                        diagnostics_accumulator.record_primary_machine_arm7tdmi_performance_counters(arm7tdmi_performance_counters);
                    }
                    diagnostics_accumulator.accumulate_all_machine_arm7tdmi_performance_counters(arm7tdmi_performance_counters);
                }
            }
            publish_mixed_audio_samples(audio_callback, &step_outcome, &mut mixed_audio_samples);

            if step_outcome.blocked_on_joybus_host_work() {
                linked_session
                    .service_blocked_joybus_host_command_batch(step_outcome.pending_joybus_host_command_requests())
                    .map_err(|error| {
                        format!(
                            "Live linked GBA session JoyBus host command servicing failed for {} pending request(s): {}",
                            step_outcome.pending_joybus_host_command_requests().len(),
                            error.message()
                        )
                    })?;
                continue;
            }

            let frame_publication_outcome = write_completed_frame_publications(frame_state, request_repaint, step_outcome.completed_frame_publications());
            if collect_public_step_diagnostics {
                diagnostics_accumulator.record_frame_publication(
                    frame_publication_outcome.attempted_frame_count,
                    frame_publication_outcome.written_frame_count,
                    frame_publication_outcome.lock_miss_batch_count,
                    frame_publication_outcome.missing_console_slot_count,
                    frame_publication_outcome.busy_frame_slot_count,
                    frame_publication_outcome.borrowed_frame_slot_count,
                );
            }
            if frame_publication_outcome.wrote_any_frame() {
                published_completed_frame = true;
            }
        }

        if collect_effect_graph_refinement_samples {
            if let Some(outcome) =
                record_completed_effect_graph_refinement_publication_worker(&mut effect_graph_refinement_worker, &mut diagnostics_accumulator)
            {
                record_effect_graph_refinement_static_imports(linked_session, &mut diagnostics_accumulator, outcome, static_publication_filter)?;
            }
            diagnostics_accumulator.refresh_effect_graph_refinement_publication_state(effect_graph_refinement_worker.is_some());
            let diagnostics_snapshot = diagnostics_accumulator.snapshot();
            if collect_effect_graph_refinement_samples
                && effect_graph_refinement_worker.is_none()
                && startup_effect_graph_publication.can_publish_refined_analysis()
            {
                let miss_samples = diagnostics_snapshot.effect_graph_startup_summary_miss_samples();
                let hit_samples = diagnostics_snapshot.effect_graph_startup_summary_hit_samples();
                let shape_samples = diagnostics_snapshot.effect_graph_startup_summary_shape_samples();
                if let Some(seed_window) = effect_graph_refinement_seed_window_from_samples(
                    miss_samples,
                    hit_samples,
                    shape_samples,
                    diagnostics_snapshot.effect_graph_startup_summary_miss_count(),
                    rom_load_plan.visible_rom_bytes().len(),
                ) {
                    if seed_window.seed_addresses.unique_seed_address_count() == 0 {
                        diagnostics_accumulator.record_effect_graph_refinement_publication_no_seed_window();
                        diagnostics_accumulator.clear_effect_graph_startup_summary_miss_samples();
                    } else if seed_window.seed_addresses.seeded_sample_count() < EFFECT_GRAPH_REFINEMENT_MIN_SEEDED_SAMPLE_COUNT {
                        diagnostics_accumulator.record_effect_graph_refinement_publication_insufficient_seed_window();
                    } else if effect_graph_refinement_seed_addresses_match_last_publication(
                        &seed_window.seed_addresses,
                        &last_effect_graph_refinement_seed_addresses,
                    ) {
                        if seed_window.includes_miss_samples {
                            diagnostics_accumulator.clear_effect_graph_startup_summary_miss_samples();
                        }
                    } else if effect_graph_refinement_seed_addresses_are_refined_published(startup_effect_graph_publication, &seed_window.seed_addresses) {
                        if seed_window.includes_miss_samples {
                            diagnostics_accumulator.clear_effect_graph_startup_summary_miss_samples();
                        }
                    } else {
                        diagnostics_accumulator.record_effect_graph_refinement_publication_spawn(
                            seed_window.seed_addresses.unique_seed_address_count(),
                            seed_window.seed_addresses.seeded_sample_count(),
                            seed_window.seed_addresses.ignored_sample_count(),
                        );
                        last_effect_graph_refinement_seed_addresses = Some(seed_window.seed_addresses.clone());
                        effect_graph_refinement_worker = Some(spawn_effect_graph_refinement_publication_worker(
                            startup_effect_graph_publication.clone(),
                            rom_load_plan.clone(),
                            startup_static_publication_imports.clone(),
                            seed_window.seed_addresses,
                        )?);
                        if seed_window.includes_miss_samples {
                            diagnostics_accumulator.clear_effect_graph_startup_summary_miss_samples();
                        }
                    }
                }
            }
            diagnostics_accumulator.refresh_effect_graph_refinement_publication_state(effect_graph_refinement_worker.is_some());
            if !collect_public_step_diagnostics && !collect_arm7tdmi_performance_counters {
                write_diagnostics_snapshot(frame_state, diagnostics_accumulator.snapshot());
            }
        }
        if collect_public_step_diagnostics || collect_arm7tdmi_performance_counters {
            let diagnostics_snapshot = diagnostics_accumulator.snapshot();
            write_diagnostics_snapshot(frame_state, diagnostics_snapshot);
        }

        if !published_completed_frame {
            thread::sleep(SESSION_IDLE_SLEEP);
        }
    }

    if let Some(effect_graph_refinement_worker) = effect_graph_refinement_worker.take() {
        if let Some(outcome) =
            record_effect_graph_refinement_publication_worker_join_result(effect_graph_refinement_worker.join(), &mut diagnostics_accumulator)
        {
            record_effect_graph_refinement_static_imports(linked_session, &mut diagnostics_accumulator, outcome, static_publication_filter)?;
        }
    }

    if collect_effect_graph_refinement_samples {
        diagnostics_accumulator.refresh_effect_graph_refinement_publication_state(false);
        write_diagnostics_snapshot(frame_state, diagnostics_accumulator.snapshot());
    }

    Ok(())
}

fn effect_graph_refinement_seed_addresses_match_last_publication(
    seed_addresses: &RuntimeGbaEffectGraphSeedAddresses,
    last_published_seed_addresses: &Option<RuntimeGbaEffectGraphSeedAddresses>,
) -> bool {
    last_published_seed_addresses
        .as_ref()
        .is_some_and(|last_published_seed_addresses| {
            last_published_seed_addresses.arm_seed_block_start_addresses() == seed_addresses.arm_seed_block_start_addresses()
                && last_published_seed_addresses.thumb_seed_block_start_addresses() == seed_addresses.thumb_seed_block_start_addresses()
        })
}

struct RuntimeGbaEffectGraphRefinementSeedWindow {
    seed_addresses: RuntimeGbaEffectGraphSeedAddresses,
    includes_miss_samples: bool,
}

fn effect_graph_refinement_seed_window_from_samples(
    miss_samples: &[RuntimeGbaEffectGraphStartupSummarySample],
    hit_samples: &[RuntimeGbaEffectGraphStartupSummarySample],
    shape_samples: &[RuntimeGbaEffectGraphStartupSummaryShapeSample],
    miss_sample_count: u64,
    rom_byte_count: usize,
) -> Option<RuntimeGbaEffectGraphRefinementSeedWindow> {
    let miss_seed_addresses = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples(miss_samples, rom_byte_count);
    let miss_seed_window_ready =
        miss_sample_count >= EFFECT_GRAPH_REFINEMENT_MIN_MISS_SAMPLE_COUNT && miss_samples.len() >= EFFECT_GRAPH_REFINEMENT_MIN_UNIQUE_MISS_SAMPLE_COUNT;
    let hot_miss_seed_window_ready = miss_seed_addresses.seeded_sample_count() >= EFFECT_GRAPH_REFINEMENT_MIN_HOT_MISS_SEEDED_SAMPLE_COUNT
        && miss_seed_addresses.unique_seed_address_count() > 0;
    let hot_hit_seed_addresses = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples(hit_samples, rom_byte_count);
    let hot_hit_seed_window_ready = hot_hit_seed_addresses.seeded_sample_count() >= EFFECT_GRAPH_REFINEMENT_MIN_HOT_HIT_SEEDED_SAMPLE_COUNT
        && hot_hit_seed_addresses.unique_seed_address_count() > 0;
    let hot_shape_seed_addresses = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples_and_shape_samples(&[], shape_samples, rom_byte_count);
    let hot_shape_seed_window_ready = hot_shape_seed_addresses.seeded_sample_count() >= EFFECT_GRAPH_REFINEMENT_MIN_HOT_SHAPE_SEEDED_SAMPLE_COUNT
        && hot_shape_seed_addresses.unique_seed_address_count() > 0;

    if !(miss_seed_window_ready || hot_miss_seed_window_ready || hot_hit_seed_window_ready || hot_shape_seed_window_ready) {
        return None;
    }

    let includes_miss_samples = miss_seed_window_ready || hot_miss_seed_window_ready;
    let seed_addresses = if includes_miss_samples || hot_hit_seed_window_ready {
        let mut sample_groups = Vec::with_capacity(2);
        if includes_miss_samples {
            sample_groups.push(miss_samples);
        }
        if hot_hit_seed_window_ready {
            sample_groups.push(hit_samples);
        }
        RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_sample_groups_and_shape_samples(
            &sample_groups,
            if hot_shape_seed_window_ready { shape_samples } else { &[] },
            rom_byte_count,
        )
    } else {
        hot_shape_seed_addresses
    };

    Some(RuntimeGbaEffectGraphRefinementSeedWindow {
        seed_addresses,
        includes_miss_samples,
    })
}

fn effect_graph_refinement_seed_addresses_are_refined_published(
    startup_effect_graph_publication: &RuntimeGbaEffectGraphStartupSummaryPublication,
    seed_addresses: &RuntimeGbaEffectGraphSeedAddresses,
) -> bool {
    if seed_addresses.unique_seed_address_count() == 0 || !startup_effect_graph_publication.refined_analysis_is_published() {
        return false;
    }

    seed_addresses
        .arm_seed_block_start_addresses()
        .iter()
        .all(|address| {
            startup_effect_graph_publication.summary_containing_address_source(*address, EffectInstructionSet::ARM7TDMI_ARM)
                == Some(RuntimeGbaEffectGraphStartupSummarySource::Refined)
        })
        && seed_addresses
            .thumb_seed_block_start_addresses()
            .iter()
            .all(|address| {
                startup_effect_graph_publication.summary_containing_address_source(*address, EffectInstructionSet::ARM7TDMI_THUMB)
                    == Some(RuntimeGbaEffectGraphStartupSummarySource::Refined)
            })
}

fn record_effect_graph_startup_static_imports(
    linked_session: &mut GbaLinkedSession,
    analysis: &RuntimeGbaEffectGraphStartupAnalysis,
    static_publication_filter: RuntimeGbaLinkedSessionStaticPreparedPublicationFilter,
) -> Result<emulation_session_orchestrator::GbaLinkedSessionStaticPreparedPayloadPublicationStats, String> {
    let full_publication_exceeds_budget = startup_static_prepared_entry_publication_exceeds_budget(
        analysis.static_prepared_register_entry_imports().len(),
        analysis.static_prepared_block_memory_entry_imports().len(),
        analysis.static_prepared_control_entry_imports().len(),
    );
    if !full_publication_exceeds_budget {
        let publication_imports = RuntimeGbaEffectGraphStartupPreparedPublicationImports::from_startup_analysis(analysis);
        return record_effect_graph_static_imports(linked_session, publication_imports.as_view(), static_publication_filter, "startup");
    }

    let selected_batches = capped_startup_static_prepared_entry_import_batches(analysis);
    let (selected_register_entry_count, selected_block_memory_entry_count, selected_control_entry_count) =
        prepared_entry_import_batch_entry_counts(&selected_batches);
    if selected_batches.is_empty()
        || startup_static_prepared_entry_publication_exceeds_budget(
            selected_register_entry_count,
            selected_block_memory_entry_count,
            selected_control_entry_count,
        )
    {
        return Ok(emulation_session_orchestrator::GbaLinkedSessionStaticPreparedPayloadPublicationStats::default());
    }

    let publication_imports = RuntimeGbaEffectGraphStartupPreparedPublicationImports::from_startup_analysis(analysis);
    let publication_import_view = publication_imports.as_view();
    record_effect_graph_static_import_slices(
        linked_session,
        publication_import_view.bulk_memory_plan_import_batch_slices(),
        publication_import_view.bulk_memory_plan_import_summary(),
        selected_batches.iter().map(|batch| {
            (
                batch.static_prepared_register_entry_imports(),
                batch.static_prepared_block_memory_entry_imports(),
                batch.static_prepared_control_entry_imports(),
            )
        }),
        static_publication_filter,
        "startup-selected",
    )
}

fn startup_static_prepared_entry_publication_exceeds_budget(
    register_entry_count: usize,
    block_memory_entry_count: usize,
    control_entry_count: usize,
) -> bool {
    register_entry_count
        .saturating_add(block_memory_entry_count)
        .saturating_add(control_entry_count)
        > STARTUP_STATIC_PREPARED_ENTRY_PUBLICATION_BUDGET
}

fn startup_static_prepared_publication_imports(analysis: &RuntimeGbaEffectGraphStartupAnalysis) -> RuntimeGbaEffectGraphPreparedPublicationImports {
    let full_publication_exceeds_budget = startup_static_prepared_entry_publication_exceeds_budget(
        analysis.static_prepared_register_entry_imports().len(),
        analysis.static_prepared_block_memory_entry_imports().len(),
        analysis.static_prepared_control_entry_imports().len(),
    );
    if !full_publication_exceeds_budget {
        return RuntimeGbaEffectGraphPreparedPublicationImports::from_startup_analysis(analysis);
    }

    let selected_batches = capped_startup_static_prepared_entry_import_batches(analysis);
    let (selected_register_entry_count, selected_block_memory_entry_count, selected_control_entry_count) =
        prepared_entry_import_batch_entry_counts(&selected_batches);
    if selected_batches.is_empty()
        || startup_static_prepared_entry_publication_exceeds_budget(
            selected_register_entry_count,
            selected_block_memory_entry_count,
            selected_control_entry_count,
        )
    {
        return RuntimeGbaEffectGraphPreparedPublicationImports::from_startup_analysis_with_prepared_entry_imports(analysis, Arc::default());
    }

    RuntimeGbaEffectGraphPreparedPublicationImports::from_startup_analysis_with_prepared_entry_imports(analysis, selected_batches)
}

fn capped_startup_static_prepared_entry_import_batches(
    analysis: &RuntimeGbaEffectGraphStartupAnalysis
) -> Arc<[crate::RuntimeGbaEffectGraphPreparedEntryImportBatch]> {
    analysis
        .static_prepared_entry_imports()
        .clone_shared_selected_package_batches_up_to_instruction_budget(STARTUP_STATIC_PREPARED_ENTRY_PUBLICATION_INSTRUCTION_BUDGET)
}

fn prepared_entry_import_batch_entry_counts(batches: &[crate::RuntimeGbaEffectGraphPreparedEntryImportBatch]) -> (usize, usize, usize) {
    batches.iter().fold((0usize, 0usize, 0usize), |counts, batch| {
        (
            counts
                .0
                .saturating_add(batch.static_prepared_register_entry_imports().len()),
            counts
                .1
                .saturating_add(batch.static_prepared_block_memory_entry_imports().len()),
            counts
                .2
                .saturating_add(batch.static_prepared_control_entry_imports().len()),
        )
    })
}

fn record_effect_graph_static_imports(
    linked_session: &mut GbaLinkedSession,
    publication_imports: RuntimeGbaEffectGraphPreparedPublicationImportView<'_>,
    static_publication_filter: RuntimeGbaLinkedSessionStaticPreparedPublicationFilter,
    import_context: &str,
) -> Result<emulation_session_orchestrator::GbaLinkedSessionStaticPreparedPayloadPublicationStats, String> {
    record_effect_graph_static_import_slices(
        linked_session,
        publication_imports.bulk_memory_plan_import_batch_slices(),
        publication_imports.bulk_memory_plan_import_summary(),
        publication_imports.prepared_payload_entry_import_batches(),
        static_publication_filter,
        import_context,
    )
}

fn record_effect_graph_static_import_slices<'a, B>(
    linked_session: &mut GbaLinkedSession,
    plan_import_batches: &[B],
    plan_import_summary: &GbaMachineArm7tdmiBulkMemoryPlanImportSummary,
    prepared_entry_import_batches: impl IntoIterator<
        Item = (
            &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
            &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
            &'a [GbaMachineArm7tdmiPreparedControlEntryImport],
        ),
    >,
    static_publication_filter: RuntimeGbaLinkedSessionStaticPreparedPublicationFilter,
    import_context: &str,
) -> Result<emulation_session_orchestrator::GbaLinkedSessionStaticPreparedPayloadPublicationStats, String>
where
    B: AsRef<[GbaMachineArm7tdmiBulkMemoryPlanImport]> + Sync,
{
    let filtered_plan_import_batches = if static_publication_filter.includes_bulk_memory_plans() {
        plan_import_batches
    } else {
        &[]
    };
    let filtered_prepared_entry_import_batches = prepared_entry_import_batches
        .into_iter()
        .map(|(register_entries, block_memory_entries, control_entries)| {
            (
                filtered_static_prepared_register_entries(register_entries, static_publication_filter),
                filtered_static_prepared_block_memory_entries(block_memory_entries, static_publication_filter),
                filtered_static_prepared_control_entries(control_entries, static_publication_filter),
            )
        });
    let stats = linked_session
        .publish_static_arm7tdmi_prepared_payload_and_bulk_memory_plan_batch_slices_with_summary_for_all_machines_with_stats(
            filtered_plan_import_batches,
            plan_import_summary,
            filtered_prepared_entry_import_batches,
        )
        .map_err(|error| {
            format!(
                "Live linked GBA session {import_context} effect graph static publication failed: {}",
                error.message()
            )
        })?;

    Ok(stats)
}

fn filtered_static_prepared_register_entries<'a>(
    register_entries: &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
    static_publication_filter: RuntimeGbaLinkedSessionStaticPreparedPublicationFilter,
) -> &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport] {
    if static_publication_filter.includes_register_entries() {
        register_entries
    } else {
        &[]
    }
}

fn filtered_static_prepared_block_memory_entries<'a>(
    block_memory_entries: &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    static_publication_filter: RuntimeGbaLinkedSessionStaticPreparedPublicationFilter,
) -> &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport] {
    if static_publication_filter.includes_block_memory_entries() {
        block_memory_entries
    } else {
        &[]
    }
}

fn filtered_static_prepared_control_entries<'a>(
    control_entries: &'a [GbaMachineArm7tdmiPreparedControlEntryImport],
    static_publication_filter: RuntimeGbaLinkedSessionStaticPreparedPublicationFilter,
) -> &'a [GbaMachineArm7tdmiPreparedControlEntryImport] {
    if static_publication_filter.includes_control_entries() {
        control_entries
    } else {
        &[]
    }
}

fn record_completed_effect_graph_refinement_publication_worker(
    effect_graph_refinement_worker: &mut Option<JoinHandle<RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome>>,
    diagnostics_accumulator: &mut RuntimeGbaLinkedSessionDiagnosticsAccumulator,
) -> Option<RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome> {
    if !effect_graph_refinement_worker
        .as_ref()
        .is_some_and(JoinHandle::is_finished)
    {
        return None;
    }

    if let Some(effect_graph_refinement_worker) = effect_graph_refinement_worker.take() {
        return record_effect_graph_refinement_publication_worker_join_result(effect_graph_refinement_worker.join(), diagnostics_accumulator);
    }

    None
}

fn record_effect_graph_refinement_publication_worker_join_result(
    join_result: std::thread::Result<RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome>,
    diagnostics_accumulator: &mut RuntimeGbaLinkedSessionDiagnosticsAccumulator,
) -> Option<RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome> {
    let Ok(outcome) = join_result else {
        return None;
    };

    diagnostics_accumulator.record_effect_graph_refinement_publication_complete(
        outcome.seed_address_count,
        outcome.seeded_sample_count,
        outcome.ignored_sample_count,
        outcome.build_elapsed_nanoseconds,
        outcome.published,
        outcome.skipped,
    );
    Some(outcome)
}

fn record_effect_graph_refinement_static_imports(
    linked_session: &mut GbaLinkedSession,
    diagnostics_accumulator: &mut RuntimeGbaLinkedSessionDiagnosticsAccumulator,
    outcome: RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome,
    static_publication_filter: RuntimeGbaLinkedSessionStaticPreparedPublicationFilter,
) -> Result<(), String> {
    if !outcome.published {
        return Ok(());
    }
    let stats = record_effect_graph_static_imports(
        linked_session,
        outcome.prepared_publication_imports.as_view(),
        static_publication_filter,
        "refined",
    )?;
    diagnostics_accumulator.record_effect_graph_refinement_static_import_publication(stats);
    Ok(())
}

fn spawn_effect_graph_refinement_publication_worker(
    startup_effect_graph_publication: RuntimeGbaEffectGraphStartupSummaryPublication,
    rom_load_plan: Arc<RuntimeGbaCachedRomLoadPlan>,
    startup_static_publication_imports: RuntimeGbaEffectGraphPreparedPublicationImports,
    seed_addresses: RuntimeGbaEffectGraphSeedAddresses,
) -> Result<JoinHandle<RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome>, String> {
    thread::Builder::new()
        .name("gba-effect-refine".to_string())
        .stack_size(EFFECT_GRAPH_REFINEMENT_WORKER_THREAD_STACK_SIZE)
        .spawn(move || {
            if !startup_effect_graph_publication.can_publish_refined_analysis() {
                return RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome {
                    skipped: true,
                    published: startup_effect_graph_publication.refined_analysis_is_published(),
                    ..RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome::default()
                };
            }

            let build_started_at = Instant::now();
            let refined_analysis =
                build_runtime_gba_effect_graph_seeded_refined_startup_analysis_from_seed_addresses(rom_load_plan.visible_rom_bytes(), None, seed_addresses);
            let build_elapsed_nanoseconds = saturating_nanoseconds(build_started_at.elapsed());
            let seed_addresses = refined_analysis.seed_addresses();
            let prepared_publication_imports =
                RuntimeGbaEffectGraphPreparedPublicationImports::from_refined_analysis_overlaying_base_publication_with_seeded_baseline_packages(
                    refined_analysis.startup_analysis(),
                    startup_effect_graph_publication.baseline_analysis(),
                    startup_static_publication_imports,
                    seed_addresses.arm_seed_block_start_addresses(),
                    seed_addresses.thumb_seed_block_start_addresses(),
                );
            RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome {
                seed_address_count: seed_addresses.unique_seed_address_count(),
                seeded_sample_count: seed_addresses.seeded_sample_count(),
                ignored_sample_count: seed_addresses.ignored_sample_count(),
                build_elapsed_nanoseconds,
                prepared_publication_imports,
                published: startup_effect_graph_publication.publish_refined_analysis(refined_analysis.into_startup_analysis()),
                skipped: false,
            }
        })
        .map_err(|error| format!("Failed to spawn GBA effect graph refinement worker: {error}"))
}

fn saturating_nanoseconds(duration: Duration) -> u64 {
    duration.as_nanos().min(u128::from(u64::MAX)) as u64
}

fn publish_mixed_audio_samples(
    audio_callback: Option<&RuntimeGbaLinkedSessionAudioCallback>,
    step_outcome: &GbaLinkedSessionStepOutcome,
    mixed_audio_samples: &mut Vec<GbaAudioStereoSample>,
) {
    let Some(audio_callback) = audio_callback else {
        return;
    };

    mix_machine_audio_samples(step_outcome, mixed_audio_samples);
    if !mixed_audio_samples.is_empty() {
        audio_callback(mixed_audio_samples);
    }
}

fn mix_machine_audio_samples(
    step_outcome: &GbaLinkedSessionStepOutcome,
    mixed_audio_samples: &mut Vec<GbaAudioStereoSample>,
) {
    mixed_audio_samples.clear();
    let max_sample_count = step_outcome
        .machine_step_outcomes()
        .iter()
        .map(|machine_step_outcome| {
            machine_step_outcome
                .audio_step_outcome()
                .produced_stereo_samples()
                .len()
        })
        .max()
        .unwrap_or(0);
    if max_sample_count == 0 {
        return;
    }

    mixed_audio_samples.reserve(max_sample_count);
    for sample_index in 0..max_sample_count {
        let mut mixed_left_sample = 0i32;
        let mut mixed_right_sample = 0i32;

        for machine_step_outcome in step_outcome.machine_step_outcomes() {
            if let Some(sample) = machine_step_outcome
                .audio_step_outcome()
                .produced_stereo_samples()
                .get(sample_index)
            {
                mixed_left_sample += i32::from(sample.left());
                mixed_right_sample += i32::from(sample.right());
            }
        }

        mixed_audio_samples.push(GbaAudioStereoSample::new(clamp_i16(mixed_left_sample), clamp_i16(mixed_right_sample)));
    }
}

fn clamp_i16(sample: i32) -> i16 {
    sample.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

fn write_diagnostics_snapshot(
    frame_state: &Arc<RwLock<RuntimeGbaLinkedSessionRawFrameState>>,
    diagnostics_snapshot: RuntimeGbaLinkedSessionDiagnosticsSnapshot,
) {
    if let Ok(mut frame_state) = frame_state.write() {
        frame_state.diagnostics_snapshot = diagnostics_snapshot;
    }
}

fn write_worker_error(
    frame_state: &Arc<RwLock<RuntimeGbaLinkedSessionRawFrameState>>,
    request_repaint: &Arc<dyn Fn() + Send + Sync>,
    worker_error_message: String,
) {
    if let Ok(mut frame_state) = frame_state.write() {
        frame_state.worker_error_message = Some(worker_error_message);
    }
    (request_repaint.as_ref())();
}

fn write_completed_frame_publications(
    frame_state: &Arc<RwLock<RuntimeGbaLinkedSessionRawFrameState>>,
    request_repaint: &Arc<dyn Fn() + Send + Sync>,
    completed_frame_publications: &[emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication],
) -> RuntimeGbaLinkedSessionFramePublicationOutcome {
    let mut outcome = RuntimeGbaLinkedSessionFramePublicationOutcome {
        attempted_frame_count: completed_frame_publications.len() as u64,
        ..RuntimeGbaLinkedSessionFramePublicationOutcome::default()
    };

    if completed_frame_publications.is_empty() {
        return outcome;
    }

    let Ok(mut frame_state) = frame_state.write() else {
        outcome.lock_miss_batch_count = 1;
        return outcome;
    };

    for completed_frame_publication in completed_frame_publications {
        let console_index = completed_frame_publication.console_index();
        let Some(console_frame_slots) = frame_state.console_frame_slots.get_mut(console_index) else {
            outcome.missing_console_slot_count = outcome.missing_console_slot_count.saturating_add(1);
            continue;
        };
        let Some(writable_published_frame_slot_index) =
            find_writable_published_frame_slot_index(&console_frame_slots.published_frames, console_frame_slots.published_frame_slot_index)
        else {
            outcome.busy_frame_slot_count = outcome.busy_frame_slot_count.saturating_add(1);
            continue;
        };
        let Some(staged_published_frame) = Arc::get_mut(&mut console_frame_slots.published_frames[writable_published_frame_slot_index]) else {
            outcome.borrowed_frame_slot_count = outcome.borrowed_frame_slot_count.saturating_add(1);
            continue;
        };

        staged_published_frame.sync_from_visible_frame(completed_frame_publication.completed_frame().visible_frame());
        console_frame_slots.published_frame_slot_index = writable_published_frame_slot_index;
        frame_state.published_frames[console_index] = Arc::clone(&console_frame_slots.published_frames[writable_published_frame_slot_index]);
        outcome.written_frame_count = outcome.written_frame_count.saturating_add(1);
    }

    if !outcome.wrote_any_frame() {
        return outcome;
    }

    frame_state.frame_serial = frame_state.frame_serial.saturating_add(1);
    drop(frame_state);
    (request_repaint.as_ref())();
    outcome
}

fn find_writable_published_frame_slot_index<Frame>(
    published_frames: &[Arc<Frame>; FRAME_BUFFER_SLOT_COUNT],
    published_frame_slot_index: usize,
) -> Option<usize> {
    for frame_slot_index in 0..FRAME_BUFFER_SLOT_COUNT {
        if frame_slot_index == published_frame_slot_index {
            continue;
        }

        if Arc::strong_count(&published_frames[frame_slot_index]) == 1 {
            return Some(frame_slot_index);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::{
        RuntimeGbaLinkedSessionPreparedExecutionMode, RuntimeGbaLinkedSessionStaticPreparedPublicationFilter,
        effect_graph_refinement_seed_addresses_are_refined_published, effect_graph_refinement_seed_addresses_match_last_publication,
        effect_graph_refinement_seed_window_from_samples, find_writable_published_frame_slot_index, startup_static_prepared_entry_publication_exceeds_budget,
    };
    use crate::runtime_gba_linked_session_diagnostics::RuntimeGbaEffectGraphStartupSummarySample;
    use crate::{
        RuntimeGbaEffectGraphSeedAddresses, RuntimeGbaEffectGraphStartupSummaryPublication, build_runtime_gba_effect_graph_startup_analysis,
        build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses,
    };
    use emulation_common_effect_graph_representations::EffectInstructionSet;
    use std::sync::Arc;

    #[test]
    fn writable_frame_slot_skips_the_current_slot_and_prefers_unshared_slots() {
        let published_frames = std::array::from_fn(|slot_index| Arc::new(slot_index));

        let writable_slot_index = find_writable_published_frame_slot_index(&published_frames, 0);

        assert_eq!(writable_slot_index, Some(1));
    }

    #[test]
    fn writable_frame_slot_returns_none_when_every_alternate_slot_is_shared() {
        let published_frames = std::array::from_fn(|slot_index| Arc::new(slot_index));
        let _held_slot_one = Arc::clone(&published_frames[1]);
        let _held_slot_two = Arc::clone(&published_frames[2]);

        let writable_slot_index = find_writable_published_frame_slot_index(&published_frames, 0);

        assert_eq!(writable_slot_index, None);
    }

    #[test]
    fn effect_graph_refinement_seed_addresses_match_last_publication_only_for_same_window() {
        let first = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples(
            &[RuntimeGbaEffectGraphStartupSummarySample::new_for_test(
                0x0800_0002,
                EffectInstructionSet::ARM7TDMI_THUMB,
                7,
            )],
            16,
        );
        let same = first.clone();
        let same_addresses_different_counts = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples(
            &[RuntimeGbaEffectGraphStartupSummarySample::new_for_test(
                0x0800_0002,
                EffectInstructionSet::ARM7TDMI_THUMB,
                99,
            )],
            16,
        );
        let different = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples(
            &[RuntimeGbaEffectGraphStartupSummarySample::new_for_test(
                0x0800_0004,
                EffectInstructionSet::ARM7TDMI_THUMB,
                7,
            )],
            16,
        );

        assert!(!effect_graph_refinement_seed_addresses_match_last_publication(&first, &None));
        assert!(effect_graph_refinement_seed_addresses_match_last_publication(&same, &Some(first)));
        assert!(effect_graph_refinement_seed_addresses_match_last_publication(
            &same_addresses_different_counts,
            &Some(same.clone())
        ));
        assert!(!effect_graph_refinement_seed_addresses_match_last_publication(&different, &Some(same)));
    }

    #[test]
    fn effect_graph_refinement_seed_addresses_are_refined_published_only_after_refined_coverage() {
        let seed_addresses = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples(
            &[RuntimeGbaEffectGraphStartupSummarySample::new_for_test(
                0x0800_0002,
                EffectInstructionSet::ARM7TDMI_THUMB,
                7,
            )],
            16,
        );
        let mut rom_bytes = vec![0u8; 16];
        rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
        let publication =
            RuntimeGbaEffectGraphStartupSummaryPublication::new(Arc::new(build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()))));

        assert!(!effect_graph_refinement_seed_addresses_are_refined_published(&publication, &seed_addresses));

        assert!(
            publication.publish_refined_analysis(build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(
                &rom_bytes,
                Some(rom_bytes.len()),
                &[],
                &[0x0800_0002]
            ))
        );

        assert!(effect_graph_refinement_seed_addresses_are_refined_published(&publication, &seed_addresses));
    }

    #[test]
    fn effect_graph_refinement_seed_window_accepts_one_hot_miss_pc() {
        let miss_samples = [RuntimeGbaEffectGraphStartupSummarySample::new_for_test(
            0x0800_0002,
            EffectInstructionSet::ARM7TDMI_THUMB,
            300,
        )];

        let seed_window = effect_graph_refinement_seed_window_from_samples(&miss_samples, &[], &[], 300, 16)
            .expect("one hot miss PC should be enough to refine a direct-safe fallback path");

        assert!(seed_window.includes_miss_samples);
        assert_eq!(seed_window.seed_addresses.thumb_seed_block_start_addresses(), &[0x0800_0002]);
        assert_eq!(seed_window.seed_addresses.arm_seed_block_start_addresses(), &[]);
        assert_eq!(seed_window.seed_addresses.seeded_sample_count(), 300);
    }

    #[test]
    fn effect_graph_refinement_seed_window_rejects_cold_single_miss_pc() {
        let miss_samples = [RuntimeGbaEffectGraphStartupSummarySample::new_for_test(
            0x0800_0002,
            EffectInstructionSet::ARM7TDMI_THUMB,
            32,
        )];

        assert!(effect_graph_refinement_seed_window_from_samples(&miss_samples, &[], &[], 32, 16).is_none());
    }

    #[test]
    fn startup_static_prepared_entry_publication_budget_caps_full_rom_imports() {
        assert!(!startup_static_prepared_entry_publication_exceeds_budget(128, 64, 16));
        assert!(startup_static_prepared_entry_publication_exceeds_budget(256 * 1024, 1, 0));
        assert!(startup_static_prepared_entry_publication_exceeds_budget(usize::MAX, 1, 1));
    }

    #[test]
    fn default_prepared_mode_admits_static_entries_but_keeps_bulk_plans_quarantined_for_live_sessions() {
        assert_eq!(
            RuntimeGbaLinkedSessionPreparedExecutionMode::Enabled.live_startup_static_publication_filter(1),
            RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::All
        );
        assert_eq!(
            RuntimeGbaLinkedSessionPreparedExecutionMode::Enabled.live_startup_static_publication_filter(4),
            RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::All
        );
        assert!(RuntimeGbaLinkedSessionPreparedExecutionMode::Enabled.static_publication_enabled());
        assert!(
            !RuntimeGbaLinkedSessionPreparedExecutionMode::Enabled
                .live_startup_static_publication_filter(4)
                .includes_bulk_memory_plans()
        );
        assert_eq!(
            RuntimeGbaLinkedSessionPreparedExecutionMode::EnabledWithStaticBlockMemoryEntriesOnly.live_startup_static_publication_filter(4),
            RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::BlockMemoryEntriesOnly
        );
    }

    #[test]
    fn no_static_prepared_mode_skips_startup_analysis() {
        assert!(RuntimeGbaLinkedSessionPreparedExecutionMode::Enabled.startup_analysis_enabled());
        assert!(!RuntimeGbaLinkedSessionPreparedExecutionMode::EnabledWithoutStaticPublication.startup_analysis_enabled());
        assert!(!RuntimeGbaLinkedSessionPreparedExecutionMode::Disabled.startup_analysis_enabled());
    }

    #[test]
    fn static_all_publication_keeps_bulk_memory_plans_quarantined() {
        assert!(!RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::All.includes_bulk_memory_plans());
        assert!(RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::All.includes_register_entries());
        assert!(RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::All.includes_block_memory_entries());
        assert!(RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::All.includes_control_entries());
        assert!(RuntimeGbaLinkedSessionStaticPreparedPublicationFilter::BulkMemoryPlansOnly.includes_bulk_memory_plans());
    }
}
