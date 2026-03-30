use crate::{GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionStepOutcome};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionSteppedJoybusHostWorkOutcome {
    step_outcome: GbaLinkedSessionStepOutcome,
    blocked_joybus_host_work_batch: Option<GbaLinkedSessionBlockedJoybusHostWorkBatch>,
}

impl GbaLinkedSessionSteppedJoybusHostWorkOutcome {
    pub fn new(
        step_outcome: GbaLinkedSessionStepOutcome,
        blocked_joybus_host_work_batch: Option<GbaLinkedSessionBlockedJoybusHostWorkBatch>,
    ) -> Self {
        Self {
            step_outcome,
            blocked_joybus_host_work_batch,
        }
    }

    pub fn step_outcome(&self) -> &GbaLinkedSessionStepOutcome {
        &self.step_outcome
    }

    pub fn blocked_joybus_host_work_batch(&self) -> Option<&GbaLinkedSessionBlockedJoybusHostWorkBatch> {
        self.blocked_joybus_host_work_batch.as_ref()
    }

    pub fn into_parts(self) -> (GbaLinkedSessionStepOutcome, Option<GbaLinkedSessionBlockedJoybusHostWorkBatch>) {
        (self.step_outcome, self.blocked_joybus_host_work_batch)
    }
}
