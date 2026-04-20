use common_errors::DolrusError;
use emulation_gba_loader::{GbaProgramLoadRequest, GbaProgramLoader};
use emulation_gba_machine::{GbaMachine, GbaMachineStepOutcome, GbaMachineVisibleFrame};
use epaint::{Color32, ColorImage};
use std::simd::{Simd, num::SimdUint};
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
const GBA_KEY_MASK_NONE_PRESSED: u16 = 0;
const GBA_CPU_CYCLES_PER_SECOND: f64 = 16_777_216.0;
const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;
const GBA_VISIBLE_FRAME_CYCLE_COUNT: u32 = GBA_PPU_SCANLINE_CYCLE_COUNT * 160;
const GBA_FRAME_CYCLE_COUNT: f64 = (GBA_PPU_SCANLINE_CYCLE_COUNT * 228) as f64;
const SESSION_STEP_CHUNK_CYCLE_COUNT: u32 = 4096;
const MAX_SESSION_CATCH_UP: Duration = Duration::from_millis(33);
const SESSION_IDLE_SLEEP: Duration = Duration::from_millis(1);
const FRAME_BUFFER_SLOT_COUNT: usize = 3;
// The GBA visible width is 240 pixels, so 16-lane chunks cover a row exactly.
const GBA_COLOR_SIMD_LANE_COUNT: usize = 16;
const OPAQUE_BLACK_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);
#[cfg(test)]
const GBA_COLOR_LOOKUP_TABLE_PACKED: [u32; 0x8000] = build_gba_color_lookup_table_packed();
#[cfg(test)]
static GBA_COLOR_LOOKUP_TABLE: [Color32; 0x8000] = build_gba_color_lookup_table();
const OPAQUE_ALPHA_COLOR32_PACKED: u32 = u32::from_le_bytes([0x00, 0x00, 0x00, 0xFF]);

struct DesktopGbaSessionFrameState {
    color_images: [Arc<ColorImage>; FRAME_BUFFER_SLOT_COUNT],
    published_color_image_slot_index: usize,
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
            color_images: std::array::from_fn(|_| Arc::new(new_visible_frame_color_image())),
            published_color_image_slot_index: 0,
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
        let published_color_image = &frame_state.color_images[frame_state.published_color_image_slot_index];
        Some(callback(frame_state.frame_serial, published_color_image))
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
                        published_completed_frame |= write_visible_frame(&frame_state, completed_frame.visible_frame());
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
) -> bool {
    let Ok(mut frame_state) = frame_state.write() else {
        return false;
    };

    let Some(writable_color_image_slot_index) = find_writable_color_image_slot_index(&frame_state) else {
        return false;
    };

    let Some(color_image) = Arc::get_mut(&mut frame_state.color_images[writable_color_image_slot_index]) else {
        return false;
    };

    copy_visible_frame_to_color_image(color_image, visible_frame);
    frame_state.published_color_image_slot_index = writable_color_image_slot_index;
    frame_state.frame_serial = frame_state.frame_serial.saturating_add(1);
    true
}

fn copy_visible_frame_to_color_image(
    color_image: &mut ColorImage,
    visible_frame: &GbaMachineVisibleFrame,
) {
    for scanline in 0..GBA_VISIBLE_SCANLINE_COUNT as u16 {
        let scanline_start = usize::from(scanline) * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let scanline_end = scanline_start + GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT;
        let scanline_pixels = &mut color_image.pixels[scanline_start..scanline_end];
        let Some(scanline_colors) = visible_frame.scanline_colors(scanline) else {
            color32_pixels_as_packed_u32s(scanline_pixels).fill(OPAQUE_BLACK_COLOR32_PACKED);
            continue;
        };

        // GBA scanline storage is a contiguous `[repr(transparent)]` wrapper over `u16`, so we can
        // reinterpret a whole row and run a packed conversion over it without per-pixel method calls.
        let raw_scanline_colors = unsafe { &*(scanline_colors as *const _ as *const [u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT]) };

        copy_raw_gba_scanline_to_color_image_row(scanline_pixels, raw_scanline_colors);
    }
}

fn copy_raw_gba_scanline_to_color_image_row(
    scanline_pixels: &mut [Color32],
    raw_scanline_colors: &[u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
) {
    copy_raw_gba_scanline_to_color_image_row_simd::<GBA_COLOR_SIMD_LANE_COUNT>(scanline_pixels, raw_scanline_colors);
}

fn copy_raw_gba_scanline_to_color_image_row_simd<const LANE_COUNT: usize>(
    scanline_pixels: &mut [Color32],
    raw_scanline_colors: &[u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
) {
    let packed_scanline_pixels = color32_pixels_as_packed_u32s(scanline_pixels);
    let (raw_color_chunks, raw_color_tail) = raw_scanline_colors.as_slice().as_chunks::<LANE_COUNT>();
    let (packed_pixel_chunks, packed_pixel_tail) = packed_scanline_pixels.as_chunks_mut::<LANE_COUNT>();

    debug_assert_eq!(raw_color_tail.len(), packed_pixel_tail.len());

    for (raw_color_chunk, packed_pixel_chunk) in raw_color_chunks.iter().zip(packed_pixel_chunks.iter_mut()) {
        let raw_color_vector = Simd::<u16, LANE_COUNT>::from_array(*raw_color_chunk);
        let packed_pixel_vector = pack_gba_colors_to_color32(raw_color_vector);
        *packed_pixel_chunk = packed_pixel_vector.to_array();
    }

    for pixel_index in 0..packed_pixel_tail.len() {
        packed_pixel_tail[pixel_index] = pack_gba_color_to_color32(raw_color_tail[pixel_index]);
    }
}

fn pack_gba_colors_to_color32<const LANE_COUNT: usize>(raw_colors: Simd<u16, LANE_COUNT>) -> Simd<u32, LANE_COUNT> {
    let red = expand_gba_color_component_simd(raw_colors & Simd::splat(0x001F)).cast::<u32>();
    let green = expand_gba_color_component_simd((raw_colors >> 5) & Simd::splat(0x001F)).cast::<u32>();
    let blue = expand_gba_color_component_simd((raw_colors >> 10) & Simd::splat(0x001F)).cast::<u32>();

    red | (green << 8) | (blue << 16) | Simd::splat(OPAQUE_ALPHA_COLOR32_PACKED)
}

fn expand_gba_color_component_simd<const LANE_COUNT: usize>(component: Simd<u16, LANE_COUNT>) -> Simd<u16, LANE_COUNT> {
    (component << 3) | (component >> 2)
}

fn pack_gba_color_to_color32(raw_color: u16) -> u32 {
    u32::from_le_bytes([
        expand_gba_color_component((raw_color & 0x001F) as u8),
        expand_gba_color_component(((raw_color >> 5) & 0x001F) as u8),
        expand_gba_color_component(((raw_color >> 10) & 0x001F) as u8),
        0xFF,
    ])
}

fn color32_pixels_as_packed_u32s(pixels: &mut [Color32]) -> &mut [u32] {
    // `Color32` is a 4-byte `[r, g, b, a]` with 4-byte alignment, so a row can be written as
    // packed `u32` values without changing its in-memory representation.
    unsafe { std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u32>(), pixels.len()) }
}

#[cfg(test)]
fn gba_color_to_color32(raw_color: u16) -> Color32 {
    GBA_COLOR_LOOKUP_TABLE[(raw_color & 0x7FFF) as usize]
}

#[cfg(test)]
fn gba_color_to_color32_packed(raw_color: u16) -> u32 {
    GBA_COLOR_LOOKUP_TABLE_PACKED[(raw_color & 0x7FFF) as usize]
}

const fn expand_gba_color_component(component: u8) -> u8 {
    (component << 3) | (component >> 2)
}

#[cfg(test)]
const fn build_gba_color_lookup_table_packed() -> [u32; 0x8000] {
    let mut lookup_table = [OPAQUE_BLACK_COLOR32_PACKED; 0x8000];
    let mut raw_color_index = 0;
    while raw_color_index < lookup_table.len() {
        let raw_color = raw_color_index as u16;
        lookup_table[raw_color_index] = u32::from_le_bytes([
            expand_gba_color_component((raw_color & 0x001F) as u8),
            expand_gba_color_component(((raw_color >> 5) & 0x001F) as u8),
            expand_gba_color_component(((raw_color >> 10) & 0x001F) as u8),
            0xFF,
        ]);
        raw_color_index += 1;
    }

    lookup_table
}

#[cfg(test)]
const fn build_gba_color_lookup_table() -> [Color32; 0x8000] {
    let mut lookup_table = [Color32::BLACK; 0x8000];
    let mut raw_color_index = 0;
    while raw_color_index < lookup_table.len() {
        let raw_color = raw_color_index as u16;
        lookup_table[raw_color_index] = Color32::from_rgba_premultiplied(
            expand_gba_color_component((raw_color & 0x001F) as u8),
            expand_gba_color_component(((raw_color >> 5) & 0x001F) as u8),
            expand_gba_color_component(((raw_color >> 10) & 0x001F) as u8),
            0xFF,
        );
        raw_color_index += 1;
    }

    lookup_table
}

fn new_visible_frame_color_image() -> ColorImage {
    ColorImage::filled(
        [GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT, GBA_VISIBLE_SCANLINE_COUNT],
        Color32::BLACK,
    )
}

fn find_writable_color_image_slot_index(frame_state: &DesktopGbaSessionFrameState) -> Option<usize> {
    for color_image_slot_index in 0..FRAME_BUFFER_SLOT_COUNT {
        if color_image_slot_index == frame_state.published_color_image_slot_index {
            continue;
        }

        if Arc::strong_count(&frame_state.color_images[color_image_slot_index]) == 1 {
            return Some(color_image_slot_index);
        }
    }

    None
}

#[cfg(test)]
fn copy_raw_gba_scanline_to_color_image_row_scalar(
    scanline_pixels: &mut [Color32],
    raw_scanline_colors: &[u16; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT],
) {
    for pixel_index in 0..GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT {
        scanline_pixels[pixel_index] = gba_color_to_color32(raw_scanline_colors[pixel_index]);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GBA_COLOR_SIMD_LANE_COUNT, copy_raw_gba_scanline_to_color_image_row, copy_raw_gba_scanline_to_color_image_row_scalar,
        copy_raw_gba_scanline_to_color_image_row_simd, expand_gba_color_component, gba_color_to_color32, gba_color_to_color32_packed,
    };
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

    #[test]
    fn copies_raw_gba_scanline_colors_into_color_image_pixels() {
        let mut scanline_pixels = [Color32::BLACK; 240];
        let mut raw_scanline_colors = [0u16; 240];

        raw_scanline_colors[0] = 0x001F;
        raw_scanline_colors[1] = 0x03E0;
        raw_scanline_colors[2] = 0x7C00;
        raw_scanline_colors[3] = 0x7FFF;
        raw_scanline_colors[239] = 0x4210;

        copy_raw_gba_scanline_to_color_image_row(&mut scanline_pixels, &raw_scanline_colors);

        assert_eq!(scanline_pixels[0], gba_color_to_color32(0x001F));
        assert_eq!(scanline_pixels[1], gba_color_to_color32(0x03E0));
        assert_eq!(scanline_pixels[2], gba_color_to_color32(0x7C00));
        assert_eq!(scanline_pixels[3], gba_color_to_color32(0x7FFF));
        assert_eq!(scanline_pixels[239], gba_color_to_color32(0x4210));
    }

    #[test]
    fn simd_scanline_conversion_matches_scalar_reference() {
        let mut simd_pixels = [Color32::BLACK; 240];
        let mut scalar_pixels = [Color32::BLACK; 240];
        let mut raw_scanline_colors = [0u16; 240];

        for (index, raw_color) in raw_scanline_colors.iter_mut().enumerate() {
            *raw_color = (((index as u16).wrapping_mul(1973)) ^ ((index as u16) << 7) ^ 0x5A5A) & 0x7FFF;
        }

        copy_raw_gba_scanline_to_color_image_row_simd::<GBA_COLOR_SIMD_LANE_COUNT>(&mut simd_pixels, &raw_scanline_colors);
        copy_raw_gba_scanline_to_color_image_row_scalar(&mut scalar_pixels, &raw_scanline_colors);

        assert_eq!(simd_pixels, scalar_pixels);
    }

    #[test]
    fn live_scanline_conversion_matches_scalar_reference() {
        let mut live_pixels = [Color32::BLACK; 240];
        let mut scalar_pixels = [Color32::BLACK; 240];
        let mut raw_scanline_colors = [0u16; 240];

        for (index, raw_color) in raw_scanline_colors.iter_mut().enumerate() {
            *raw_color = (((index as u16).wrapping_mul(1973)) ^ ((index as u16) << 7) ^ 0x5A5A) & 0x7FFF;
        }

        copy_raw_gba_scanline_to_color_image_row(&mut live_pixels, &raw_scanline_colors);
        copy_raw_gba_scanline_to_color_image_row_scalar(&mut scalar_pixels, &raw_scanline_colors);

        assert_eq!(live_pixels, scalar_pixels);
    }

    #[test]
    fn packed_lookup_matches_color32_lookup_reference() {
        for raw_color in [0x0000u16, 0x001F, 0x03E0, 0x7C00, 0x4210, 0x7FFF] {
            assert_eq!(
                Color32::from_rgba_premultiplied(
                    gba_color_to_color32_packed(raw_color) as u8,
                    (gba_color_to_color32_packed(raw_color) >> 8) as u8,
                    (gba_color_to_color32_packed(raw_color) >> 16) as u8,
                    (gba_color_to_color32_packed(raw_color) >> 24) as u8,
                ),
                gba_color_to_color32(raw_color)
            );
        }
    }
}
