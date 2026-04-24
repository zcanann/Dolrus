use crate::models::desktop::desktop_gba_frame_buffer::{
    GBA_VISIBLE_SCANLINE_COUNT, PACKED_GBA_FRAME_PIXEL_COUNT, new_packed_gba_frame_buffer, sync_packed_gba_frame_buffer_row_range_from_visible_frame,
};
use crate::models::desktop::desktop_repaint_signal::DesktopRepaintSignal;
use common_errors::DolrusError;
use emulation_gba_loader::{GbaProgramLoadRequest, GbaProgramLoader};
use emulation_gba_machine::{GbaMachine, GbaMachineStepOutcome, GbaMachineVisibleFrame};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, AtomicU16, Ordering},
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
const PACKED_FRAME_CONVERTER_SCANLINE_BAND_HEIGHT: usize = 20;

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
    pixels: Vec<u32>,
}

impl DesktopGbaSessionPublishedPackedFrame {
    fn new() -> Self {
        Self {
            pixels: new_packed_gba_frame_buffer(),
        }
    }

    fn sync_from_staging_pixels(
        &mut self,
        staging_pixels: &mut Vec<u32>,
    ) {
        debug_assert_eq!(staging_pixels.len(), PACKED_GBA_FRAME_PIXEL_COUNT);
        std::mem::swap(&mut self.pixels, staging_pixels);
    }

    pub fn pixels(&self) -> &[u32] {
        &self.pixels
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
        let mut staging_packed_frame_pixels = new_packed_gba_frame_buffer();
        let mut staged_frame_serial = 0u64;
        let mut staged_frame_ready = false;

        while !stop_requested.load(Ordering::Relaxed) {
            if staged_frame_ready {
                if write_packed_frame(&packed_frame_state, staged_frame_serial, &mut staging_packed_frame_pixels) {
                    last_converted_frame_serial = staged_frame_serial;
                    staged_frame_ready = false;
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

            let mut conversion_aborted = false;
            let mut start_scanline_index = 0;
            while start_scanline_index < GBA_VISIBLE_SCANLINE_COUNT {
                let end_scanline_index = (start_scanline_index + PACKED_FRAME_CONVERTER_SCANLINE_BAND_HEIGHT).min(GBA_VISIBLE_SCANLINE_COUNT);
                sync_packed_gba_frame_buffer_row_range_from_visible_frame(
                    &mut staging_packed_frame_pixels,
                    published_frame.visible_frame(),
                    start_scanline_index,
                    end_scanline_index,
                );

                if latest_visible_frame_serial(&raw_frame_state).is_some_and(|latest_frame_serial| latest_frame_serial > raw_frame_serial) {
                    conversion_aborted = true;
                    break;
                }

                start_scanline_index = end_scanline_index;
            }
            if conversion_aborted {
                continue;
            }

            staged_frame_serial = raw_frame_serial;
            staged_frame_ready = true;
        }
    })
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
    source_frame_serial: u64,
    staging_packed_frame_pixels: &mut Vec<u32>,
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

    staged_published_frame.sync_from_staging_pixels(staging_packed_frame_pixels);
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
