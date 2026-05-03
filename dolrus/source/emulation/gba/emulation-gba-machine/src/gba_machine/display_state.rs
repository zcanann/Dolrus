use common_errors::DolrusError;
use emulation_gba_ppu::{GbaPpuBitmapDirectScanlineMissReason, GbaPpuBitmapDirectScanlinePath};

use super::GbaMachine;
use crate::GbaMachineDisplayState;

impl GbaMachine {
    pub fn display_state(&self) -> Result<GbaMachineDisplayState, DolrusError> {
        let (display_control, blend_effect, display_status_raw_value, vertical_count) = self.memory_map.with_io_register_bank(|register_bank| {
            Ok((
                register_bank.display_control_register(),
                register_bank.blend_control_register().effect(),
                register_bank.display_status(),
                u16::from(register_bank.vertical_count()),
            ))
        })?;
        let backdrop_color_raw_value = self.memory_map.read_palette_entry(0)?;
        let bitmap_direct_scanline_path = if !matches!(display_control.display_mode(), 3..=5) {
            GbaPpuBitmapDirectScanlinePath::Miss(GbaPpuBitmapDirectScanlineMissReason::UnsupportedDisplayMode)
        } else {
            self.ppu_controller
                .classify_bitmap_direct_scanline_path(&self.memory_map)?
        };

        Ok(GbaMachineDisplayState::new(
            display_control.raw_value(),
            display_status_raw_value,
            vertical_count,
            backdrop_color_raw_value,
            display_control.display_mode(),
            display_control.frame_select(),
            display_control.forced_blank(),
            blend_effect,
            display_control.background_0_enabled(),
            display_control.background_1_enabled(),
            display_control.background_2_enabled(),
            display_control.background_3_enabled(),
            display_control.objects_enabled(),
            display_control.window_0_enabled(),
            display_control.window_1_enabled(),
            display_control.object_window_enabled(),
            bitmap_direct_scanline_path,
        ))
    }
}
