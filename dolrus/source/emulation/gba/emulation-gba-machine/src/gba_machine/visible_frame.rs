use common_errors::DolrusError;
use common_types::FrameIndex;

use super::GbaMachine;
use crate::{GbaMachineCompletedFrame, GbaMachineVisibleFrame};

impl GbaMachine {
    pub fn visible_frame(&self) -> &GbaMachineVisibleFrame {
        if self.frame_store.visible_frame_presents_completed_frame {
            if let Some(completed_frame) = self.frame_store.completed_frame.as_ref() {
                return completed_frame.visible_frame();
            }
        }

        &self.frame_store.visible_frame
    }

    pub fn completed_frame(&self) -> Option<&GbaMachineCompletedFrame> {
        self.frame_store.completed_frame.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn next_completed_frame_index(&self) -> FrameIndex {
        self.frame_store.next_completed_frame_index
    }

    pub(crate) fn clear_visible_frame(&mut self) {
        self.frame_store.clear_visible_frame();
    }

    pub(crate) fn latch_completed_visible_frame(&mut self) -> Result<(), DolrusError> {
        let completed_frame_index = self.frame_store.next_completed_frame_index;
        let next_completed_frame_index = completed_frame_index
            .0
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine completed frame index overflowed"))?;

        let next_visible_frame = self
            .frame_store
            .recycled_visible_frame
            .take()
            .unwrap_or_default();
        let completed_visible_frame = std::mem::replace(&mut self.frame_store.visible_frame, next_visible_frame);
        self.frame_store.recycled_visible_frame = match self.frame_store.completed_frame.as_mut() {
            Some(completed_frame) => Some(completed_frame.replace_contents(completed_frame_index, completed_visible_frame)),
            None => {
                self.frame_store.completed_frame = Some(GbaMachineCompletedFrame::new(completed_frame_index, completed_visible_frame));
                None
            }
        };
        self.frame_store.visible_frame_presents_completed_frame = true;
        self.frame_store.next_completed_frame_index = FrameIndex(next_completed_frame_index);
        Ok(())
    }

    pub(crate) fn capture_current_visible_scanline(&mut self) -> Result<(), DolrusError> {
        let register_bank = self.memory_map.io_register_bank()?;
        let current_scanline = register_bank.vertical_count();
        let display_control = register_bank.display_control_register();
        let display_mode = display_control.display_mode();

        if usize::from(current_scanline) >= GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT || display_mode > 5 {
            return Ok(());
        }

        let visible_frame = &mut self.frame_store.visible_frame;
        let uses_bitmap_runs = matches!(display_mode, 3..=5);
        if display_control.forced_blank() {
            return visible_frame.capture_forced_blank_scanline(current_scanline, uses_bitmap_runs);
        }

        if uses_bitmap_runs {
            let (scanline_pixels, scanline_bitmap_runs) = visible_frame.scanline_capture_buffers_mut(current_scanline)?;
            self.ppu_controller
                .write_bitmap_scanline_colors_and_runs_from_register_bank(
                    register_bank,
                    &self.memory_map,
                    current_scanline,
                    scanline_pixels,
                    scanline_bitmap_runs,
                )?;
        } else {
            let scanline_pixels = visible_frame.scanline_pixels_mut(current_scanline)?;
            self.ppu_controller
                .write_scanline_colors_from_register_bank(register_bank, &self.memory_map, current_scanline, scanline_pixels)?;
        }
        visible_frame.mark_scanline_captured(current_scanline, uses_bitmap_runs)
    }
}
