use crate::{GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionStepOutcome};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionSteppedJoybusHostWorkOutcome {
    step_outcome: Box<GbaLinkedSessionStepOutcome>,
    blocked_joybus_host_work_batch: Option<GbaLinkedSessionBlockedJoybusHostWorkBatch>,
}

impl GbaLinkedSessionSteppedJoybusHostWorkOutcome {
    pub fn new(
        step_outcome: GbaLinkedSessionStepOutcome,
        blocked_joybus_host_work_batch: Option<GbaLinkedSessionBlockedJoybusHostWorkBatch>,
    ) -> Self {
        Self {
            step_outcome: Box::new(step_outcome),
            blocked_joybus_host_work_batch,
        }
    }

    pub fn into_parts(self) -> (GbaLinkedSessionStepOutcome, Option<GbaLinkedSessionBlockedJoybusHostWorkBatch>) {
        (*self.step_outcome, self.blocked_joybus_host_work_batch)
    }
}
