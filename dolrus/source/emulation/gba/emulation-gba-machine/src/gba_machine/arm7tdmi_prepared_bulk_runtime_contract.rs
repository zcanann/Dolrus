use common_errors::DolrusError;
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::EffectGraphPreparedEffectGroupMemberPayloadRef;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::{
    GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiActiveBlockTailCursorAdvance, GbaMachineArm7tdmiActiveBlockTailRunStep,
};
use super::arm7tdmi_timing::GbaMachineArm7tdmiInstructionFetchTimingPlan;
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiBlockFallbackReason;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBulkInstructionTiming {
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
}

impl GbaMachineArm7tdmiPreparedBulkInstructionTiming {
    const fn from_tail_cursor(tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor) -> Self {
        Self {
            instruction_address: tail_cursor.instruction_address(),
            instruction_fetch_timing_plan: tail_cursor.instruction_fetch_timing_plan,
        }
    }

    pub(super) const fn instruction_address(&self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn instruction_fetch_timing_plan(&self) -> GbaMachineArm7tdmiInstructionFetchTimingPlan {
        self.instruction_fetch_timing_plan
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBulkRuntimeContract {
    first_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    consumed_op_count: u16,
    max_cycle_count: u32,
}

impl GbaMachineArm7tdmiPreparedBulkRuntimeContract {
    pub(super) fn try_new(
        first_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        consumed_op_count: u16,
        max_cycle_count: u32,
    ) -> Option<Self> {
        if consumed_op_count == 0 || max_cycle_count == 0 || consumed_op_count > first_tail_cursor.remaining_runtime_safe_op_count() {
            return None;
        }
        Some(Self {
            first_tail_cursor,
            consumed_op_count,
            max_cycle_count,
        })
    }

    pub(super) const fn first_tail_cursor(&self) -> GbaMachineArm7tdmiActiveBlockTailCursor {
        self.first_tail_cursor
    }

    pub(super) const fn instruction_address(&self) -> u32 {
        self.first_tail_cursor.instruction_address()
    }

    pub(super) const fn execution_mode(&self) -> ArmExecutionMode {
        self.first_tail_cursor.execution_mode()
    }

    pub(super) fn member_payload_ref(&self) -> EffectGraphPreparedEffectGroupMemberPayloadRef {
        EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(u64::from(self.instruction_address()), self.consumed_op_count())
    }

    pub(super) fn validate_current_execution(
        &self,
        machine: &mut GbaMachine,
    ) -> Result<bool, DolrusError> {
        if machine.direct_safe_active_tail_cursor_matches_current_execution(self.first_tail_cursor())? {
            return Ok(true);
        }
        machine.clear_active_arm7tdmi_block_cursor();
        machine
            .arm7tdmi_performance_counters
            .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMismatch);
        Ok(false)
    }

    pub(super) fn trusted_instruction_timing_after_op_count(
        &self,
        machine: &GbaMachine,
        trusted_op_count: u16,
    ) -> Option<GbaMachineArm7tdmiPreparedBulkInstructionTiming> {
        machine
            .trusted_active_arm7tdmi_block_tail_cursor_after_op_count(self.first_tail_cursor(), trusted_op_count)
            .cursor()
            .map(GbaMachineArm7tdmiPreparedBulkInstructionTiming::from_tail_cursor)
    }

    pub(super) fn advance_after_trusted_run(
        &self,
        machine: &mut GbaMachine,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailCursor>, DolrusError> {
        let executed_instruction_count = usize::try_from(self.executed_instruction_count())
            .map_err(|_| DolrusError::new("gba machine prepared bulk executed instruction count exceeded host usize"))?;
        let next_tail_cursor = match machine.advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(self.first_tail_cursor(), executed_instruction_count) {
            GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted => {
                return Err(DolrusError::new("gba machine prepared bulk could not advance active cursor after execution"));
            }
            GbaMachineArm7tdmiActiveBlockTailCursorAdvance::BlockEnd => None,
            GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(next_tail_cursor) => Some(next_tail_cursor),
        };
        if machine.active_arm7tdmi_block_cursor_is_active() {
            Ok(next_tail_cursor)
        } else {
            Ok(None)
        }
    }

    pub(super) const fn executed_instruction_count(&self) -> u32 {
        self.consumed_op_count as u32
    }

    pub(super) const fn consumed_op_count(&self) -> u16 {
        self.consumed_op_count
    }

    pub(super) const fn max_cycle_count(&self) -> u32 {
        self.max_cycle_count
    }

    pub(super) const fn run_step(
        &self,
        total_cycle_count: u32,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> GbaMachineArm7tdmiActiveBlockTailRunStep {
        GbaMachineArm7tdmiActiveBlockTailRunStep::new(total_cycle_count, self.executed_instruction_count(), next_tail_cursor)
    }
}
