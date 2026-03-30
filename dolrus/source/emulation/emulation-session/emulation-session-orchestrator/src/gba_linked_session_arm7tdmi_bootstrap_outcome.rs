use crate::GbaLinkedSessionCompletedFramePublication;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionArm7tdmiBootstrapOutcome {
    completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
}

impl GbaLinkedSessionArm7tdmiBootstrapOutcome {
    pub fn new(completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>) -> Self {
        Self { completed_frame_publications }
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        &self.completed_frame_publications
    }
}
