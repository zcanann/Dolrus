use common_types::FrameIndex;

use crate::GbaMachineVisibleFrame;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaMachineCompletedFrame {
    frame_index: FrameIndex,
    visible_frame: Box<GbaMachineVisibleFrame>,
}

impl GbaMachineCompletedFrame {
    pub fn new(
        frame_index: FrameIndex,
        visible_frame: GbaMachineVisibleFrame,
    ) -> Self {
        Self {
            frame_index,
            visible_frame: Box::new(visible_frame),
        }
    }

    pub const fn frame_index(&self) -> FrameIndex {
        self.frame_index
    }

    pub fn visible_frame(&self) -> &GbaMachineVisibleFrame {
        self.visible_frame.as_ref()
    }
}
