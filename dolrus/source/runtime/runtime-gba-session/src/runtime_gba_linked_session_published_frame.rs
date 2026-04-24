use emulation_gba_machine::GbaMachineVisibleFrame;

pub struct RuntimeGbaLinkedSessionPublishedFrame {
    visible_frame: GbaMachineVisibleFrame,
}

impl RuntimeGbaLinkedSessionPublishedFrame {
    pub(crate) fn new() -> Self {
        Self {
            visible_frame: GbaMachineVisibleFrame::new(),
        }
    }

    pub(crate) fn sync_from_visible_frame(
        &mut self,
        visible_frame: &GbaMachineVisibleFrame,
    ) {
        self.visible_frame.copy_from_frame(visible_frame);
    }

    pub fn visible_frame(&self) -> &GbaMachineVisibleFrame {
        &self.visible_frame
    }
}
