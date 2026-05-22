use super::GbaMachine;
use super::arm7tdmi_active_block_tail::{
    GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiActiveBlockTailInstructionStep, GbaMachineArm7tdmiActiveBlockTailRunStep,
};
use super::arm7tdmi_block_lookup_lane::GBA_ARM7TDMI_BLOCK_CACHE_PAGE_SIZE_BYTES;
use super::arm7tdmi_block_memory_plan::{
    GbaMachineArm7tdmiDirectSafeBlockMemoryEffect, GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind, GbaMachineArm7tdmiDirectSafeBlockMemoryPlan,
};
use super::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;
use super::arm7tdmi_block_transfer_execution_plan::{
    GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan, GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan, GbaMachineArm7tdmiSafeIoArmHalfwordStorePlan,
    GbaMachineArm7tdmiSafeIoThumbBlockStorePlan, GbaMachineArm7tdmiSafeIoThumbStorePlan,
};
use super::arm7tdmi_condition_failed_memory_plan::active_tail_cursor_is_condition_failed_arm_memory_plan;
use super::arm7tdmi_effect_block::GbaMachineArm7tdmiExecutableEffectBlockRun;
use crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionStep;
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiDirectSafeSpanRunStopReason;
use common_errors::DolrusError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDirectSafeExecutableSpan {
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    next_instruction_address: u32,
    remaining_op_count: u16,
    direct_safe_item: Option<GbaMachineArm7tdmiDirectSafeExecutableSpanItem>,
    preproved_next_direct_safe_plan: Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor>,
    first_plan_proof_is_trusted_until_effect: bool,
    source: GbaMachineArm7tdmiDirectSafeExecutableSpanSource,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum GbaMachineArm7tdmiDirectSafeExecutableSpanSource {
    #[default]
    Cursor,
    ExecutableEffectBlock,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiDirectSafeExecutableSpanPlan {
    ArmBlockTransfer(GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan),
    BlockMemory(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan),
    SafeIoArmHalfwordStore(GbaMachineArm7tdmiSafeIoArmHalfwordStorePlan),
    SafeIoThumbBlockStore(GbaMachineArm7tdmiSafeIoThumbBlockStorePlan),
    SafeIoThumbStore(GbaMachineArm7tdmiSafeIoThumbStorePlan),
    ThumbBlockTransfer(GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDirectSafeExecutableSpanItem {
    plan: GbaMachineArm7tdmiDirectSafeExecutableSpanPlan,
    effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
}

impl GbaMachineArm7tdmiDirectSafeExecutableSpanPlan {
    const fn memory_plan_kind(&self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        match self {
            Self::ArmBlockTransfer(_) => GbaMachineArm7tdmiBlockMemoryPlanKind::ArmBlockDataTransfer,
            Self::BlockMemory(plan) => plan.memory_plan_kind(),
            Self::SafeIoArmHalfwordStore(plan) => plan.memory_plan_kind(),
            Self::SafeIoThumbBlockStore(_) => GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer,
            Self::SafeIoThumbStore(plan) => plan.memory_plan_kind(),
            Self::ThumbBlockTransfer(_) => GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer,
        }
    }

    const fn effect(&self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        match self {
            Self::ArmBlockTransfer(plan) => plan.effect(),
            Self::BlockMemory(plan) => plan.effect(),
            Self::SafeIoArmHalfwordStore(plan) => plan.effect(),
            Self::SafeIoThumbBlockStore(plan) => plan.effect(),
            Self::SafeIoThumbStore(plan) => plan.effect(),
            Self::ThumbBlockTransfer(plan) => plan.effect(),
        }
    }

    fn proof_is_current(
        &self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        match self {
            Self::ArmBlockTransfer(plan) => machine.direct_safe_arm_block_transfer_plan_is_current(plan),
            Self::BlockMemory(plan) => plan.proof_is_current(machine),
            Self::SafeIoArmHalfwordStore(_) => Ok(true),
            Self::SafeIoThumbBlockStore(_) | Self::SafeIoThumbStore(_) => Ok(true),
            Self::ThumbBlockTransfer(plan) => machine.direct_safe_thumb_block_transfer_plan_is_current(plan),
        }
    }

    fn execute_from_active_block_tail_cursor(
        &self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        match self {
            Self::ArmBlockTransfer(plan) => machine.execute_proven_direct_safe_arm_block_transfer_from_active_block_tail_cursor(active_block_tail_cursor, plan),
            Self::BlockMemory(plan) => machine.execute_proven_direct_safe_arm7tdmi_memory_plan_from_active_block_tail_cursor(active_block_tail_cursor, plan),
            Self::SafeIoArmHalfwordStore(_) => machine.execute_safe_io_arm_halfword_store_from_active_block_tail_cursor(active_block_tail_cursor),
            Self::SafeIoThumbBlockStore(_) => machine.execute_safe_io_thumb_block_store_from_active_block_tail_cursor(active_block_tail_cursor),
            Self::SafeIoThumbStore(_) => machine.execute_safe_io_thumb_store_from_active_block_tail_cursor(active_block_tail_cursor),
            Self::ThumbBlockTransfer(plan) => {
                machine.execute_proven_direct_safe_thumb_block_transfer_from_active_block_tail_cursor(active_block_tail_cursor, plan)
            }
        }
    }

    const fn requires_post_instruction_dma_service(&self) -> bool {
        match self {
            Self::SafeIoThumbBlockStore(plan) => plan.requires_post_instruction_dma_service(),
            Self::SafeIoThumbStore(plan) => plan.requires_post_instruction_dma_service(),
            Self::ArmBlockTransfer(_) | Self::BlockMemory(_) | Self::SafeIoArmHalfwordStore(_) | Self::ThumbBlockTransfer(_) => false,
        }
    }

    const fn requires_runtime_flush_after_read(&self) -> bool {
        match self {
            Self::BlockMemory(plan) => plan.requires_runtime_flush_after_read(),
            Self::SafeIoArmHalfwordStore(plan) => plan.requires_runtime_flush_after_store(),
            Self::ArmBlockTransfer(_) | Self::SafeIoThumbBlockStore(_) | Self::SafeIoThumbStore(_) | Self::ThumbBlockTransfer(_) => false,
        }
    }

    fn needs_instruction_boundary_step(&self) -> bool {
        match self {
            Self::SafeIoArmHalfwordStore(plan) => crate::gba_machine::arm7tdmi_safe_io_store::audio_halfword_store_can_execute_in_active_tail(plan.address),
            Self::SafeIoThumbStore(plan) => match plan.access_width {
                emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth::Halfword => {
                    crate::gba_machine::arm7tdmi_safe_io_store::audio_halfword_store_can_execute_in_active_tail(plan.address)
                }
                emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth::Word => {
                    crate::gba_machine::arm7tdmi_safe_io_store::audio_word_store_can_execute_in_active_tail(plan.address)
                }
                emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth::Byte => {
                    crate::gba_machine::arm7tdmi_safe_io_store::audio_byte_store_can_execute_in_active_tail(plan.address)
                }
            },
            Self::ArmBlockTransfer(_) | Self::BlockMemory(_) | Self::SafeIoThumbBlockStore(_) | Self::ThumbBlockTransfer(_) => false,
        }
    }

    const fn is_dynamic_safe_io_plan(&self) -> bool {
        matches!(
            self,
            Self::SafeIoArmHalfwordStore(_) | Self::SafeIoThumbBlockStore(_) | Self::SafeIoThumbStore(_)
        )
    }
}

impl GbaMachineArm7tdmiDirectSafeExecutableSpanItem {
    const fn new(plan: GbaMachineArm7tdmiDirectSafeExecutableSpanPlan) -> Self {
        Self { plan, effect: plan.effect() }
    }

    const fn from_parts(
        plan: GbaMachineArm7tdmiDirectSafeExecutableSpanPlan,
        effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
    ) -> Self {
        Self { plan, effect }
    }

    const fn plan(&self) -> &GbaMachineArm7tdmiDirectSafeExecutableSpanPlan {
        &self.plan
    }

    const fn effect(&self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        self.effect
    }

    const fn memory_plan_kind(&self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        self.plan.memory_plan_kind()
    }

    fn proof_is_current(
        &self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        self.plan.proof_is_current(machine)
    }

    const fn requires_post_instruction_dma_service(&self) -> bool {
        self.plan.requires_post_instruction_dma_service()
    }

    const fn requires_runtime_flush_after_read(&self) -> bool {
        self.plan.requires_runtime_flush_after_read()
    }

    const fn is_dynamic_safe_io_plan(&self) -> bool {
        self.plan.is_dynamic_safe_io_plan()
    }
}

impl GbaMachineArm7tdmiDirectSafeExecutableSpan {
    const fn new(
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        start_instruction_address: u32,
        remaining_op_count: u16,
        direct_safe_plan: Option<GbaMachineArm7tdmiDirectSafeExecutableSpanPlan>,
        source: GbaMachineArm7tdmiDirectSafeExecutableSpanSource,
    ) -> Option<Self> {
        if remaining_op_count == 0 || matches!(memory_plan_kind, GbaMachineArm7tdmiBlockMemoryPlanKind::None) {
            None
        } else {
            let direct_safe_item = match direct_safe_plan {
                Some(direct_safe_plan) => Some(GbaMachineArm7tdmiDirectSafeExecutableSpanItem::new(direct_safe_plan)),
                None => None,
            };
            Some(Self {
                memory_plan_kind,
                next_instruction_address: start_instruction_address,
                remaining_op_count,
                direct_safe_item,
                preproved_next_direct_safe_plan: None,
                first_plan_proof_is_trusted_until_effect: direct_safe_plan.is_some(),
                source,
            })
        }
    }

    fn from_active_tail_cursor(
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<Self>, DolrusError> {
        let Some(direct_safe_plan) = prove_direct_safe_executable_span_plan_for_cursor(machine, active_block_tail_cursor)? else {
            return Ok(None);
        };
        Ok(Self::new(
            direct_safe_plan.memory_plan_kind(),
            active_block_tail_cursor.instruction_address(),
            active_block_tail_cursor.remaining_direct_safe_memory_plan_run_op_count(),
            Some(direct_safe_plan),
            GbaMachineArm7tdmiDirectSafeExecutableSpanSource::Cursor,
        ))
    }

    fn from_trusted_active_tail_cursor(
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<Self>, DolrusError> {
        if machine.execution_diagnostics_enabled() {
            return Ok(None);
        }

        let Some(direct_safe_plan) = prove_direct_safe_executable_span_plan_for_trusted_cursor(machine, active_block_tail_cursor)? else {
            return Ok(None);
        };
        Ok(Self::new(
            direct_safe_plan.memory_plan_kind(),
            active_block_tail_cursor.instruction_address(),
            active_block_tail_cursor.remaining_direct_safe_memory_plan_run_op_count(),
            Some(direct_safe_plan),
            GbaMachineArm7tdmiDirectSafeExecutableSpanSource::Cursor,
        ))
    }

    fn from_executable_direct_memory_plan_active_tail_cursor(
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        executable_direct_memory_plan_run_op_count: u16,
    ) -> Result<Option<Self>, DolrusError> {
        if machine.execution_diagnostics_enabled() {
            return Ok(None);
        }
        if executable_direct_memory_plan_run_op_count == 0 {
            return Ok(None);
        }

        let Some(direct_safe_plan) = prove_direct_safe_executable_span_plan_for_trusted_cursor(machine, active_block_tail_cursor)? else {
            return Ok(None);
        };
        Ok(Self::new(
            direct_safe_plan.memory_plan_kind(),
            active_block_tail_cursor.instruction_address(),
            executable_direct_memory_plan_run_op_count,
            Some(direct_safe_plan),
            GbaMachineArm7tdmiDirectSafeExecutableSpanSource::ExecutableEffectBlock,
        ))
    }

    const fn should_skip_register_only_probe(&self) -> bool {
        !matches!(self.memory_plan_kind, GbaMachineArm7tdmiBlockMemoryPlanKind::None) && self.remaining_op_count != 0
    }

    const fn next_instruction_address(&self) -> u32 {
        self.next_instruction_address
    }

    fn can_continue_from(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> bool {
        self.next_instruction_address == active_block_tail_cursor.instruction_address() && self.memory_plan_kind == active_block_tail_cursor.memory_plan_kind()
    }

    const fn remaining_op_count(&self) -> u16 {
        self.remaining_op_count
    }

    const fn direct_safe_item(&self) -> Option<&GbaMachineArm7tdmiDirectSafeExecutableSpanItem> {
        self.direct_safe_item.as_ref()
    }

    const fn preproved_next_direct_safe_plan(&self) -> Option<&GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor> {
        self.preproved_next_direct_safe_plan.as_ref()
    }

    fn consume_first_plan_proof_trust(&mut self) -> bool {
        let first_plan_proof_is_trusted = self.first_plan_proof_is_trusted_until_effect;
        self.first_plan_proof_is_trusted_until_effect = false;
        first_plan_proof_is_trusted
    }

    const fn source(&self) -> GbaMachineArm7tdmiDirectSafeExecutableSpanSource {
        self.source
    }

    const fn should_preprove_next_direct_safe_plan(&self) -> bool {
        matches!(self.source, GbaMachineArm7tdmiDirectSafeExecutableSpanSource::ExecutableEffectBlock) && self.remaining_op_count > 1
    }

    fn consume_next_cursor(
        &mut self,
        machine: &mut GbaMachine,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
        preproved_direct_safe_plan: Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanPlan>,
    ) -> Result<(), DolrusError> {
        self.remaining_op_count = self.remaining_op_count.saturating_sub(1);
        let Some(next_tail_cursor) = next_tail_cursor else {
            self.remaining_op_count = 0;
            self.direct_safe_item = None;
            self.preproved_next_direct_safe_plan = None;
            return Ok(());
        };
        self.next_instruction_address = next_tail_cursor.instruction_address();
        self.memory_plan_kind = next_tail_cursor.memory_plan_kind();
        let (next_direct_safe_item, next_preproved_direct_safe_plan) = if self.remaining_op_count == 0 {
            (None, None)
        } else if let Some(preproved_direct_safe_plan) = preproved_direct_safe_plan {
            let direct_safe_item = preproved_direct_safe_plan.item();
            debug_assert_eq!(direct_safe_item.memory_plan_kind(), next_tail_cursor.memory_plan_kind());
            if preproved_direct_safe_plan.proof_is_trusted_after_current_effect() || direct_safe_item.proof_is_current(machine)? {
                (Some(direct_safe_item), preproved_direct_safe_plan.successor())
            } else {
                let reproved_direct_safe_plan = prove_direct_safe_executable_span_plan_for_cursor(machine, next_tail_cursor)?;
                (reproved_direct_safe_plan.map(GbaMachineArm7tdmiDirectSafeExecutableSpanItem::new), None)
            }
        } else {
            let direct_safe_plan = prove_direct_safe_executable_span_plan_for_cursor(machine, next_tail_cursor)?;
            (direct_safe_plan.map(GbaMachineArm7tdmiDirectSafeExecutableSpanItem::new), None)
        };
        self.direct_safe_item = next_direct_safe_item;
        self.preproved_next_direct_safe_plan = next_preproved_direct_safe_plan;
        if self.direct_safe_item.is_none() {
            self.remaining_op_count = 0;
            self.preproved_next_direct_safe_plan = None;
        }
        self.first_plan_proof_is_trusted_until_effect = false;
        Ok(())
    }

    #[cfg(test)]
    fn consume_one_for_test(&mut self) {
        self.remaining_op_count = self.remaining_op_count.saturating_sub(1);
    }

    const fn is_empty(self) -> bool {
        self.remaining_op_count == 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreRegisterDirectSafeObservation {
    DirectSafeCursorIneligible,
    NoDirectSafeCursor,
    SpanObserved,
}

impl GbaMachineArm7tdmiPreRegisterDirectSafeObservation {
    pub(super) const fn should_skip_register_only_probe(self) -> bool {
        matches!(self, Self::DirectSafeCursorIneligible | Self::SpanObserved)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDirectSafeExecutableSpanOp<'a> {
    direct_safe_item: &'a GbaMachineArm7tdmiDirectSafeExecutableSpanItem,
    preproved_next_direct_safe_plan: Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanPlan>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanPlan {
    item: GbaMachineArm7tdmiDirectSafeExecutableSpanItem,
    proof_is_trusted_after_current_effect: bool,
    successor: Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor {
    item: GbaMachineArm7tdmiDirectSafeExecutableSpanItem,
    proof_is_trusted_after_current_effect: bool,
    successor: Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanTerminalSuccessor>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanTerminalSuccessor {
    item: GbaMachineArm7tdmiDirectSafeExecutableSpanItem,
    proof_is_trusted_after_current_effect: bool,
}

impl GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanPlan {
    const fn new(
        item: GbaMachineArm7tdmiDirectSafeExecutableSpanItem,
        proof_is_trusted_after_current_effect: bool,
        successor: Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor>,
    ) -> Self {
        Self {
            item,
            proof_is_trusted_after_current_effect,
            successor,
        }
    }

    fn from_successor(successor: &GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor) -> Self {
        Self::new(
            successor.item,
            successor.proof_is_trusted_after_current_effect,
            successor
                .successor
                .map(GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanTerminalSuccessor::into_successor),
        )
    }

    const fn item(self) -> GbaMachineArm7tdmiDirectSafeExecutableSpanItem {
        self.item
    }

    const fn proof_is_trusted_after_current_effect(self) -> bool {
        self.proof_is_trusted_after_current_effect
    }

    const fn successor(self) -> Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor> {
        self.successor
    }
}

impl GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor {
    const fn new(
        item: GbaMachineArm7tdmiDirectSafeExecutableSpanItem,
        proof_is_trusted_after_current_effect: bool,
        successor: Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanTerminalSuccessor>,
    ) -> Self {
        Self {
            item,
            proof_is_trusted_after_current_effect,
            successor,
        }
    }
}

impl GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanTerminalSuccessor {
    const fn new(
        item: GbaMachineArm7tdmiDirectSafeExecutableSpanItem,
        proof_is_trusted_after_current_effect: bool,
    ) -> Self {
        Self {
            item,
            proof_is_trusted_after_current_effect,
        }
    }

    const fn into_successor(self) -> GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor {
        GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor::new(self.item, self.proof_is_trusted_after_current_effect, None)
    }
}

impl<'a> GbaMachineArm7tdmiDirectSafeExecutableSpanOp<'a> {
    fn prepare(
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        direct_safe_item: &'a GbaMachineArm7tdmiDirectSafeExecutableSpanItem,
        should_preprove_next_direct_safe_plan: bool,
        preproved_next_direct_safe_plan: Option<&GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor>,
    ) -> Result<Self, DolrusError> {
        let preproved_next_direct_safe_plan = if should_preprove_next_direct_safe_plan
            && !direct_safe_item.requires_runtime_flush_after_read()
            && !direct_safe_item.requires_post_instruction_dma_service()
        {
            if let Some(preproved_next_direct_safe_plan) = preproved_next_direct_safe_plan {
                machine
                    .arm7tdmi_performance_counters
                    .record_runtime_safe_active_block_tail_direct_safe_successor_hit();
                Some(GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanPlan::from_successor(
                    preproved_next_direct_safe_plan,
                ))
            } else {
                machine
                    .arm7tdmi_performance_counters
                    .record_runtime_safe_active_block_tail_direct_safe_successor_miss();
                preprove_next_direct_safe_plan_before_effect(
                    machine,
                    active_block_tail_cursor.trusted_next_tail_cursor_after_one_op(),
                    direct_safe_item.effect(),
                )?
            }
        } else {
            None
        };
        Ok(Self {
            direct_safe_item,
            preproved_next_direct_safe_plan,
        })
    }

    fn execute_from_active_block_tail_cursor(
        &self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeExecutableSpanStep>, DolrusError> {
        if !self.direct_safe_item.proof_is_current(machine)? {
            return Ok(None);
        }
        self.execute_from_trusted_active_block_tail_cursor(machine, active_block_tail_cursor)
    }

    fn execute_from_trusted_active_block_tail_cursor(
        &self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeExecutableSpanStep>, DolrusError> {
        let Some(active_tail_instruction_step) = self
            .direct_safe_item
            .plan()
            .execute_from_active_block_tail_cursor(machine, active_block_tail_cursor)?
        else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeExecutableSpanStep {
            active_tail_instruction_step,
            effect: self.direct_safe_item.effect(),
            preproved_next_direct_safe_plan: self.preproved_next_direct_safe_plan,
            requires_post_instruction_dma_service: self.direct_safe_item.requires_post_instruction_dma_service(),
        }))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDirectSafeExecutableSpanStep {
    active_tail_instruction_step: GbaMachineArm7tdmiActiveBlockTailInstructionStep,
    effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
    preproved_next_direct_safe_plan: Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanPlan>,
    requires_post_instruction_dma_service: bool,
}

impl GbaMachineArm7tdmiDirectSafeExecutableSpanStep {
    const fn next_tail_cursor(&self) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        self.active_tail_instruction_step.next_tail_cursor()
    }

    fn into_active_tail_instruction_step_and_preproved_plan(
        self
    ) -> (
        GbaMachineArm7tdmiActiveBlockTailInstructionStep,
        Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanPlan>,
    ) {
        (self.active_tail_instruction_step, self.preproved_next_direct_safe_plan)
    }

    fn record_into_run(
        self,
        direct_safe_run: &mut GbaMachineArm7tdmiDirectSafeExecutableRun,
    ) -> Result<
        (
            Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
            Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanPlan>,
        ),
        DolrusError,
    > {
        let Self {
            active_tail_instruction_step,
            effect,
            preproved_next_direct_safe_plan,
            requires_post_instruction_dma_service,
        } = self;
        let requires_runtime_flush_after_read = active_tail_instruction_step.requires_runtime_flush_after_read();
        let (instruction_step, next_tail_cursor) = active_tail_instruction_step.into_parts();
        direct_safe_run.record_step(
            effect,
            instruction_step,
            next_tail_cursor,
            requires_runtime_flush_after_read,
            requires_post_instruction_dma_service,
        )?;
        Ok((next_tail_cursor, preproved_next_direct_safe_plan))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt {
    Unavailable,
    Blocked,
    Executed(GbaMachineArm7tdmiDirectSafeExecutableSpanStep),
}

impl GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt {
    fn into_executed_step(self) -> Option<GbaMachineArm7tdmiDirectSafeExecutableSpanStep> {
        match self {
            Self::Executed(span_step) => Some(span_step),
            Self::Unavailable | Self::Blocked => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiDirectSafeExecutableRunStopReason {
    NotStopped,
    CycleBudget,
    OpBudget,
    RuntimeFlushAfterRead,
    PostInstructionDma,
    TailEnded,
    SpanUnavailable,
    SpanBlocked,
}

impl GbaMachineArm7tdmiDirectSafeExecutableRunStopReason {
    pub(super) const fn is_stopped(self) -> bool {
        !matches!(self, Self::NotStopped)
    }

    pub(super) const fn reached_runtime_budget(self) -> bool {
        matches!(self, Self::CycleBudget | Self::OpBudget)
    }

    const fn performance_counter_reason(self) -> GbaMachineArm7tdmiDirectSafeSpanRunStopReason {
        match self {
            Self::NotStopped => GbaMachineArm7tdmiDirectSafeSpanRunStopReason::NotStopped,
            Self::CycleBudget => GbaMachineArm7tdmiDirectSafeSpanRunStopReason::CycleBudget,
            Self::OpBudget => GbaMachineArm7tdmiDirectSafeSpanRunStopReason::OpBudget,
            Self::RuntimeFlushAfterRead => GbaMachineArm7tdmiDirectSafeSpanRunStopReason::RuntimeFlushAfterRead,
            Self::PostInstructionDma => GbaMachineArm7tdmiDirectSafeSpanRunStopReason::PostInstructionDma,
            Self::TailEnded => GbaMachineArm7tdmiDirectSafeSpanRunStopReason::TailEnded,
            Self::SpanUnavailable => GbaMachineArm7tdmiDirectSafeSpanRunStopReason::SpanUnavailable,
            Self::SpanBlocked => GbaMachineArm7tdmiDirectSafeSpanRunStopReason::SpanBlocked,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDirectSafeExecutableRunBudget {
    max_cycle_count: u32,
    max_op_count: u16,
}

impl GbaMachineArm7tdmiDirectSafeExecutableRunBudget {
    const fn new(
        max_cycle_count: u32,
        max_op_count: u16,
    ) -> Self {
        Self { max_cycle_count, max_op_count }
    }

    const fn stop_reason_after(
        self,
        total_cycle_count: u32,
        executed_op_count: u16,
    ) -> GbaMachineArm7tdmiDirectSafeExecutableRunStopReason {
        if total_cycle_count >= self.max_cycle_count {
            GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::CycleBudget
        } else if executed_op_count >= self.max_op_count {
            GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::OpBudget
        } else {
            GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::NotStopped
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDirectSafeExecutableRun {
    budget: GbaMachineArm7tdmiDirectSafeExecutableRunBudget,
    effect_summary: GbaMachineArm7tdmiDirectSafeExecutableRunEffectSummary,
    stop_reason: GbaMachineArm7tdmiDirectSafeExecutableRunStopReason,
    total_cycle_count: u32,
    executed_op_count: u16,
    next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    requires_post_instruction_dma_service: bool,
    requires_runtime_flush_after_read: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiDirectSafeExecutableRunEffectSummary {
    first_effect: Option<GbaMachineArm7tdmiDirectSafeBlockMemoryEffect>,
    last_effect: Option<GbaMachineArm7tdmiDirectSafeBlockMemoryEffect>,
    address_register_mask: u16,
    address_depends_on_status: bool,
    written_register_mask: u16,
    load_count: u16,
    store_count: u16,
}

impl GbaMachineArm7tdmiDirectSafeExecutableRunEffectSummary {
    fn record_effect(
        &mut self,
        effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
    ) {
        if self.first_effect.is_none() {
            self.first_effect = Some(effect);
        }
        self.last_effect = Some(effect);
        self.address_register_mask |= effect.address_register_mask();
        self.address_depends_on_status |= effect.address_depends_on_status();
        self.written_register_mask |= effect.written_register_mask();
        match effect.effect_kind() {
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load => {
                self.load_count = self.load_count.saturating_add(1);
            }
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store => {
                self.store_count = self.store_count.saturating_add(1);
            }
        }
    }

    #[cfg(test)]
    const fn first_effect(self) -> Option<GbaMachineArm7tdmiDirectSafeBlockMemoryEffect> {
        self.first_effect
    }

    #[cfg(test)]
    const fn last_effect(self) -> Option<GbaMachineArm7tdmiDirectSafeBlockMemoryEffect> {
        self.last_effect
    }

    #[cfg(test)]
    const fn address_register_mask(self) -> u16 {
        self.address_register_mask
    }

    #[cfg(test)]
    const fn address_depends_on_status(self) -> bool {
        self.address_depends_on_status
    }

    #[cfg(test)]
    const fn written_register_mask(self) -> u16 {
        self.written_register_mask
    }

    #[cfg(test)]
    const fn load_count(self) -> u16 {
        self.load_count
    }

    #[cfg(test)]
    const fn store_count(self) -> u16 {
        self.store_count
    }
}

impl GbaMachineArm7tdmiDirectSafeExecutableRun {
    const fn new(
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        budget: GbaMachineArm7tdmiDirectSafeExecutableRunBudget,
    ) -> Self {
        Self {
            budget,
            effect_summary: GbaMachineArm7tdmiDirectSafeExecutableRunEffectSummary {
                first_effect: None,
                last_effect: None,
                address_register_mask: 0,
                address_depends_on_status: false,
                written_register_mask: 0,
                load_count: 0,
                store_count: 0,
            },
            stop_reason: budget.stop_reason_after(0, 0),
            total_cycle_count: 0,
            executed_op_count: 0,
            next_tail_cursor: Some(active_block_tail_cursor),
            requires_post_instruction_dma_service: false,
            requires_runtime_flush_after_read: false,
        }
    }

    const fn can_accept_next_step(self) -> bool {
        !self.stop_reason.is_stopped()
    }

    fn record_step(
        &mut self,
        effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
        instruction_step: GbaMachineArm7tdmiInstructionStep,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
        requires_runtime_flush_after_read: bool,
        requires_post_instruction_dma_service: bool,
    ) -> Result<(), DolrusError> {
        self.effect_summary.record_effect(effect);
        self.requires_post_instruction_dma_service |= requires_post_instruction_dma_service;
        self.requires_runtime_flush_after_read |= requires_runtime_flush_after_read;
        self.total_cycle_count = self
            .total_cycle_count
            .checked_add(instruction_step.cycle_count())
            .ok_or_else(|| DolrusError::new("gba machine direct-safe executable span cycle count overflowed"))?;
        self.executed_op_count = self.executed_op_count.saturating_add(1);
        self.next_tail_cursor = next_tail_cursor;
        self.stop_reason = if requires_runtime_flush_after_read {
            GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::RuntimeFlushAfterRead
        } else if requires_post_instruction_dma_service {
            GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::PostInstructionDma
        } else {
            self.budget
                .stop_reason_after(self.total_cycle_count, self.executed_op_count)
        };
        Ok(())
    }

    fn record_stop_reason(
        &mut self,
        stop_reason: GbaMachineArm7tdmiDirectSafeExecutableRunStopReason,
    ) {
        if !self.stop_reason.is_stopped() {
            self.stop_reason = stop_reason;
        }
    }

    fn into_span_run_result(self) -> GbaMachineArm7tdmiDirectSafeExecutableSpanRunResult {
        GbaMachineArm7tdmiDirectSafeExecutableSpanRunResult {
            active_tail_run_step: if self.executed_op_count == 0 {
                None
            } else if self.requires_runtime_flush_after_read {
                Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read(
                    self.total_cycle_count,
                    u32::from(self.executed_op_count),
                    self.next_tail_cursor,
                ))
            } else if self.requires_post_instruction_dma_service {
                Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_post_instruction_dma_service(
                    self.total_cycle_count,
                    u32::from(self.executed_op_count),
                    self.next_tail_cursor,
                ))
            } else {
                Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    self.total_cycle_count,
                    u32::from(self.executed_op_count),
                    self.next_tail_cursor,
                ))
            },
            stop_reason: self.stop_reason,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeExecutableSpanRunResult {
    active_tail_run_step: Option<GbaMachineArm7tdmiActiveBlockTailRunStep>,
    stop_reason: GbaMachineArm7tdmiDirectSafeExecutableRunStopReason,
}

impl GbaMachineArm7tdmiDirectSafeExecutableSpanRunResult {
    pub(super) fn into_parts(
        self
    ) -> (
        Option<GbaMachineArm7tdmiActiveBlockTailRunStep>,
        GbaMachineArm7tdmiDirectSafeExecutableRunStopReason,
    ) {
        (self.active_tail_run_step, self.stop_reason)
    }

    fn executed_instruction_count(&self) -> u32 {
        self.active_tail_run_step
            .as_ref()
            .map(GbaMachineArm7tdmiActiveBlockTailRunStep::executed_instruction_count)
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveTailExecutableSpanCandidate {
    direct_safe_span: Option<GbaMachineArm7tdmiDirectSafeExecutableSpan>,
}

impl GbaMachineArm7tdmiActiveTailExecutableSpanCandidate {
    pub(super) fn should_skip_register_only_probe(&self) -> bool {
        self.direct_safe_span
            .as_ref()
            .is_some_and(GbaMachineArm7tdmiDirectSafeExecutableSpan::should_skip_register_only_probe)
    }

    pub(super) fn observe_direct_safe_cursor(
        &mut self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<(), DolrusError> {
        if active_tail_cursor_is_condition_failed_arm_memory_plan(active_block_tail_cursor, machine.arm7tdmi_register_file.program_status_register()) {
            return Ok(());
        }

        let Some(candidate_span) = GbaMachineArm7tdmiDirectSafeExecutableSpan::from_active_tail_cursor(machine, active_block_tail_cursor)? else {
            return Ok(());
        };
        self.observe_direct_safe_span_candidate(machine, active_block_tail_cursor, candidate_span);
        Ok(())
    }

    pub(super) fn observe_direct_safe_cursor_before_register_only_probe(
        &mut self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<GbaMachineArm7tdmiPreRegisterDirectSafeObservation, DolrusError> {
        if self.should_skip_register_only_probe() {
            return Ok(GbaMachineArm7tdmiPreRegisterDirectSafeObservation::SpanObserved);
        }
        if machine.execution_diagnostics_enabled()
            || active_block_tail_cursor.memory_plan_kind() == GbaMachineArm7tdmiBlockMemoryPlanKind::None
            || active_block_tail_cursor.remaining_direct_safe_memory_plan_run_op_count() == 0
        {
            return Ok(GbaMachineArm7tdmiPreRegisterDirectSafeObservation::NoDirectSafeCursor);
        }

        let Some(candidate_span) = GbaMachineArm7tdmiDirectSafeExecutableSpan::from_trusted_active_tail_cursor(machine, active_block_tail_cursor)? else {
            return Ok(GbaMachineArm7tdmiPreRegisterDirectSafeObservation::DirectSafeCursorIneligible);
        };
        self.observe_direct_safe_span_candidate(machine, active_block_tail_cursor, candidate_span);
        Ok(GbaMachineArm7tdmiPreRegisterDirectSafeObservation::SpanObserved)
    }

    pub(super) fn observe_executable_direct_memory_plan_before_register_only_probe(
        &mut self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        executable_direct_memory_plan_run: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
    ) -> Result<GbaMachineArm7tdmiPreRegisterDirectSafeObservation, DolrusError> {
        if self.should_skip_register_only_probe() {
            return Ok(GbaMachineArm7tdmiPreRegisterDirectSafeObservation::SpanObserved);
        }
        let Some(executable_direct_memory_plan_run) = executable_direct_memory_plan_run else {
            return Ok(GbaMachineArm7tdmiPreRegisterDirectSafeObservation::NoDirectSafeCursor);
        };
        let executable_direct_memory_plan_run_op_count = executable_direct_memory_plan_run.op_count();
        machine
            .arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_preproved_direct_safe_cursor_hit(executable_direct_memory_plan_run_op_count);

        let Some(candidate_span) = GbaMachineArm7tdmiDirectSafeExecutableSpan::from_executable_direct_memory_plan_active_tail_cursor(
            machine,
            active_block_tail_cursor,
            executable_direct_memory_plan_run_op_count,
        )?
        else {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_preproved_direct_safe_cursor_proof_miss();
            return Ok(GbaMachineArm7tdmiPreRegisterDirectSafeObservation::DirectSafeCursorIneligible);
        };
        self.observe_direct_safe_span_candidate(machine, active_block_tail_cursor, candidate_span);
        Ok(GbaMachineArm7tdmiPreRegisterDirectSafeObservation::SpanObserved)
    }

    fn observe_direct_safe_span_candidate(
        &mut self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        candidate_span: GbaMachineArm7tdmiDirectSafeExecutableSpan,
    ) {
        debug_assert_eq!(candidate_span.next_instruction_address(), active_block_tail_cursor.instruction_address());
        if candidate_span.remaining_op_count() > self.remaining_direct_safe_op_count() {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_direct_safe_memory_plan_run_candidate(candidate_span.remaining_op_count());
            if candidate_span.source() == GbaMachineArm7tdmiDirectSafeExecutableSpanSource::ExecutableEffectBlock {
                machine
                    .arm7tdmi_performance_counters
                    .record_runtime_safe_active_block_tail_preproved_direct_safe_span_candidate(candidate_span.remaining_op_count());
            }
            self.direct_safe_span = Some(candidate_span);
        }
    }

    pub(super) fn observe_next_direct_safe_cursor(
        &mut self,
        machine: &mut GbaMachine,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Result<(), DolrusError> {
        let Some(next_tail_cursor) = next_tail_cursor else {
            self.clear();
            return Ok(());
        };
        self.observe_direct_safe_cursor(machine, next_tail_cursor)
    }

    pub(super) fn execute_direct_safe_cursor_step(
        &mut self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        match self.execute_current_direct_safe_span_step(machine, active_block_tail_cursor)? {
            GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Executed(span_step) => {
                let next_tail_cursor = span_step.next_tail_cursor();
                let (direct_safe_step, preproved_next_direct_safe_plan) = span_step.into_active_tail_instruction_step_and_preproved_plan();
                self.consume_next_cursor_with_preproved_plan(machine, next_tail_cursor, preproved_next_direct_safe_plan)?;
                Ok(Some(direct_safe_step))
            }
            GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Blocked => Ok(None),
            GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Unavailable => {
                let direct_safe_step = machine.execute_direct_safe_arm7tdmi_memory_plan_from_active_block_tail_cursor(active_block_tail_cursor)?;
                if let Some(direct_safe_step) = &direct_safe_step {
                    self.observe_next_direct_safe_cursor(machine, direct_safe_step.next_tail_cursor())?;
                }
                Ok(direct_safe_step)
            }
        }
    }

    pub(super) fn execute_direct_safe_cursor_span_run(
        &mut self,
        machine: &mut GbaMachine,
        mut active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        max_cycle_count: u32,
        max_op_count: u16,
    ) -> Result<GbaMachineArm7tdmiDirectSafeExecutableSpanRunResult, DolrusError> {
        let Some(direct_safe_span) = self.direct_safe_span.as_ref() else {
            let span_run_result = GbaMachineArm7tdmiDirectSafeExecutableSpanRunResult {
                active_tail_run_step: None,
                stop_reason: GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::SpanUnavailable,
            };
            Self::record_direct_safe_span_run_result(machine, &span_run_result);
            return Ok(span_run_result);
        };
        let max_direct_safe_op_count = direct_safe_span.remaining_op_count().min(max_op_count);
        if max_cycle_count == 0 || max_direct_safe_op_count == 0 {
            let run_budget = GbaMachineArm7tdmiDirectSafeExecutableRunBudget::new(max_cycle_count, max_direct_safe_op_count);
            let span_run_result = GbaMachineArm7tdmiDirectSafeExecutableRun::new(active_block_tail_cursor, run_budget).into_span_run_result();
            Self::record_direct_safe_span_run_result(machine, &span_run_result);
            return Ok(span_run_result);
        }

        let direct_safe_span_source = direct_safe_span.source();
        let run_budget = GbaMachineArm7tdmiDirectSafeExecutableRunBudget::new(max_cycle_count, max_direct_safe_op_count);
        let mut direct_safe_run = GbaMachineArm7tdmiDirectSafeExecutableRun::new(active_block_tail_cursor, run_budget);
        let first_plan_proof_is_trusted = self
            .direct_safe_span
            .as_mut()
            .map(GbaMachineArm7tdmiDirectSafeExecutableSpan::consume_first_plan_proof_trust)
            .unwrap_or_default();
        if !first_plan_proof_is_trusted {
            let first_plan_proof_is_current = match self
                .direct_safe_span
                .as_ref()
                .and_then(GbaMachineArm7tdmiDirectSafeExecutableSpan::direct_safe_item)
            {
                Some(direct_safe_item) => direct_safe_item.proof_is_current(machine)?,
                None => true,
            };
            if !first_plan_proof_is_current {
                direct_safe_run.record_stop_reason(GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::SpanBlocked);
                self.clear();
            }
        }
        while direct_safe_run.can_accept_next_step() {
            let span_step = self
                .execute_current_trusted_direct_safe_span_step(machine, active_block_tail_cursor)?
                .into_executed_step();
            let Some(span_step) = span_step else {
                direct_safe_run.record_stop_reason(GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::SpanBlocked);
                self.clear();
                break;
            };
            let (next_cursor, preproved_next_direct_safe_plan) = span_step.record_into_run(&mut direct_safe_run)?;
            self.consume_next_cursor_with_preproved_plan(machine, next_cursor, preproved_next_direct_safe_plan)?;
            let Some(next_cursor) = next_cursor else {
                direct_safe_run.record_stop_reason(GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::TailEnded);
                break;
            };
            active_block_tail_cursor = next_cursor;
        }
        if direct_safe_run.can_accept_next_step() && self.remaining_direct_safe_op_count() != 0 {
            direct_safe_run.record_stop_reason(GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::SpanBlocked);
        }

        let span_run_result = direct_safe_run.into_span_run_result();
        Self::record_direct_safe_span_run_result(machine, &span_run_result);
        if direct_safe_span_source == GbaMachineArm7tdmiDirectSafeExecutableSpanSource::ExecutableEffectBlock {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_preproved_direct_safe_span_run(span_run_result.executed_instruction_count());
        }
        Ok(span_run_result)
    }

    fn record_direct_safe_span_run_result(
        machine: &mut GbaMachine,
        span_run_result: &GbaMachineArm7tdmiDirectSafeExecutableSpanRunResult,
    ) {
        machine
            .arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_direct_safe_span_run(
                span_run_result.stop_reason.performance_counter_reason(),
                span_run_result.executed_instruction_count(),
            );
    }

    pub(super) fn clear(&mut self) {
        self.direct_safe_span = None;
    }

    fn execute_current_direct_safe_span_step(
        &self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt, DolrusError> {
        let Some(direct_safe_span) = self.direct_safe_span.as_ref() else {
            return Ok(GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Unavailable);
        };
        if !direct_safe_span.can_continue_from(active_block_tail_cursor) {
            return Ok(GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Unavailable);
        }
        let Some(direct_safe_item) = direct_safe_span.direct_safe_item() else {
            return Ok(GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Unavailable);
        };
        let span_op = GbaMachineArm7tdmiDirectSafeExecutableSpanOp::prepare(
            machine,
            active_block_tail_cursor,
            direct_safe_item,
            direct_safe_span.should_preprove_next_direct_safe_plan(),
            direct_safe_span.preproved_next_direct_safe_plan(),
        )?;
        let Some(span_step) = span_op.execute_from_active_block_tail_cursor(machine, active_block_tail_cursor)? else {
            return Ok(GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Blocked);
        };

        Ok(GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Executed(span_step))
    }

    fn execute_current_trusted_direct_safe_span_step(
        &self,
        machine: &mut GbaMachine,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt, DolrusError> {
        let Some(direct_safe_span) = self.direct_safe_span.as_ref() else {
            return Ok(GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Unavailable);
        };
        if !direct_safe_span.can_continue_from(active_block_tail_cursor) {
            return Ok(GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Unavailable);
        }
        let Some(direct_safe_item) = direct_safe_span.direct_safe_item() else {
            return Ok(GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Unavailable);
        };
        let span_op = GbaMachineArm7tdmiDirectSafeExecutableSpanOp::prepare(
            machine,
            active_block_tail_cursor,
            direct_safe_item,
            direct_safe_span.should_preprove_next_direct_safe_plan(),
            direct_safe_span.preproved_next_direct_safe_plan(),
        )?;
        let Some(span_step) = span_op.execute_from_trusted_active_block_tail_cursor(machine, active_block_tail_cursor)? else {
            return Ok(GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Blocked);
        };

        Ok(GbaMachineArm7tdmiDirectSafeExecutableSpanStepAttempt::Executed(span_step))
    }

    pub(super) fn consume_next_cursor(
        &mut self,
        machine: &mut GbaMachine,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Result<(), DolrusError> {
        self.consume_next_cursor_with_preproved_plan(machine, next_tail_cursor, None)
    }

    fn consume_next_cursor_with_preproved_plan(
        &mut self,
        machine: &mut GbaMachine,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
        preproved_direct_safe_plan: Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanPlan>,
    ) -> Result<(), DolrusError> {
        let Some(direct_safe_span) = self.direct_safe_span.as_mut() else {
            return Ok(());
        };
        direct_safe_span.consume_next_cursor(machine, next_tail_cursor, preproved_direct_safe_plan)?;
        if direct_safe_span.is_empty() {
            self.clear();
        }
        Ok(())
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

    fn remaining_direct_safe_op_count(&self) -> u16 {
        self.direct_safe_span
            .as_ref()
            .map(GbaMachineArm7tdmiDirectSafeExecutableSpan::remaining_op_count)
            .unwrap_or_default()
    }

    pub(super) fn current_plan_needs_instruction_boundary_step(&self) -> bool {
        self.direct_safe_span
            .as_ref()
            .and_then(|direct_safe_span| direct_safe_span.direct_safe_item.as_ref())
            .is_some_and(|direct_safe_item| direct_safe_item.plan().needs_instruction_boundary_step())
    }
}

fn preprove_next_direct_safe_plan_before_effect(
    machine: &mut GbaMachine,
    next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    current_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
) -> Result<Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanPlan>, DolrusError> {
    let Some(next_tail_cursor) = next_tail_cursor else {
        return Ok(None);
    };
    let Some(next_direct_safe_plan) = prove_direct_safe_executable_span_plan_for_trusted_cursor(machine, next_tail_cursor)? else {
        return Ok(None);
    };
    let next_effect = next_direct_safe_plan.effect();
    let next_item = GbaMachineArm7tdmiDirectSafeExecutableSpanItem::from_parts(next_direct_safe_plan, next_effect);
    if next_item.is_dynamic_safe_io_plan() {
        return Ok(None);
    }
    if !current_effect_can_preserve_next_plan_address(current_effect, next_effect) {
        return Ok(None);
    }
    let successor = if !next_item.requires_runtime_flush_after_read() && !next_item.requires_post_instruction_dma_service() {
        preprove_following_direct_safe_plan_before_effects(machine, next_tail_cursor.trusted_next_tail_cursor_after_one_op(), current_effect, next_effect)?
    } else {
        None
    };
    if successor.is_some() {
        machine
            .arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_direct_safe_successor_prepared();
    }

    Ok(Some(GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanPlan::new(
        next_item,
        current_effect_can_preserve_next_plan_proof(current_effect, next_effect),
        successor,
    )))
}

fn preprove_following_direct_safe_plan_before_effects(
    machine: &mut GbaMachine,
    following_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    current_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
    next_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
) -> Result<Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor>, DolrusError> {
    let Some(following_tail_cursor) = following_tail_cursor else {
        return Ok(None);
    };
    let Some(following_direct_safe_plan) = prove_direct_safe_executable_span_plan_for_trusted_cursor(machine, following_tail_cursor)? else {
        return Ok(None);
    };
    let following_effect = following_direct_safe_plan.effect();
    let following_item = GbaMachineArm7tdmiDirectSafeExecutableSpanItem::from_parts(following_direct_safe_plan, following_effect);
    if following_item.is_dynamic_safe_io_plan() {
        return Ok(None);
    }
    if !effects_can_preserve_next_plan_address([current_effect, next_effect], following_effect) {
        return Ok(None);
    }
    let successor = if !following_item.requires_runtime_flush_after_read() && !following_item.requires_post_instruction_dma_service() {
        preprove_terminal_direct_safe_plan_before_effects(
            machine,
            following_tail_cursor.trusted_next_tail_cursor_after_one_op(),
            current_effect,
            next_effect,
            following_effect,
        )?
    } else {
        None
    };

    Ok(Some(GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanSuccessor::new(
        following_item,
        effects_can_preserve_next_plan_proof([current_effect, next_effect], following_effect),
        successor,
    )))
}

fn preprove_terminal_direct_safe_plan_before_effects(
    machine: &mut GbaMachine,
    terminal_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    current_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
    next_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
    following_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
) -> Result<Option<GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanTerminalSuccessor>, DolrusError> {
    let Some(terminal_tail_cursor) = terminal_tail_cursor else {
        return Ok(None);
    };
    let Some(terminal_direct_safe_plan) = prove_direct_safe_executable_span_plan_for_trusted_cursor(machine, terminal_tail_cursor)? else {
        return Ok(None);
    };
    let terminal_effect = terminal_direct_safe_plan.effect();
    let terminal_item = GbaMachineArm7tdmiDirectSafeExecutableSpanItem::from_parts(terminal_direct_safe_plan, terminal_effect);
    if terminal_item.is_dynamic_safe_io_plan() {
        return Ok(None);
    }
    if !effects_can_preserve_next_plan_address([current_effect, next_effect, following_effect], terminal_effect) {
        return Ok(None);
    }

    Ok(Some(GbaMachineArm7tdmiPreprovedDirectSafeExecutableSpanTerminalSuccessor::new(
        terminal_item,
        effects_can_preserve_next_plan_proof([current_effect, next_effect, following_effect], terminal_effect),
    )))
}

fn prove_direct_safe_executable_span_plan_for_cursor(
    machine: &mut GbaMachine,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
) -> Result<Option<GbaMachineArm7tdmiDirectSafeExecutableSpanPlan>, DolrusError> {
    if active_block_tail_cursor.memory_plan_kind() == GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer {
        if let Some(plan) = machine.safe_io_thumb_block_store_plan_for_active_tail_cursor(active_block_tail_cursor)?
            && plan.can_execute_in_span()
        {
            return Ok(Some(GbaMachineArm7tdmiDirectSafeExecutableSpanPlan::SafeIoThumbBlockStore(plan)));
        }
        return machine
            .prove_current_executable_direct_safe_thumb_block_transfer_plan_for_cursor(active_block_tail_cursor)
            .map(|plan| plan.map(GbaMachineArm7tdmiDirectSafeExecutableSpanPlan::ThumbBlockTransfer));
    }
    if active_block_tail_cursor.memory_plan_kind() == GbaMachineArm7tdmiBlockMemoryPlanKind::ArmBlockDataTransfer {
        return machine
            .prove_current_executable_direct_safe_arm_block_transfer_plan_for_cursor(active_block_tail_cursor)
            .map(|plan| plan.map(GbaMachineArm7tdmiDirectSafeExecutableSpanPlan::ArmBlockTransfer));
    }
    if let Some(plan) = machine.safe_io_arm_halfword_store_plan_for_active_tail_cursor(active_block_tail_cursor)?
        && plan.can_execute_in_span()
    {
        return Ok(Some(GbaMachineArm7tdmiDirectSafeExecutableSpanPlan::SafeIoArmHalfwordStore(plan)));
    }
    if let Some(plan) = machine.safe_io_thumb_store_plan_for_active_tail_cursor(active_block_tail_cursor)?
        && plan.can_execute_in_span()
    {
        return Ok(Some(GbaMachineArm7tdmiDirectSafeExecutableSpanPlan::SafeIoThumbStore(plan)));
    }

    machine
        .prove_current_executable_direct_safe_arm7tdmi_memory_plan_for_cursor(active_block_tail_cursor)
        .map(|plan| plan.map(GbaMachineArm7tdmiDirectSafeExecutableSpanPlan::BlockMemory))
}

fn prove_direct_safe_executable_span_plan_for_trusted_cursor(
    machine: &mut GbaMachine,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
) -> Result<Option<GbaMachineArm7tdmiDirectSafeExecutableSpanPlan>, DolrusError> {
    if active_block_tail_cursor.memory_plan_kind() == GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer {
        if let Some(plan) = machine.safe_io_thumb_block_store_plan_for_active_tail_cursor(active_block_tail_cursor)?
            && plan.can_execute_in_span()
        {
            return Ok(Some(GbaMachineArm7tdmiDirectSafeExecutableSpanPlan::SafeIoThumbBlockStore(plan)));
        }
        return machine
            .prove_trusted_executable_direct_safe_thumb_block_transfer_plan_for_cursor(active_block_tail_cursor)
            .map(|plan| plan.map(GbaMachineArm7tdmiDirectSafeExecutableSpanPlan::ThumbBlockTransfer));
    }
    if active_block_tail_cursor.memory_plan_kind() == GbaMachineArm7tdmiBlockMemoryPlanKind::ArmBlockDataTransfer {
        return machine
            .prove_trusted_executable_direct_safe_arm_block_transfer_plan_for_cursor(active_block_tail_cursor)
            .map(|plan| plan.map(GbaMachineArm7tdmiDirectSafeExecutableSpanPlan::ArmBlockTransfer));
    }
    if let Some(plan) = machine.safe_io_arm_halfword_store_plan_for_active_tail_cursor(active_block_tail_cursor)?
        && plan.can_execute_in_span()
    {
        return Ok(Some(GbaMachineArm7tdmiDirectSafeExecutableSpanPlan::SafeIoArmHalfwordStore(plan)));
    }
    if let Some(plan) = machine.safe_io_thumb_store_plan_for_active_tail_cursor(active_block_tail_cursor)?
        && plan.can_execute_in_span()
    {
        return Ok(Some(GbaMachineArm7tdmiDirectSafeExecutableSpanPlan::SafeIoThumbStore(plan)));
    }

    let Some(direct_safe_plan) = machine.prove_direct_safe_arm7tdmi_block_memory_plan_for_trusted_cursor(active_block_tail_cursor)? else {
        return Ok(None);
    };
    if !direct_safe_block_memory_plan_is_executable(&direct_safe_plan) {
        return Ok(None);
    }
    if !direct_safe_plan.proof_is_current(machine)? {
        return Ok(None);
    }

    Ok(Some(GbaMachineArm7tdmiDirectSafeExecutableSpanPlan::BlockMemory(direct_safe_plan)))
}

const fn current_effect_can_preserve_next_plan_address(
    current_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
    next_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
) -> bool {
    current_effect.written_register_mask() & next_effect.address_register_mask() == 0
}

fn effects_can_preserve_next_plan_address<const N: usize>(
    effects: [GbaMachineArm7tdmiDirectSafeBlockMemoryEffect; N],
    next_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
) -> bool {
    effects
        .into_iter()
        .all(|effect| current_effect_can_preserve_next_plan_address(effect, next_effect))
}

fn current_effect_can_preserve_next_plan_proof(
    current_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
    next_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
) -> bool {
    current_effect_can_preserve_next_plan_address(current_effect, next_effect)
        && !current_effect_may_invalidate_next_effect_work_ram_code_generation(current_effect, next_effect)
}

fn effects_can_preserve_next_plan_proof<const N: usize>(
    effects: [GbaMachineArm7tdmiDirectSafeBlockMemoryEffect; N],
    next_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
) -> bool {
    effects
        .into_iter()
        .all(|effect| current_effect_can_preserve_next_plan_proof(effect, next_effect))
}

fn current_effect_may_invalidate_next_effect_work_ram_code_generation(
    current_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
    next_effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect,
) -> bool {
    if current_effect.effect_kind() != GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store {
        return false;
    }

    let Some((current_region, current_first_page, current_last_page)) = effect_work_ram_write_page_range(current_effect) else {
        return false;
    };
    let Some((next_region, next_page)) = effect_work_ram_proof_page(next_effect) else {
        return false;
    };

    current_region == next_region && (current_first_page..=current_last_page).contains(&next_page)
}

fn effect_work_ram_write_page_range(effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect) -> Option<(u8, u32, u32)> {
    let (region, local_address) = work_ram_local_address(effect.address())?;
    let byte_count = effect.access_width().byte_count();
    let last_local_address = local_address.saturating_add(byte_count.saturating_sub(1));
    Some((
        region,
        local_address / GBA_ARM7TDMI_BLOCK_CACHE_PAGE_SIZE_BYTES,
        last_local_address / GBA_ARM7TDMI_BLOCK_CACHE_PAGE_SIZE_BYTES,
    ))
}

fn effect_work_ram_proof_page(effect: GbaMachineArm7tdmiDirectSafeBlockMemoryEffect) -> Option<(u8, u32)> {
    let aligned_address = effect.access_width().aligned_address(effect.address());
    let (region, local_address) = work_ram_local_address(aligned_address)?;
    Some((region, local_address / GBA_ARM7TDMI_BLOCK_CACHE_PAGE_SIZE_BYTES))
}

const fn work_ram_local_address(address: u32) -> Option<(u8, u32)> {
    if address >= 0x0200_0000 && address <= 0x02FF_FFFF {
        Some((0, address & 0x0003_FFFF))
    } else if address >= 0x0300_0000 && address <= 0x03FF_FFFF {
        Some((1, address & 0x0000_7FFF))
    } else {
        None
    }
}

const fn direct_safe_block_memory_plan_is_executable(direct_safe_plan: &GbaMachineArm7tdmiDirectSafeBlockMemoryPlan) -> bool {
    matches!(
        direct_safe_plan.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
    )
}

#[cfg(test)]
mod tests {
    use super::{
        GbaMachineArm7tdmiActiveTailExecutableSpanCandidate, GbaMachineArm7tdmiDirectSafeExecutableRunBudget,
        GbaMachineArm7tdmiDirectSafeExecutableRunEffectSummary, GbaMachineArm7tdmiDirectSafeExecutableRunStopReason,
        GbaMachineArm7tdmiDirectSafeExecutableSpan, GbaMachineArm7tdmiDirectSafeExecutableSpanSource, current_effect_can_preserve_next_plan_address,
        current_effect_can_preserve_next_plan_proof,
    };
    use crate::gba_machine::arm7tdmi_block_memory_plan::{
        GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies, GbaMachineArm7tdmiDirectSafeBlockMemoryEffect, GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind,
    };
    use crate::gba_machine::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;
    use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;

    #[test]
    fn direct_safe_executable_span_ignores_empty_runs() {
        assert_eq!(
            GbaMachineArm7tdmiDirectSafeExecutableSpan::new(
                GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
                0x0800_0000,
                0,
                None,
                GbaMachineArm7tdmiDirectSafeExecutableSpanSource::Cursor,
            ),
            None
        );
        assert_eq!(
            GbaMachineArm7tdmiDirectSafeExecutableSpan::new(
                GbaMachineArm7tdmiBlockMemoryPlanKind::None,
                0x0800_0000,
                3,
                None,
                GbaMachineArm7tdmiDirectSafeExecutableSpanSource::Cursor,
            ),
            None
        );
        assert_eq!(
            GbaMachineArm7tdmiDirectSafeExecutableSpan::new(
                GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
                0x0800_0000,
                3,
                None,
                GbaMachineArm7tdmiDirectSafeExecutableSpanSource::Cursor,
            )
            .as_ref()
            .map(GbaMachineArm7tdmiDirectSafeExecutableSpan::remaining_op_count),
            Some(3)
        );
    }

    #[test]
    fn direct_safe_executable_span_consumes_first_plan_proof_trust_once() {
        let mut span = GbaMachineArm7tdmiDirectSafeExecutableSpan {
            memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
            next_instruction_address: 0x0800_0000,
            remaining_op_count: 2,
            direct_safe_item: None,
            preproved_next_direct_safe_plan: None,
            first_plan_proof_is_trusted_until_effect: true,
            source: GbaMachineArm7tdmiDirectSafeExecutableSpanSource::ExecutableEffectBlock,
        };

        assert!(span.consume_first_plan_proof_trust());
        assert!(!span.consume_first_plan_proof_trust());
    }

    #[test]
    fn direct_safe_successor_preproof_is_limited_to_executable_effect_block_spans() {
        let cursor_span = GbaMachineArm7tdmiDirectSafeExecutableSpan {
            memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
            next_instruction_address: 0x0800_0000,
            remaining_op_count: 3,
            direct_safe_item: None,
            preproved_next_direct_safe_plan: None,
            first_plan_proof_is_trusted_until_effect: false,
            source: GbaMachineArm7tdmiDirectSafeExecutableSpanSource::Cursor,
        };
        let executable_effect_block_span = GbaMachineArm7tdmiDirectSafeExecutableSpan {
            source: GbaMachineArm7tdmiDirectSafeExecutableSpanSource::ExecutableEffectBlock,
            ..cursor_span
        };
        let single_op_executable_effect_block_span = GbaMachineArm7tdmiDirectSafeExecutableSpan {
            remaining_op_count: 1,
            ..executable_effect_block_span
        };

        assert!(!cursor_span.should_preprove_next_direct_safe_plan());
        assert!(executable_effect_block_span.should_preprove_next_direct_safe_plan());
        assert!(!single_op_executable_effect_block_span.should_preprove_next_direct_safe_plan());
    }

    #[test]
    fn active_tail_executable_span_candidate_consumes_direct_safe_span() {
        let mut candidate = GbaMachineArm7tdmiActiveTailExecutableSpanCandidate {
            direct_safe_span: GbaMachineArm7tdmiDirectSafeExecutableSpan::new(
                GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
                0x0800_0000,
                2,
                None,
                GbaMachineArm7tdmiDirectSafeExecutableSpanSource::Cursor,
            ),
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
            direct_safe_span: GbaMachineArm7tdmiDirectSafeExecutableSpan::new(
                GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
                0x0800_0000,
                2,
                None,
                GbaMachineArm7tdmiDirectSafeExecutableSpanSource::Cursor,
            ),
        };

        candidate.clear();

        assert!(!candidate.should_skip_register_only_probe());
    }

    #[test]
    fn direct_safe_executable_run_summary_carries_effect_metadata() {
        let first_effect = GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load,
            0x0200_2404,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new((1 << 2) | (1 << 3), false),
            1,
            1 << 1,
        );
        let second_effect = GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset,
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
            0x0200_2408,
            Arm7tdmiMemoryAccessWidth::Halfword,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(1 << 4, false),
            2,
            0,
        );
        let mut effect_summary = GbaMachineArm7tdmiDirectSafeExecutableRunEffectSummary::default();

        effect_summary.record_effect(first_effect);
        effect_summary.record_effect(second_effect);

        assert_eq!(effect_summary.first_effect(), Some(first_effect));
        assert_eq!(effect_summary.last_effect(), Some(second_effect));
        assert_eq!(effect_summary.address_register_mask(), (1 << 2) | (1 << 3) | (1 << 4));
        assert!(!effect_summary.address_depends_on_status());
        assert_eq!(effect_summary.written_register_mask(), 1 << 1);
        assert_eq!(effect_summary.load_count(), 1);
        assert_eq!(effect_summary.store_count(), 1);
        assert_eq!(
            effect_summary
                .first_effect()
                .map(GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::memory_plan_kind),
            Some(GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset)
        );
        assert_eq!(
            effect_summary
                .last_effect()
                .map(GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::address),
            Some(0x0200_2408)
        );
        assert_eq!(
            effect_summary
                .last_effect()
                .map(GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::access_width),
            Some(Arm7tdmiMemoryAccessWidth::Halfword)
        );
        assert_eq!(
            effect_summary
                .last_effect()
                .map(GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::destination_register_index),
            Some(2)
        );
    }

    #[test]
    fn direct_safe_run_budget_reports_runtime_window_stop_reasons() {
        let budget = GbaMachineArm7tdmiDirectSafeExecutableRunBudget::new(12, 4);

        assert_eq!(budget.stop_reason_after(0, 0), GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::NotStopped);
        assert_eq!(budget.stop_reason_after(11, 3), GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::NotStopped);
        assert_eq!(
            budget.stop_reason_after(12, 3),
            GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::CycleBudget
        );
        assert_eq!(budget.stop_reason_after(11, 4), GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::OpBudget);
    }

    #[test]
    fn direct_safe_run_budget_prefers_cycle_budget_when_limits_end_together() {
        let budget = GbaMachineArm7tdmiDirectSafeExecutableRunBudget::new(12, 4);

        assert_eq!(
            budget.stop_reason_after(12, 4),
            GbaMachineArm7tdmiDirectSafeExecutableRunStopReason::CycleBudget
        );
    }

    #[test]
    fn direct_safe_effect_dependency_check_rejects_written_address_registers() {
        let current_effect = GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load,
            0x0200_2404,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(1 << 2, false),
            1,
            1 << 1,
        );
        let independent_next_effect = GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load,
            0x0200_2408,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(1 << 2, false),
            3,
            1 << 3,
        );
        let dependent_next_effect = GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load,
            0x0200_240C,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(1 << 1, false),
            3,
            1 << 3,
        );

        assert!(current_effect_can_preserve_next_plan_address(current_effect, independent_next_effect));
        assert!(!current_effect_can_preserve_next_plan_address(current_effect, dependent_next_effect));
    }

    #[test]
    fn direct_safe_effect_proof_lifetime_trusts_store_when_code_generation_page_is_independent() {
        let current_store = GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset,
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
            0x0200_0400,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(1 << 2, false),
            0,
            0,
        );
        let independent_work_ram_load = GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load,
            0x0200_0800,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(1 << 3, false),
            1,
            1 << 1,
        );
        let same_page_work_ram_load = GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load,
            0x0200_0408,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(1 << 3, false),
            1,
            1 << 1,
        );
        let rom_load = GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad,
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load,
            0x0800_0400,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(1 << 15, false),
            1,
            1 << 1,
        );

        assert!(current_effect_can_preserve_next_plan_proof(current_store, independent_work_ram_load));
        assert!(!current_effect_can_preserve_next_plan_proof(current_store, same_page_work_ram_load));
        assert!(current_effect_can_preserve_next_plan_proof(current_store, rom_load));
    }
}
