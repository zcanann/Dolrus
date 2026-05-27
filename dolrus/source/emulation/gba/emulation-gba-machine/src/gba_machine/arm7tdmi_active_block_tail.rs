use common_types::ArenaHandle;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;

use super::arm7tdmi_block_store::{
    GbaMachineArm7tdmiArmRegisterOnlyEffect, GbaMachineArm7tdmiBlockMemoryPlanKind, GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
    GbaMachineArm7tdmiThumbRegisterOnlyEffect,
};
use super::arm7tdmi_decode_cache::{CachedDecodedInstruction, DecodedHandlerKind};
use super::arm7tdmi_timing::{GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiInstructionFetchTimingPlan};
use super::audio_mmio_replay::GbaMachineInstructionAudioMmioReplayPlan;
use crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionStep;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveBlockCursor {
    pub(super) header_handle: ArenaHandle,
    pub(super) next_op_offset: u16,
}

impl GbaMachineArm7tdmiActiveBlockCursor {
    pub(super) const fn is_active(self) -> bool {
        !self.header_handle.is_dummy()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveBlockTailCursor {
    pub(super) active_block_cursor: GbaMachineArm7tdmiActiveBlockCursor,
    pub(super) block_op_index: usize,
    pub(super) decoded_instruction: CachedDecodedInstruction,
    pub(super) instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    pub(super) execution_mode: ArmExecutionMode,
    pub(super) instruction_address: u32,
    pub(super) memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    pub(super) register_only_internal_wait_kind: GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
    pub(super) arm_register_only_effect: Option<GbaMachineArm7tdmiArmRegisterOnlyEffect>,
    pub(super) thumb_register_only_effect: Option<GbaMachineArm7tdmiThumbRegisterOnlyEffect>,
    pub(super) second_register_only_run_op: Option<GbaMachineArm7tdmiActiveBlockTailRunOp>,
    pub(super) remaining_runtime_safe_op_count: u16,
    pub(super) remaining_register_only_run_op_count: u16,
    pub(super) remaining_direct_safe_memory_plan_run_op_count: u16,
    pub(super) preproved_runtime_safe_run_op_count: u16,
    pub(super) preproved_memory_tail_direct_safe_run_op_count: u16,
    pub(super) next_tail_cursor_after_one_op: Option<GbaMachineArm7tdmiActiveBlockTailCursorContinuation>,
    pub(super) next_tail_cursor_after_two_ops: Option<GbaMachineArm7tdmiActiveBlockTailCursorContinuation>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiRunAudioMmioReplayStep {
    replay_plan: GbaMachineInstructionAudioMmioReplayPlan,
    preceding_cycle_count: u32,
    instruction_cycle_count: u32,
}

impl GbaMachineArm7tdmiRunAudioMmioReplayStep {
    pub(super) const fn new(
        replay_plan: GbaMachineInstructionAudioMmioReplayPlan,
        preceding_cycle_count: u32,
        instruction_cycle_count: u32,
    ) -> Self {
        Self {
            replay_plan,
            preceding_cycle_count,
            instruction_cycle_count,
        }
    }

    pub(super) fn with_preceding_cycle_count_offset(
        &self,
        additional_preceding_cycle_count: u32,
    ) -> Option<Self> {
        Some(Self {
            replay_plan: self.replay_plan.clone(),
            preceding_cycle_count: self
                .preceding_cycle_count
                .checked_add(additional_preceding_cycle_count)?,
            instruction_cycle_count: self.instruction_cycle_count,
        })
    }

    pub(super) const fn replay_plan(&self) -> &GbaMachineInstructionAudioMmioReplayPlan {
        &self.replay_plan
    }

    pub(super) const fn preceding_cycle_count(&self) -> u32 {
        self.preceding_cycle_count
    }

    pub(super) const fn instruction_cycle_count(&self) -> u32 {
        self.instruction_cycle_count
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveBlockTailRunStep {
    cycle_count: u32,
    executed_instruction_count: u32,
    next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    requires_post_instruction_dma_service: bool,
    requires_runtime_flush_after_read: bool,
    suppresses_prepared_static_entry_after_run: bool,
    audio_mmio_replay_step: Option<GbaMachineArm7tdmiRunAudioMmioReplayStep>,
}

impl GbaMachineArm7tdmiActiveBlockTailRunStep {
    pub(super) const fn new(
        cycle_count: u32,
        executed_instruction_count: u32,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Self {
        Self {
            cycle_count,
            executed_instruction_count,
            next_tail_cursor,
            requires_post_instruction_dma_service: false,
            requires_runtime_flush_after_read: false,
            suppresses_prepared_static_entry_after_run: false,
            audio_mmio_replay_step: None,
        }
    }

    pub(super) const fn new_with_post_instruction_dma_service(
        cycle_count: u32,
        executed_instruction_count: u32,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Self {
        Self {
            cycle_count,
            executed_instruction_count,
            next_tail_cursor,
            requires_post_instruction_dma_service: true,
            requires_runtime_flush_after_read: false,
            suppresses_prepared_static_entry_after_run: false,
            audio_mmio_replay_step: None,
        }
    }

    pub(super) const fn new_with_runtime_flush_after_read(
        cycle_count: u32,
        executed_instruction_count: u32,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Self {
        Self {
            cycle_count,
            executed_instruction_count,
            next_tail_cursor,
            requires_post_instruction_dma_service: false,
            requires_runtime_flush_after_read: true,
            suppresses_prepared_static_entry_after_run: false,
            audio_mmio_replay_step: None,
        }
    }

    pub(super) const fn new_with_suppressing_runtime_boundary_flush(
        cycle_count: u32,
        executed_instruction_count: u32,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Self {
        Self {
            cycle_count,
            executed_instruction_count,
            next_tail_cursor,
            requires_post_instruction_dma_service: false,
            requires_runtime_flush_after_read: true,
            suppresses_prepared_static_entry_after_run: true,
            audio_mmio_replay_step: None,
        }
    }

    pub(super) const fn new_with_runtime_flush_after_read_and_post_instruction_dma_service(
        cycle_count: u32,
        executed_instruction_count: u32,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Self {
        Self {
            cycle_count,
            executed_instruction_count,
            next_tail_cursor,
            requires_post_instruction_dma_service: true,
            requires_runtime_flush_after_read: true,
            suppresses_prepared_static_entry_after_run: false,
            audio_mmio_replay_step: None,
        }
    }

    pub(super) const fn new_with_suppressing_runtime_boundary_flush_and_post_instruction_dma_service(
        cycle_count: u32,
        executed_instruction_count: u32,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Self {
        Self {
            cycle_count,
            executed_instruction_count,
            next_tail_cursor,
            requires_post_instruction_dma_service: true,
            requires_runtime_flush_after_read: true,
            suppresses_prepared_static_entry_after_run: true,
            audio_mmio_replay_step: None,
        }
    }

    pub(super) fn new_with_audio_mmio_replay_runtime_flush(
        cycle_count: u32,
        executed_instruction_count: u32,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
        audio_mmio_replay_step: GbaMachineArm7tdmiRunAudioMmioReplayStep,
    ) -> Self {
        Self {
            cycle_count,
            executed_instruction_count,
            next_tail_cursor,
            requires_post_instruction_dma_service: false,
            requires_runtime_flush_after_read: true,
            suppresses_prepared_static_entry_after_run: false,
            audio_mmio_replay_step: Some(audio_mmio_replay_step),
        }
    }

    pub(super) const fn cycle_count(&self) -> u32 {
        self.cycle_count
    }

    pub(super) const fn executed_instruction_count(&self) -> u32 {
        self.executed_instruction_count
    }

    pub(super) const fn next_tail_cursor(&self) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        self.next_tail_cursor
    }

    pub(super) const fn requires_runtime_flush_after_read(&self) -> bool {
        self.requires_runtime_flush_after_read
    }

    pub(super) const fn suppresses_prepared_static_entry_after_run(&self) -> bool {
        self.suppresses_prepared_static_entry_after_run
    }

    pub(super) const fn requires_post_instruction_dma_service(&self) -> bool {
        self.requires_post_instruction_dma_service
    }

    pub(super) const fn audio_mmio_replay_step(&self) -> Option<&GbaMachineArm7tdmiRunAudioMmioReplayStep> {
        self.audio_mmio_replay_step.as_ref()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveBlockTailInstructionStep {
    instruction_step: GbaMachineArm7tdmiInstructionStep,
    next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    requires_runtime_flush_after_read: bool,
}

impl GbaMachineArm7tdmiActiveBlockTailInstructionStep {
    pub(super) const fn new(
        instruction_step: GbaMachineArm7tdmiInstructionStep,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Self {
        Self {
            instruction_step,
            next_tail_cursor,
            requires_runtime_flush_after_read: false,
        }
    }

    pub(super) const fn new_with_runtime_flush_after_read(
        instruction_step: GbaMachineArm7tdmiInstructionStep,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Self {
        Self {
            instruction_step,
            next_tail_cursor,
            requires_runtime_flush_after_read: true,
        }
    }

    pub(super) fn into_parts(self) -> (GbaMachineArm7tdmiInstructionStep, Option<GbaMachineArm7tdmiActiveBlockTailCursor>) {
        (self.instruction_step, self.next_tail_cursor)
    }

    pub(super) const fn next_tail_cursor(&self) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        self.next_tail_cursor
    }

    pub(super) const fn requires_runtime_flush_after_read(&self) -> bool {
        self.requires_runtime_flush_after_read
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveBlockTailCursorContinuation {
    pub(super) block_op_index: usize,
    pub(super) decoded_instruction: CachedDecodedInstruction,
    pub(super) instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    pub(super) execution_mode: ArmExecutionMode,
    pub(super) instruction_address: u32,
    pub(super) memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    pub(super) register_only_internal_wait_kind: GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
    pub(super) arm_register_only_effect: Option<GbaMachineArm7tdmiArmRegisterOnlyEffect>,
    pub(super) thumb_register_only_effect: Option<GbaMachineArm7tdmiThumbRegisterOnlyEffect>,
    pub(super) second_register_only_run_op: Option<GbaMachineArm7tdmiActiveBlockTailRunOp>,
    pub(super) remaining_runtime_safe_op_count: u16,
    pub(super) remaining_register_only_run_op_count: u16,
    pub(super) remaining_direct_safe_memory_plan_run_op_count: u16,
    pub(super) preproved_runtime_safe_run_op_count: u16,
    pub(super) preproved_memory_tail_direct_safe_run_op_count: u16,
}

impl GbaMachineArm7tdmiActiveBlockTailCursorContinuation {
    pub(super) const fn into_cursor_with_next(
        self,
        active_block_cursor: GbaMachineArm7tdmiActiveBlockCursor,
        next_tail_cursor_after_one_op: Option<Self>,
        next_tail_cursor_after_two_ops: Option<Self>,
    ) -> GbaMachineArm7tdmiActiveBlockTailCursor {
        GbaMachineArm7tdmiActiveBlockTailCursor {
            active_block_cursor,
            block_op_index: self.block_op_index,
            decoded_instruction: self.decoded_instruction,
            instruction_fetch_timing_plan: self.instruction_fetch_timing_plan,
            execution_mode: self.execution_mode,
            instruction_address: self.instruction_address,
            memory_plan_kind: self.memory_plan_kind,
            register_only_internal_wait_kind: self.register_only_internal_wait_kind,
            arm_register_only_effect: self.arm_register_only_effect,
            thumb_register_only_effect: self.thumb_register_only_effect,
            second_register_only_run_op: self.second_register_only_run_op,
            remaining_runtime_safe_op_count: self.remaining_runtime_safe_op_count,
            remaining_register_only_run_op_count: self.remaining_register_only_run_op_count,
            remaining_direct_safe_memory_plan_run_op_count: self.remaining_direct_safe_memory_plan_run_op_count,
            preproved_runtime_safe_run_op_count: self.preproved_runtime_safe_run_op_count,
            preproved_memory_tail_direct_safe_run_op_count: self.preproved_memory_tail_direct_safe_run_op_count,
            next_tail_cursor_after_one_op,
            next_tail_cursor_after_two_ops,
        }
    }
}

impl GbaMachineArm7tdmiActiveBlockTailCursor {
    pub(super) const fn active_block_cursor(self) -> GbaMachineArm7tdmiActiveBlockCursor {
        self.active_block_cursor
    }

    pub(super) const fn execution_block_handle(self) -> ArenaHandle {
        self.active_block_cursor.header_handle
    }

    pub(super) const fn decoded_instruction(self) -> CachedDecodedInstruction {
        self.decoded_instruction
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn instruction_address_is_common_visible_rom(self) -> bool {
        matches!(self.instruction_address >> 24, 0x08 | 0x09)
    }

    pub(super) const fn memory_plan_kind(self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        self.memory_plan_kind
    }

    pub(super) const fn register_only_run_op(self) -> GbaMachineArm7tdmiActiveBlockTailRunOp {
        GbaMachineArm7tdmiActiveBlockTailRunOp::from_slab_parts(
            self.decoded_instruction.raw_opcode_bits,
            self.register_only_internal_wait_kind,
            self.arm_register_only_effect,
            self.thumb_register_only_effect,
            self.instruction_fetch_timing_plan,
            self.instruction_address,
        )
    }

    #[cfg(test)]
    pub(super) const fn instruction_access_region(self) -> GbaMachineArm7tdmiAccessRegion {
        self.instruction_fetch_timing_plan.access_region()
    }

    #[cfg(test)]
    pub(super) const fn instruction_access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.instruction_fetch_timing_plan.access_width()
    }

    pub(super) const fn remaining_runtime_safe_op_count(self) -> u16 {
        self.remaining_runtime_safe_op_count
    }

    pub(super) const fn remaining_register_only_run_op_count(self) -> u16 {
        self.remaining_register_only_run_op_count
    }

    pub(super) const fn remaining_direct_safe_memory_plan_run_op_count(self) -> u16 {
        self.remaining_direct_safe_memory_plan_run_op_count
    }

    pub(super) const fn preproved_runtime_safe_run_op_count(self) -> u16 {
        self.preproved_runtime_safe_run_op_count
    }

    #[cfg(test)]
    #[cfg(test)]
    pub(super) const fn preproved_memory_tail_direct_safe_run_op_count(self) -> u16 {
        self.preproved_memory_tail_direct_safe_run_op_count
    }

    pub(super) fn trusted_next_tail_cursor_after_one_op(self) -> Option<Self> {
        let next_op_offset = self.active_block_cursor.next_op_offset.checked_add(1)?;
        self.next_tail_cursor_after_one_op.map(|continuation| {
            continuation.into_cursor_with_next(
                GbaMachineArm7tdmiActiveBlockCursor {
                    header_handle: self.active_block_cursor.header_handle,
                    next_op_offset,
                },
                self.next_tail_cursor_after_two_ops,
                None,
            )
        })
    }

    pub(super) const fn has_trusted_next_tail_cursor_after_one_op(self) -> bool {
        self.next_tail_cursor_after_one_op.is_some()
    }

    pub(super) fn trusted_consumed_with_next(self) -> GbaMachineArm7tdmiConsumedActiveBlockTailCursor {
        GbaMachineArm7tdmiConsumedActiveBlockTailCursor {
            decoded_instruction: self.decoded_instruction,
            instruction_fetch_timing_plan: self.instruction_fetch_timing_plan,
            execution_mode: self.execution_mode,
            instruction_address: self.instruction_address,
            next_tail_cursor: self.trusted_next_tail_cursor_after_one_op(),
        }
    }

    #[cfg(test)]
    pub(super) fn trusted_next_tail_cursor_after_op_count(
        self,
        op_count: u16,
    ) -> GbaMachineArm7tdmiActiveBlockTailCursorAdvance {
        match op_count {
            0 => GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(self),
            1 => GbaMachineArm7tdmiActiveBlockTailCursorAdvance::from_trusted_cursor(self.trusted_next_tail_cursor_after_one_op()),
            2 => {
                let Some(next_op_offset) = self.active_block_cursor.next_op_offset.checked_add(2) else {
                    return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
                };
                GbaMachineArm7tdmiActiveBlockTailCursorAdvance::from_trusted_cursor(self.next_tail_cursor_after_two_ops.map(|continuation| {
                    continuation.into_cursor_with_next(
                        GbaMachineArm7tdmiActiveBlockCursor {
                            header_handle: self.active_block_cursor.header_handle,
                            next_op_offset,
                        },
                        None,
                        None,
                    )
                }))
            }
            _ => GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted,
        }
    }

    fn trusted_next_tail_cursor_after_short_op_count(
        self,
        op_count: usize,
    ) -> GbaMachineArm7tdmiActiveBlockTailCursorAdvance {
        match op_count {
            0 => GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(self),
            1 => GbaMachineArm7tdmiActiveBlockTailCursorAdvance::from_trusted_cursor(self.trusted_next_tail_cursor_after_one_op()),
            2 => {
                let Some(next_op_offset) = self.active_block_cursor.next_op_offset.checked_add(2) else {
                    return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
                };
                GbaMachineArm7tdmiActiveBlockTailCursorAdvance::from_trusted_cursor(self.next_tail_cursor_after_two_ops.map(|continuation| {
                    continuation.into_cursor_with_next(
                        GbaMachineArm7tdmiActiveBlockCursor {
                            header_handle: self.active_block_cursor.header_handle,
                            next_op_offset,
                        },
                        None,
                        None,
                    )
                }))
            }
            _ => GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted,
        }
    }

    pub(super) const fn trusted_instruction_address_and_mode_after_op_count(
        self,
        op_count: u16,
    ) -> Option<(u32, ArmExecutionMode)> {
        match op_count {
            0 => Some((self.instruction_address, self.execution_mode)),
            1 => match self.next_tail_cursor_after_one_op {
                Some(continuation) => Some((continuation.instruction_address, continuation.execution_mode)),
                None => None,
            },
            2 => match self.next_tail_cursor_after_two_ops {
                Some(continuation) => Some((continuation.instruction_address, continuation.execution_mode)),
                None => None,
            },
            _ => None,
        }
    }

    pub(super) fn debug_execution_equivalent_to(
        self,
        other: Self,
    ) -> bool {
        self.active_block_cursor == other.active_block_cursor
            && self.block_op_index == other.block_op_index
            && self.decoded_instruction == other.decoded_instruction
            && self.instruction_fetch_timing_plan == other.instruction_fetch_timing_plan
            && self.execution_mode == other.execution_mode
            && self.instruction_address == other.instruction_address
            && self.memory_plan_kind == other.memory_plan_kind
            && self.register_only_internal_wait_kind == other.register_only_internal_wait_kind
            && self.second_register_only_run_op == other.second_register_only_run_op
            && self.remaining_runtime_safe_op_count == other.remaining_runtime_safe_op_count
            && self.remaining_register_only_run_op_count == other.remaining_register_only_run_op_count
            && self.remaining_direct_safe_memory_plan_run_op_count == other.remaining_direct_safe_memory_plan_run_op_count
            && self.preproved_runtime_safe_run_op_count == other.preproved_runtime_safe_run_op_count
            && self.preproved_memory_tail_direct_safe_run_op_count == other.preproved_memory_tail_direct_safe_run_op_count
    }

    pub(super) fn trusted_register_only_run(
        self,
        max_op_count: u16,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailRun> {
        let max_run_op_count = usize::from(max_op_count).min(usize::from(self.remaining_register_only_run_op_count));
        if max_run_op_count == 0 {
            return None;
        }

        let next_tail_cursor_after_full_run = self.trusted_next_tail_cursor_after_short_op_count(max_run_op_count);
        Some(GbaMachineArm7tdmiActiveBlockTailRun {
            first_block_op_index: self.block_op_index,
            first_run_op: self.register_only_run_op(),
            second_run_op: if max_run_op_count > 1 {
                Some(self.second_register_only_run_op?)
            } else {
                None
            },
            trusted_next_tail_cursor_after_full_run: !next_tail_cursor_after_full_run.is_untrusted(),
            next_tail_cursor_after_full_run: next_tail_cursor_after_full_run.cursor(),
            op_count: max_run_op_count,
            execution_mode: self.execution_mode,
            handler_kind: self.decoded_instruction.handler_kind,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiConsumedActiveBlockTailCursor {
    pub(super) decoded_instruction: CachedDecodedInstruction,
    pub(super) instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    pub(super) execution_mode: ArmExecutionMode,
    pub(super) instruction_address: u32,
    pub(super) next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveBlockTailRunOp {
    raw_opcode_bits: u32,
    register_only_internal_wait_kind: GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
    arm_register_only_effect: Option<GbaMachineArm7tdmiArmRegisterOnlyEffect>,
    thumb_register_only_effect: Option<GbaMachineArm7tdmiThumbRegisterOnlyEffect>,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    instruction_address: u32,
}

impl GbaMachineArm7tdmiActiveBlockTailRunOp {
    pub(super) const fn from_slab_parts(
        raw_opcode_bits: u32,
        register_only_internal_wait_kind: GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
        arm_register_only_effect: Option<GbaMachineArm7tdmiArmRegisterOnlyEffect>,
        thumb_register_only_effect: Option<GbaMachineArm7tdmiThumbRegisterOnlyEffect>,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        instruction_address: u32,
    ) -> Self {
        Self {
            raw_opcode_bits,
            register_only_internal_wait_kind,
            arm_register_only_effect,
            thumb_register_only_effect,
            instruction_fetch_timing_plan,
            instruction_address,
        }
    }

    pub(super) const fn raw_opcode_bits(self) -> u32 {
        self.raw_opcode_bits
    }

    pub(super) const fn register_only_internal_wait_kind(self) -> GbaMachineArm7tdmiRegisterOnlyInternalWaitKind {
        self.register_only_internal_wait_kind
    }

    pub(super) const fn arm_register_only_effect(self) -> Option<GbaMachineArm7tdmiArmRegisterOnlyEffect> {
        self.arm_register_only_effect
    }

    pub(super) const fn thumb_register_only_effect(self) -> Option<GbaMachineArm7tdmiThumbRegisterOnlyEffect> {
        self.thumb_register_only_effect
    }

    pub(super) const fn instruction_fetch_timing_plan(self) -> GbaMachineArm7tdmiInstructionFetchTimingPlan {
        self.instruction_fetch_timing_plan
    }

    pub(super) const fn instruction_address(self) -> u32 {
        self.instruction_address
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiActiveBlockTailCursorAdvance {
    Untrusted,
    BlockEnd,
    Cursor(GbaMachineArm7tdmiActiveBlockTailCursor),
}

impl GbaMachineArm7tdmiActiveBlockTailCursorAdvance {
    pub(super) const fn from_trusted_cursor(cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>) -> Self {
        match cursor {
            Some(cursor) => Self::Cursor(cursor),
            None => Self::BlockEnd,
        }
    }

    pub(super) const fn is_untrusted(self) -> bool {
        matches!(self, Self::Untrusted)
    }

    #[cfg(test)]
    pub(super) const fn is_block_end(self) -> bool {
        matches!(self, Self::BlockEnd)
    }

    pub(super) const fn cursor(self) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        match self {
            Self::Cursor(cursor) => Some(cursor),
            Self::Untrusted | Self::BlockEnd => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveBlockTailRun {
    pub(super) first_block_op_index: usize,
    pub(super) first_run_op: GbaMachineArm7tdmiActiveBlockTailRunOp,
    pub(super) second_run_op: Option<GbaMachineArm7tdmiActiveBlockTailRunOp>,
    pub(super) trusted_next_tail_cursor_after_full_run: bool,
    pub(super) next_tail_cursor_after_full_run: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    pub(super) op_count: usize,
    pub(super) execution_mode: ArmExecutionMode,
    pub(super) handler_kind: DecodedHandlerKind,
}

impl GbaMachineArm7tdmiActiveBlockTailRun {
    pub(super) const fn first_block_op_index(self) -> usize {
        self.first_block_op_index
    }

    pub(super) const fn run_op(
        self,
        run_op_offset: usize,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailRunOp> {
        match run_op_offset {
            0 => Some(self.first_run_op),
            1 => self.second_run_op,
            _ => None,
        }
    }

    pub(super) const fn trusted_next_tail_cursor_after_full_run(self) -> GbaMachineArm7tdmiActiveBlockTailCursorAdvance {
        if self.trusted_next_tail_cursor_after_full_run {
            GbaMachineArm7tdmiActiveBlockTailCursorAdvance::from_trusted_cursor(self.next_tail_cursor_after_full_run)
        } else {
            GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted
        }
    }

    #[cfg(debug_assertions)]
    pub(super) fn debug_execution_equivalent_to(
        self,
        other: Self,
    ) -> bool {
        self.first_block_op_index == other.first_block_op_index
            && self.first_run_op == other.first_run_op
            && self.second_run_op == other.second_run_op
            && self.op_count == other.op_count
            && self.execution_mode == other.execution_mode
            && self.handler_kind == other.handler_kind
    }

    pub(super) const fn op_count(self) -> usize {
        self.op_count
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn handler_kind(self) -> DecodedHandlerKind {
        self.handler_kind
    }
}

impl GbaMachineArm7tdmiConsumedActiveBlockTailCursor {
    pub(super) const fn decoded_instruction(self) -> CachedDecodedInstruction {
        self.decoded_instruction
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn instruction_access_region(self) -> GbaMachineArm7tdmiAccessRegion {
        self.instruction_fetch_timing_plan.access_region()
    }

    pub(super) const fn instruction_access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.instruction_fetch_timing_plan.access_width()
    }

    pub(super) const fn instruction_fetch_timing_plan(self) -> GbaMachineArm7tdmiInstructionFetchTimingPlan {
        self.instruction_fetch_timing_plan
    }

    pub(super) const fn next_tail_cursor(self) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        self.next_tail_cursor
    }
}
