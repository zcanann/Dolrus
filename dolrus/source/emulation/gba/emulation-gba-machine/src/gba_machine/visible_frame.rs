use common_errors::DolrusError;
use common_types::FrameIndex;

use super::GbaMachine;
use crate::{GbaMachineCompletedFrame, GbaMachineVisibleFrame};

impl GbaMachine {
    pub fn visible_frame(&self) -> &GbaMachineVisibleFrame {
        self.visible_frame.as_ref()
    }

    pub fn completed_frame(&self) -> Option<&GbaMachineCompletedFrame> {
        self.completed_frame.as_deref()
    }

    pub(crate) fn clear_visible_frame(&mut self) {
        self.visible_frame.as_mut().clear();
    }

    pub(crate) fn latch_completed_visible_frame(&mut self) -> Result<(), DolrusError> {
        let completed_frame_index = self.next_completed_frame_index;
        let next_completed_frame_index = completed_frame_index
            .0
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine completed frame index overflowed"))?;

        self.completed_frame = Some(Box::new(GbaMachineCompletedFrame::new(
            completed_frame_index,
            self.visible_frame.as_ref().clone(),
        )));
        self.next_completed_frame_index = FrameIndex(next_completed_frame_index);
        Ok(())
    }

    pub(crate) fn capture_current_visible_scanline(&mut self) -> Result<(), DolrusError> {
        let (current_scanline, display_mode) = self
            .memory_map
            .with_io_register_bank(|register_bank| Ok((register_bank.vertical_count(), register_bank.display_control_register().display_mode())))?;

        if usize::from(current_scanline) >= GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT || display_mode > 5 {
            return Ok(());
        }

        let scanline_output = self.ppu_controller.resolve_scanline_output(&self.memory_map)?;
        if scanline_output.scanline() != current_scanline {
            return Err(DolrusError::new(format!(
                "gba machine visible frame capture expected scanline {current_scanline} but the PPU resolved scanline {}",
                scanline_output.scanline()
            )));
        }

        self.visible_frame
            .as_mut()
            .capture_scanline_output(scanline_output)
    }
}
