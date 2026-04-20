use common_errors::DolrusError;
use common_types::FrameIndex;

use super::GbaMachine;
use crate::{GbaMachineCompletedFrame, GbaMachineVisibleFrame};

impl GbaMachine {
    pub fn visible_frame(&self) -> &GbaMachineVisibleFrame {
        if self.visible_frame_presents_completed_frame {
            if let Some(completed_frame) = self.completed_frame.as_deref() {
                return completed_frame.visible_frame();
            }
        }

        self.visible_frame.as_ref()
    }

    pub fn completed_frame(&self) -> Option<&GbaMachineCompletedFrame> {
        self.completed_frame.as_deref()
    }

    pub(crate) fn clear_visible_frame(&mut self) {
        self.visible_frame.as_mut().clear();
        self.visible_frame_presents_completed_frame = false;
    }

    pub(crate) fn latch_completed_visible_frame(&mut self) -> Result<(), DolrusError> {
        let completed_frame_index = self.next_completed_frame_index;
        let next_completed_frame_index = completed_frame_index
            .0
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine completed frame index overflowed"))?;

        let next_visible_frame = self
            .recycled_visible_frame
            .take()
            .unwrap_or_else(|| Box::new(GbaMachineVisibleFrame::new()));
        let completed_visible_frame = std::mem::replace(&mut self.visible_frame, next_visible_frame);
        self.recycled_visible_frame = match self.completed_frame.as_mut() {
            Some(completed_frame) => Some(completed_frame.replace_contents(completed_frame_index, completed_visible_frame)),
            None => {
                self.completed_frame = Some(Box::new(GbaMachineCompletedFrame::from_boxed(completed_frame_index, completed_visible_frame)));
                None
            }
        };
        self.visible_frame_presents_completed_frame = true;
        self.next_completed_frame_index = FrameIndex(next_completed_frame_index);
        Ok(())
    }

    pub(crate) fn capture_current_visible_scanline(&mut self) -> Result<(), DolrusError> {
        let register_bank = self.memory_map.io_register_bank()?;
        let current_scanline = register_bank.vertical_count();
        let display_mode = register_bank.display_control_register().display_mode();

        if usize::from(current_scanline) >= GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT || display_mode > 5 {
            return Ok(());
        }

        let scanline_output = self
            .ppu_controller
            .resolve_scanline_output_from_register_bank(register_bank, &self.memory_map)?;
        if scanline_output.scanline() != current_scanline {
            return Err(DolrusError::new(format!(
                "gba machine visible frame capture expected scanline {current_scanline} but the PPU resolved scanline {}",
                scanline_output.scanline()
            )));
        }

        self.visible_frame
            .as_mut()
            .capture_scanline_output(&scanline_output)
    }
}
