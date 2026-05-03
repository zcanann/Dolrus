use super::GbaMachine;
use super::arm7tdmi_block_store::{GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiBlockMemoryPlanKind};
use super::arm7tdmi_execution::GbaMachineArm7tdmiActiveBlockTailInstructionStep;
use common_errors::DolrusError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDirectSafeEffectRun {
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    start_instruction_address: u32,
    remaining_op_count: u16,
}

impl GbaMachineArm7tdmiDirectSafeEffectRun {
    const fn new(
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        start_instruction_address: u32,
        remaining_op_count: u16,
    ) -> Option<Self> {
        if remaining_op_count == 0 || matches!(memory_plan_kind, GbaMachineArm7tdmiBlockMemoryPlanKind::None) {
            None
        } else {
            Some(Self {
                memory_plan_kind,
                start_instruction_address,
                remaining_op_count,
            })
        }
    }

    fn from_active_tail_cursor(active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor) -> Option<Self> {
        Self::new(
            active_block_tail_cursor.memory_plan_kind(),
            active_block_tail_cursor.instruction_address(),
            active_block_tail_cursor.remaining_direct_safe_memory_plan_run_op_count(),
        )
    }

    const fn should_skip_register_only_probe(self) -> bool {
        !matches!(self.memory_plan_kind, GbaMachineArm7tdmiBlockMemoryPlanKind::None) && self.remaining_op_count != 0
    }

    const fn start_instruction_address(self) -> u32 {
        self.start_instruction_address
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
        self.direct_safe_run
            .is_some_and(GbaMachineArm7tdmiDirectSafeEffectRun::should_skip_register_only_probe)
    }

    pub(super) fn observe_direct_safe_cursor(
        &mut self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) {
        let Some(candidate_run) = GbaMachineArm7tdmiDirectSafeEffectRun::from_active_tail_cursor(active_block_tail_cursor) else {
            return;
        };
        debug_assert_eq!(candidate_run.start_instruction_address(), active_block_tail_cursor.instruction_address());
        if candidate_run.remaining_op_count() > self.remaining_direct_safe_op_count() {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate(candidate_run.remaining_op_count());
            self.direct_safe_run = Some(candidate_run);
        }
    }

    pub(super) fn execute_direct_safe_cursor_step(
        &mut self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let direct_safe_step = machine.execute_direct_safe_arm7tdmi_memory_plan_from_active_block_tail_cursor(active_block_tail_cursor)?;
        if direct_safe_step.is_some() {
            self.observe_direct_safe_cursor(machine, active_block_tail_cursor);
        }
        Ok(direct_safe_step)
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
    use crate::gba_machine::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;

    #[test]
    fn direct_safe_effect_run_ignores_empty_runs() {
        assert_eq!(
            GbaMachineArm7tdmiDirectSafeEffectRun::new(GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset, 0x0800_0000, 0),
            None
        );
        assert_eq!(
            GbaMachineArm7tdmiDirectSafeEffectRun::new(GbaMachineArm7tdmiBlockMemoryPlanKind::None, 0x0800_0000, 3),
            None
        );
        assert_eq!(
            GbaMachineArm7tdmiDirectSafeEffectRun::new(GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset, 0x0800_0000, 3,)
                .map(GbaMachineArm7tdmiDirectSafeEffectRun::remaining_op_count),
            Some(3)
        );
    }

    #[test]
    fn active_tail_effect_candidate_consumes_direct_safe_run() {
        let mut candidate = GbaMachineArm7tdmiActiveTailEffectTapeCandidate {
            direct_safe_run: GbaMachineArm7tdmiDirectSafeEffectRun::new(GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset, 0x0800_0000, 2),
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
            direct_safe_run: GbaMachineArm7tdmiDirectSafeEffectRun::new(GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset, 0x0800_0000, 2),
        };

        candidate.clear();

        assert!(!candidate.should_skip_register_only_probe());
    }
}
