use super::GbaMachine;
use super::arm7tdmi_block_store::{GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiBlockMemoryPlanKind};
use super::arm7tdmi_execution::{GbaMachineArm7tdmiActiveBlockTailInstructionStep, GbaMachineArm7tdmiActiveBlockTailRunStep};
use common_errors::DolrusError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDirectSafeExecutableSpan {
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    next_instruction_address: u32,
    remaining_op_count: u16,
}

impl GbaMachineArm7tdmiDirectSafeExecutableSpan {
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
                next_instruction_address: start_instruction_address,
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

    const fn next_instruction_address(self) -> u32 {
        self.next_instruction_address
    }

    fn can_continue_from(
        self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> bool {
        self.next_instruction_address == active_block_tail_cursor.instruction_address() && self.memory_plan_kind == active_block_tail_cursor.memory_plan_kind()
    }

    const fn remaining_op_count(self) -> u16 {
        self.remaining_op_count
    }

    fn consume_next_cursor(
        &mut self,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) {
        self.remaining_op_count = self.remaining_op_count.saturating_sub(1);
        let Some(next_tail_cursor) = next_tail_cursor else {
            self.remaining_op_count = 0;
            return;
        };
        self.next_instruction_address = next_tail_cursor.instruction_address();
        self.memory_plan_kind = next_tail_cursor.memory_plan_kind();
    }

    #[cfg(test)]
    fn consume_one_for_test(&mut self) {
        self.remaining_op_count = self.remaining_op_count.saturating_sub(1);
    }

    const fn is_empty(self) -> bool {
        self.remaining_op_count == 0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveTailExecutableSpanCandidate {
    direct_safe_span: Option<GbaMachineArm7tdmiDirectSafeExecutableSpan>,
}

impl GbaMachineArm7tdmiActiveTailExecutableSpanCandidate {
    pub(super) fn should_skip_register_only_probe(self) -> bool {
        self.direct_safe_span
            .is_some_and(GbaMachineArm7tdmiDirectSafeExecutableSpan::should_skip_register_only_probe)
    }

    pub(super) fn observe_direct_safe_cursor(
        &mut self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) {
        let Some(candidate_span) = GbaMachineArm7tdmiDirectSafeExecutableSpan::from_active_tail_cursor(active_block_tail_cursor) else {
            return;
        };
        debug_assert_eq!(candidate_span.next_instruction_address(), active_block_tail_cursor.instruction_address());
        if candidate_span.remaining_op_count() > self.remaining_direct_safe_op_count() {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate(candidate_span.remaining_op_count());
            self.direct_safe_span = Some(candidate_span);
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

    pub(super) fn execute_direct_safe_cursor_run(
        &mut self,
        machine: &mut GbaMachine,
        mut active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        max_cycle_count: u32,
        max_op_count: u16,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let Some(direct_safe_span) = self.direct_safe_span else {
            return Ok(None);
        };
        let max_direct_safe_op_count = direct_safe_span.remaining_op_count().min(max_op_count);
        if max_cycle_count == 0 || max_direct_safe_op_count == 0 {
            return Ok(None);
        }

        let mut total_cycle_count = 0u32;
        let mut executed_op_count = 0u16;
        let mut next_tail_cursor = Some(active_block_tail_cursor);
        while executed_op_count < max_direct_safe_op_count && total_cycle_count < max_cycle_count {
            let Some(direct_safe_span) = self.direct_safe_span else {
                break;
            };
            if !direct_safe_span.can_continue_from(active_block_tail_cursor) {
                self.clear();
                break;
            }
            let Some(direct_safe_step) = machine.execute_direct_safe_arm7tdmi_memory_plan_from_active_block_tail_cursor(active_block_tail_cursor)? else {
                self.clear();
                break;
            };
            let (instruction_step, next_cursor) = direct_safe_step.into_parts();
            total_cycle_count = total_cycle_count
                .checked_add(instruction_step.cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine direct-safe executable span cycle count overflowed"))?;
            executed_op_count = executed_op_count.saturating_add(1);
            next_tail_cursor = next_cursor;
            self.consume_next_cursor(next_tail_cursor);
            let Some(next_cursor) = next_cursor else {
                break;
            };
            active_block_tail_cursor = next_cursor;
        }

        if executed_op_count == 0 {
            return Ok(None);
        }

        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            u32::from(executed_op_count),
            next_tail_cursor,
        )))
    }

    pub(super) fn clear(&mut self) {
        self.direct_safe_span = None;
    }

    pub(super) fn consume_next_cursor(
        &mut self,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) {
        let Some(direct_safe_span) = self.direct_safe_span.as_mut() else {
            return;
        };
        direct_safe_span.consume_next_cursor(next_tail_cursor);
        if direct_safe_span.is_empty() {
            self.clear();
        }
    }

    #[cfg(test)]
    fn consume_one_for_test(&mut self) {
        let Some(direct_safe_span) = self.direct_safe_span.as_mut() else {
            return;
        };
        direct_safe_span.consume_one_for_test();
        if direct_safe_span.is_empty() {
            self.clear();
        }
    }

    fn remaining_direct_safe_op_count(self) -> u16 {
        self.direct_safe_span
            .map(GbaMachineArm7tdmiDirectSafeExecutableSpan::remaining_op_count)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::{GbaMachineArm7tdmiActiveTailExecutableSpanCandidate, GbaMachineArm7tdmiDirectSafeExecutableSpan};
    use crate::gba_machine::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;

    #[test]
    fn direct_safe_executable_span_ignores_empty_runs() {
        assert_eq!(
            GbaMachineArm7tdmiDirectSafeExecutableSpan::new(GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset, 0x0800_0000, 0),
            None
        );
        assert_eq!(
            GbaMachineArm7tdmiDirectSafeExecutableSpan::new(GbaMachineArm7tdmiBlockMemoryPlanKind::None, 0x0800_0000, 3),
            None
        );
        assert_eq!(
            GbaMachineArm7tdmiDirectSafeExecutableSpan::new(GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset, 0x0800_0000, 3,)
                .map(GbaMachineArm7tdmiDirectSafeExecutableSpan::remaining_op_count),
            Some(3)
        );
    }

    #[test]
    fn active_tail_executable_span_candidate_consumes_direct_safe_span() {
        let mut candidate = GbaMachineArm7tdmiActiveTailExecutableSpanCandidate {
            direct_safe_span: GbaMachineArm7tdmiDirectSafeExecutableSpan::new(GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset, 0x0800_0000, 2),
        };

        assert!(candidate.should_skip_register_only_probe());
        candidate.consume_one_for_test();
        assert!(candidate.should_skip_register_only_probe());
        candidate.consume_one_for_test();
        assert!(!candidate.should_skip_register_only_probe());
    }

    #[test]
    fn active_tail_executable_span_candidate_clear_discards_direct_safe_span() {
        let mut candidate = GbaMachineArm7tdmiActiveTailExecutableSpanCandidate {
            direct_safe_span: GbaMachineArm7tdmiDirectSafeExecutableSpan::new(GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset, 0x0800_0000, 2),
        };

        candidate.clear();

        assert!(!candidate.should_skip_register_only_probe());
    }
}
