use common_types::FrameIndex;

use crate::GbaMachineVisibleFrame;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaMachineCompletedFrame {
    frame_index: FrameIndex,
    visible_frame: GbaMachineVisibleFrame,
}

impl GbaMachineCompletedFrame {
    pub fn new(
        frame_index: FrameIndex,
        visible_frame: GbaMachineVisibleFrame,
    ) -> Self {
        Self { frame_index, visible_frame }
    }

    pub const fn frame_index(&self) -> FrameIndex {
        self.frame_index
    }

    pub fn visible_frame(&self) -> &GbaMachineVisibleFrame {
        &self.visible_frame
    }

    pub(crate) fn replace_contents(
        &mut self,
        frame_index: FrameIndex,
        visible_frame: GbaMachineVisibleFrame,
    ) -> GbaMachineVisibleFrame {
        self.frame_index = frame_index;
        std::mem::replace(&mut self.visible_frame, visible_frame)
    }
}
