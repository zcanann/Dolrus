use crate::RuntimeGbaLinkedSessionPublishedFrame;
use crate::runtime_gba_linked_machine_stepper::RuntimeGbaLinkedMachineStepper;
use crate::runtime_gba_linked_session_diagnostics::{
    RuntimeGbaEffectGraphStartupSummarySample, RuntimeGbaEffectGraphStartupSummaryShapeSample, RuntimeGbaLinkedSessionDiagnosticsAccumulator,
    RuntimeGbaLinkedSessionDiagnosticsSnapshot,
};
use crate::runtime_gba_linked_session_step_window::{RuntimeGbaLinkedSessionStepBoundaryState, RuntimeGbaLinkedSessionStepWindowPolicy};
use crate::runtime_gba_rom_load_plan_cache::{load_cached_rom_load_plan_from_path, load_cached_rom_startup_effect_graph_analysis_from_path};
use crate::{
    RuntimeGbaEffectGraphRefinementProjection, RuntimeGbaEffectGraphSeedAddresses, RuntimeGbaEffectGraphStartupAnalysis,
    RuntimeGbaEffectGraphStartupSummaryPublication, build_runtime_gba_effect_graph_refined_startup_analysis_from_samples,
    build_runtime_gba_effect_graph_seeded_refined_startup_analysis_from_samples,
};
use common_errors::DolrusError;
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph::{EffectGraphExecutableSpanEntryKind, EffectGraphExecutableSpanRecord, EffectGraphSummaryRecord, EffectInstructionSet};
use emulation_gba_audio::GbaAudioStereoSample;
use emulation_gba_cartridge::GbaCartridgeRomLoadPlan;
use emulation_gba_machine::{
    GbaMachineArm7tdmiRomBlockWarmupCandidate, GbaMachineArm7tdmiSharedRomBlockCache, GbaMachineArm7tdmiSharedRomDecodeCache, GbaMachineStepCollection,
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
const EFFECT_GRAPH_REFINEMENT_MIN_MISS_SAMPLE_COUNT: u64 = 1_024;
const EFFECT_GRAPH_REFINEMENT_MIN_UNIQUE_MISS_SAMPLE_COUNT: usize = 8;
const EFFECT_GRAPH_REFINEMENT_MIN_SEEDED_MISS_SAMPLE_COUNT: u64 = 64;
const EFFECT_GRAPH_REFINEMENT_MAX_PREWARM_CANDIDATE_COUNT: usize = 64;
const EFFECT_GRAPH_STARTUP_MAX_PREWARM_CANDIDATE_COUNT: usize = 64;
const EFFECT_GRAPH_HOT_SUMMARY_INITIAL_PREWARM_CANDIDATE_COUNT: usize = 16;
const EFFECT_GRAPH_HOT_SUMMARY_INITIAL_PREWARM_MIN_HIT_COUNT: u64 = 8;
const EFFECT_GRAPH_HOT_SUMMARY_PREWARM_MIN_HIT_DELTA: u64 = 64;
const EFFECT_GRAPH_HOT_SUMMARY_PREWARM_MIN_UNIQUE_SAMPLE_COUNT: usize = 4;

pub type RuntimeGbaLinkedSessionAudioCallback = Arc<dyn Fn(&[GbaAudioStereoSample]) + Send + Sync>;

static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);
const GBA_EXECUTION_DIAGNOSTICS_ENV_VAR: &str = "DOLRUS_GBA_EXEC_DIAGNOSTICS";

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
    prewarm_candidates: Vec<GbaMachineArm7tdmiRomBlockWarmupCandidate>,
    published: bool,
    skipped: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RuntimeGbaEffectGraphPrewarmCandidate {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    instruction_count: u32,
    has_memory_effect: bool,
    starts_at_memory_effect: bool,
    runtime_hit_count: u64,
}

impl RuntimeGbaEffectGraphPrewarmCandidate {
    const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        instruction_count: u32,
        has_memory_effect: bool,
        starts_at_memory_effect: bool,
    ) -> Self {
        Self {
            instruction_address,
            execution_mode,
            instruction_count,
            has_memory_effect,
            starts_at_memory_effect,
            runtime_hit_count: 0,
        }
    }

    const fn with_runtime_hit_count(
        mut self,
        runtime_hit_count: u64,
    ) -> Self {
        self.runtime_hit_count = runtime_hit_count;
        self
    }

    const fn dedup_key(self) -> (u32, u8) {
        (self.instruction_address, arm_execution_mode_dedup_key(self.execution_mode))
    }

    fn into_warmup_candidate(self) -> GbaMachineArm7tdmiRomBlockWarmupCandidate {
        let candidate = GbaMachineArm7tdmiRomBlockWarmupCandidate::new(
            self.instruction_address,
            self.execution_mode,
            u16::try_from(self.instruction_count).unwrap_or(u16::MAX),
        );
        if self.starts_at_memory_effect {
            candidate.with_memory_effect_start()
        } else {
            candidate
        }
    }
}

pub struct RuntimeGbaLinkedSession {
    primary_rom_path: PathBuf,
    rom_load_plan: Arc<GbaCartridgeRomLoadPlan>,
    startup_effect_graph_publication: RuntimeGbaEffectGraphStartupSummaryPublication,
    raw_frame_state: Arc<RwLock<RuntimeGbaLinkedSessionRawFrameState>>,
    pressed_keys_mask: Arc<AtomicU16>,
    stop_requested: Arc<AtomicBool>,
    worker_thread: Option<JoinHandle<()>>,
}

impl RuntimeGbaLinkedSession {
    pub fn load_repeated_rom_path(
        rom_path: &Path,
        machine_count: usize,
        request_repaint: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, DolrusError> {
        Self::load_repeated_rom_path_with_step_collection(rom_path, machine_count, request_repaint, GbaMachineStepCollection::live_playback())
    }

    pub fn load_repeated_rom_path_with_step_collection(
        rom_path: &Path,
        machine_count: usize,
        request_repaint: Arc<dyn Fn() + Send + Sync>,
        step_collection: GbaMachineStepCollection,
    ) -> Result<Self, DolrusError> {
        Self::load_repeated_rom_path_with_step_collection_and_audio_callback(rom_path, machine_count, request_repaint, step_collection, None)
    }

    pub fn load_repeated_rom_path_with_step_collection_and_audio_callback(
        rom_path: &Path,
        machine_count: usize,
        request_repaint: Arc<dyn Fn() + Send + Sync>,
        step_collection: GbaMachineStepCollection,
        audio_callback: Option<RuntimeGbaLinkedSessionAudioCallback>,
    ) -> Result<Self, DolrusError> {
        let rom_load_plan = load_cached_rom_load_plan_from_path(rom_path)?;
        let startup_effect_graph_analysis = load_cached_rom_startup_effect_graph_analysis_from_path(rom_path)?;
        let startup_effect_graph_publication = RuntimeGbaEffectGraphStartupSummaryPublication::new(startup_effect_graph_analysis);
        let session_id = SessionId(NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed));
        let machine_load_requests = (0..machine_count)
            .map(|_| Some(emulation_gba_loader::GbaProgramLoadRequest::new().with_cartridge_rom_load_plan(rom_load_plan.as_ref())))
            .collect::<Vec<_>>();
        let mut linked_session = GbaLinkedSession::from_machine_count_and_optional_program_load_requests(session_id, machine_count, &machine_load_requests)?;
        linked_session.set_shared_arm7tdmi_rom_decode_cache_for_all_machines(Arc::new(GbaMachineArm7tdmiSharedRomDecodeCache::new()))?;
        linked_session.set_shared_arm7tdmi_rom_block_cache_for_all_machines(Arc::new(GbaMachineArm7tdmiSharedRomBlockCache::new()))?;
        linked_session.set_execution_diagnostics_enabled_for_all_machines(execution_diagnostics_requested())?;
        linked_session.set_arm7tdmi_performance_counters_enabled_for_all_machines(step_collection.collect_arm7tdmi_performance_counters())?;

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
        let worker_thread = Some(spawn_linked_session_worker(
            linked_session,
            startup_effect_graph_publication.clone(),
            rom_load_plan.clone(),
            request_repaint,
            raw_frame_state.clone(),
            pressed_keys_mask.clone(),
            stop_requested.clone(),
            step_collection,
            audio_callback,
        ));

        Ok(Self {
            primary_rom_path: rom_path.to_path_buf(),
            rom_load_plan,
            startup_effect_graph_publication,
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

    pub fn startup_effect_graph_refinement_is_published(&self) -> bool {
        self.startup_effect_graph_publication
            .refined_analysis_is_published()
    }

    pub fn effect_graph_refinement_projection_from_diagnostics_snapshot(
        &self,
        diagnostics_snapshot: &RuntimeGbaLinkedSessionDiagnosticsSnapshot,
    ) -> Option<RuntimeGbaEffectGraphRefinementProjection> {
        let miss_samples = diagnostics_snapshot.effect_graph_startup_summary_miss_samples();
        if miss_samples.is_empty() {
            return None;
        }
        if self.startup_effect_graph_refinement_is_published() {
            return Some(self.effect_graph_refinement_projection_for_current_analysis(miss_samples));
        }

        let refined_analysis = build_runtime_gba_effect_graph_refined_startup_analysis_from_samples(self.rom_load_plan.visible_rom_bytes(), None, miss_samples);
        Some(refined_analysis.project_startup_summary_samples(miss_samples))
    }

    pub fn publish_effect_graph_refinement_from_diagnostics_snapshot(
        &self,
        diagnostics_snapshot: &RuntimeGbaLinkedSessionDiagnosticsSnapshot,
    ) -> Option<RuntimeGbaEffectGraphRefinementProjection> {
        let miss_samples = diagnostics_snapshot.effect_graph_startup_summary_miss_samples();
        if miss_samples.is_empty() {
            return None;
        }
        if self.startup_effect_graph_refinement_is_published() {
            return Some(self.effect_graph_refinement_projection_for_current_analysis(miss_samples));
        }

        let refined_analysis = build_runtime_gba_effect_graph_refined_startup_analysis_from_samples(self.rom_load_plan.visible_rom_bytes(), None, miss_samples);
        let projection = refined_analysis.project_startup_summary_samples(miss_samples);
        self.startup_effect_graph_publication
            .publish_refined_analysis(refined_analysis.into_startup_analysis());
        Some(projection)
    }

    fn effect_graph_refinement_projection_for_current_analysis(
        &self,
        miss_samples: &[RuntimeGbaEffectGraphStartupSummarySample],
    ) -> RuntimeGbaEffectGraphRefinementProjection {
        let seed_addresses = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples(miss_samples, self.rom_load_plan.visible_rom_bytes().len());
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
    rom_load_plan: Arc<GbaCartridgeRomLoadPlan>,
    request_repaint: Arc<dyn Fn() + Send + Sync>,
    frame_state: Arc<RwLock<RuntimeGbaLinkedSessionRawFrameState>>,
    pressed_keys_mask: Arc<AtomicU16>,
    stop_requested: Arc<AtomicBool>,
    step_collection: GbaMachineStepCollection,
    audio_callback: Option<RuntimeGbaLinkedSessionAudioCallback>,
) -> JoinHandle<()> {
    thread::spawn(move || {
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
}

fn run_linked_session_worker(
    linked_session: &mut GbaLinkedSession,
    startup_effect_graph_publication: &RuntimeGbaEffectGraphStartupSummaryPublication,
    rom_load_plan: &Arc<GbaCartridgeRomLoadPlan>,
    request_repaint: &Arc<dyn Fn() + Send + Sync>,
    frame_state: &Arc<RwLock<RuntimeGbaLinkedSessionRawFrameState>>,
    pressed_keys_mask: &Arc<AtomicU16>,
    stop_requested: &Arc<AtomicBool>,
    step_collection: GbaMachineStepCollection,
    audio_callback: Option<&RuntimeGbaLinkedSessionAudioCallback>,
) -> Result<(), String> {
    let console_count = linked_session.topology_summary().console_handles().len();
    let mut machine_stepper =
        RuntimeGbaLinkedMachineStepper::new(console_count).map_err(|error| format!("Failed to create live linked GBA machine stepper: {}", error.message()))?;
    let step_window_policy = RuntimeGbaLinkedSessionStepWindowPolicy::live_desktop(console_count);
    let mut accumulated_cycles = f64::from(GBA_VISIBLE_FRAME_CYCLE_COUNT);
    let mut diagnostics_accumulator = RuntimeGbaLinkedSessionDiagnosticsAccumulator::new(startup_effect_graph_publication.clone());
    let mut mixed_audio_samples = Vec::new();
    let mut last_step_instant = Instant::now();
    let mut last_pressed_keys_mask = GBA_KEY_MASK_NONE_PRESSED;
    let mut step_outcome = GbaLinkedSessionStepOutcome::default();
    let collect_public_step_diagnostics = step_collection.collect_public_step_diagnostics();
    let collect_effect_graph_refinement_samples = step_collection.collect_effect_graph_refinement_samples();
    let collect_arm7tdmi_performance_counters = step_collection.collect_arm7tdmi_performance_counters();
    let mut effect_graph_refinement_worker = None;
    let mut last_hot_summary_prewarm_hit_count = 0u64;
    record_effect_graph_startup_candidate_prewarm(
        linked_session,
        startup_effect_graph_publication.current_analysis(),
        &mut diagnostics_accumulator,
    )?;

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
                .step_into_with_machine_stepper_and_collection(step_cycle_count, &mut step_outcome, &mut machine_stepper, step_collection)
                .map_err(|error| format!("Live linked GBA session stepping failed: {}", error.message()))?;
            if collect_public_step_diagnostics {
                diagnostics_accumulator.record_linked_stepper(machine_stepper.drain_diagnostics());
                if let Some(machine_step_outcome) = step_outcome.machine_step_outcome(0) {
                    let machine = linked_session
                        .machine(0)
                        .map_err(|error| format!("Live linked GBA session diagnostic machine lookup failed: {}", error.message()))?;
                    diagnostics_accumulator.record_step(machine, machine_step_outcome);
                }
            } else if collect_effect_graph_refinement_samples {
                let machine = linked_session
                    .machine(0)
                    .map_err(|error| format!("Live linked GBA session effect graph sampler machine lookup failed: {}", error.message()))?;
                diagnostics_accumulator.record_effect_graph_runtime_sample(machine);
            }
            if collect_arm7tdmi_performance_counters {
                let mut all_machine_arm7tdmi_performance_counters = Vec::with_capacity(console_count);
                for machine_index in 0..console_count {
                    let machine = linked_session
                        .machine(machine_index)
                        .map_err(|error| format!("Live linked GBA session diagnostic machine {machine_index} lookup failed: {}", error.message()))?;
                    let arm7tdmi_performance_counters = machine.arm7tdmi_performance_counters();
                    if machine_index == 0 {
                        diagnostics_accumulator.record_primary_machine_arm7tdmi_performance_counters(arm7tdmi_performance_counters);
                    }
                    all_machine_arm7tdmi_performance_counters.push(arm7tdmi_performance_counters);
                }
                diagnostics_accumulator.record_all_machine_arm7tdmi_performance_counters(all_machine_arm7tdmi_performance_counters);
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
                record_effect_graph_refinement_candidate_prewarm(linked_session, outcome, &mut diagnostics_accumulator)?;
            }
            diagnostics_accumulator.refresh_effect_graph_refinement_publication_state(effect_graph_refinement_worker.is_some());
            let diagnostics_snapshot = diagnostics_accumulator.snapshot();
            record_effect_graph_hot_summary_candidate_prewarm(
                linked_session,
                startup_effect_graph_publication.current_analysis(),
                &diagnostics_snapshot,
                &mut diagnostics_accumulator,
                &mut last_hot_summary_prewarm_hit_count,
            )?;
            if collect_effect_graph_refinement_samples
                && effect_graph_refinement_worker.is_none()
                && startup_effect_graph_publication.can_publish_refined_analysis()
                && diagnostics_snapshot.effect_graph_startup_summary_miss_count() >= EFFECT_GRAPH_REFINEMENT_MIN_MISS_SAMPLE_COUNT
                && diagnostics_snapshot
                    .effect_graph_startup_summary_miss_samples()
                    .len()
                    >= EFFECT_GRAPH_REFINEMENT_MIN_UNIQUE_MISS_SAMPLE_COUNT
            {
                let seed_addresses = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples(
                    diagnostics_snapshot.effect_graph_startup_summary_miss_samples(),
                    rom_load_plan.visible_rom_bytes().len(),
                );
                if seed_addresses.unique_seed_address_count() == 0 {
                    diagnostics_accumulator.record_effect_graph_refinement_publication_no_seed_window();
                } else if seed_addresses.seeded_sample_count() < EFFECT_GRAPH_REFINEMENT_MIN_SEEDED_MISS_SAMPLE_COUNT {
                    diagnostics_accumulator.record_effect_graph_refinement_publication_insufficient_seed_window();
                } else {
                    diagnostics_accumulator.record_effect_graph_refinement_publication_spawn(
                        seed_addresses.unique_seed_address_count(),
                        seed_addresses.seeded_sample_count(),
                        seed_addresses.ignored_sample_count(),
                    );
                    effect_graph_refinement_worker = Some(spawn_effect_graph_refinement_publication_worker(
                        startup_effect_graph_publication.clone(),
                        rom_load_plan.clone(),
                        diagnostics_snapshot
                            .effect_graph_startup_summary_miss_samples()
                            .to_vec(),
                        diagnostics_snapshot
                            .effect_graph_startup_summary_hit_samples()
                            .to_vec(),
                        diagnostics_snapshot
                            .effect_graph_startup_summary_shape_samples()
                            .to_vec(),
                    ));
                }
                diagnostics_accumulator.clear_effect_graph_startup_summary_miss_samples();
            }
            diagnostics_accumulator.refresh_effect_graph_refinement_publication_state(effect_graph_refinement_worker.is_some());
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
            record_effect_graph_refinement_candidate_prewarm(linked_session, outcome, &mut diagnostics_accumulator)?;
        }
        diagnostics_accumulator.refresh_effect_graph_refinement_publication_state(false);
        write_diagnostics_snapshot(frame_state, diagnostics_accumulator.snapshot());
    }

    Ok(())
}

fn record_effect_graph_startup_candidate_prewarm(
    linked_session: &mut GbaLinkedSession,
    analysis: &RuntimeGbaEffectGraphStartupAnalysis,
    diagnostics_accumulator: &mut RuntimeGbaLinkedSessionDiagnosticsAccumulator,
) -> Result<(), String> {
    let prewarm_candidates = effect_graph_prewarm_candidates(analysis, EFFECT_GRAPH_STARTUP_MAX_PREWARM_CANDIDATE_COUNT);
    if prewarm_candidates.is_empty() {
        return Ok(());
    }

    let warmup_outcome = linked_session
        .warm_arm7tdmi_rom_block_cache_for_all_machines_with_outcome(&prewarm_candidates)
        .map_err(|error| format!("Live linked GBA session startup effect graph ROM block prewarm failed: {}", error.message()))?;
    let prewarm_candidate_instruction_count = prewarm_candidates
        .iter()
        .map(|candidate| u64::from(candidate.effect_instruction_count()))
        .sum();
    let memory_tail_candidate_count = memory_tail_prewarm_candidate_count(&prewarm_candidates);
    diagnostics_accumulator.record_effect_graph_startup_prewarm(
        prewarm_candidates.len(),
        prewarm_candidate_instruction_count,
        memory_tail_candidate_count,
        warmup_outcome.success_count(),
        warmup_outcome.memory_tail_success_count(),
        warmup_outcome.memory_tail_direct_safe_success_count(),
        warmup_outcome.memory_tail_direct_safe_instruction_count(),
        warmup_outcome.memory_tail_direct_safe_max_instruction_count(),
    );

    Ok(())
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

fn record_effect_graph_refinement_candidate_prewarm(
    linked_session: &mut GbaLinkedSession,
    outcome: RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome,
    diagnostics_accumulator: &mut RuntimeGbaLinkedSessionDiagnosticsAccumulator,
) -> Result<(), String> {
    if !outcome.published || outcome.prewarm_candidates.is_empty() {
        return Ok(());
    }

    let warmup_outcome = linked_session
        .warm_arm7tdmi_rom_block_cache_for_all_machines_with_outcome(&outcome.prewarm_candidates)
        .map_err(|error| format!("Live linked GBA session effect graph ROM block prewarm failed: {}", error.message()))?;
    let prewarm_candidate_instruction_count = outcome
        .prewarm_candidates
        .iter()
        .map(|candidate| u64::from(candidate.effect_instruction_count()))
        .sum();
    let memory_tail_candidate_count = memory_tail_prewarm_candidate_count(&outcome.prewarm_candidates);
    diagnostics_accumulator.record_effect_graph_refinement_publication_prewarm(
        outcome.prewarm_candidates.len(),
        prewarm_candidate_instruction_count,
        memory_tail_candidate_count,
        warmup_outcome.success_count(),
        warmup_outcome.memory_tail_success_count(),
        warmup_outcome.memory_tail_direct_safe_success_count(),
        warmup_outcome.memory_tail_direct_safe_instruction_count(),
        warmup_outcome.memory_tail_direct_safe_max_instruction_count(),
    );

    Ok(())
}

fn record_effect_graph_hot_summary_candidate_prewarm(
    linked_session: &mut GbaLinkedSession,
    analysis: &RuntimeGbaEffectGraphStartupAnalysis,
    diagnostics_snapshot: &RuntimeGbaLinkedSessionDiagnosticsSnapshot,
    diagnostics_accumulator: &mut RuntimeGbaLinkedSessionDiagnosticsAccumulator,
    last_prewarm_hit_count: &mut u64,
) -> Result<bool, String> {
    let summary_hit_count = diagnostics_snapshot.effect_graph_startup_summary_hit_count();
    if !hot_summary_prewarm_should_run(
        summary_hit_count,
        diagnostics_snapshot
            .effect_graph_startup_summary_hit_samples()
            .len(),
        diagnostics_snapshot
            .effect_graph_startup_summary_shape_samples()
            .len(),
        *last_prewarm_hit_count,
    ) {
        return Ok(false);
    }

    let max_prewarm_candidate_count = if *last_prewarm_hit_count == 0 {
        EFFECT_GRAPH_HOT_SUMMARY_INITIAL_PREWARM_CANDIDATE_COUNT
    } else {
        EFFECT_GRAPH_REFINEMENT_MAX_PREWARM_CANDIDATE_COUNT
    };
    let prewarm_candidates = effect_graph_prewarm_candidates_for_analysis_and_hot_summary_shapes(
        analysis,
        diagnostics_snapshot.effect_graph_startup_summary_hit_samples(),
        diagnostics_snapshot.effect_graph_startup_summary_shape_samples(),
        max_prewarm_candidate_count,
    );
    if prewarm_candidates.is_empty() {
        *last_prewarm_hit_count = summary_hit_count;
        return Ok(false);
    }

    let warmup_outcome = linked_session
        .warm_arm7tdmi_rom_block_cache_for_all_machines_with_outcome(&prewarm_candidates)
        .map_err(|error| format!("Live linked GBA session hot effect graph ROM block prewarm failed: {}", error.message()))?;
    let prewarm_candidate_instruction_count = prewarm_candidates
        .iter()
        .map(|candidate| u64::from(candidate.effect_instruction_count()))
        .sum();
    let memory_tail_candidate_count = memory_tail_prewarm_candidate_count(&prewarm_candidates);
    diagnostics_accumulator.record_effect_graph_hot_summary_prewarm(
        prewarm_candidates.len(),
        prewarm_candidate_instruction_count,
        memory_tail_candidate_count,
        warmup_outcome.success_count(),
        warmup_outcome.memory_tail_success_count(),
        warmup_outcome.memory_tail_direct_safe_success_count(),
        warmup_outcome.memory_tail_direct_safe_instruction_count(),
        warmup_outcome.memory_tail_direct_safe_max_instruction_count(),
    );
    *last_prewarm_hit_count = summary_hit_count;
    Ok(true)
}

fn hot_summary_prewarm_should_run(
    summary_hit_count: u64,
    hit_sample_count: usize,
    shape_sample_count: usize,
    last_prewarm_hit_count: u64,
) -> bool {
    if hit_sample_count.saturating_add(shape_sample_count) < EFFECT_GRAPH_HOT_SUMMARY_PREWARM_MIN_UNIQUE_SAMPLE_COUNT {
        return false;
    }

    if last_prewarm_hit_count == 0 {
        return summary_hit_count >= EFFECT_GRAPH_HOT_SUMMARY_INITIAL_PREWARM_MIN_HIT_COUNT;
    }

    summary_hit_count.saturating_sub(last_prewarm_hit_count) >= EFFECT_GRAPH_HOT_SUMMARY_PREWARM_MIN_HIT_DELTA
}

fn memory_tail_prewarm_candidate_count(candidates: &[GbaMachineArm7tdmiRomBlockWarmupCandidate]) -> usize {
    candidates
        .iter()
        .filter(|candidate| candidate.starts_at_memory_effect())
        .count()
}

fn spawn_effect_graph_refinement_publication_worker(
    startup_effect_graph_publication: RuntimeGbaEffectGraphStartupSummaryPublication,
    rom_load_plan: Arc<GbaCartridgeRomLoadPlan>,
    miss_samples: Vec<RuntimeGbaEffectGraphStartupSummarySample>,
    hot_summary_hit_samples: Vec<RuntimeGbaEffectGraphStartupSummarySample>,
    hot_summary_shape_samples: Vec<RuntimeGbaEffectGraphStartupSummaryShapeSample>,
) -> JoinHandle<RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome> {
    thread::spawn(move || {
        if !startup_effect_graph_publication.can_publish_refined_analysis() {
            return RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome {
                skipped: true,
                published: startup_effect_graph_publication.refined_analysis_is_published(),
                ..RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome::default()
            };
        }

        let build_started_at = Instant::now();
        let refined_analysis =
            build_runtime_gba_effect_graph_seeded_refined_startup_analysis_from_samples(rom_load_plan.visible_rom_bytes(), None, &miss_samples);
        let build_elapsed_nanoseconds = saturating_nanoseconds(build_started_at.elapsed());
        let seed_addresses = refined_analysis.seed_addresses();
        let prewarm_candidates = effect_graph_prewarm_candidates_for_analysis_and_hot_summary_shapes(
            refined_analysis.startup_analysis(),
            &hot_summary_hit_samples,
            &hot_summary_shape_samples,
            EFFECT_GRAPH_REFINEMENT_MAX_PREWARM_CANDIDATE_COUNT,
        );
        let outcome = RuntimeGbaEffectGraphRefinementPublicationWorkerOutcome {
            seed_address_count: seed_addresses.unique_seed_address_count(),
            seeded_sample_count: seed_addresses.seeded_sample_count(),
            ignored_sample_count: seed_addresses.ignored_sample_count(),
            build_elapsed_nanoseconds,
            prewarm_candidates,
            published: startup_effect_graph_publication.publish_refined_analysis(refined_analysis.into_startup_analysis()),
            skipped: false,
        };

        outcome
    })
}

fn effect_graph_prewarm_candidates(
    analysis: &RuntimeGbaEffectGraphStartupAnalysis,
    max_candidate_count: usize,
) -> Vec<GbaMachineArm7tdmiRomBlockWarmupCandidate> {
    let mut candidates = Vec::new();
    collect_effect_graph_refinement_prewarm_candidates(analysis.arm_linear_bundle().executable_spans(), &mut candidates);
    collect_effect_graph_refinement_prewarm_candidates(analysis.thumb_linear_bundle().executable_spans(), &mut candidates);
    finalize_effect_graph_prewarm_candidates(candidates, max_candidate_count)
}

fn effect_graph_prewarm_candidates_for_analysis_and_hot_summary_shapes(
    analysis: &RuntimeGbaEffectGraphStartupAnalysis,
    hot_summary_hit_samples: &[RuntimeGbaEffectGraphStartupSummarySample],
    hot_summary_shape_samples: &[RuntimeGbaEffectGraphStartupSummaryShapeSample],
    max_candidate_count: usize,
) -> Vec<GbaMachineArm7tdmiRomBlockWarmupCandidate> {
    let mut candidates = Vec::new();
    for hot_summary_hit_sample in hot_summary_hit_samples {
        collect_effect_graph_summary_hit_sample_prewarm_candidates(analysis, *hot_summary_hit_sample, &mut candidates);
    }
    for hot_summary_shape_sample in hot_summary_shape_samples {
        collect_effect_graph_summary_record_prewarm_candidates_with_runtime_hit_count(
            hot_summary_shape_sample.summary_record(),
            hot_summary_shape_sample.count(),
            &mut candidates,
        );
    }
    collect_effect_graph_refinement_prewarm_candidates(analysis.arm_linear_bundle().executable_spans(), &mut candidates);
    collect_effect_graph_refinement_prewarm_candidates(analysis.thumb_linear_bundle().executable_spans(), &mut candidates);
    finalize_effect_graph_prewarm_candidates(candidates, max_candidate_count)
}

fn finalize_effect_graph_prewarm_candidates(
    mut candidates: Vec<RuntimeGbaEffectGraphPrewarmCandidate>,
    max_candidate_count: usize,
) -> Vec<GbaMachineArm7tdmiRomBlockWarmupCandidate> {
    sort_effect_graph_prewarm_candidates(&mut candidates);
    dedup_effect_graph_prewarm_candidates_by_key(&mut candidates);
    candidates
        .into_iter()
        .take(max_candidate_count)
        .map(RuntimeGbaEffectGraphPrewarmCandidate::into_warmup_candidate)
        .collect()
}

const fn arm_execution_mode_dedup_key(execution_mode: ArmExecutionMode) -> u8 {
    match execution_mode {
        ArmExecutionMode::Arm => 0,
        ArmExecutionMode::Thumb => 1,
    }
}

fn sort_effect_graph_prewarm_candidates(candidates: &mut [RuntimeGbaEffectGraphPrewarmCandidate]) {
    candidates.sort_by(|left, right| {
        right
            .has_memory_effect
            .cmp(&left.has_memory_effect)
            .then_with(|| right.runtime_hit_count.cmp(&left.runtime_hit_count))
            .then_with(|| right.starts_at_memory_effect.cmp(&left.starts_at_memory_effect))
            .then_with(|| right.instruction_count.cmp(&left.instruction_count))
            .then_with(|| left.instruction_address.cmp(&right.instruction_address))
            .then_with(|| {
                left.execution_mode
                    .instruction_width_bytes()
                    .cmp(&right.execution_mode.instruction_width_bytes())
            })
    });
}

fn dedup_effect_graph_prewarm_candidates_by_key(candidates: &mut Vec<RuntimeGbaEffectGraphPrewarmCandidate>) {
    let mut ranked_candidates = candidates.iter().copied().enumerate().collect::<Vec<_>>();
    ranked_candidates.sort_by(|(left_rank, left_candidate), (right_rank, right_candidate)| {
        left_candidate
            .dedup_key()
            .cmp(&right_candidate.dedup_key())
            .then_with(|| left_rank.cmp(right_rank))
    });
    ranked_candidates.dedup_by_key(|(_, candidate)| candidate.dedup_key());
    ranked_candidates.sort_by_key(|(rank, _)| *rank);

    candidates.clear();
    candidates.extend(ranked_candidates.into_iter().map(|(_, candidate)| candidate));
}

fn collect_effect_graph_refinement_prewarm_candidates(
    executable_spans: &[EffectGraphExecutableSpanRecord],
    candidates: &mut Vec<RuntimeGbaEffectGraphPrewarmCandidate>,
) {
    candidates.extend(executable_spans.iter().copied().filter_map(|executable_span| {
        let execution_mode = match executable_span.instruction_set() {
            EffectInstructionSet::ARM7TDMI_ARM => ArmExecutionMode::Arm,
            EffectInstructionSet::ARM7TDMI_THUMB => ArmExecutionMode::Thumb,
            _ => return None,
        };
        let instruction_address = u32::try_from(executable_span.entry_address()).ok()?;
        Some(RuntimeGbaEffectGraphPrewarmCandidate::new(
            instruction_address,
            execution_mode,
            executable_span.instruction_count(),
            executable_span.has_memory_effect(),
            executable_span.entry_kind() == EffectGraphExecutableSpanEntryKind::FirstMemoryEffect,
        ))
    }));
}

#[cfg(test)]
fn collect_effect_graph_summary_record_prewarm_candidates(
    summary_record: EffectGraphSummaryRecord,
    candidates: &mut Vec<RuntimeGbaEffectGraphPrewarmCandidate>,
) {
    collect_effect_graph_summary_record_prewarm_candidates_with_runtime_hit_count(summary_record, 0, candidates);
}

fn collect_effect_graph_summary_hit_sample_prewarm_candidates(
    analysis: &RuntimeGbaEffectGraphStartupAnalysis,
    sample: RuntimeGbaEffectGraphStartupSummarySample,
    candidates: &mut Vec<RuntimeGbaEffectGraphPrewarmCandidate>,
) {
    let execution_mode = match sample.instruction_set() {
        EffectInstructionSet::ARM7TDMI_ARM => ArmExecutionMode::Arm,
        EffectInstructionSet::ARM7TDMI_THUMB => ArmExecutionMode::Thumb,
        _ => return,
    };
    let Some(summary_hit) = analysis.summary_containing_address(u64::from(sample.instruction_address()), sample.instruction_set()) else {
        return;
    };
    let summary_record = summary_hit.summary_record();
    if !summary_record.is_straight_line_optimizable_candidate() {
        return;
    }
    let Some(byte_count) = summary_record
        .end_address_exclusive()
        .checked_sub(u64::from(sample.instruction_address()))
    else {
        return;
    };
    let instruction_count = u32::try_from(byte_count / u64::from(execution_mode.instruction_width_bytes()))
        .ok()
        .filter(|instruction_count| *instruction_count != 0)
        .unwrap_or(summary_record.instruction_count());
    let starts_at_memory_effect = summary_record
        .first_memory_effect_address()
        .is_some_and(|first_memory_effect_address| first_memory_effect_address == u64::from(sample.instruction_address()));

    candidates.push(
        RuntimeGbaEffectGraphPrewarmCandidate::new(
            sample.instruction_address(),
            execution_mode,
            instruction_count,
            summary_record.has_memory_effect(),
            starts_at_memory_effect,
        )
        .with_runtime_hit_count(sample.count()),
    );
}

fn collect_effect_graph_summary_record_prewarm_candidates_with_runtime_hit_count(
    summary_record: EffectGraphSummaryRecord,
    runtime_hit_count: u64,
    candidates: &mut Vec<RuntimeGbaEffectGraphPrewarmCandidate>,
) {
    if !summary_record.is_straight_line_optimizable_candidate() {
        return;
    }
    let execution_mode = match summary_record.instruction_set() {
        EffectInstructionSet::ARM7TDMI_ARM => ArmExecutionMode::Arm,
        EffectInstructionSet::ARM7TDMI_THUMB => ArmExecutionMode::Thumb,
        _ => return,
    };
    let Some(entry_address) = u32::try_from(summary_record.entry_address()).ok() else {
        return;
    };
    candidates.push(
        RuntimeGbaEffectGraphPrewarmCandidate::new(
            entry_address,
            execution_mode,
            summary_record.instruction_count(),
            summary_record.has_memory_effect(),
            false,
        )
        .with_runtime_hit_count(runtime_hit_count),
    );

    let Some(first_memory_effect_address) = summary_record.first_memory_effect_address() else {
        return;
    };
    if first_memory_effect_address == summary_record.entry_address() {
        return;
    }
    let Some(first_memory_effect_address_u32) = u32::try_from(first_memory_effect_address).ok() else {
        return;
    };
    let Some(byte_count) = summary_record
        .end_address_exclusive()
        .checked_sub(first_memory_effect_address)
    else {
        return;
    };
    let instruction_width_bytes = execution_mode.instruction_width_bytes() as u64;
    let instruction_count = u32::try_from(byte_count / instruction_width_bytes)
        .ok()
        .filter(|instruction_count| *instruction_count != 0)
        .unwrap_or(summary_record.instruction_count());
    candidates.push(
        RuntimeGbaEffectGraphPrewarmCandidate::new(
            first_memory_effect_address_u32,
            execution_mode,
            instruction_count,
            summary_record.has_memory_effect(),
            true,
        )
        .with_runtime_hit_count(runtime_hit_count),
    );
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
        RuntimeGbaEffectGraphPrewarmCandidate, collect_effect_graph_summary_hit_sample_prewarm_candidates,
        collect_effect_graph_summary_record_prewarm_candidates, dedup_effect_graph_prewarm_candidates_by_key, find_writable_published_frame_slot_index,
        hot_summary_prewarm_should_run, sort_effect_graph_prewarm_candidates,
    };
    use crate::{
        RuntimeGbaEffectGraphStartupSummarySample,
        runtime_gba_effect_graph_startup_analysis::{GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, build_runtime_gba_effect_graph_startup_analysis},
    };
    use emulation_arm_core::ArmExecutionMode;
    use emulation_common_effect_graph::{EffectGraphDependencyRange, EffectGraphSummaryRecord, EffectGraphSummaryStatus, EffectInstructionSet};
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
    fn effect_graph_prewarm_sort_prefers_memory_tail_candidates() {
        let mut candidates = [
            RuntimeGbaEffectGraphPrewarmCandidate::new(0x0800_0000, ArmExecutionMode::Thumb, 64, true, false),
            RuntimeGbaEffectGraphPrewarmCandidate::new(0x0800_0040, ArmExecutionMode::Thumb, 8, true, true),
            RuntimeGbaEffectGraphPrewarmCandidate::new(0x0800_0080, ArmExecutionMode::Thumb, 64, false, false),
        ];

        sort_effect_graph_prewarm_candidates(&mut candidates);

        assert_eq!(candidates[0].instruction_address, 0x0800_0040);
        assert_eq!(candidates[1].instruction_address, 0x0800_0000);
        assert_eq!(candidates[2].instruction_address, 0x0800_0080);
    }

    #[test]
    fn effect_graph_prewarm_sort_prefers_runtime_hot_candidates_before_static_tails() {
        let mut candidates = [
            RuntimeGbaEffectGraphPrewarmCandidate::new(0x0800_0000, ArmExecutionMode::Thumb, 64, true, true),
            RuntimeGbaEffectGraphPrewarmCandidate::new(0x0800_0040, ArmExecutionMode::Thumb, 16, true, false).with_runtime_hit_count(10),
            RuntimeGbaEffectGraphPrewarmCandidate::new(0x0800_0080, ArmExecutionMode::Thumb, 8, true, true).with_runtime_hit_count(5),
        ];

        sort_effect_graph_prewarm_candidates(&mut candidates);

        assert_eq!(candidates[0].instruction_address, 0x0800_0040);
        assert_eq!(candidates[1].instruction_address, 0x0800_0080);
        assert_eq!(candidates[2].instruction_address, 0x0800_0000);
    }

    #[test]
    fn effect_graph_prewarm_candidate_marks_memory_tail_warmup() {
        let candidate = RuntimeGbaEffectGraphPrewarmCandidate::new(0x0800_0040, ArmExecutionMode::Thumb, 8, true, true).into_warmup_candidate();

        assert!(candidate.starts_at_memory_effect());
        assert_eq!(candidate.instruction_address(), 0x0800_0040);
    }

    #[test]
    fn effect_graph_prewarm_dedup_preserves_ranked_candidate_when_duplicates_are_not_adjacent() {
        let mut candidates = vec![
            RuntimeGbaEffectGraphPrewarmCandidate::new(0x0800_0000, ArmExecutionMode::Thumb, 64, true, true),
            RuntimeGbaEffectGraphPrewarmCandidate::new(0x0800_0040, ArmExecutionMode::Thumb, 32, true, true),
            RuntimeGbaEffectGraphPrewarmCandidate::new(0x0800_0000, ArmExecutionMode::Thumb, 128, true, false),
            RuntimeGbaEffectGraphPrewarmCandidate::new(0x0800_0040, ArmExecutionMode::Arm, 16, true, true),
        ];

        dedup_effect_graph_prewarm_candidates_by_key(&mut candidates);

        assert_eq!(candidates.len(), 3);
        assert_eq!(candidates[0].instruction_address, 0x0800_0000);
        assert!(candidates[0].starts_at_memory_effect);
        assert_eq!(candidates[1].instruction_address, 0x0800_0040);
        assert_eq!(candidates[2].execution_mode, ArmExecutionMode::Arm);
    }

    #[test]
    fn hot_summary_prewarm_candidates_include_entry_and_memory_tail() {
        let summary_record = EffectGraphSummaryRecord::new(
            0x0800_0000,
            0x0800_0008,
            EffectInstructionSet::ARM7TDMI_THUMB,
            4,
            true,
            Some(0x0800_0004),
            true,
            1,
            EffectGraphSummaryStatus::Valid,
            EffectGraphDependencyRange::default(),
        );
        let mut candidates = Vec::new();

        collect_effect_graph_summary_record_prewarm_candidates(summary_record, &mut candidates);

        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].instruction_address, 0x0800_0000);
        assert!(!candidates[0].starts_at_memory_effect);
        assert_eq!(candidates[1].instruction_address, 0x0800_0004);
        assert_eq!(candidates[1].instruction_count, 2);
        assert!(candidates[1].starts_at_memory_effect);
    }

    #[test]
    fn hot_summary_hit_prewarm_candidates_include_sampled_pc_suffix() {
        let rom_bytes = vec![0u8; 16];
        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, None);
        let mut candidates = Vec::new();

        collect_effect_graph_summary_hit_sample_prewarm_candidates(
            &analysis,
            RuntimeGbaEffectGraphStartupSummarySample::new_for_test(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 2, EffectInstructionSet::ARM7TDMI_THUMB, 7),
            &mut candidates,
        );

        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].instruction_address, GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 2);
        assert_eq!(candidates[0].execution_mode, ArmExecutionMode::Thumb);
        assert_eq!(candidates[0].instruction_count, 7);
        assert_eq!(candidates[0].runtime_hit_count, 7);
    }

    #[test]
    fn hot_summary_prewarm_candidates_skip_non_optimizable_summaries() {
        let summary_record = EffectGraphSummaryRecord::new(
            0x0800_0000,
            0x0800_0008,
            EffectInstructionSet::ARM7TDMI_THUMB,
            4,
            true,
            Some(0x0800_0004),
            false,
            1,
            EffectGraphSummaryStatus::Valid,
            EffectGraphDependencyRange::default(),
        );
        let mut candidates = Vec::new();

        collect_effect_graph_summary_record_prewarm_candidates(summary_record, &mut candidates);

        assert!(candidates.is_empty());
    }

    #[test]
    fn hot_summary_prewarm_waits_for_enough_new_samples() {
        assert!(!hot_summary_prewarm_should_run(7, 4, 0, 0));
        assert!(!hot_summary_prewarm_should_run(8, 3, 0, 0));
        assert!(hot_summary_prewarm_should_run(8, 4, 0, 0));
        assert!(!hot_summary_prewarm_should_run(95, 4, 0, 64));
        assert!(hot_summary_prewarm_should_run(128, 3, 1, 64));
    }
}
