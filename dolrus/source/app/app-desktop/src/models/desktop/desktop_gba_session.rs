use common_errors::DolrusError;
use emulation_gba_loader::{GbaProgramLoadRequest, GbaProgramLoader};
use emulation_gba_machine::{GbaMachine, GbaMachineStepOutcome, GbaMachineVisibleFrame};
use epaint::{Color32, ColorImage};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock, RwLock,
        atomic::{AtomicBool, AtomicU16, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_HORIZONTAL_PIXEL_COUNT;
const GBA_VISIBLE_SCANLINE_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT;
const GBA_KEY_MASK_NONE_PRESSED: u16 = 0;
const GBA_CPU_CYCLES_PER_SECOND: f64 = 16_777_216.0;
const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;
const GBA_VISIBLE_FRAME_CYCLE_COUNT: u32 = GBA_PPU_SCANLINE_CYCLE_COUNT * 160;
const GBA_FRAME_CYCLE_COUNT: f64 = (GBA_PPU_SCANLINE_CYCLE_COUNT * 228) as f64;
const SESSION_STEP_CHUNK_CYCLE_COUNT: u32 = 4096;
const MAX_SESSION_CATCH_UP: Duration = Duration::from_millis(33);
const SESSION_IDLE_SLEEP: Duration = Duration::from_millis(1);

#[derive(Default)]
struct DesktopGbaSessionFrameState {
    color_image: Arc<ColorImage>,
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
        let rom_bytes =
            std::fs::read(rom_path).map_err(|error| DolrusError::new(format!("Failed to read ROM bytes from {}: {}", rom_path.display(), error)))?;
        let (mut machine, _load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&rom_bytes))?;
        // Desktop live rendering does not use the deep ARM provenance reports, so keep that
        // expensive bookkeeping out of the hot runtime path unless we explicitly need it.
        machine.set_execution_diagnostics_enabled(false);

        let frame_state = Arc::new(RwLock::new(DesktopGbaSessionFrameState {
            color_image: Arc::new(ColorImage::filled(
                [GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT],
                Color32::BLACK,
            )),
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
        callback: impl FnOnce(u64, &Arc<ColorImage>) -> ResultValue,
    ) -> Option<ResultValue> {
        let frame_state = self.frame_state.read().ok()?;
        Some(callback(frame_state.frame_serial, &frame_state.color_image))
    }

    pub fn set_pressed_keys_mask(
        &self,
        pressed_keys_mask: u16,
    ) {
        self.pressed_keys_mask
            .store(pressed_keys_mask, Ordering::Relaxed);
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
        let mut step_outcome = GbaMachineStepOutcome::default();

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
                    write_worker_error(&frame_state, format!("Live GBA session stepping failed: {}", error.message()));
                    return;
                }

                let latest_step_completed_frame_index = step_outcome
                    .latest_completed_frame_index()
                    .map(|frame_index| frame_index.0);
                if latest_step_completed_frame_index != latest_completed_frame_index {
                    if let Some(completed_frame) = machine.completed_frame() {
                        latest_completed_frame_index = Some(completed_frame.frame_index().0);
                        write_visible_frame(&frame_state, completed_frame.visible_frame());
                        published_completed_frame = true;
                    }
                }
            }

            if !published_completed_frame {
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

    let color_image = Arc::make_mut(&mut frame_state.color_image);
    copy_visible_frame_to_color_image(color_image, visible_frame);
    frame_state.frame_serial = frame_state.frame_serial.saturating_add(1);
}

fn copy_visible_frame_to_color_image(
    color_image: &mut ColorImage,
    visible_frame: &GbaMachineVisibleFrame,
) {
    let gba_color_lookup = gba_color_lookup();

    for scanline in 0..GBA_VISIBLE_SCANLINE_COUNT as u16 {
        let scanline_start = usize::from(scanline) * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let scanline_end = scanline_start + GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let scanline_pixels = &mut color_image.pixels[scanline_start..scanline_end];
        let Some(scanline_colors) = visible_frame.scanline_colors(scanline) else {
            scanline_pixels.fill(Color32::BLACK);
            continue;
        };

        for pixel_index in 0..GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
            scanline_pixels[pixel_index] = gba_color_lookup[scanline_colors[pixel_index].raw_value() as usize];
        }
    }
}

fn gba_color_lookup() -> &'static [Color32; 0x8000] {
    static GBA_COLOR_LOOKUP: OnceLock<Box<[Color32; 0x8000]>> = OnceLock::new();

    GBA_COLOR_LOOKUP.get_or_init(|| {
        let mut lookup = Box::new([Color32::BLACK; 0x8000]);
        for (raw_color, expanded_color) in lookup.iter_mut().enumerate() {
            *expanded_color = gba_color_to_color32(raw_color as u16);
        }
        lookup
    })
}

fn gba_color_to_color32(raw_color: u16) -> Color32 {
    Color32::from_rgb(
        expand_gba_color_component((raw_color & 0x001F) as u8),
        expand_gba_color_component(((raw_color >> 5) & 0x001F) as u8),
        expand_gba_color_component(((raw_color >> 10) & 0x001F) as u8),
    )
}

const fn expand_gba_color_component(component: u8) -> u8 {
    (component << 3) | (component >> 2)
}

#[cfg(test)]
mod tests {
    use super::{expand_gba_color_component, gba_color_to_color32};
    use epaint::Color32;

    #[test]
    fn expands_five_bit_color_components_to_eight_bit_space() {
        assert_eq!(expand_gba_color_component(0x00), 0x00);
        assert_eq!(expand_gba_color_component(0x1F), 0xFF);
        assert_eq!(expand_gba_color_component(0x10), 0x84);
    }

    #[test]
    fn converts_raw_gba_colors_to_color32() {
        assert_eq!(gba_color_to_color32(0x0000), Color32::from_rgb(0x00, 0x00, 0x00));
        assert_eq!(gba_color_to_color32(0x001F), Color32::from_rgb(0xFF, 0x00, 0x00));
        assert_eq!(gba_color_to_color32(0x03E0), Color32::from_rgb(0x00, 0xFF, 0x00));
        assert_eq!(gba_color_to_color32(0x7C00), Color32::from_rgb(0x00, 0x00, 0xFF));
    }
}
