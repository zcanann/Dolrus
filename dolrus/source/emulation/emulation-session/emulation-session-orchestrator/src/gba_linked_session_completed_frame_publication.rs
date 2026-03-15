use emulation_gba_machine::GbaMachineCompletedFrame;
use emulation_session_types::ConsoleHandle;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaLinkedSessionCompletedFramePublication {
    completed_frame: GbaMachineCompletedFrame,
    completed_frame_handoff_count: u32,
    console_handle: ConsoleHandle,
}

impl GbaLinkedSessionCompletedFramePublication {
    pub fn new(
        console_handle: ConsoleHandle,
        completed_frame_handoff_count: u32,
        completed_frame: GbaMachineCompletedFrame,
    ) -> Self {
        Self {
            completed_frame,
            completed_frame_handoff_count,
            console_handle,
        }
    }

    pub const fn completed_frame(&self) -> &GbaMachineCompletedFrame {
        &self.completed_frame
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
}
