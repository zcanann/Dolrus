use common_errors::DolrusError;

use super::GbaMachine;
use crate::GbaMachineVisibleFrame;

impl GbaMachine {
    pub const fn visible_frame(&self) -> &GbaMachineVisibleFrame {
        &self.visible_frame
    }

    pub(crate) fn clear_visible_frame(&mut self) {
        self.visible_frame.clear();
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

        self.visible_frame.capture_scanline_output(scanline_output)
    }
}
