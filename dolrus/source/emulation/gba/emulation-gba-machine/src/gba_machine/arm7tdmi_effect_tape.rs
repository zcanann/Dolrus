use super::GbaMachine;
use super::arm7tdmi_block_store::GbaMachineArm7tdmiActiveBlockTailCursor;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDirectSafeEffectRun {
    remaining_op_count: u16,
}

impl GbaMachineArm7tdmiDirectSafeEffectRun {
    const fn new(remaining_op_count: u16) -> Option<Self> {
        if remaining_op_count == 0 { None } else { Some(Self { remaining_op_count }) }
    }

    const fn remaining_op_count(self) -> u16 {
        self.remaining_op_count
    }

    fn consume_one(&mut self) {
        self.remaining_op_count = self.remaining_op_count.saturating_sub(1);
    }

    const fn is_empty(self) -> bool {
        self.remaining_op_count == 0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveTailEffectTapeCandidate {
    direct_safe_run: Option<GbaMachineArm7tdmiDirectSafeEffectRun>,
}

impl GbaMachineArm7tdmiActiveTailEffectTapeCandidate {
    pub(super) fn should_skip_register_only_probe(self) -> bool {
        self.remaining_direct_safe_op_count() != 0
    }

    pub(super) fn observe_direct_safe_cursor(
        &mut self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) {
        let candidate_op_count = active_block_tail_cursor.remaining_direct_safe_memory_plan_run_op_count();
        if candidate_op_count > self.remaining_direct_safe_op_count() {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate(candidate_op_count);
            self.direct_safe_run = GbaMachineArm7tdmiDirectSafeEffectRun::new(candidate_op_count);
        }
    }

    pub(super) fn clear(&mut self) {
        self.direct_safe_run = None;
    }

    pub(super) fn consume_one(&mut self) {
        let Some(direct_safe_run) = self.direct_safe_run.as_mut() else {
            return;
        };
        direct_safe_run.consume_one();
        if direct_safe_run.is_empty() {
            self.clear();
        }
    }

    fn remaining_direct_safe_op_count(self) -> u16 {
        self.direct_safe_run
            .map(GbaMachineArm7tdmiDirectSafeEffectRun::remaining_op_count)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::{GbaMachineArm7tdmiActiveTailEffectTapeCandidate, GbaMachineArm7tdmiDirectSafeEffectRun};

    #[test]
    fn direct_safe_effect_run_ignores_empty_runs() {
        assert_eq!(GbaMachineArm7tdmiDirectSafeEffectRun::new(0), None);
        assert_eq!(
            GbaMachineArm7tdmiDirectSafeEffectRun::new(3).map(GbaMachineArm7tdmiDirectSafeEffectRun::remaining_op_count),
            Some(3)
        );
    }

    #[test]
    fn active_tail_effect_candidate_consumes_direct_safe_run() {
        let mut candidate = GbaMachineArm7tdmiActiveTailEffectTapeCandidate {
            direct_safe_run: GbaMachineArm7tdmiDirectSafeEffectRun::new(2),
        };

        assert!(candidate.should_skip_register_only_probe());
        candidate.consume_one();
        assert!(candidate.should_skip_register_only_probe());
        candidate.consume_one();
        assert!(!candidate.should_skip_register_only_probe());
    }

    #[test]
    fn active_tail_effect_candidate_clear_discards_direct_safe_run() {
        let mut candidate = GbaMachineArm7tdmiActiveTailEffectTapeCandidate {
            direct_safe_run: GbaMachineArm7tdmiDirectSafeEffectRun::new(2),
        };

        candidate.clear();

        assert!(!candidate.should_skip_register_only_probe());
    }
}
