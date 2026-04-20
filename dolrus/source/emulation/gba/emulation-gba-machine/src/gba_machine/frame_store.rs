use common_types::FrameIndex;

use crate::{GbaMachineCompletedFrame, GbaMachineVisibleFrame};

#[derive(Debug)]
pub(super) struct GbaMachineFrameStore {
    pub(super) completed_frame: Option<GbaMachineCompletedFrame>,
    pub(super) next_completed_frame_index: FrameIndex,
    pub(super) recycled_visible_frame: Option<GbaMachineVisibleFrame>,
    pub(super) visible_frame: GbaMachineVisibleFrame,
    pub(super) visible_frame_presents_completed_frame: bool,
}

impl Default for GbaMachineFrameStore {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaMachineFrameStore {
    pub(super) fn new() -> Self {
        Self {
            completed_frame: None,
            next_completed_frame_index: FrameIndex(0),
            recycled_visible_frame: None,
            visible_frame: GbaMachineVisibleFrame::new(),
            visible_frame_presents_completed_frame: false,
        }
    }

    pub(super) fn clear_visible_frame(&mut self) {
        self.visible_frame.clear();
        self.visible_frame_presents_completed_frame = false;
    }

    pub(super) fn clear_display_state_preserving_frame_index(&mut self) {
        self.completed_frame = None;
        self.recycled_visible_frame = None;
        self.visible_frame = GbaMachineVisibleFrame::new();
        self.visible_frame_presents_completed_frame = false;
    }
}
