use crate::RuntimeGbaLinkedSessionPublishedFrame;
use crate::runtime_gba_linked_machine_stepper::RuntimeGbaLinkedMachineStepper;
use crate::runtime_gba_linked_session_diagnostics::{RuntimeGbaLinkedSessionDiagnosticsAccumulator, RuntimeGbaLinkedSessionDiagnosticsSnapshot};
use common_errors::DolrusError;
use emulation_session_orchestrator::{GbaLinkedSession, GbaLinkedSessionStepOutcome};
use emulation_session_types::SessionId;
use std::{
    backtrace::Backtrace,
    env, fs,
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
const SESSION_STEP_CHUNK_CYCLE_COUNT: u32 = 4096;
const MAX_SESSION_CATCH_UP: Duration = Duration::from_millis(33);
const SESSION_IDLE_SLEEP: Duration = Duration::from_millis(1);
const FRAME_BUFFER_SLOT_COUNT: usize = 3;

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

pub struct RuntimeGbaLinkedSession {
    primary_rom_path: PathBuf,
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
        let rom_bytes = fs::read(rom_path).map_err(|error| DolrusError::new(format!("Failed to read ROM bytes from {}: {}", rom_path.display(), error)))?;
        let cartridge_save_bytes = read_sibling_cartridge_save_bytes(rom_path)?;
        let session_id = SessionId(NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed));
        let machine_load_requests = (0..machine_count)
            .map(|_| {
                let load_request = emulation_gba_loader::GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&rom_bytes);
                let load_request = if let Some(cartridge_save_bytes) = cartridge_save_bytes.as_deref() {
                    load_request.with_cartridge_save_bytes(cartridge_save_bytes)
                } else {
                    load_request
                };

                Some(load_request)
            })
            .collect::<Vec<_>>();
        let mut linked_session = GbaLinkedSession::from_machine_count_and_optional_program_load_requests(session_id, machine_count, &machine_load_requests)?;
        linked_session.set_execution_diagnostics_enabled_for_all_machines(execution_diagnostics_requested())?;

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
            request_repaint,
            raw_frame_state.clone(),
            pressed_keys_mask.clone(),
            stop_requested.clone(),
        ));

        Ok(Self {
            primary_rom_path: rom_path.to_path_buf(),
            raw_frame_state,
            pressed_keys_mask,
            stop_requested,
            worker_thread,
        })
    }

    pub fn primary_rom_path(&self) -> &Path {
        &self.primary_rom_path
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

fn read_sibling_cartridge_save_bytes(rom_path: &Path) -> Result<Option<Vec<u8>>, DolrusError> {
    let save_path = sibling_cartridge_save_path(rom_path);
    if !save_path.is_file() {
        return Ok(None);
    }

    let save_bytes = fs::read(&save_path)
        .map_err(|error| DolrusError::new(format!("Failed to read sibling cartridge save bytes from {}: {}", save_path.display(), error)))?;

    Ok(Some(save_bytes))
}

fn sibling_cartridge_save_path(rom_path: &Path) -> PathBuf {
    rom_path.with_extension("sav")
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
    request_repaint: Arc<dyn Fn() + Send + Sync>,
    frame_state: Arc<RwLock<RuntimeGbaLinkedSessionRawFrameState>>,
    pressed_keys_mask: Arc<AtomicU16>,
    stop_requested: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let worker_result = panic::catch_unwind(AssertUnwindSafe(|| {
            run_linked_session_worker(&mut linked_session, &request_repaint, &frame_state, &pressed_keys_mask, &stop_requested)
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
    request_repaint: &Arc<dyn Fn() + Send + Sync>,
    frame_state: &Arc<RwLock<RuntimeGbaLinkedSessionRawFrameState>>,
    pressed_keys_mask: &Arc<AtomicU16>,
    stop_requested: &Arc<AtomicBool>,
) -> Result<(), String> {
    let console_count = linked_session.topology_summary().console_handles().len();
    let mut machine_stepper =
        RuntimeGbaLinkedMachineStepper::new(console_count).map_err(|error| format!("Failed to create live linked GBA machine stepper: {}", error.message()))?;
    let mut accumulated_cycles = f64::from(GBA_VISIBLE_FRAME_CYCLE_COUNT);
    let mut diagnostics_accumulator = RuntimeGbaLinkedSessionDiagnosticsAccumulator::new();
    let mut last_step_instant = Instant::now();
    let mut last_pressed_keys_mask = GBA_KEY_MASK_NONE_PRESSED;
    let mut step_outcome = GbaLinkedSessionStepOutcome::default();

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
            let step_cycle_count = remaining_elapsed_cycles.min(SESSION_STEP_CHUNK_CYCLE_COUNT);
            remaining_elapsed_cycles -= step_cycle_count;

            linked_session
                .step_into_with_machine_stepper(step_cycle_count, &mut step_outcome, &mut machine_stepper)
                .map_err(|error| format!("Live linked GBA session stepping failed: {}", error.message()))?;
            if let Some(machine_step_outcome) = step_outcome.machine_step_outcome(0) {
                let machine = linked_session
                    .machine(0)
                    .map_err(|error| format!("Live linked GBA session diagnostic machine lookup failed: {}", error.message()))?;
                diagnostics_accumulator.record_step(machine, machine_step_outcome);
            }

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

            if write_completed_frame_publications(frame_state, request_repaint, step_outcome.completed_frame_publications()) {
                published_completed_frame = true;
            }
        }

        write_diagnostics_snapshot(frame_state, diagnostics_accumulator.snapshot());

        if !published_completed_frame {
            thread::sleep(SESSION_IDLE_SLEEP);
        }
    }

    Ok(())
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
) -> bool {
    if completed_frame_publications.is_empty() {
        return false;
    }

    let Ok(mut frame_state) = frame_state.write() else {
        return false;
    };

    let mut wrote_any_frame = false;
    for completed_frame_publication in completed_frame_publications {
        let console_index = completed_frame_publication.console_index();
        let Some(console_frame_slots) = frame_state.console_frame_slots.get_mut(console_index) else {
            continue;
        };
        let Some(writable_published_frame_slot_index) =
            find_writable_published_frame_slot_index(&console_frame_slots.published_frames, console_frame_slots.published_frame_slot_index)
        else {
            continue;
        };
        let Some(staged_published_frame) = Arc::get_mut(&mut console_frame_slots.published_frames[writable_published_frame_slot_index]) else {
            continue;
        };

        staged_published_frame.sync_from_visible_frame(completed_frame_publication.completed_frame().visible_frame());
        console_frame_slots.published_frame_slot_index = writable_published_frame_slot_index;
        frame_state.published_frames[console_index] = Arc::clone(&console_frame_slots.published_frames[writable_published_frame_slot_index]);
        wrote_any_frame = true;
    }

    if !wrote_any_frame {
        return false;
    }

    frame_state.frame_serial = frame_state.frame_serial.saturating_add(1);
    drop(frame_state);
    (request_repaint.as_ref())();
    true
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
    use super::{find_writable_published_frame_slot_index, read_sibling_cartridge_save_bytes, sibling_cartridge_save_path};
    use std::{
        fs,
        sync::Arc,
        time::{SystemTime, UNIX_EPOCH},
    };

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
    fn sibling_cartridge_save_path_replaces_the_rom_extension_with_sav() {
        let rom_path = std::path::Path::new("library/Madden NFL 2003 (USA).gba");

        let save_path = sibling_cartridge_save_path(rom_path);

        assert_eq!(save_path, std::path::PathBuf::from("library/Madden NFL 2003 (USA).sav"));
    }

    #[test]
    fn read_sibling_cartridge_save_bytes_returns_none_when_no_save_exists() {
        let temporary_directory = unique_temporary_directory("dolrus-missing-save");
        fs::create_dir_all(&temporary_directory).unwrap();
        let rom_path = temporary_directory.join("game.gba");

        let save_bytes = read_sibling_cartridge_save_bytes(&rom_path).unwrap();

        assert_eq!(save_bytes, None);
        fs::remove_dir_all(temporary_directory).unwrap();
    }

    #[test]
    fn read_sibling_cartridge_save_bytes_loads_matching_sav_file() {
        let temporary_directory = unique_temporary_directory("dolrus-sibling-save");
        fs::create_dir_all(&temporary_directory).unwrap();
        let rom_path = temporary_directory.join("game.gba");
        let save_path = temporary_directory.join("game.sav");
        fs::write(&save_path, [0x12, 0x34, 0x56, 0x78]).unwrap();

        let save_bytes = read_sibling_cartridge_save_bytes(&rom_path).unwrap();

        assert_eq!(save_bytes, Some(vec![0x12, 0x34, 0x56, 0x78]));
        fs::remove_dir_all(temporary_directory).unwrap();
    }

    fn unique_temporary_directory(prefix: &str) -> std::path::PathBuf {
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();

        std::env::temp_dir().join(format!("{prefix}-{timestamp}"))
    }
}
