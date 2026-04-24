use crate::models::desktop::desktop_gba_frame_buffer::{
    GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT, sync_packed_gba_frame_buffer_band_from_visible_frame,
};
use crate::models::desktop::desktop_repaint_signal::DesktopRepaintSignal;
use common_errors::DolrusError;
use emulation_gba_loader::{GbaProgramLoadRequest, GbaProgramLoader};
use emulation_gba_machine::{GbaMachine, GbaMachineStepOutcome, GbaMachineVisibleFrame};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, AtomicU16, Ordering},
        mpsc::{self, Receiver, Sender},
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
const PACKED_FRAME_CONVERTER_WORKER_COUNT: usize = 4;

pub struct DesktopGbaSessionPublishedFrame {
    visible_frame: GbaMachineVisibleFrame,
}

impl DesktopGbaSessionPublishedFrame {
    fn new() -> Self {
        Self {
            visible_frame: GbaMachineVisibleFrame::new(),
        }
    }

    fn sync_from_visible_frame(
        &mut self,
        visible_frame: &GbaMachineVisibleFrame,
    ) {
        self.visible_frame = visible_frame.clone();
    }

    pub fn visible_frame(&self) -> &GbaMachineVisibleFrame {
        &self.visible_frame
    }
}

pub struct DesktopGbaSessionPublishedPackedFrame {
    band_pixels: [Vec<u32>; PACKED_FRAME_CONVERTER_WORKER_COUNT],
}

impl DesktopGbaSessionPublishedPackedFrame {
    pub(crate) fn new() -> Self {
        let scanlines_per_worker = GBA_VISIBLE_SCANLINE_COUNT / PACKED_FRAME_CONVERTER_WORKER_COUNT;
        let band_pixel_count = scanlines_per_worker * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        Self {
            band_pixels: std::array::from_fn(|_| vec![0; band_pixel_count]),
        }
    }

    pub fn scanline_pixels(
        &self,
        scanline_index: usize,
    ) -> &[u32] {
        debug_assert!(scanline_index < GBA_VISIBLE_SCANLINE_COUNT);

        let scanlines_per_worker = GBA_VISIBLE_SCANLINE_COUNT / PACKED_FRAME_CONVERTER_WORKER_COUNT;
        let band_index = scanline_index / scanlines_per_worker;
        let band_scanline_index = scanline_index % scanlines_per_worker;
        let band_scanline_start = band_scanline_index * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let band_scanline_end = band_scanline_start + GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        &self.band_pixels[band_index][band_scanline_start..band_scanline_end]
    }

    pub fn copy_pixels_into(
        &self,
        destination_pixels: &mut [u32],
    ) {
        debug_assert_eq!(destination_pixels.len(), GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * GBA_VISIBLE_SCANLINE_COUNT);

        let scanlines_per_worker = GBA_VISIBLE_SCANLINE_COUNT / PACKED_FRAME_CONVERTER_WORKER_COUNT;
        for (band_index, band_pixels) in self.band_pixels.iter().enumerate() {
            let band_start_scanline_index = band_index * scanlines_per_worker;
            let band_end_scanline_index = band_start_scanline_index + scanlines_per_worker;
            let band_start_pixel_index = band_start_scanline_index * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
            let band_end_pixel_index = band_end_scanline_index * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
            destination_pixels[band_start_pixel_index..band_end_pixel_index].copy_from_slice(band_pixels);
        }
    }

    #[cfg(test)]
    pub(crate) fn band_pixels_mut(
        &mut self,
        band_index: usize,
    ) -> &mut [u32] {
        &mut self.band_pixels[band_index]
    }
}

struct DesktopGbaSessionRawFrameState {
    published_frames: [Arc<DesktopGbaSessionPublishedFrame>; FRAME_BUFFER_SLOT_COUNT],
    published_frame_slot_index: usize,
    frame_serial: u64,
    worker_error_message: Option<String>,
}

struct DesktopGbaSessionPackedFrameState {
    published_frames: [Arc<DesktopGbaSessionPublishedPackedFrame>; FRAME_BUFFER_SLOT_COUNT],
    published_frame_slot_index: usize,
    frame_serial: u64,
}

struct DesktopGbaFrameConverterBandWorkerState {
    band_pixels: Vec<u32>,
    completed_generation: u64,
    completed_frame_serial: u64,
}

enum DesktopGbaFrameConverterBandWorkerCommand {
    Convert {
        generation: u64,
        frame_serial: u64,
        published_frame: Arc<DesktopGbaSessionPublishedFrame>,
    },
    Stop,
}

enum DesktopGbaFrameConverterWaitOutcome {
    Ready,
    Aborted,
    Failed,
}

pub struct DesktopGbaSession {
    rom_path: PathBuf,
    raw_frame_state: Arc<RwLock<DesktopGbaSessionRawFrameState>>,
    packed_frame_state: Arc<RwLock<DesktopGbaSessionPackedFrameState>>,
    pressed_keys_mask: Arc<AtomicU16>,
    stop_requested: Arc<AtomicBool>,
    worker_thread: Option<JoinHandle<()>>,
    frame_converter_thread: Option<JoinHandle<()>>,
}

impl DesktopGbaSession {
    pub fn load_from_rom_path(
        rom_path: &Path,
        repaint_signal: DesktopRepaintSignal,
    ) -> Result<Self, DolrusError> {
        let rom_bytes =
            std::fs::read(rom_path).map_err(|error| DolrusError::new(format!("Failed to read ROM bytes from {}: {}", rom_path.display(), error)))?;
        let (mut machine, _load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&rom_bytes))?;
        // Desktop live rendering does not use the deep ARM provenance reports, so keep that
        // expensive bookkeeping out of the hot runtime path unless we explicitly need it.
        machine.set_execution_diagnostics_enabled(false);

        let raw_frame_state = Arc::new(RwLock::new(DesktopGbaSessionRawFrameState {
            published_frames: std::array::from_fn(|_| Arc::new(DesktopGbaSessionPublishedFrame::new())),
            published_frame_slot_index: 0,
            frame_serial: 0,
            worker_error_message: None,
        }));
        let packed_frame_state = Arc::new(RwLock::new(DesktopGbaSessionPackedFrameState {
            published_frames: std::array::from_fn(|_| Arc::new(DesktopGbaSessionPublishedPackedFrame::new())),
            published_frame_slot_index: 0,
            frame_serial: 0,
        }));
        let pressed_keys_mask = Arc::new(AtomicU16::new(GBA_KEY_MASK_NONE_PRESSED));
        let stop_requested = Arc::new(AtomicBool::new(false));
        let worker_thread = Some(spawn_session_worker(
            machine,
            repaint_signal.clone(),
            raw_frame_state.clone(),
            pressed_keys_mask.clone(),
            stop_requested.clone(),
        ));
        let frame_converter_thread = Some(spawn_frame_converter_worker(
            repaint_signal.clone(),
            raw_frame_state.clone(),
            packed_frame_state.clone(),
            stop_requested.clone(),
        ));

        Ok(Self {
            rom_path: rom_path.to_path_buf(),
            raw_frame_state,
            packed_frame_state,
            pressed_keys_mask,
            stop_requested,
            worker_thread,
            frame_converter_thread,
        })
    }

    pub fn rom_path(&self) -> &Path {
        &self.rom_path
    }

    pub fn with_frame_state<ResultValue>(
        &self,
        callback: impl FnOnce(u64, &Arc<DesktopGbaSessionPublishedFrame>) -> ResultValue,
    ) -> Option<ResultValue> {
        let frame_state = self.raw_frame_state.read().ok()?;
        if frame_state.frame_serial == 0 {
            return None;
        }
        let published_frame = &frame_state.published_frames[frame_state.published_frame_slot_index];
        Some(callback(frame_state.frame_serial, published_frame))
    }

    pub fn with_packed_frame_state<ResultValue>(
        &self,
        callback: impl FnOnce(u64, &Arc<DesktopGbaSessionPublishedPackedFrame>) -> ResultValue,
    ) -> Option<ResultValue> {
        let frame_state = self.packed_frame_state.read().ok()?;
        if frame_state.frame_serial == 0 {
            return None;
        }
        let published_frame = &frame_state.published_frames[frame_state.published_frame_slot_index];
        Some(callback(frame_state.frame_serial, published_frame))
    }

    pub fn set_pressed_keys_mask(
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
}

impl Drop for DesktopGbaSession {
    fn drop(&mut self) {
        self.stop_requested.store(true, Ordering::Relaxed);

        if let Some(worker_thread) = self.worker_thread.take() {
            let _ = worker_thread.join();
        }

        if let Some(frame_converter_thread) = self.frame_converter_thread.take() {
            let _ = frame_converter_thread.join();
        }
    }
}

fn spawn_session_worker(
    mut machine: GbaMachine,
    repaint_signal: DesktopRepaintSignal,
    frame_state: Arc<RwLock<DesktopGbaSessionRawFrameState>>,
    pressed_keys_mask: Arc<AtomicU16>,
    stop_requested: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut latest_completed_frame_index = None;
        let mut accumulated_cycles = f64::from(GBA_VISIBLE_FRAME_CYCLE_COUNT);
        let mut last_step_instant = Instant::now();
        let mut last_pressed_keys_mask = GBA_KEY_MASK_NONE_PRESSED;
        let mut step_outcome = GbaMachineStepOutcome::default();

        while !stop_requested.load(Ordering::Relaxed) {
            let next_pressed_keys_mask = pressed_keys_mask.load(Ordering::Relaxed);
            if next_pressed_keys_mask != last_pressed_keys_mask {
                if let Err(error) = machine.set_pressed_keys(next_pressed_keys_mask) {
                    write_worker_error(&frame_state, &repaint_signal, format!("Live GBA session input failed: {}", error.message()));
                    break;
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

                if let Err(error) = machine.step_into(step_cycle_count, &mut step_outcome) {
                    write_worker_error(&frame_state, &repaint_signal, format!("Live GBA session stepping failed: {}", error.message()));
                    return;
                }

                let latest_step_completed_frame_index = step_outcome
                    .latest_completed_frame_index()
                    .map(|frame_index| frame_index.0);
                if latest_step_completed_frame_index != latest_completed_frame_index {
                    if let Some(completed_frame) = machine.completed_frame() {
                        latest_completed_frame_index = Some(completed_frame.frame_index().0);
                        if write_visible_frame(&frame_state, completed_frame.visible_frame()) {
                            published_completed_frame = true;
                        }
                    }
                }
            }

            if !published_completed_frame {
                thread::sleep(SESSION_IDLE_SLEEP);
            }
        }
    })
}

fn spawn_frame_converter_worker(
    repaint_signal: DesktopRepaintSignal,
    raw_frame_state: Arc<RwLock<DesktopGbaSessionRawFrameState>>,
    packed_frame_state: Arc<RwLock<DesktopGbaSessionPackedFrameState>>,
    stop_requested: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut last_converted_frame_serial = 0u64;
        let mut pending_packed_frame_generation = 0u64;
        let mut pending_packed_frame_serial = 0u64;
        let mut pending_packed_frame_ready = false;
        let Some(frame_converter_worker_set) = create_frame_converter_worker_set(&raw_frame_state, &repaint_signal, stop_requested.clone()) else {
            return;
        };
        let (band_command_senders, band_completion_receiver, band_worker_states, band_worker_threads) = frame_converter_worker_set;
        let mut next_conversion_generation = 1u64;

        while !stop_requested.load(Ordering::Relaxed) {
            if pending_packed_frame_ready {
                if write_packed_frame(
                    &packed_frame_state,
                    pending_packed_frame_generation,
                    pending_packed_frame_serial,
                    &band_worker_states,
                ) {
                    last_converted_frame_serial = pending_packed_frame_serial;
                    pending_packed_frame_ready = false;
                    repaint_signal.request_repaint();
                } else {
                    thread::sleep(SESSION_IDLE_SLEEP);
                }
                continue;
            }

            let Some((raw_frame_serial, published_frame)) = read_latest_visible_frame(&raw_frame_state) else {
                thread::sleep(SESSION_IDLE_SLEEP);
                continue;
            };
            if raw_frame_serial == last_converted_frame_serial {
                thread::sleep(SESSION_IDLE_SLEEP);
                continue;
            }

            let current_conversion_generation = next_conversion_generation;
            next_conversion_generation = next_conversion_generation.saturating_add(1);
            if !dispatch_frame_converter_workers(&band_command_senders, current_conversion_generation, raw_frame_serial, published_frame.clone()) {
                write_worker_error(&raw_frame_state, &repaint_signal, "Live GBA frame converter dispatch failed.".to_string());
                break;
            }
            match wait_for_frame_converter_workers(
                &raw_frame_state,
                &stop_requested,
                &band_completion_receiver,
                &band_worker_states,
                current_conversion_generation,
                raw_frame_serial,
            ) {
                DesktopGbaFrameConverterWaitOutcome::Ready => {}
                DesktopGbaFrameConverterWaitOutcome::Aborted => continue,
                DesktopGbaFrameConverterWaitOutcome::Failed => {
                    write_worker_error(
                        &raw_frame_state,
                        &repaint_signal,
                        "Live GBA frame converter worker synchronization failed.".to_string(),
                    );
                    break;
                }
            }

            pending_packed_frame_generation = current_conversion_generation;
            pending_packed_frame_serial = raw_frame_serial;
            pending_packed_frame_ready = true;
        }

        stop_frame_converter_workers(band_command_senders, band_worker_threads);
    })
}

fn create_frame_converter_worker_set(
    raw_frame_state: &Arc<RwLock<DesktopGbaSessionRawFrameState>>,
    repaint_signal: &DesktopRepaintSignal,
    stop_requested: Arc<AtomicBool>,
) -> Option<(
    Vec<Sender<DesktopGbaFrameConverterBandWorkerCommand>>,
    Receiver<usize>,
    Vec<Arc<Mutex<DesktopGbaFrameConverterBandWorkerState>>>,
    Vec<JoinHandle<()>>,
)> {
    debug_assert_eq!(GBA_VISIBLE_SCANLINE_COUNT % PACKED_FRAME_CONVERTER_WORKER_COUNT, 0);

    let (band_completion_sender, band_completion_receiver) = mpsc::channel();
    let scanlines_per_worker = GBA_VISIBLE_SCANLINE_COUNT / PACKED_FRAME_CONVERTER_WORKER_COUNT;
    let mut band_command_senders = Vec::with_capacity(PACKED_FRAME_CONVERTER_WORKER_COUNT);
    let mut band_worker_states = Vec::with_capacity(PACKED_FRAME_CONVERTER_WORKER_COUNT);
    let mut band_worker_threads = Vec::with_capacity(PACKED_FRAME_CONVERTER_WORKER_COUNT);
    for band_worker_index in 0..PACKED_FRAME_CONVERTER_WORKER_COUNT {
        let start_scanline_index = band_worker_index * scanlines_per_worker;
        let end_scanline_index = start_scanline_index + scanlines_per_worker;
        let band_pixel_count = (end_scanline_index - start_scanline_index) * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let band_state = Arc::new(Mutex::new(DesktopGbaFrameConverterBandWorkerState {
            band_pixels: vec![0; band_pixel_count],
            completed_generation: 0,
            completed_frame_serial: 0,
        }));
        let (band_command_sender, band_command_receiver) = mpsc::channel();
        let Some(band_worker_thread) = spawn_frame_converter_band_worker(
            band_worker_index,
            band_state.clone(),
            band_completion_sender.clone(),
            band_command_receiver,
            start_scanline_index,
            end_scanline_index,
            stop_requested.clone(),
        ) else {
            write_worker_error(
                raw_frame_state,
                repaint_signal,
                "Live GBA frame converter worker initialization failed.".to_string(),
            );
            stop_frame_converter_workers(band_command_senders, band_worker_threads);
            return None;
        };

        band_command_senders.push(band_command_sender);
        band_worker_states.push(band_state);
        band_worker_threads.push(band_worker_thread);
    }

    Some((band_command_senders, band_completion_receiver, band_worker_states, band_worker_threads))
}

fn spawn_frame_converter_band_worker(
    band_worker_index: usize,
    band_state: Arc<Mutex<DesktopGbaFrameConverterBandWorkerState>>,
    band_completion_sender: Sender<usize>,
    band_command_receiver: Receiver<DesktopGbaFrameConverterBandWorkerCommand>,
    start_scanline_index: usize,
    end_scanline_index: usize,
    stop_requested: Arc<AtomicBool>,
) -> Option<JoinHandle<()>> {
    thread::Builder::new()
        .name(format!("desktop-gba-frame-converter-{band_worker_index}"))
        .spawn(move || {
            while !stop_requested.load(Ordering::Relaxed) {
                let Ok(command) = band_command_receiver.recv() else {
                    break;
                };

                match command {
                    DesktopGbaFrameConverterBandWorkerCommand::Convert {
                        generation,
                        frame_serial,
                        published_frame,
                    } => {
                        let Ok(mut band_state) = band_state.lock() else {
                            break;
                        };
                        sync_packed_gba_frame_buffer_band_from_visible_frame(
                            &mut band_state.band_pixels,
                            published_frame.visible_frame(),
                            start_scanline_index,
                            end_scanline_index,
                        );
                        band_state.completed_generation = generation;
                        band_state.completed_frame_serial = frame_serial;
                        drop(band_state);

                        if band_completion_sender.send(band_worker_index).is_err() {
                            break;
                        }
                    }
                    DesktopGbaFrameConverterBandWorkerCommand::Stop => break,
                }
            }
        })
        .ok()
}

fn dispatch_frame_converter_workers(
    band_command_senders: &[Sender<DesktopGbaFrameConverterBandWorkerCommand>],
    generation: u64,
    frame_serial: u64,
    published_frame: Arc<DesktopGbaSessionPublishedFrame>,
) -> bool {
    for band_command_sender in band_command_senders {
        if band_command_sender
            .send(DesktopGbaFrameConverterBandWorkerCommand::Convert {
                generation,
                frame_serial,
                published_frame: published_frame.clone(),
            })
            .is_err()
        {
            return false;
        }
    }

    true
}

fn wait_for_frame_converter_workers(
    raw_frame_state: &Arc<RwLock<DesktopGbaSessionRawFrameState>>,
    stop_requested: &Arc<AtomicBool>,
    band_completion_receiver: &Receiver<usize>,
    band_worker_states: &[Arc<Mutex<DesktopGbaFrameConverterBandWorkerState>>],
    generation: u64,
    frame_serial: u64,
) -> DesktopGbaFrameConverterWaitOutcome {
    let mut completed_band_count = 0usize;
    let mut conversion_aborted = false;
    while completed_band_count < band_worker_states.len() {
        if stop_requested.load(Ordering::Relaxed) {
            return DesktopGbaFrameConverterWaitOutcome::Aborted;
        }

        match band_completion_receiver.recv_timeout(SESSION_IDLE_SLEEP) {
            Ok(_completed_band_worker_index) => completed_band_count += 1,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => return DesktopGbaFrameConverterWaitOutcome::Failed,
        }

        if latest_visible_frame_serial(raw_frame_state).is_some_and(|latest_frame_serial| latest_frame_serial > frame_serial) {
            conversion_aborted = true;
        }
    }
    if conversion_aborted {
        return DesktopGbaFrameConverterWaitOutcome::Aborted;
    }

    for band_worker_state in band_worker_states {
        let Ok(band_worker_state) = band_worker_state.lock() else {
            return DesktopGbaFrameConverterWaitOutcome::Failed;
        };
        if band_worker_state.completed_generation != generation || band_worker_state.completed_frame_serial != frame_serial {
            return DesktopGbaFrameConverterWaitOutcome::Failed;
        }
    }

    DesktopGbaFrameConverterWaitOutcome::Ready
}

fn stop_frame_converter_workers(
    band_command_senders: Vec<Sender<DesktopGbaFrameConverterBandWorkerCommand>>,
    band_worker_threads: Vec<JoinHandle<()>>,
) {
    for band_command_sender in band_command_senders {
        let _ = band_command_sender.send(DesktopGbaFrameConverterBandWorkerCommand::Stop);
    }

    for band_worker_thread in band_worker_threads {
        let _ = band_worker_thread.join();
    }
}

fn write_worker_error(
    frame_state: &Arc<RwLock<DesktopGbaSessionRawFrameState>>,
    repaint_signal: &DesktopRepaintSignal,
    worker_error_message: String,
) {
    if let Ok(mut frame_state) = frame_state.write() {
        frame_state.worker_error_message = Some(worker_error_message);
    }
    repaint_signal.request_repaint();
}

fn write_visible_frame(
    frame_state: &Arc<RwLock<DesktopGbaSessionRawFrameState>>,
    visible_frame: &GbaMachineVisibleFrame,
) -> bool {
    let Ok(mut frame_state) = frame_state.write() else {
        return false;
    };

    let Some(writable_published_frame_slot_index) =
        find_writable_published_frame_slot_index(&frame_state.published_frames, frame_state.published_frame_slot_index)
    else {
        return false;
    };

    let Some(staged_published_frame) = Arc::get_mut(&mut frame_state.published_frames[writable_published_frame_slot_index]) else {
        return false;
    };

    staged_published_frame.sync_from_visible_frame(visible_frame);
    frame_state.published_frame_slot_index = writable_published_frame_slot_index;
    frame_state.frame_serial = frame_state.frame_serial.saturating_add(1);
    true
}

fn read_latest_visible_frame(raw_frame_state: &Arc<RwLock<DesktopGbaSessionRawFrameState>>) -> Option<(u64, Arc<DesktopGbaSessionPublishedFrame>)> {
    let frame_state = raw_frame_state.read().ok()?;
    if frame_state.frame_serial == 0 {
        return None;
    }
    let published_frame = Arc::clone(&frame_state.published_frames[frame_state.published_frame_slot_index]);
    Some((frame_state.frame_serial, published_frame))
}

fn latest_visible_frame_serial(raw_frame_state: &Arc<RwLock<DesktopGbaSessionRawFrameState>>) -> Option<u64> {
    let frame_state = raw_frame_state.read().ok()?;
    (frame_state.frame_serial != 0).then_some(frame_state.frame_serial)
}

fn write_packed_frame(
    packed_frame_state: &Arc<RwLock<DesktopGbaSessionPackedFrameState>>,
    generation: u64,
    source_frame_serial: u64,
    band_worker_states: &[Arc<Mutex<DesktopGbaFrameConverterBandWorkerState>>],
) -> bool {
    let Ok(mut frame_state) = packed_frame_state.write() else {
        return false;
    };
    let Some(writable_published_frame_slot_index) =
        find_writable_published_frame_slot_index(&frame_state.published_frames, frame_state.published_frame_slot_index)
    else {
        return false;
    };
    let Some(staged_published_frame) = Arc::get_mut(&mut frame_state.published_frames[writable_published_frame_slot_index]) else {
        return false;
    };

    for (band_index, band_worker_state) in band_worker_states.iter().enumerate() {
        let Ok(mut band_worker_state) = band_worker_state.lock() else {
            return false;
        };
        if band_worker_state.completed_generation != generation || band_worker_state.completed_frame_serial != source_frame_serial {
            return false;
        }

        std::mem::swap(&mut staged_published_frame.band_pixels[band_index], &mut band_worker_state.band_pixels);
    }
    frame_state.published_frame_slot_index = writable_published_frame_slot_index;
    frame_state.frame_serial = source_frame_serial;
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
