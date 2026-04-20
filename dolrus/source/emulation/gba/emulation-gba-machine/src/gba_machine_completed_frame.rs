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
        Self::from_boxed(frame_index, Box::new(visible_frame))
    }

    pub(crate) fn from_boxed(
        frame_index: FrameIndex,
        visible_frame: Box<GbaMachineVisibleFrame>,
    ) -> Self {
        Self { frame_index, visible_frame }
    }

    pub const fn frame_index(&self) -> FrameIndex {
        self.frame_index
    }

    pub fn visible_frame(&self) -> &GbaMachineVisibleFrame {
        self.visible_frame.as_ref()
    }

    pub(crate) fn replace_contents(
        &mut self,
        frame_index: FrameIndex,
        visible_frame: Box<GbaMachineVisibleFrame>,
    ) -> Box<GbaMachineVisibleFrame> {
        self.frame_index = frame_index;
        std::mem::replace(&mut self.visible_frame, visible_frame)
    }
}
