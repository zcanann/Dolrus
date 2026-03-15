use common_types::FrameIndex;
use emulation_session_types::ConsoleHandle;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaLinkedSessionCompletedFrameEvent {
    completed_frame_handoff_count: u32,
    console_handle: ConsoleHandle,
    latest_completed_frame_index: FrameIndex,
}

impl GbaLinkedSessionCompletedFrameEvent {
    pub fn new(
        console_handle: ConsoleHandle,
        completed_frame_handoff_count: u32,
        latest_completed_frame_index: FrameIndex,
    ) -> Self {
        Self {
            completed_frame_handoff_count,
            console_handle,
            latest_completed_frame_index,
        }
    }

    pub const fn completed_frame_handoff_count(&self) -> u32 {
        self.completed_frame_handoff_count
    }

    pub const fn console_handle(&self) -> ConsoleHandle {
        self.console_handle
    }

    pub fn console_index(&self) -> usize {
        usize::from(self.console_handle.console_index)
    }

    pub const fn latest_completed_frame_index(&self) -> FrameIndex {
        self.latest_completed_frame_index
    }
}
