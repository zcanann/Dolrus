use super::GbaMachine;
use super::arm7tdmi_block_store::GbaMachineArm7tdmiActiveBlockTailCursor;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveTailEffectTapeCandidate {
    remaining_op_count: u16,
}

impl GbaMachineArm7tdmiActiveTailEffectTapeCandidate {
    pub(super) const fn should_skip_register_only_probe(self) -> bool {
        self.remaining_op_count != 0
    }

    pub(super) fn observe_direct_safe_cursor(
        &mut self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) {
        let candidate_op_count = active_block_tail_cursor.remaining_direct_safe_memory_plan_run_op_count();
        if candidate_op_count > self.remaining_op_count {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate(candidate_op_count);
            self.remaining_op_count = candidate_op_count;
        }
    }

    pub(super) fn clear(&mut self) {
        self.remaining_op_count = 0;
    }

    pub(super) fn consume_one(&mut self) {
        self.remaining_op_count = self.remaining_op_count.saturating_sub(1);
    }
}
