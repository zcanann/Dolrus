use common_errors::DolrusError;
use emulation_gba_loader::{GbaProgramLoadRequest, GbaProgramLoader};
use emulation_gba_machine::{GbaMachine, GbaMachineVisibleFrame};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, AtomicU16, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_HORIZONTAL_PIXEL_COUNT;
const GBA_VISIBLE_SCANLINE_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT;
const GBA_RGBA_BYTE_COUNT: usize = GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * GBA_VISIBLE_SCANLINE_COUNT * 4;
const GBA_KEY_MASK_NONE_PRESSED: u16 = 0;
const GBA_CPU_CYCLES_PER_SECOND: f64 = 16_777_216.0;
const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;
const GBA_VISIBLE_FRAME_CYCLE_COUNT: u32 = GBA_PPU_SCANLINE_CYCLE_COUNT * 160;
const GBA_FRAME_CYCLE_COUNT: f64 = (GBA_PPU_SCANLINE_CYCLE_COUNT * 228) as f64;
const MAX_SESSION_CATCH_UP: Duration = Duration::from_millis(33);
const SESSION_IDLE_SLEEP: Duration = Duration::from_millis(1);

#[derive(Default)]
struct DesktopGbaSessionFrameState {
    rgba_frame_buffer: Vec<u8>,
    frame_serial: u64,
    worker_error_message: Option<String>,
}

pub struct DesktopGbaSession {
    rom_path: PathBuf,
    frame_state: Arc<RwLock<DesktopGbaSessionFrameState>>,
    pressed_keys_mask: Arc<AtomicU16>,
    stop_requested: Arc<AtomicBool>,
    worker_thread: Option<JoinHandle<()>>,
}

impl DesktopGbaSession {
    pub fn load_from_rom_path(rom_path: &Path) -> Result<Self, DolrusError> {
        let rom_bytes = std::fs::read(rom_path).map_err(|error| {
            DolrusError::new(format!(
                "Failed to read ROM bytes from {}: {}",
                rom_path.display(),
                error
            ))
        })?;
        let (mut machine, _load_report) = GbaProgramLoader::load_machine(
            GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&rom_bytes),
        )?;
        // Desktop live rendering does not use the deep ARM provenance reports, so keep that
        // expensive bookkeeping out of the hot runtime path unless we explicitly need it.
        machine.set_execution_diagnostics_enabled(false);

        let frame_state = Arc::new(RwLock::new(DesktopGbaSessionFrameState {
            rgba_frame_buffer: vec![0; GBA_RGBA_BYTE_COUNT],
            frame_serial: 0,
            worker_error_message: None,
        }));
        let pressed_keys_mask = Arc::new(AtomicU16::new(GBA_KEY_MASK_NONE_PRESSED));
        let stop_requested = Arc::new(AtomicBool::new(false));
        let worker_thread = Some(spawn_session_worker(
            machine,
            frame_state.clone(),
            pressed_keys_mask.clone(),
            stop_requested.clone(),
        ));

        Ok(Self {
            rom_path: rom_path.to_path_buf(),
            frame_state,
            pressed_keys_mask,
            stop_requested,
            worker_thread,
        })
    }

    pub fn rom_path(&self) -> &Path {
        &self.rom_path
    }

    pub fn with_frame_state<ResultValue>(
        &self,
        callback: impl FnOnce(u64, &[u8]) -> ResultValue,
    ) -> Option<ResultValue> {
        let frame_state = self.frame_state.read().ok()?;
        Some(callback(frame_state.frame_serial, &frame_state.rgba_frame_buffer))
    }

    pub fn set_pressed_keys_mask(
        &self,
        pressed_keys_mask: u16,
    ) {
        self.pressed_keys_mask.store(pressed_keys_mask, Ordering::Relaxed);
    }

    pub fn take_error_message(&self) -> Option<String> {
        let mut frame_state = self.frame_state.write().ok()?;
        frame_state.worker_error_message.take()
    }
}

impl Drop for DesktopGbaSession {
    fn drop(&mut self) {
        self.stop_requested.store(true, Ordering::Relaxed);

        if let Some(worker_thread) = self.worker_thread.take() {
            let _ = worker_thread.join();
        }
    }
}

fn spawn_session_worker(
    mut machine: GbaMachine,
    frame_state: Arc<RwLock<DesktopGbaSessionFrameState>>,
    pressed_keys_mask: Arc<AtomicU16>,
    stop_requested: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut latest_completed_frame_index = None;
        let mut accumulated_cycles = f64::from(GBA_VISIBLE_FRAME_CYCLE_COUNT);
        let mut last_step_instant = Instant::now();
        let mut last_pressed_keys_mask = GBA_KEY_MASK_NONE_PRESSED;

        while !stop_requested.load(Ordering::Relaxed) {
            let next_pressed_keys_mask = pressed_keys_mask.load(Ordering::Relaxed);
            if next_pressed_keys_mask != last_pressed_keys_mask {
                if let Err(error) = machine.set_pressed_keys(next_pressed_keys_mask) {
                    write_worker_error(&frame_state, format!("Live GBA session input failed: {}", error.message()));
                    break;
                }

                last_pressed_keys_mask = next_pressed_keys_mask;
            }

            let now = Instant::now();
            let elapsed = now
                .saturating_duration_since(last_step_instant)
                .min(MAX_SESSION_CATCH_UP);
            last_step_instant = now;

            accumulated_cycles = (accumulated_cycles + (elapsed.as_secs_f64() * GBA_CPU_CYCLES_PER_SECOND))
                .min(GBA_FRAME_CYCLE_COUNT);

            let elapsed_cycles = accumulated_cycles.floor() as u32;
            if elapsed_cycles == 0 {
                thread::sleep(SESSION_IDLE_SLEEP);
                continue;
            }

            accumulated_cycles -= f64::from(elapsed_cycles);

            let step_outcome = match machine.step(elapsed_cycles) {
                Ok(step_outcome) => step_outcome,
                Err(error) => {
                    write_worker_error(&frame_state, format!("Live GBA session stepping failed: {}", error.message()));
                    break;
                }
            };

            let latest_step_completed_frame_index = step_outcome.latest_completed_frame_index().map(|frame_index| frame_index.0);
            if latest_step_completed_frame_index != latest_completed_frame_index {
                if let Some(completed_frame) = machine.completed_frame() {
                    latest_completed_frame_index = Some(completed_frame.frame_index().0);
                    write_visible_frame(&frame_state, completed_frame.visible_frame());
                }
            } else {
                thread::sleep(SESSION_IDLE_SLEEP);
            }
        }
    })
}

fn write_worker_error(
    frame_state: &Arc<RwLock<DesktopGbaSessionFrameState>>,
    worker_error_message: String,
) {
    if let Ok(mut frame_state) = frame_state.write() {
        frame_state.worker_error_message = Some(worker_error_message);
    }
}

fn write_visible_frame(
    frame_state: &Arc<RwLock<DesktopGbaSessionFrameState>>,
    visible_frame: &GbaMachineVisibleFrame,
) {
    let Ok(mut frame_state) = frame_state.write() else {
        return;
    };

    copy_visible_frame_to_rgba_buffer(&mut frame_state.rgba_frame_buffer, visible_frame);
    frame_state.frame_serial = frame_state.frame_serial.saturating_add(1);
}

fn copy_visible_frame_to_rgba_buffer(
    rgba_frame_buffer: &mut [u8],
    visible_frame: &GbaMachineVisibleFrame,
) {
    rgba_frame_buffer.fill(0);

    for scanline in 0..GBA_VISIBLE_SCANLINE_COUNT as u16 {
        let Some(scanline_colors) = visible_frame.scanline_colors(scanline) else {
            continue;
        };

        let scanline_start = usize::from(scanline) * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * 4;
        for (pixel_index, color) in scanline_colors.iter().copied().enumerate() {
            let rgba_index = scanline_start + (pixel_index * 4);
            rgba_frame_buffer[rgba_index] = expand_gba_color_component(color.red());
            rgba_frame_buffer[rgba_index + 1] = expand_gba_color_component(color.green());
            rgba_frame_buffer[rgba_index + 2] = expand_gba_color_component(color.blue());
            rgba_frame_buffer[rgba_index + 3] = 0xFF;
        }
    }
}

const fn expand_gba_color_component(component: u8) -> u8 {
    (component << 3) | (component >> 2)
}

#[cfg(test)]
mod tests {
    use super::expand_gba_color_component;

    #[test]
    fn expands_five_bit_color_components_to_eight_bit_space() {
        assert_eq!(expand_gba_color_component(0x00), 0x00);
        assert_eq!(expand_gba_color_component(0x1F), 0xFF);
        assert_eq!(expand_gba_color_component(0x10), 0x84);
    }
}
