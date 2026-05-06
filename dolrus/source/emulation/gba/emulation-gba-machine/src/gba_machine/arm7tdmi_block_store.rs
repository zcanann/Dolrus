use common_errors::DolrusError;
use common_types::{Arena, ArenaHandle, ScratchVec};
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmBlockDataTransferOpcode, Arm7tdmiArmHalfwordSignedDataTransferOffset, Arm7tdmiArmHalfwordSignedDataTransferOpcode,
    Arm7tdmiArmSingleDataTransferOffset, Arm7tdmiArmSingleDataTransferOpcode, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferOpcode,
    Arm7tdmiThumbLoadStoreOpcode, Arm7tdmiThumbLoadStoreOperation, decode_arm7tdmi_arm_block_data_transfer_opcode,
    decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode, decode_arm7tdmi_arm_single_data_transfer_opcode,
    decode_arm7tdmi_thumb_block_data_transfer_opcode, decode_arm7tdmi_thumb_load_store_opcode,
};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_arm_interpreter::{
    ArmDataProcessingImmediateEffect, ArmDataProcessingRegisterEffect, ArmMultiplyEffect, ArmProgramStatusTransferEffect, ThumbAddressOperationEffect,
    ThumbDataProcessingEffect, ThumbRegisterOperationEffect,
};
use emulation_gba_cartridge::GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT;
use emulation_gba_memory::GbaMemoryMap;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

use super::GbaMachine;
use super::arm7tdmi_decode_cache::{
    CachedDecodedInstruction, DecodedArmBlockDataTransferOpcode, DecodedHandlerKind, DecodedInstructionFlags, DecodedMemoryKind,
    DecodedThumbBlockDataTransferOpcode, DecodedTimingKind, GbaMachineArm7tdmiDecodeCache,
};
use super::arm7tdmi_timing::{GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiInstructionFetchTimingPlan};

pub(super) const GBA_ARM7TDMI_BLOCK_CACHE_PAGE_SIZE_BYTES: u32 = 1024;
const GBA_ARM7TDMI_INITIAL_ROM_BLOCK_RESERVE_BYTE_COUNT: u32 = 0x0001_0000;
pub(super) const GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT: usize = 16;
const GBA_ARM7TDMI_MAX_GRAPH_WARMUP_BLOCK_OP_COUNT: usize = 64;
const GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET: u16 = u16::MAX;
const GBA_EWRAM_BYTE_COUNT: u32 = 0x0004_0000;
const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_IWRAM_BYTE_COUNT: u32 = 0x0000_8000;
const GBA_IWRAM_START_ADDRESS: u32 = 0x0300_0000;
const GBA_ROM_LOCAL_BASE_ADDRESS: u32 = 0;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_MASK: u32 = 0x0FB0_FFF0;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_BITS: u32 = 0x0120_F000;
const ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_MASK: u32 = 0x0FBF_0FFF;
const ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_BITS: u32 = 0x010F_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_ANY_FIELD_REGISTER_CLASS_MASK: u32 = 0x0FB0_0FF0;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_ANY_FIELD_REGISTER_CLASS_BITS: u32 = 0x0120_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_MASK: u32 = 0x0FB0_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_BITS: u32 = 0x0320_0000;
const ARM_PROGRAM_STATUS_TRANSFER_SAVED_STATUS_REGISTER_BIT: u32 = 1 << 22;
const ARM_PROGRAM_STATUS_TRANSFER_CONTROL_FIELD_BIT: u32 = 1 << 16;
const ARM_PROGRAM_STATUS_TRANSFER_FLAGS_FIELD_BIT: u32 = 1 << 19;
const ARM_DATA_PROCESSING_REGISTER_CLASS_MASK: u32 = 0x0E00_0000;
const ARM_DATA_PROCESSING_REGISTER_CLASS_BITS: u32 = 0x0000_0000;
const ARM_DATA_PROCESSING_OPERATION_CODE_MASK: u32 = 0x01E0_0000;
const ARM_DATA_PROCESSING_SET_FLAGS_BIT: u32 = 1 << 20;
const ARM_SHIFT_BY_REGISTER_BIT: u32 = 1 << 4;
const ARM_REGISTER_SHIFT_RESERVED_BIT: u32 = 1 << 7;
const THUMB_REGISTER_ALU_CLASS_MASK: u16 = 0xFC00;
const THUMB_REGISTER_ALU_CLASS_BITS: u16 = 0x4000;
const THUMB_REGISTER_ALU_OPERATION_MASK: u16 = 0x03C0;
const THUMB_MULTIPLY_CLASS_MASK: u16 = 0xFFC0;
const THUMB_MULTIPLY_CLASS_BITS: u16 = 0x4340;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Arm7tdmiBlockExitKind {
    #[default]
    ConservativeBoundary,
    DecodeCacheMiss,
    MaxOpCount,
    PageBoundary,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiRomBlockWarmupCandidate {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    max_instruction_count: u16,
    effect_instruction_count: u16,
    starts_at_memory_effect: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiRomBlockWarmupOutcome {
    warmed: bool,
    direct_safe_memory_plan_run_op_count: u16,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiGraphWarmupProbe {
    cached_block_present: bool,
    runtime_safe_active_tail_op_count: u16,
    direct_safe_memory_plan_run_op_count: u16,
    graph_runtime_safe_run_op_count: u16,
    graph_memory_tail_direct_safe_run_op_count: u16,
    recorded_graph_memory_tail_direct_safe_run_op_count: u16,
}

impl GbaMachineArm7tdmiGraphWarmupProbe {
    const fn from_cached_block(
        runtime_safe_active_tail_op_count: u16,
        direct_safe_memory_plan_run_op_count: u16,
        graph_runtime_safe_run_op_count: u16,
        graph_memory_tail_direct_safe_run_op_count: u16,
        recorded_graph_memory_tail_direct_safe_run_op_count: u16,
    ) -> Self {
        Self {
            cached_block_present: true,
            runtime_safe_active_tail_op_count,
            direct_safe_memory_plan_run_op_count,
            graph_runtime_safe_run_op_count,
            graph_memory_tail_direct_safe_run_op_count,
            recorded_graph_memory_tail_direct_safe_run_op_count,
        }
    }

    const fn with_recorded_graph_memory_tail_direct_safe_run_op_count(recorded_graph_memory_tail_direct_safe_run_op_count: u16) -> Self {
        Self {
            recorded_graph_memory_tail_direct_safe_run_op_count,
            ..Self::empty()
        }
    }

    const fn empty() -> Self {
        Self {
            cached_block_present: false,
            runtime_safe_active_tail_op_count: 0,
            direct_safe_memory_plan_run_op_count: 0,
            graph_runtime_safe_run_op_count: 0,
            graph_memory_tail_direct_safe_run_op_count: 0,
            recorded_graph_memory_tail_direct_safe_run_op_count: 0,
        }
    }

    pub const fn cached_block_present(self) -> bool {
        self.cached_block_present
    }

    pub const fn runtime_safe_active_tail_op_count(self) -> u16 {
        self.runtime_safe_active_tail_op_count
    }

    pub const fn direct_safe_memory_plan_run_op_count(self) -> u16 {
        self.direct_safe_memory_plan_run_op_count
    }

    pub const fn graph_runtime_safe_run_op_count(self) -> u16 {
        self.graph_runtime_safe_run_op_count
    }

    pub const fn graph_memory_tail_direct_safe_run_op_count(self) -> u16 {
        self.graph_memory_tail_direct_safe_run_op_count
    }

    pub const fn recorded_graph_memory_tail_direct_safe_run_op_count(self) -> u16 {
        self.recorded_graph_memory_tail_direct_safe_run_op_count
    }
}

impl GbaMachineArm7tdmiRomBlockWarmupOutcome {
    const fn success(direct_safe_memory_plan_run_op_count: u16) -> Self {
        Self {
            warmed: true,
            direct_safe_memory_plan_run_op_count,
        }
    }

    pub const fn warmed(self) -> bool {
        self.warmed
    }

    pub const fn direct_safe_memory_plan_run_op_count(self) -> u16 {
        self.direct_safe_memory_plan_run_op_count
    }
}

impl GbaMachineArm7tdmiRomBlockWarmupCandidate {
    pub const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_instruction_count: u16,
    ) -> Self {
        let effect_instruction_count = if max_instruction_count == 0 {
            1
        } else if max_instruction_count > GBA_ARM7TDMI_MAX_GRAPH_WARMUP_BLOCK_OP_COUNT as u16 {
            GBA_ARM7TDMI_MAX_GRAPH_WARMUP_BLOCK_OP_COUNT as u16
        } else {
            max_instruction_count
        };
        let max_instruction_count = if max_instruction_count < GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT as u16 {
            GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT as u16
        } else if max_instruction_count > GBA_ARM7TDMI_MAX_GRAPH_WARMUP_BLOCK_OP_COUNT as u16 {
            GBA_ARM7TDMI_MAX_GRAPH_WARMUP_BLOCK_OP_COUNT as u16
        } else {
            max_instruction_count
        };
        Self {
            instruction_address,
            execution_mode,
            max_instruction_count,
            effect_instruction_count,
            starts_at_memory_effect: false,
        }
    }

    pub const fn with_memory_effect_start(mut self) -> Self {
        self.starts_at_memory_effect = true;
        self
    }

    pub const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub const fn max_instruction_count(self) -> u16 {
        self.max_instruction_count
    }

    pub const fn effect_instruction_count(self) -> u16 {
        self.effect_instruction_count
    }

    pub const fn starts_at_memory_effect(self) -> bool {
        self.starts_at_memory_effect
    }

    fn compile_op_limit(self) -> usize {
        usize::from(self.max_instruction_count)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Arm7tdmiGraphMemoryTailDirectSafeRun {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    direct_safe_memory_plan_run_op_count: u16,
}

impl Arm7tdmiGraphMemoryTailDirectSafeRun {
    const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        direct_safe_memory_plan_run_op_count: u16,
    ) -> Self {
        Self {
            instruction_address,
            execution_mode,
            direct_safe_memory_plan_run_op_count,
        }
    }

    const fn key(self) -> (u8, u32) {
        graph_memory_tail_direct_safe_run_key(self.execution_mode, self.instruction_address)
    }
}

const fn graph_memory_tail_direct_safe_run_key(
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> (u8, u32) {
    graph_runtime_run_key(execution_mode, instruction_address)
}

const fn graph_runtime_run_key(
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> (u8, u32) {
    let execution_mode_key = match execution_mode {
        ArmExecutionMode::Arm => 0,
        ArmExecutionMode::Thumb => 1,
    };
    (execution_mode_key, instruction_address)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct DecodedBlockHeader {
    pub(super) start_address: u32,
    pub(super) execution_mode: ArmExecutionMode,
    pub(super) first_op_index: u32,
    pub(super) op_count: u16,
    pub(super) generation_stamp: u32,
    pub(super) exit_kind: Arm7tdmiBlockExitKind,
    pub(super) prefix_metadata: DecodedBlockPrefixMetadata,
    pub(super) execution_region_proof: Arm7tdmiBlockExecutionRegionProof,
}

impl Default for DecodedBlockHeader {
    fn default() -> Self {
        Self {
            start_address: 0,
            execution_mode: ArmExecutionMode::Arm,
            first_op_index: 0,
            op_count: 0,
            generation_stamp: 0,
            exit_kind: Arm7tdmiBlockExitKind::default(),
            prefix_metadata: DecodedBlockPrefixMetadata::default(),
            execution_region_proof: Arm7tdmiBlockExecutionRegionProof::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DecodedBlockPrefixMetadata {
    first_runtime_fence_op_offset: u16,
    first_program_counter_write_op_offset: u16,
    first_execution_mode_change_op_offset: u16,
    first_memory_touch_op_offset: u16,
    first_register_only_run_break_op_offset: u16,
    first_slow_path_op_offset: u16,
}

impl Default for DecodedBlockPrefixMetadata {
    fn default() -> Self {
        Self {
            first_runtime_fence_op_offset: GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET,
            first_program_counter_write_op_offset: GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET,
            first_execution_mode_change_op_offset: GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET,
            first_memory_touch_op_offset: GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET,
            first_register_only_run_break_op_offset: GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET,
            first_slow_path_op_offset: GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET,
        }
    }
}

impl DecodedBlockPrefixMetadata {
    fn from_ops(block_ops: &[DecodedBlockOp]) -> Result<Self, DolrusError> {
        let mut metadata = Self::default();
        for (op_offset, block_op) in block_ops.iter().copied().enumerate() {
            let op_offset = u16::try_from(op_offset).map_err(|_| DolrusError::new("ARM7TDMI block prefix metadata op offset overflowed"))?;
            metadata.record_op(op_offset, block_op);
        }

        Ok(metadata)
    }

    fn record_op(
        &mut self,
        op_offset: u16,
        block_op: DecodedBlockOp,
    ) {
        if block_op_requires_runtime_fence(block_op) && self.first_runtime_fence_op_offset == GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET {
            self.first_runtime_fence_op_offset = op_offset;
        }
        if block_op.flags.writes_program_counter_candidate() && self.first_program_counter_write_op_offset == GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET {
            self.first_program_counter_write_op_offset = op_offset;
        }
        if block_op_execution_mode_change_candidate(block_op) && self.first_execution_mode_change_op_offset == GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET {
            self.first_execution_mode_change_op_offset = op_offset;
        }
        if block_op.memory_kind != DecodedMemoryKind::RegisterOnly && self.first_memory_touch_op_offset == GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET {
            self.first_memory_touch_op_offset = op_offset;
        }
        if !block_op_is_register_only_run_candidate(block_op) && self.first_register_only_run_break_op_offset == GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET {
            self.first_register_only_run_break_op_offset = op_offset;
        }
        if block_op.flags.slow_path_required() && self.first_slow_path_op_offset == GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET {
            self.first_slow_path_op_offset = op_offset;
        }
    }

    #[cfg(test)]
    pub(crate) const fn first_runtime_fence_op_offset(self) -> Option<u16> {
        maybe_block_op_offset(self.first_runtime_fence_op_offset)
    }

    #[cfg(test)]
    pub(crate) const fn first_program_counter_write_op_offset(self) -> Option<u16> {
        maybe_block_op_offset(self.first_program_counter_write_op_offset)
    }

    #[cfg(test)]
    pub(crate) const fn first_execution_mode_change_op_offset(self) -> Option<u16> {
        maybe_block_op_offset(self.first_execution_mode_change_op_offset)
    }

    #[cfg(test)]
    pub(crate) const fn first_memory_touch_op_offset(self) -> Option<u16> {
        maybe_block_op_offset(self.first_memory_touch_op_offset)
    }

    #[cfg(test)]
    pub(crate) const fn first_register_only_run_break_op_offset(self) -> Option<u16> {
        maybe_block_op_offset(self.first_register_only_run_break_op_offset)
    }

    #[cfg(test)]
    pub(crate) const fn first_slow_path_op_offset(self) -> Option<u16> {
        maybe_block_op_offset(self.first_slow_path_op_offset)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct DecodedBlockOp {
    flags: DecodedInstructionFlags,
    handler_kind: DecodedHandlerKind,
    instruction_address: u32,
    memory_kind: DecodedMemoryKind,
    arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode,
    raw_opcode_bits: u32,
    thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode,
    timing_kind: DecodedTimingKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiThumbRegisterOnlyEffect {
    AddressOperation(ThumbAddressOperationEffect),
    DataProcessing(ThumbDataProcessingEffect),
    RegisterOperation(ThumbRegisterOperationEffect),
}

impl GbaMachineArm7tdmiThumbRegisterOnlyEffect {
    fn from_block_op(block_op: DecodedBlockOp) -> Option<Self> {
        match block_op.handler_kind {
            DecodedHandlerKind::ThumbAddressOperation => {
                ThumbAddressOperationEffect::from_opcode_bits(block_op.raw_opcode_bits as u16).map(Self::AddressOperation)
            }
            DecodedHandlerKind::ThumbDataProcessing => ThumbDataProcessingEffect::from_opcode_bits(block_op.raw_opcode_bits as u16).map(Self::DataProcessing),
            DecodedHandlerKind::ThumbRegisterOperation => {
                ThumbRegisterOperationEffect::from_opcode_bits(block_op.raw_opcode_bits as u16).map(Self::RegisterOperation)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiArmRegisterOnlyEffect {
    DataProcessingImmediate(ArmDataProcessingImmediateEffect),
    DataProcessingRegister(ArmDataProcessingRegisterEffect),
    Multiply(ArmMultiplyEffect),
    ProgramStatusTransfer(ArmProgramStatusTransferEffect),
}

impl GbaMachineArm7tdmiArmRegisterOnlyEffect {
    fn from_block_op(block_op: DecodedBlockOp) -> Option<Self> {
        match block_op.handler_kind {
            DecodedHandlerKind::ArmDataProcessingImmediate => {
                ArmDataProcessingImmediateEffect::from_opcode_bits(block_op.raw_opcode_bits).map(Self::DataProcessingImmediate)
            }
            DecodedHandlerKind::ArmDataProcessingRegister => {
                ArmDataProcessingRegisterEffect::from_opcode_bits(block_op.raw_opcode_bits).map(Self::DataProcessingRegister)
            }
            DecodedHandlerKind::ArmMultiply => ArmMultiplyEffect::from_opcode_bits(block_op.raw_opcode_bits).map(Self::Multiply),
            DecodedHandlerKind::ArmProgramStatusTransfer => {
                ArmProgramStatusTransferEffect::from_opcode_bits(block_op.raw_opcode_bits).map(Self::ProgramStatusTransfer)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
struct Arm7tdmiSharedRomBlockPreparedMetadata {
    instruction_fetch_timing_plans: Box<[GbaMachineArm7tdmiInstructionFetchTimingPlan]>,
    register_only_internal_wait_kinds: Box<[GbaMachineArm7tdmiRegisterOnlyInternalWaitKind]>,
    arm_register_only_effects: Box<[Option<GbaMachineArm7tdmiArmRegisterOnlyEffect>]>,
    thumb_register_only_effects: Box<[Option<GbaMachineArm7tdmiThumbRegisterOnlyEffect>]>,
    memory_plan_kinds: Box<[GbaMachineArm7tdmiBlockMemoryPlanKind]>,
    runtime_safe_active_tail_op_counts: Box<[u16]>,
    register_only_run_op_counts: Box<[u16]>,
    direct_safe_memory_plan_run_op_counts: Box<[u16]>,
    graph_runtime_safe_run_op_counts: Box<[u16]>,
    graph_memory_tail_direct_safe_run_op_counts: Box<[u16]>,
}

impl Arm7tdmiSharedRomBlockPreparedMetadata {
    fn from_ops(
        block_ops: &[DecodedBlockOp],
        execution_mode: ArmExecutionMode,
        _prefix_metadata: DecodedBlockPrefixMetadata,
    ) -> Self {
        let runtime_safe_active_tail_op_counts = runtime_safe_active_tail_op_counts(block_ops);
        let mut register_only_run_op_counts = vec![0u16; block_ops.len()];
        let mut direct_safe_memory_plan_run_op_counts = vec![0u16; block_ops.len()];
        let mut next_register_only_break_op_offset = block_ops.len();
        let mut next_register_only_handler_kind = None;
        let mut next_direct_safe_memory_plan_break_op_offset = block_ops.len();
        for block_op_offset in (0..block_ops.len()).rev() {
            let block_op = block_ops[block_op_offset];
            if block_op_is_register_only_run_candidate_for_execution_mode(block_op, execution_mode) {
                if next_register_only_handler_kind != Some(block_op.handler_kind) {
                    next_register_only_break_op_offset = block_op_offset.saturating_add(1);
                    next_register_only_handler_kind = Some(block_op.handler_kind);
                }

                register_only_run_op_counts[block_op_offset] =
                    u16::try_from(next_register_only_break_op_offset.saturating_sub(block_op_offset)).unwrap_or(u16::MAX);
            } else {
                next_register_only_break_op_offset = block_op_offset;
                next_register_only_handler_kind = None;
            }

            let memory_plan_kind = GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op);
            if !memory_plan_kind.is_runtime_safe_active_tail_direct_safe_run_candidate() {
                next_direct_safe_memory_plan_break_op_offset = block_op_offset;
                continue;
            }

            let contiguous_run_op_count = next_direct_safe_memory_plan_break_op_offset.saturating_sub(block_op_offset);
            direct_safe_memory_plan_run_op_counts[block_op_offset] = u16::try_from(contiguous_run_op_count).unwrap_or(u16::MAX);
        }

        Self {
            instruction_fetch_timing_plans: block_ops
                .iter()
                .map(|block_op| {
                    GbaMachineArm7tdmiInstructionFetchTimingPlan::new(
                        GbaMachineArm7tdmiAccessRegion::from_address(block_op.instruction_address),
                        execution_mode,
                    )
                })
                .collect(),
            register_only_internal_wait_kinds: block_ops
                .iter()
                .copied()
                .map(GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op)
                .collect(),
            arm_register_only_effects: block_ops
                .iter()
                .copied()
                .map(GbaMachineArm7tdmiArmRegisterOnlyEffect::from_block_op)
                .collect(),
            thumb_register_only_effects: block_ops
                .iter()
                .copied()
                .map(GbaMachineArm7tdmiThumbRegisterOnlyEffect::from_block_op)
                .collect(),
            memory_plan_kinds: block_ops
                .iter()
                .copied()
                .map(GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op)
                .collect(),
            runtime_safe_active_tail_op_counts: runtime_safe_active_tail_op_counts.into_boxed_slice(),
            register_only_run_op_counts: register_only_run_op_counts.into_boxed_slice(),
            direct_safe_memory_plan_run_op_counts: direct_safe_memory_plan_run_op_counts.into_boxed_slice(),
            graph_runtime_safe_run_op_counts: vec![0u16; block_ops.len()].into_boxed_slice(),
            graph_memory_tail_direct_safe_run_op_counts: vec![0u16; block_ops.len()].into_boxed_slice(),
        }
    }

    fn with_graph_runtime_safe_run_op_count(
        &self,
        block_op_index: usize,
        max_effect_op_count: u16,
    ) -> Option<Self> {
        let mut prepared_metadata = self.clone();
        mark_graph_runtime_safe_run_op_counts(
            &mut prepared_metadata.graph_runtime_safe_run_op_counts,
            &prepared_metadata.runtime_safe_active_tail_op_counts,
            block_op_index,
            max_effect_op_count,
        )?;
        Some(prepared_metadata)
    }

    fn with_graph_memory_tail_direct_safe_run_op_count(
        &self,
        block_op_index: usize,
        direct_safe_memory_plan_run_op_count: u16,
    ) -> Option<Self> {
        let mut prepared_metadata = self.clone();
        mark_graph_memory_tail_direct_safe_run_op_counts(
            &mut prepared_metadata.graph_memory_tail_direct_safe_run_op_counts,
            block_op_index,
            direct_safe_memory_plan_run_op_count,
        )?;
        Some(prepared_metadata)
    }
}

#[derive(Clone, Debug)]
struct Arm7tdmiSharedRomBlockMetadata {
    start_address: u32,
    execution_mode: ArmExecutionMode,
    exit_kind: Arm7tdmiBlockExitKind,
    prefix_metadata: DecodedBlockPrefixMetadata,
    ops: Box<[DecodedBlockOp]>,
    prepared_metadata: Arm7tdmiSharedRomBlockPreparedMetadata,
}

impl Arm7tdmiSharedRomBlockMetadata {
    fn new(
        start_address: u32,
        execution_mode: ArmExecutionMode,
        exit_kind: Arm7tdmiBlockExitKind,
        ops: Vec<DecodedBlockOp>,
    ) -> Result<Self, DolrusError> {
        let prefix_metadata = DecodedBlockPrefixMetadata::from_ops(&ops)?;
        let prepared_metadata = Arm7tdmiSharedRomBlockPreparedMetadata::from_ops(&ops, execution_mode, prefix_metadata);
        Ok(Self {
            start_address,
            execution_mode,
            exit_kind,
            prefix_metadata,
            ops: ops.into_boxed_slice(),
            prepared_metadata,
        })
    }

    fn with_graph_memory_tail_direct_safe_run_op_count(
        &self,
        block_op_index: usize,
        direct_safe_memory_plan_run_op_count: u16,
    ) -> Option<Self> {
        let mut metadata = self.clone();
        metadata.prepared_metadata = self
            .prepared_metadata
            .with_graph_memory_tail_direct_safe_run_op_count(block_op_index, direct_safe_memory_plan_run_op_count)?;
        Some(metadata)
    }

    fn with_graph_runtime_safe_run_op_count(
        &self,
        block_op_index: usize,
        max_effect_op_count: u16,
    ) -> Option<Self> {
        let mut metadata = self.clone();
        metadata.prepared_metadata = self
            .prepared_metadata
            .with_graph_runtime_safe_run_op_count(block_op_index, max_effect_op_count)?;
        Some(metadata)
    }
}

#[derive(Clone, Debug)]
enum Arm7tdmiSharedRomBlockEntry {
    Positive(Arc<Arm7tdmiSharedRomBlockMetadata>),
    Negative,
}

#[derive(Debug)]
struct Arm7tdmiSharedRomBlockLane {
    entries_by_start_address: RwLock<HashMap<u32, Arm7tdmiSharedRomBlockEntry>>,
}

enum Arm7tdmiSharedRomBlockAccess {
    Hit(Arc<Arm7tdmiSharedRomBlockMetadata>),
    NegativeHit,
    Published(Option<Arc<Arm7tdmiSharedRomBlockMetadata>>),
    Replaced(Arc<Arm7tdmiSharedRomBlockMetadata>),
}

impl Arm7tdmiSharedRomBlockLane {
    fn new() -> Self {
        Self {
            entries_by_start_address: RwLock::new(HashMap::new()),
        }
    }

    fn get_or_build_block(
        &self,
        start_address: u32,
        requested_max_op_count: usize,
        build_block: impl FnOnce() -> Result<Option<Arm7tdmiSharedRomBlockMetadata>, DolrusError>,
    ) -> Result<Arm7tdmiSharedRomBlockAccess, DolrusError> {
        let entries_by_start_address = match self.entries_by_start_address.read() {
            Ok(guard) => guard,
            Err(poisoned_guard) => poisoned_guard.into_inner(),
        };
        if let Some(entry) = entries_by_start_address.get(&start_address).cloned() {
            let existing_access = match entry {
                Arm7tdmiSharedRomBlockEntry::Positive(metadata) if shared_rom_block_metadata_satisfies_compile_request(&metadata, requested_max_op_count) => {
                    Some(Arm7tdmiSharedRomBlockAccess::Hit(metadata))
                }
                Arm7tdmiSharedRomBlockEntry::Positive(_) => None,
                Arm7tdmiSharedRomBlockEntry::Negative => Some(Arm7tdmiSharedRomBlockAccess::NegativeHit),
            };
            if let Some(existing_access) = existing_access {
                return Ok(existing_access);
            }
        }
        drop(entries_by_start_address);

        let mut entries_by_start_address = match self.entries_by_start_address.write() {
            Ok(guard) => guard,
            Err(poisoned_guard) => poisoned_guard.into_inner(),
        };
        if let Some(entry) = entries_by_start_address.get(&start_address).cloned() {
            match entry {
                Arm7tdmiSharedRomBlockEntry::Positive(metadata) if shared_rom_block_metadata_satisfies_compile_request(&metadata, requested_max_op_count) => {
                    return Ok(Arm7tdmiSharedRomBlockAccess::Hit(metadata));
                }
                Arm7tdmiSharedRomBlockEntry::Negative => return Ok(Arm7tdmiSharedRomBlockAccess::NegativeHit),
                Arm7tdmiSharedRomBlockEntry::Positive(_) => {}
            }
        }

        let metadata = build_block()?.map(Arc::new);
        let Some(metadata) = metadata else {
            entries_by_start_address.insert(start_address, Arm7tdmiSharedRomBlockEntry::Negative);
            return Ok(Arm7tdmiSharedRomBlockAccess::Published(None));
        };
        let replaced_existing = entries_by_start_address
            .insert(start_address, Arm7tdmiSharedRomBlockEntry::Positive(Arc::clone(&metadata)))
            .is_some();
        if replaced_existing {
            Ok(Arm7tdmiSharedRomBlockAccess::Replaced(metadata))
        } else {
            Ok(Arm7tdmiSharedRomBlockAccess::Published(Some(metadata)))
        }
    }

    fn mark_graph_memory_tail_direct_safe_run_op_count(
        &self,
        start_address: u32,
        direct_safe_memory_plan_run_op_count: u16,
    ) -> Option<u16> {
        let mut entries_by_start_address = match self.entries_by_start_address.write() {
            Ok(guard) => guard,
            Err(poisoned_guard) => poisoned_guard.into_inner(),
        };
        let metadata = match entries_by_start_address.get(&start_address)? {
            Arm7tdmiSharedRomBlockEntry::Positive(metadata) => metadata,
            Arm7tdmiSharedRomBlockEntry::Negative => return None,
        };
        let updated_metadata = metadata.with_graph_memory_tail_direct_safe_run_op_count(0, direct_safe_memory_plan_run_op_count)?;
        entries_by_start_address.insert(start_address, Arm7tdmiSharedRomBlockEntry::Positive(Arc::new(updated_metadata)));
        Some(direct_safe_memory_plan_run_op_count)
    }

    fn mark_graph_runtime_safe_run_op_count(
        &self,
        start_address: u32,
        max_effect_op_count: u16,
    ) -> Option<u16> {
        let mut entries_by_start_address = match self.entries_by_start_address.write() {
            Ok(guard) => guard,
            Err(poisoned_guard) => poisoned_guard.into_inner(),
        };
        let metadata = match entries_by_start_address.get(&start_address)? {
            Arm7tdmiSharedRomBlockEntry::Positive(metadata) => metadata,
            Arm7tdmiSharedRomBlockEntry::Negative => return None,
        };
        let updated_metadata = metadata.with_graph_runtime_safe_run_op_count(0, max_effect_op_count)?;
        entries_by_start_address.insert(start_address, Arm7tdmiSharedRomBlockEntry::Positive(Arc::new(updated_metadata)));
        Some(max_effect_op_count)
    }

    #[cfg(test)]
    fn cached_entry_count(&self) -> usize {
        match self.entries_by_start_address.read() {
            Ok(guard) => guard.len(),
            Err(poisoned_guard) => poisoned_guard.into_inner().len(),
        }
    }
}

fn shared_rom_block_metadata_satisfies_compile_request(
    metadata: &Arm7tdmiSharedRomBlockMetadata,
    requested_max_op_count: usize,
) -> bool {
    metadata.ops.len() >= requested_max_op_count || metadata.exit_kind != Arm7tdmiBlockExitKind::MaxOpCount
}

#[derive(Debug)]
pub struct GbaMachineArm7tdmiSharedRomBlockCache {
    thumb_rom: Arm7tdmiSharedRomBlockLane,
    arm_rom: Arm7tdmiSharedRomBlockLane,
}

impl GbaMachineArm7tdmiSharedRomBlockCache {
    pub fn new() -> Self {
        Self {
            thumb_rom: Arm7tdmiSharedRomBlockLane::new(),
            arm_rom: Arm7tdmiSharedRomBlockLane::new(),
        }
    }
}

impl Default for GbaMachineArm7tdmiSharedRomBlockCache {
    fn default() -> Self {
        Self::new()
    }
}

impl DecodedBlockOp {
    fn from_decoded_instruction(
        instruction_address: u32,
        decoded_instruction: CachedDecodedInstruction,
    ) -> Self {
        Self {
            flags: decoded_instruction.flags,
            handler_kind: decoded_instruction.handler_kind,
            instruction_address,
            memory_kind: decoded_instruction.memory_kind,
            arm_block_data_transfer_opcode: decoded_instruction.arm_block_data_transfer_opcode,
            raw_opcode_bits: decoded_instruction.raw_opcode_bits,
            thumb_block_data_transfer_opcode: decoded_instruction.thumb_block_data_transfer_opcode,
            timing_kind: decoded_instruction.timing_kind,
        }
    }

    fn decoded_instruction(self) -> CachedDecodedInstruction {
        CachedDecodedInstruction {
            raw_opcode_bits: self.raw_opcode_bits,
            handler_kind: self.handler_kind,
            flags: self.flags,
            timing_kind: self.timing_kind,
            memory_kind: self.memory_kind,
            arm_block_data_transfer_opcode: self.arm_block_data_transfer_opcode,
            thumb_block_data_transfer_opcode: self.thumb_block_data_transfer_opcode,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiRegisterOnlyInternalWaitKind {
    #[default]
    None,
    ArmRegisterShift,
    ArmMultiply,
    ThumbRegisterShift,
    ThumbMultiply,
}

impl GbaMachineArm7tdmiRegisterOnlyInternalWaitKind {
    const fn from_block_op(block_op: DecodedBlockOp) -> Self {
        match block_op.handler_kind {
            DecodedHandlerKind::ArmDataProcessingRegister if arm_opcode_has_register_shift_wait_shape(block_op.raw_opcode_bits) => Self::ArmRegisterShift,
            DecodedHandlerKind::ArmMultiply => Self::ArmMultiply,
            DecodedHandlerKind::ThumbRegisterOperation if thumb_opcode_has_register_shift_wait_shape(block_op.raw_opcode_bits as u16) => {
                Self::ThumbRegisterShift
            }
            DecodedHandlerKind::ThumbRegisterOperation if thumb_opcode_has_multiply_wait_shape(block_op.raw_opcode_bits as u16) => Self::ThumbMultiply,
            _ => Self::None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiBlockMemoryPlanKind {
    #[default]
    None,
    ArmSingleLoadImmediate,
    ArmSingleLoadRegisterOffset,
    ArmSingleStoreImmediate,
    ArmSingleStoreRegisterOffset,
    ArmHalfwordSignedLoadImmediate,
    ArmHalfwordSignedLoadRegisterOffset,
    ArmHalfwordStoreImmediate,
    ArmHalfwordStoreRegisterOffset,
    ThumbLiteralLoad,
    ThumbLoadImmediateOffset,
    ThumbLoadRegisterOffset,
    ThumbStoreImmediateOffset,
    ThumbStoreRegisterOffset,
    ArmBlockDataTransfer,
    ThumbBlockDataTransfer,
}

impl GbaMachineArm7tdmiBlockMemoryPlanKind {
    fn from_block_op(block_op: DecodedBlockOp) -> Self {
        match block_op.handler_kind {
            DecodedHandlerKind::ArmSingleDataTransfer => arm_single_data_transfer_memory_plan_kind(block_op.raw_opcode_bits),
            DecodedHandlerKind::ArmHalfwordSignedDataTransfer => arm_halfword_signed_data_transfer_memory_plan_kind(block_op.raw_opcode_bits),
            DecodedHandlerKind::ThumbLoadStore => thumb_load_store_memory_plan_kind(block_op.raw_opcode_bits as u16),
            DecodedHandlerKind::ArmBlockDataTransfer => Self::ArmBlockDataTransfer,
            DecodedHandlerKind::ThumbBlockDataTransfer => Self::ThumbBlockDataTransfer,
            _ => Self::None,
        }
    }

    pub(super) fn from_cached_decoded_instruction(cached_decoded_instruction: CachedDecodedInstruction) -> Self {
        match cached_decoded_instruction.handler_kind {
            DecodedHandlerKind::ArmSingleDataTransfer => arm_single_data_transfer_memory_plan_kind(cached_decoded_instruction.raw_opcode_bits),
            DecodedHandlerKind::ArmHalfwordSignedDataTransfer => arm_halfword_signed_data_transfer_memory_plan_kind(cached_decoded_instruction.raw_opcode_bits),
            DecodedHandlerKind::ThumbLoadStore => thumb_load_store_memory_plan_kind(cached_decoded_instruction.raw_opcode_bits as u16),
            DecodedHandlerKind::ArmBlockDataTransfer => Self::ArmBlockDataTransfer,
            DecodedHandlerKind::ThumbBlockDataTransfer => Self::ThumbBlockDataTransfer,
            _ => Self::None,
        }
    }

    const fn is_runtime_safe_active_tail_direct_safe_run_candidate(self) -> bool {
        matches!(
            self,
            Self::ArmSingleLoadImmediate
                | Self::ArmSingleLoadRegisterOffset
                | Self::ArmSingleStoreImmediate
                | Self::ArmSingleStoreRegisterOffset
                | Self::ArmHalfwordSignedLoadImmediate
                | Self::ArmHalfwordSignedLoadRegisterOffset
                | Self::ArmHalfwordStoreImmediate
                | Self::ArmHalfwordStoreRegisterOffset
                | Self::ArmBlockDataTransfer
                | Self::ThumbLiteralLoad
                | Self::ThumbLoadImmediateOffset
                | Self::ThumbLoadRegisterOffset
                | Self::ThumbStoreImmediateOffset
                | Self::ThumbStoreRegisterOffset
                | Self::ThumbBlockDataTransfer
        )
    }
}

#[derive(Debug, Default)]
struct DecodedBlockOpSlab {
    instruction_addresses: Vec<u32>,
    raw_opcode_bits: Vec<u32>,
    handler_kinds: Vec<DecodedHandlerKind>,
    register_only_internal_wait_kinds: Vec<GbaMachineArm7tdmiRegisterOnlyInternalWaitKind>,
    arm_register_only_effects: Vec<Option<GbaMachineArm7tdmiArmRegisterOnlyEffect>>,
    thumb_register_only_effects: Vec<Option<GbaMachineArm7tdmiThumbRegisterOnlyEffect>>,
    memory_plan_kinds: Vec<GbaMachineArm7tdmiBlockMemoryPlanKind>,
    instruction_fetch_timing_plans: Vec<GbaMachineArm7tdmiInstructionFetchTimingPlan>,
    flags: Vec<DecodedInstructionFlags>,
    timing_kinds: Vec<DecodedTimingKind>,
    memory_kinds: Vec<DecodedMemoryKind>,
    arm_block_data_transfer_opcodes: Vec<DecodedArmBlockDataTransferOpcode>,
    thumb_block_data_transfer_opcodes: Vec<DecodedThumbBlockDataTransferOpcode>,
    runtime_safe_active_tail_op_counts: Vec<u16>,
    register_only_run_op_counts: Vec<u16>,
    direct_safe_memory_plan_run_op_counts: Vec<u16>,
    graph_runtime_safe_run_op_counts: Vec<u16>,
    graph_memory_tail_direct_safe_run_op_counts: Vec<u16>,
}

impl DecodedBlockOpSlab {
    fn len(&self) -> usize {
        self.instruction_addresses.len()
    }

    fn reserve_min_capacity(
        &mut self,
        min_capacity: usize,
    ) {
        reserve_vec_min_capacity(&mut self.instruction_addresses, min_capacity);
        reserve_vec_min_capacity(&mut self.raw_opcode_bits, min_capacity);
        reserve_vec_min_capacity(&mut self.handler_kinds, min_capacity);
        reserve_vec_min_capacity(&mut self.register_only_internal_wait_kinds, min_capacity);
        reserve_vec_min_capacity(&mut self.arm_register_only_effects, min_capacity);
        reserve_vec_min_capacity(&mut self.thumb_register_only_effects, min_capacity);
        reserve_vec_min_capacity(&mut self.memory_plan_kinds, min_capacity);
        reserve_vec_min_capacity(&mut self.instruction_fetch_timing_plans, min_capacity);
        reserve_vec_min_capacity(&mut self.flags, min_capacity);
        reserve_vec_min_capacity(&mut self.timing_kinds, min_capacity);
        reserve_vec_min_capacity(&mut self.memory_kinds, min_capacity);
        reserve_vec_min_capacity(&mut self.arm_block_data_transfer_opcodes, min_capacity);
        reserve_vec_min_capacity(&mut self.thumb_block_data_transfer_opcodes, min_capacity);
        reserve_vec_min_capacity(&mut self.runtime_safe_active_tail_op_counts, min_capacity);
        reserve_vec_min_capacity(&mut self.register_only_run_op_counts, min_capacity);
        reserve_vec_min_capacity(&mut self.direct_safe_memory_plan_run_op_counts, min_capacity);
        reserve_vec_min_capacity(&mut self.graph_runtime_safe_run_op_counts, min_capacity);
        reserve_vec_min_capacity(&mut self.graph_memory_tail_direct_safe_run_op_counts, min_capacity);
    }

    fn push(
        &mut self,
        block_op: DecodedBlockOp,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        register_only_internal_wait_kind: GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
        arm_register_only_effect: Option<GbaMachineArm7tdmiArmRegisterOnlyEffect>,
        thumb_register_only_effect: Option<GbaMachineArm7tdmiThumbRegisterOnlyEffect>,
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        runtime_safe_active_tail_op_count: u16,
        register_only_run_op_count: u16,
        direct_safe_memory_plan_run_op_count: u16,
        graph_runtime_safe_run_op_count: u16,
        graph_memory_tail_direct_safe_run_op_count: u16,
    ) {
        self.instruction_addresses.push(block_op.instruction_address);
        self.raw_opcode_bits.push(block_op.raw_opcode_bits);
        self.handler_kinds.push(block_op.handler_kind);
        self.register_only_internal_wait_kinds
            .push(register_only_internal_wait_kind);
        self.arm_register_only_effects.push(arm_register_only_effect);
        self.thumb_register_only_effects
            .push(thumb_register_only_effect);
        self.memory_plan_kinds.push(memory_plan_kind);
        self.instruction_fetch_timing_plans
            .push(instruction_fetch_timing_plan);
        self.flags.push(block_op.flags);
        self.timing_kinds.push(block_op.timing_kind);
        self.memory_kinds.push(block_op.memory_kind);
        self.arm_block_data_transfer_opcodes
            .push(block_op.arm_block_data_transfer_opcode);
        self.thumb_block_data_transfer_opcodes
            .push(block_op.thumb_block_data_transfer_opcode);
        self.runtime_safe_active_tail_op_counts
            .push(runtime_safe_active_tail_op_count);
        self.register_only_run_op_counts
            .push(register_only_run_op_count);
        self.direct_safe_memory_plan_run_op_counts
            .push(direct_safe_memory_plan_run_op_count);
        self.graph_runtime_safe_run_op_counts
            .push(graph_runtime_safe_run_op_count);
        self.graph_memory_tail_direct_safe_run_op_counts
            .push(graph_memory_tail_direct_safe_run_op_count);
    }

    fn extend_from_slice(
        &mut self,
        block_ops: &[DecodedBlockOp],
        execution_mode: ArmExecutionMode,
        _prefix_metadata: DecodedBlockPrefixMetadata,
    ) {
        let next_len = self.len().saturating_add(block_ops.len());
        self.reserve_min_capacity(next_len);
        let runtime_safe_active_tail_op_counts = runtime_safe_active_tail_op_counts(block_ops);
        let mut register_only_run_op_counts = vec![0u16; block_ops.len()];
        let mut direct_safe_memory_plan_run_op_counts = vec![0u16; block_ops.len()];
        let mut next_register_only_break_op_offset = block_ops.len();
        let mut next_register_only_handler_kind = None;
        let mut next_direct_safe_memory_plan_break_op_offset = block_ops.len();
        for block_op_offset in (0..block_ops.len()).rev() {
            let block_op = block_ops[block_op_offset];
            if block_op_is_register_only_run_candidate_for_execution_mode(block_op, execution_mode) {
                if next_register_only_handler_kind != Some(block_op.handler_kind) {
                    next_register_only_break_op_offset = block_op_offset.saturating_add(1);
                    next_register_only_handler_kind = Some(block_op.handler_kind);
                }

                register_only_run_op_counts[block_op_offset] =
                    u16::try_from(next_register_only_break_op_offset.saturating_sub(block_op_offset)).unwrap_or(u16::MAX);
            } else {
                next_register_only_break_op_offset = block_op_offset;
                next_register_only_handler_kind = None;
            }

            let memory_plan_kind = GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op);
            if !memory_plan_kind.is_runtime_safe_active_tail_direct_safe_run_candidate() {
                next_direct_safe_memory_plan_break_op_offset = block_op_offset;
                continue;
            }

            let contiguous_run_op_count = next_direct_safe_memory_plan_break_op_offset.saturating_sub(block_op_offset);
            direct_safe_memory_plan_run_op_counts[block_op_offset] = u16::try_from(contiguous_run_op_count).unwrap_or(u16::MAX);
        }

        for (block_op_offset, &block_op) in block_ops.iter().enumerate() {
            let instruction_fetch_timing_plan =
                GbaMachineArm7tdmiInstructionFetchTimingPlan::new(GbaMachineArm7tdmiAccessRegion::from_address(block_op.instruction_address), execution_mode);
            let register_only_internal_wait_kind = GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op(block_op);
            let arm_register_only_effect = GbaMachineArm7tdmiArmRegisterOnlyEffect::from_block_op(block_op);
            let thumb_register_only_effect = GbaMachineArm7tdmiThumbRegisterOnlyEffect::from_block_op(block_op);
            let memory_plan_kind = GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op);
            self.push(
                block_op,
                instruction_fetch_timing_plan,
                register_only_internal_wait_kind,
                arm_register_only_effect,
                thumb_register_only_effect,
                memory_plan_kind,
                runtime_safe_active_tail_op_counts[block_op_offset],
                register_only_run_op_counts[block_op_offset],
                direct_safe_memory_plan_run_op_counts[block_op_offset],
                0,
                0,
            );
        }
    }

    fn extend_from_prepared_slice(
        &mut self,
        block_ops: &[DecodedBlockOp],
        prepared_metadata: &Arm7tdmiSharedRomBlockPreparedMetadata,
    ) {
        let next_len = self.len().saturating_add(block_ops.len());
        self.reserve_min_capacity(next_len);
        for (block_op_offset, &block_op) in block_ops.iter().enumerate() {
            self.push(
                block_op,
                prepared_metadata.instruction_fetch_timing_plans[block_op_offset],
                prepared_metadata.register_only_internal_wait_kinds[block_op_offset],
                prepared_metadata.arm_register_only_effects[block_op_offset],
                prepared_metadata.thumb_register_only_effects[block_op_offset],
                prepared_metadata.memory_plan_kinds[block_op_offset],
                prepared_metadata.runtime_safe_active_tail_op_counts[block_op_offset],
                prepared_metadata.register_only_run_op_counts[block_op_offset],
                prepared_metadata.direct_safe_memory_plan_run_op_counts[block_op_offset],
                prepared_metadata.graph_runtime_safe_run_op_counts[block_op_offset],
                prepared_metadata.graph_memory_tail_direct_safe_run_op_counts[block_op_offset],
            );
        }
    }

    fn block_op(
        &self,
        index: usize,
    ) -> Option<DecodedBlockOp> {
        Some(DecodedBlockOp {
            instruction_address: *self.instruction_addresses.get(index)?,
            raw_opcode_bits: *self.raw_opcode_bits.get(index)?,
            handler_kind: *self.handler_kinds.get(index)?,
            flags: *self.flags.get(index)?,
            timing_kind: *self.timing_kinds.get(index)?,
            memory_kind: *self.memory_kinds.get(index)?,
            arm_block_data_transfer_opcode: *self.arm_block_data_transfer_opcodes.get(index)?,
            thumb_block_data_transfer_opcode: *self.thumb_block_data_transfer_opcodes.get(index)?,
        })
    }

    fn decoded_instruction(
        &self,
        index: usize,
    ) -> Option<CachedDecodedInstruction> {
        Some(CachedDecodedInstruction {
            raw_opcode_bits: *self.raw_opcode_bits.get(index)?,
            handler_kind: *self.handler_kinds.get(index)?,
            flags: *self.flags.get(index)?,
            timing_kind: *self.timing_kinds.get(index)?,
            memory_kind: *self.memory_kinds.get(index)?,
            arm_block_data_transfer_opcode: *self.arm_block_data_transfer_opcodes.get(index)?,
            thumb_block_data_transfer_opcode: *self.thumb_block_data_transfer_opcodes.get(index)?,
        })
    }

    fn instruction_address(
        &self,
        block_op_index: usize,
    ) -> Option<u32> {
        self.instruction_addresses.get(block_op_index).copied()
    }

    fn direct_safe_memory_plan_run_op_count(
        &self,
        block_op_index: usize,
    ) -> Option<u16> {
        self.direct_safe_memory_plan_run_op_counts
            .get(block_op_index)
            .copied()
    }

    fn runtime_safe_active_tail_op_count(
        &self,
        block_op_index: usize,
    ) -> Option<u16> {
        self.runtime_safe_active_tail_op_counts
            .get(block_op_index)
            .copied()
    }

    fn graph_memory_tail_direct_safe_run_op_count(
        &self,
        block_op_index: usize,
    ) -> Option<u16> {
        self.graph_memory_tail_direct_safe_run_op_counts
            .get(block_op_index)
            .copied()
    }

    fn graph_runtime_safe_run_op_count(
        &self,
        block_op_index: usize,
    ) -> Option<u16> {
        self.graph_runtime_safe_run_op_counts
            .get(block_op_index)
            .copied()
    }

    fn mark_graph_runtime_safe_run_op_count(
        &mut self,
        block_op_index: usize,
        runtime_safe_op_count: u16,
    ) -> Option<u16> {
        let graph_runtime_safe_run_op_count = self.graph_runtime_safe_run_op_counts.get_mut(block_op_index)?;
        *graph_runtime_safe_run_op_count = (*graph_runtime_safe_run_op_count).max(runtime_safe_op_count);
        Some(*graph_runtime_safe_run_op_count)
    }

    fn mark_graph_memory_tail_direct_safe_run_op_count(
        &mut self,
        block_op_index: usize,
        direct_safe_memory_plan_run_op_count: u16,
    ) -> Option<u16> {
        mark_graph_memory_tail_direct_safe_run_op_counts(
            &mut self.graph_memory_tail_direct_safe_run_op_counts,
            block_op_index,
            direct_safe_memory_plan_run_op_count,
        )
    }

    fn register_only_run_op(
        &self,
        index: usize,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailRunOp> {
        Some(GbaMachineArm7tdmiActiveBlockTailRunOp::from_slab_parts(
            *self.raw_opcode_bits.get(index)?,
            *self.register_only_internal_wait_kinds.get(index)?,
            *self.arm_register_only_effects.get(index)?,
            *self.thumb_register_only_effects.get(index)?,
            *self.instruction_fetch_timing_plans.get(index)?,
            *self.instruction_addresses.get(index)?,
        ))
    }

    fn active_block_tail_cursor(
        &self,
        active_block_cursor: GbaMachineArm7tdmiActiveBlockCursor,
        block_op_index: usize,
        next_op_offset: u16,
        header: &DecodedBlockHeader,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        let continuation = self.active_block_tail_cursor_continuation(block_op_index, header)?;
        let next_tail_cursor_after_one_op = if next_op_offset.checked_add(1)? < header.op_count {
            Some(self.active_block_tail_cursor_continuation(block_op_index.checked_add(1)?, header)?)
        } else {
            None
        };
        let next_tail_cursor_after_two_ops = if next_op_offset.checked_add(2)? < header.op_count {
            Some(self.active_block_tail_cursor_continuation(block_op_index.checked_add(2)?, header)?)
        } else {
            None
        };
        Some(continuation.into_cursor_with_next(
            GbaMachineArm7tdmiActiveBlockCursor {
                header_handle: active_block_cursor.header_handle,
                next_op_offset,
            },
            next_tail_cursor_after_one_op,
            next_tail_cursor_after_two_ops,
        ))
    }

    fn active_block_tail_cursor_continuation(
        &self,
        block_op_index: usize,
        header: &DecodedBlockHeader,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailCursorContinuation> {
        let remaining_register_only_run_op_count = *self.register_only_run_op_counts.get(block_op_index)?;
        let second_register_only_run_op = if remaining_register_only_run_op_count > 1 {
            Some(self.register_only_run_op(block_op_index.checked_add(1)?)?)
        } else {
            None
        };
        Some(GbaMachineArm7tdmiActiveBlockTailCursorContinuation {
            block_op_index,
            decoded_instruction: self.decoded_instruction(block_op_index)?,
            instruction_fetch_timing_plan: *self.instruction_fetch_timing_plans.get(block_op_index)?,
            execution_mode: header.execution_mode,
            instruction_address: *self.instruction_addresses.get(block_op_index)?,
            memory_plan_kind: *self.memory_plan_kinds.get(block_op_index)?,
            register_only_internal_wait_kind: *self.register_only_internal_wait_kinds.get(block_op_index)?,
            arm_register_only_effect: *self.arm_register_only_effects.get(block_op_index)?,
            thumb_register_only_effect: *self.thumb_register_only_effects.get(block_op_index)?,
            second_register_only_run_op,
            remaining_runtime_safe_op_count: *self.runtime_safe_active_tail_op_counts.get(block_op_index)?,
            remaining_register_only_run_op_count,
            remaining_direct_safe_memory_plan_run_op_count: *self.direct_safe_memory_plan_run_op_counts.get(block_op_index)?,
            graph_runtime_safe_run_op_count: *self.graph_runtime_safe_run_op_counts.get(block_op_index)?,
            graph_memory_tail_direct_safe_run_op_count: *self
                .graph_memory_tail_direct_safe_run_op_counts
                .get(block_op_index)?,
        })
    }

    #[cfg(test)]
    fn capacity(&self) -> usize {
        self.instruction_addresses.capacity()
    }
}

fn mark_graph_memory_tail_direct_safe_run_op_counts(
    graph_memory_tail_direct_safe_run_op_counts: &mut [u16],
    block_op_index: usize,
    direct_safe_memory_plan_run_op_count: u16,
) -> Option<u16> {
    graph_memory_tail_direct_safe_run_op_counts.get(block_op_index)?;
    let run_op_count = usize::from(direct_safe_memory_plan_run_op_count);
    let run_end_index = block_op_index.checked_add(run_op_count)?;
    if run_end_index > graph_memory_tail_direct_safe_run_op_counts.len() {
        return None;
    }

    for (op_offset, graph_memory_tail_direct_safe_run_op_count) in graph_memory_tail_direct_safe_run_op_counts[block_op_index..run_end_index]
        .iter_mut()
        .enumerate()
    {
        *graph_memory_tail_direct_safe_run_op_count = direct_safe_memory_plan_run_op_count.saturating_sub(u16::try_from(op_offset).ok()?);
    }

    Some(direct_safe_memory_plan_run_op_count)
}

fn mark_graph_runtime_safe_run_op_counts(
    graph_runtime_safe_run_op_counts: &mut [u16],
    runtime_safe_active_tail_op_counts: &[u16],
    block_op_index: usize,
    max_effect_op_count: u16,
) -> Option<u16> {
    if max_effect_op_count == 0 {
        return None;
    }
    graph_runtime_safe_run_op_counts.get(block_op_index)?;
    runtime_safe_active_tail_op_counts.get(block_op_index)?;
    let graph_effect_op_count = usize::from(max_effect_op_count).min(
        graph_runtime_safe_run_op_counts
            .len()
            .checked_sub(block_op_index)?,
    );
    let run_end_index = block_op_index.checked_add(graph_effect_op_count)?;
    for op_index in block_op_index..run_end_index {
        let runtime_safe_op_count = *runtime_safe_active_tail_op_counts.get(op_index)?;
        if runtime_safe_op_count == 0 {
            continue;
        }
        let remaining_graph_effect_op_count = u16::try_from(run_end_index.checked_sub(op_index)?).ok()?;
        let graph_runtime_safe_run_op_count = graph_runtime_safe_run_op_counts.get_mut(op_index)?;
        *graph_runtime_safe_run_op_count = (*graph_runtime_safe_run_op_count).max(runtime_safe_op_count.min(remaining_graph_effect_op_count));
    }

    Some(max_effect_op_count)
}

fn runtime_safe_active_tail_op_counts(block_ops: &[DecodedBlockOp]) -> Vec<u16> {
    let mut runtime_safe_active_tail_op_counts = vec![0u16; block_ops.len()];
    for block_op_offset in 0..block_ops.len() {
        runtime_safe_active_tail_op_counts[block_op_offset] = runtime_safe_active_tail_op_count(block_ops, block_op_offset);
    }
    runtime_safe_active_tail_op_counts
}

fn runtime_safe_active_tail_op_count(
    block_ops: &[DecodedBlockOp],
    block_op_offset: usize,
) -> u16 {
    let mut safe_op_count = 0u16;
    let mut candidate_op_offset = block_op_offset;
    while let Some(candidate_block_op) = block_ops.get(candidate_op_offset).copied() {
        if !block_op_can_continue_runtime_safe_active_tail(candidate_block_op) {
            break;
        }

        safe_op_count = safe_op_count.saturating_add(1);
        candidate_op_offset = candidate_op_offset.saturating_add(1);
    }

    safe_op_count
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveBlockCursor {
    header_handle: ArenaHandle,
    next_op_offset: u16,
}

impl GbaMachineArm7tdmiActiveBlockCursor {
    pub(super) const fn is_active(self) -> bool {
        !self.header_handle.is_dummy()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveBlockTailCursor {
    active_block_cursor: GbaMachineArm7tdmiActiveBlockCursor,
    block_op_index: usize,
    decoded_instruction: CachedDecodedInstruction,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    register_only_internal_wait_kind: GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
    arm_register_only_effect: Option<GbaMachineArm7tdmiArmRegisterOnlyEffect>,
    thumb_register_only_effect: Option<GbaMachineArm7tdmiThumbRegisterOnlyEffect>,
    second_register_only_run_op: Option<GbaMachineArm7tdmiActiveBlockTailRunOp>,
    remaining_runtime_safe_op_count: u16,
    remaining_register_only_run_op_count: u16,
    remaining_direct_safe_memory_plan_run_op_count: u16,
    graph_runtime_safe_run_op_count: u16,
    graph_memory_tail_direct_safe_run_op_count: u16,
    next_tail_cursor_after_one_op: Option<GbaMachineArm7tdmiActiveBlockTailCursorContinuation>,
    next_tail_cursor_after_two_ops: Option<GbaMachineArm7tdmiActiveBlockTailCursorContinuation>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiActiveBlockTailCursorContinuation {
    block_op_index: usize,
    decoded_instruction: CachedDecodedInstruction,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    register_only_internal_wait_kind: GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
    arm_register_only_effect: Option<GbaMachineArm7tdmiArmRegisterOnlyEffect>,
    thumb_register_only_effect: Option<GbaMachineArm7tdmiThumbRegisterOnlyEffect>,
    second_register_only_run_op: Option<GbaMachineArm7tdmiActiveBlockTailRunOp>,
    remaining_runtime_safe_op_count: u16,
    remaining_register_only_run_op_count: u16,
    remaining_direct_safe_memory_plan_run_op_count: u16,
    graph_runtime_safe_run_op_count: u16,
    graph_memory_tail_direct_safe_run_op_count: u16,
}

impl GbaMachineArm7tdmiActiveBlockTailCursorContinuation {
    const fn into_cursor_with_next(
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
            graph_runtime_safe_run_op_count: self.graph_runtime_safe_run_op_count,
            graph_memory_tail_direct_safe_run_op_count: self.graph_memory_tail_direct_safe_run_op_count,
            next_tail_cursor_after_one_op,
            next_tail_cursor_after_two_ops,
        }
    }
}

impl GbaMachineArm7tdmiActiveBlockTailCursor {
    pub(super) const fn decoded_instruction(self) -> CachedDecodedInstruction {
        self.decoded_instruction
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn memory_plan_kind(self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        self.memory_plan_kind
    }

    const fn register_only_run_op(self) -> GbaMachineArm7tdmiActiveBlockTailRunOp {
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

    pub(super) const fn graph_runtime_safe_run_op_count(self) -> u16 {
        self.graph_runtime_safe_run_op_count
    }

    pub(super) const fn graph_memory_tail_direct_safe_run_op_count(self) -> u16 {
        self.graph_memory_tail_direct_safe_run_op_count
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

    #[cfg(debug_assertions)]
    fn debug_execution_equivalent_to(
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
            && self.graph_runtime_safe_run_op_count == other.graph_runtime_safe_run_op_count
            && self.graph_memory_tail_direct_safe_run_op_count == other.graph_memory_tail_direct_safe_run_op_count
    }

    fn trusted_register_only_run(
        self,
        max_op_count: u16,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailRun> {
        let max_run_op_count = usize::from(max_op_count).min(usize::from(self.remaining_register_only_run_op_count));
        if max_run_op_count == 0 {
            return None;
        }

        Some(GbaMachineArm7tdmiActiveBlockTailRun {
            first_block_op_index: self.block_op_index,
            first_run_op: self.register_only_run_op(),
            second_run_op: if max_run_op_count > 1 {
                Some(self.second_register_only_run_op?)
            } else {
                None
            },
            trusted_next_tail_cursor_after_full_run: false,
            next_tail_cursor_after_full_run: None,
            op_count: max_run_op_count,
            execution_mode: self.execution_mode,
            handler_kind: self.decoded_instruction.handler_kind,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiConsumedActiveBlockTailCursor {
    decoded_instruction: CachedDecodedInstruction,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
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
    const fn from_slab_parts(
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
pub(super) struct GbaMachineArm7tdmiActiveBlockTailRun {
    first_block_op_index: usize,
    first_run_op: GbaMachineArm7tdmiActiveBlockTailRunOp,
    second_run_op: Option<GbaMachineArm7tdmiActiveBlockTailRunOp>,
    trusted_next_tail_cursor_after_full_run: bool,
    next_tail_cursor_after_full_run: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    op_count: usize,
    execution_mode: ArmExecutionMode,
    handler_kind: DecodedHandlerKind,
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

    pub(super) const fn trusted_next_tail_cursor_after_full_run(self) -> Option<Option<GbaMachineArm7tdmiActiveBlockTailCursor>> {
        if self.trusted_next_tail_cursor_after_full_run {
            Some(self.next_tail_cursor_after_full_run)
        } else {
            None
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Arm7tdmiBlockLaneSelector {
    ArmEwram,
    ArmIwram,
    ArmRom,
    ThumbEwram,
    ThumbIwram,
    ThumbRom,
}

impl Default for Arm7tdmiBlockLaneSelector {
    fn default() -> Self {
        Self::ArmRom
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Arm7tdmiBlockExecutionRegionProof {
    lane_selector: Arm7tdmiBlockLaneSelector,
    local_address_range: Arm7tdmiBlockLocalAddressRange,
    generation_stamp: u32,
    flags: Arm7tdmiBlockExecutionRegionFlags,
}

impl Default for Arm7tdmiBlockExecutionRegionProof {
    fn default() -> Self {
        Self {
            lane_selector: Arm7tdmiBlockLaneSelector::default(),
            local_address_range: Arm7tdmiBlockLocalAddressRange::default(),
            generation_stamp: 0,
            flags: Arm7tdmiBlockExecutionRegionFlags::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Arm7tdmiBlockLocalAddressRange {
    start_address: u32,
    byte_count: u32,
}

impl Default for Arm7tdmiBlockLocalAddressRange {
    fn default() -> Self {
        Self {
            start_address: 0,
            byte_count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Arm7tdmiBlockExecutionRegionFlags {
    direct_instruction_fetch: bool,
    side_effect_free_instruction_fetch: bool,
    invalidated_by_work_ram_write: bool,
    waitstate_sensitive: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Arm7tdmiWorkRamCodeGenerationStamp {
    arm_generation: u32,
    thumb_generation: u32,
}

impl Arm7tdmiWorkRamCodeGenerationStamp {
    const fn new(
        arm_generation: u32,
        thumb_generation: u32,
    ) -> Self {
        Self {
            arm_generation,
            thumb_generation,
        }
    }

    #[cfg(test)]
    pub(crate) const fn arm_generation(self) -> u32 {
        self.arm_generation
    }

    #[cfg(test)]
    pub(crate) const fn thumb_generation(self) -> u32 {
        self.thumb_generation
    }
}

impl Arm7tdmiBlockExecutionRegionProof {
    fn new(
        lane_selector: Arm7tdmiBlockLaneSelector,
        local_start_address: u32,
        byte_count: u32,
        generation_stamp: u32,
    ) -> Self {
        Self {
            lane_selector,
            local_address_range: Arm7tdmiBlockLocalAddressRange::new(local_start_address, byte_count),
            generation_stamp,
            flags: Arm7tdmiBlockExecutionRegionFlags::for_lane_selector(lane_selector),
        }
    }

    const fn generation_stamp(self) -> u32 {
        self.generation_stamp
    }

    const fn lane_selector(self) -> Arm7tdmiBlockLaneSelector {
        self.lane_selector
    }

    const fn local_start_address(self) -> u32 {
        self.local_address_range.start_address()
    }

    #[cfg(test)]
    pub(crate) const fn local_address_range(self) -> Arm7tdmiBlockLocalAddressRange {
        self.local_address_range
    }

    #[cfg(test)]
    pub(crate) const fn flags(self) -> Arm7tdmiBlockExecutionRegionFlags {
        self.flags
    }
}

impl Arm7tdmiBlockLocalAddressRange {
    const fn new(
        start_address: u32,
        byte_count: u32,
    ) -> Self {
        Self { start_address, byte_count }
    }

    pub(super) const fn start_address(self) -> u32 {
        self.start_address
    }

    pub(super) const fn byte_count(self) -> u32 {
        self.byte_count
    }
}

impl Arm7tdmiBlockExecutionRegionFlags {
    const fn for_lane_selector(lane_selector: Arm7tdmiBlockLaneSelector) -> Self {
        Self {
            direct_instruction_fetch: true,
            side_effect_free_instruction_fetch: true,
            invalidated_by_work_ram_write: lane_selector.is_work_ram(),
            waitstate_sensitive: lane_selector.is_rom(),
        }
    }

    #[cfg(test)]
    pub(crate) const fn direct_instruction_fetch(self) -> bool {
        self.direct_instruction_fetch
    }

    #[cfg(test)]
    pub(crate) const fn side_effect_free_instruction_fetch(self) -> bool {
        self.side_effect_free_instruction_fetch
    }

    #[cfg(test)]
    pub(crate) const fn invalidated_by_work_ram_write(self) -> bool {
        self.invalidated_by_work_ram_write
    }

    #[cfg(test)]
    pub(crate) const fn waitstate_sensitive(self) -> bool {
        self.waitstate_sensitive
    }
}

impl Arm7tdmiBlockLaneSelector {
    const fn is_rom(self) -> bool {
        matches!(self, Self::ArmRom | Self::ThumbRom)
    }

    const fn is_work_ram(self) -> bool {
        matches!(self, Self::ArmEwram | Self::ArmIwram | Self::ThumbEwram | Self::ThumbIwram)
    }
}

#[derive(Debug)]
struct Arm7tdmiBlockLookupLane {
    base_address: u32,
    region_byte_len: u32,
    instruction_width_bytes: u8,
    page_size_bytes: u32,
    slots_per_page: u32,
    page_memory_generations: Vec<u32>,
    page_first_slot_indices: Vec<u32>,
    block_handles: Vec<ArenaHandle>,
    valid_tags: Vec<u32>,
}

impl Arm7tdmiBlockLookupLane {
    const UNALLOCATED_PAGE_SLOT_INDEX: u32 = u32::MAX;

    fn new(
        base_address: u32,
        region_byte_len: u32,
        instruction_width_bytes: u8,
    ) -> Self {
        let page_count = region_byte_len.div_ceil(GBA_ARM7TDMI_BLOCK_CACHE_PAGE_SIZE_BYTES) as usize;
        Self {
            base_address,
            region_byte_len,
            instruction_width_bytes,
            page_size_bytes: GBA_ARM7TDMI_BLOCK_CACHE_PAGE_SIZE_BYTES,
            slots_per_page: GBA_ARM7TDMI_BLOCK_CACHE_PAGE_SIZE_BYTES / u32::from(instruction_width_bytes),
            page_memory_generations: vec![1; page_count],
            page_first_slot_indices: vec![Self::UNALLOCATED_PAGE_SLOT_INDEX; page_count],
            block_handles: Vec::new(),
            valid_tags: Vec::new(),
        }
    }

    fn reset(&mut self) {
        self.page_memory_generations.fill(1);
        self.page_first_slot_indices
            .fill(Self::UNALLOCATED_PAGE_SLOT_INDEX);
        self.block_handles.clear();
        self.valid_tags.clear();
    }

    fn reserve_slot_capacity_for_byte_len(
        &mut self,
        byte_len: u32,
    ) {
        let slot_count = self.slot_count_for_byte_len(byte_len);
        reserve_vec_min_capacity(&mut self.block_handles, slot_count);
        reserve_vec_min_capacity(&mut self.valid_tags, slot_count);
    }

    fn invalidate_local_address_range(
        &mut self,
        local_address: u32,
        byte_count: u32,
    ) {
        let Some(address_offset) = self.local_address_offset(local_address) else {
            return;
        };
        let Some(last_byte_offset) = address_offset
            .checked_add(byte_count.saturating_sub(1))
            .map(|end_offset| end_offset.min(self.region_byte_len.saturating_sub(1)))
        else {
            return;
        };

        let first_page_index = (address_offset / self.page_size_bytes) as usize;
        let last_page_index = (last_byte_offset / self.page_size_bytes) as usize;
        for page_index in first_page_index..=last_page_index {
            let next_generation = self.page_memory_generations[page_index].wrapping_add(1);
            self.page_memory_generations[page_index] = if next_generation == 0 { 1 } else { next_generation };
        }
    }

    fn cached_block_slot_state(
        &self,
        local_address: u32,
    ) -> Result<Option<Option<ArenaHandle>>, DolrusError> {
        let Some(address_offset) = self.local_address_offset(local_address) else {
            return Ok(None);
        };
        let page_index = (address_offset / self.page_size_bytes) as usize;
        let first_slot_index = self.page_first_slot_indices[page_index];
        if first_slot_index == Self::UNALLOCATED_PAGE_SLOT_INDEX {
            return Ok(None);
        }

        let slot_index = self.slot_index_for_address_offset(page_index, address_offset)?;
        if self.valid_tags[slot_index] != self.page_memory_generations[page_index] {
            return Ok(None);
        }

        let cached_handle = self.block_handles[slot_index];
        if cached_handle.is_dummy() {
            return Ok(Some(None));
        }

        Ok(Some(Some(cached_handle)))
    }

    fn store_cached_block_handle(
        &mut self,
        local_address: u32,
        cached_handle: Option<ArenaHandle>,
    ) -> Result<(), DolrusError> {
        let Some(address_offset) = self.local_address_offset(local_address) else {
            return Ok(());
        };
        let page_index = (address_offset / self.page_size_bytes) as usize;
        let slot_index = self.ensure_slot_storage_for_address_offset(page_index, address_offset)?;
        self.block_handles[slot_index] = cached_handle.unwrap_or_default();
        self.valid_tags[slot_index] = self.page_memory_generations[page_index];
        Ok(())
    }

    fn page_generation(
        &self,
        local_address: u32,
    ) -> Option<u32> {
        let address_offset = self.local_address_offset(local_address)?;
        let page_index = (address_offset / self.page_size_bytes) as usize;
        Some(self.page_memory_generations[page_index])
    }

    fn page_end_local_address(
        &self,
        local_address: u32,
    ) -> Option<u32> {
        let address_offset = self.local_address_offset(local_address)?;
        let page_start_offset = (address_offset / self.page_size_bytes) * self.page_size_bytes;
        page_start_offset
            .checked_add(self.page_size_bytes)
            .map(|page_end_offset| page_end_offset.min(self.region_byte_len))
            .and_then(|page_end_offset| self.base_address.checked_add(page_end_offset))
    }

    fn local_address_offset(
        &self,
        local_address: u32,
    ) -> Option<u32> {
        let address_offset = local_address.checked_sub(self.base_address)?;
        if address_offset >= self.region_byte_len {
            return None;
        }

        Some(address_offset)
    }

    fn ensure_slot_storage_for_address_offset(
        &mut self,
        page_index: usize,
        address_offset: u32,
    ) -> Result<usize, DolrusError> {
        let first_slot_index = self.page_first_slot_indices[page_index];
        let first_slot_index = if first_slot_index == Self::UNALLOCATED_PAGE_SLOT_INDEX {
            let first_slot_index = self.block_handles.len();
            let slot_count = self.slots_per_page as usize;
            let next_slot_len = first_slot_index
                .checked_add(slot_count)
                .ok_or_else(|| DolrusError::new("ARM7TDMI block cache slot storage length overflowed"))?;
            self.block_handles.resize(next_slot_len, ArenaHandle::default());
            self.valid_tags.resize(next_slot_len, 0);
            self.page_first_slot_indices[page_index] = first_slot_index as u32;
            first_slot_index as u32
        } else {
            first_slot_index
        };

        let slot_index_in_page = ((address_offset % self.page_size_bytes) / u32::from(self.instruction_width_bytes)) as usize;
        (first_slot_index as usize)
            .checked_add(slot_index_in_page)
            .ok_or_else(|| DolrusError::new("ARM7TDMI block cache slot index overflowed"))
    }

    fn slot_index_for_address_offset(
        &self,
        page_index: usize,
        address_offset: u32,
    ) -> Result<usize, DolrusError> {
        let first_slot_index = self.page_first_slot_indices[page_index];
        if first_slot_index == Self::UNALLOCATED_PAGE_SLOT_INDEX {
            return Err(DolrusError::new("ARM7TDMI block cache page slot storage was not allocated before slot lookup"));
        }

        let slot_index_in_page = ((address_offset % self.page_size_bytes) / u32::from(self.instruction_width_bytes)) as usize;
        (first_slot_index as usize)
            .checked_add(slot_index_in_page)
            .ok_or_else(|| DolrusError::new("ARM7TDMI block cache slot index overflowed"))
    }

    fn slot_count_for_byte_len(
        &self,
        byte_len: u32,
    ) -> usize {
        let capped_byte_len = byte_len.min(self.region_byte_len);
        if capped_byte_len == 0 {
            return 0;
        }

        let page_count = capped_byte_len.div_ceil(self.page_size_bytes) as usize;
        page_count.saturating_mul(self.slots_per_page as usize)
    }

    fn page_count_for_byte_len(
        &self,
        byte_len: u32,
    ) -> usize {
        let capped_byte_len = byte_len.min(self.region_byte_len);
        if capped_byte_len == 0 {
            return 0;
        }

        capped_byte_len.div_ceil(self.page_size_bytes) as usize
    }
}

#[derive(Debug)]
pub(super) struct GbaMachineArm7tdmiBlockStore {
    cached_block_count: usize,
    headers: Arena<DecodedBlockHeader>,
    ops: DecodedBlockOpSlab,
    builder_ops: ScratchVec<DecodedBlockOp>,
    shared_rom: Option<Arc<GbaMachineArm7tdmiSharedRomBlockCache>>,
    graph_memory_tail_direct_safe_runs: Vec<Arm7tdmiGraphMemoryTailDirectSafeRun>,
    thumb_rom: Arm7tdmiBlockLookupLane,
    thumb_iwram: Arm7tdmiBlockLookupLane,
    thumb_ewram: Arm7tdmiBlockLookupLane,
    arm_rom: Arm7tdmiBlockLookupLane,
    arm_iwram: Arm7tdmiBlockLookupLane,
    arm_ewram: Arm7tdmiBlockLookupLane,
}

impl GbaMachineArm7tdmiBlockStore {
    pub(super) fn new() -> Self {
        let mut block_store = Self {
            cached_block_count: 0,
            headers: Arena::new(),
            ops: DecodedBlockOpSlab::default(),
            builder_ops: ScratchVec::new(),
            shared_rom: None,
            graph_memory_tail_direct_safe_runs: Vec::new(),
            thumb_rom: Arm7tdmiBlockLookupLane::new(
                GBA_ROM_LOCAL_BASE_ADDRESS,
                GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32,
                Arm7tdmiMemoryAccessWidth::Halfword.byte_count() as u8,
            ),
            thumb_iwram: Arm7tdmiBlockLookupLane::new(0, GBA_IWRAM_BYTE_COUNT, Arm7tdmiMemoryAccessWidth::Halfword.byte_count() as u8),
            thumb_ewram: Arm7tdmiBlockLookupLane::new(0, GBA_EWRAM_BYTE_COUNT, Arm7tdmiMemoryAccessWidth::Halfword.byte_count() as u8),
            arm_rom: Arm7tdmiBlockLookupLane::new(
                GBA_ROM_LOCAL_BASE_ADDRESS,
                GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32,
                Arm7tdmiMemoryAccessWidth::Word.byte_count() as u8,
            ),
            arm_iwram: Arm7tdmiBlockLookupLane::new(0, GBA_IWRAM_BYTE_COUNT, Arm7tdmiMemoryAccessWidth::Word.byte_count() as u8),
            arm_ewram: Arm7tdmiBlockLookupLane::new(0, GBA_EWRAM_BYTE_COUNT, Arm7tdmiMemoryAccessWidth::Word.byte_count() as u8),
        };
        block_store.reserve_work_ram_capacity();
        block_store
    }

    fn lane(
        &self,
        lane_selector: Arm7tdmiBlockLaneSelector,
    ) -> &Arm7tdmiBlockLookupLane {
        match lane_selector {
            Arm7tdmiBlockLaneSelector::ArmEwram => &self.arm_ewram,
            Arm7tdmiBlockLaneSelector::ArmIwram => &self.arm_iwram,
            Arm7tdmiBlockLaneSelector::ArmRom => &self.arm_rom,
            Arm7tdmiBlockLaneSelector::ThumbEwram => &self.thumb_ewram,
            Arm7tdmiBlockLaneSelector::ThumbIwram => &self.thumb_iwram,
            Arm7tdmiBlockLaneSelector::ThumbRom => &self.thumb_rom,
        }
    }

    fn lane_mut(
        &mut self,
        lane_selector: Arm7tdmiBlockLaneSelector,
    ) -> &mut Arm7tdmiBlockLookupLane {
        match lane_selector {
            Arm7tdmiBlockLaneSelector::ArmEwram => &mut self.arm_ewram,
            Arm7tdmiBlockLaneSelector::ArmIwram => &mut self.arm_iwram,
            Arm7tdmiBlockLaneSelector::ArmRom => &mut self.arm_rom,
            Arm7tdmiBlockLaneSelector::ThumbEwram => &mut self.thumb_ewram,
            Arm7tdmiBlockLaneSelector::ThumbIwram => &mut self.thumb_iwram,
            Arm7tdmiBlockLaneSelector::ThumbRom => &mut self.thumb_rom,
        }
    }

    fn cached_block_slot_state(
        &self,
        lane_selector: Arm7tdmiBlockLaneSelector,
        local_address: u32,
    ) -> Result<Option<Option<ArenaHandle>>, DolrusError> {
        self.lane(lane_selector).cached_block_slot_state(local_address)
    }

    fn cache_block_handle(
        &mut self,
        lane_selector: Arm7tdmiBlockLaneSelector,
        local_address: u32,
        cached_handle: Option<ArenaHandle>,
    ) -> Result<(), DolrusError> {
        self.lane_mut(lane_selector)
            .store_cached_block_handle(local_address, cached_handle)
    }

    fn cache_committed_block_handle_aliases(
        &mut self,
        lane_selector: Arm7tdmiBlockLaneSelector,
        local_start_address: u32,
        block_handle: ArenaHandle,
    ) -> Result<(), DolrusError> {
        if !self.headers.is_valid_handle(block_handle) {
            return Ok(());
        }

        let header = *self.headers.get(block_handle);
        let instruction_width_bytes = header.execution_mode.instruction_width_bytes();
        for op_offset in 0..header.op_count {
            let Some(local_address) = local_start_address.checked_add(u32::from(op_offset).saturating_mul(instruction_width_bytes)) else {
                break;
            };
            self.cache_block_handle(lane_selector, local_address, Some(block_handle))?;
        }

        Ok(())
    }

    fn cached_block_satisfies_compile_request(
        &self,
        block_handle: ArenaHandle,
        instruction_address: u32,
        requested_max_op_count: usize,
    ) -> bool {
        let Some((header, op_offset)) = self.block_header_and_op_offset_for_instruction_address(block_handle, instruction_address) else {
            return false;
        };
        let remaining_op_count = usize::from(header.op_count.saturating_sub(op_offset));
        remaining_op_count >= requested_max_op_count || header.exit_kind != Arm7tdmiBlockExitKind::MaxOpCount
    }

    fn cached_block_direct_safe_memory_plan_run_op_count(
        &self,
        block_handle: ArenaHandle,
        instruction_address: u32,
    ) -> Option<u16> {
        let (_, block_op_index, _) = self.block_op_index_for_instruction_address(block_handle, instruction_address)?;
        self.ops.direct_safe_memory_plan_run_op_count(block_op_index)
    }

    fn cached_block_graph_warmup_probe(
        &self,
        block_handle: ArenaHandle,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        recorded_graph_memory_tail_direct_safe_run_op_count: u16,
    ) -> Option<GbaMachineArm7tdmiGraphWarmupProbe> {
        let (header, block_op_index, _) = self.block_op_index_for_instruction_address(block_handle, instruction_address)?;
        if header.execution_mode != execution_mode {
            return None;
        }
        Some(GbaMachineArm7tdmiGraphWarmupProbe::from_cached_block(
            self.ops.runtime_safe_active_tail_op_count(block_op_index)?,
            self.ops.direct_safe_memory_plan_run_op_count(block_op_index)?,
            self.ops.graph_runtime_safe_run_op_count(block_op_index)?,
            self.ops
                .graph_memory_tail_direct_safe_run_op_count(block_op_index)?,
            recorded_graph_memory_tail_direct_safe_run_op_count,
        ))
    }

    fn mark_cached_block_graph_memory_tail_direct_safe_run_op_count(
        &mut self,
        block_handle: ArenaHandle,
        instruction_address: u32,
    ) -> Option<u16> {
        let (_, block_op_index, _) = self.block_op_index_for_instruction_address(block_handle, instruction_address)?;
        let direct_safe_memory_plan_run_op_count = self.ops.direct_safe_memory_plan_run_op_count(block_op_index)?;
        self.ops
            .mark_graph_memory_tail_direct_safe_run_op_count(block_op_index, direct_safe_memory_plan_run_op_count)
    }

    fn record_cached_block_graph_memory_tail_direct_safe_run_op_counts(
        &mut self,
        block_handle: ArenaHandle,
    ) -> Option<()> {
        if !self.headers.is_valid_handle(block_handle) {
            return None;
        }

        let header = *self.headers.get(block_handle);
        if header.op_count == 0 || !self.execution_region_proof_is_current(header.execution_region_proof) {
            return None;
        }

        let first_op_index = usize::try_from(header.first_op_index).ok()?;
        let end_op_index = first_op_index.checked_add(usize::from(header.op_count))?;
        for block_op_index in first_op_index..end_op_index {
            let graph_memory_tail_direct_safe_run_op_count = self
                .ops
                .graph_memory_tail_direct_safe_run_op_count(block_op_index)?;
            if graph_memory_tail_direct_safe_run_op_count == 0 {
                continue;
            }
            let instruction_address = self.ops.instruction_address(block_op_index)?;
            self.record_graph_memory_tail_direct_safe_run_op_count(instruction_address, header.execution_mode, graph_memory_tail_direct_safe_run_op_count);
        }

        Some(())
    }

    fn mark_cached_block_graph_runtime_safe_run_op_counts(
        &mut self,
        block_handle: ArenaHandle,
        instruction_address: u32,
        max_effect_op_count: u16,
    ) -> Option<()> {
        if max_effect_op_count == 0 {
            return None;
        }
        let (header, first_effect_op_index, op_offset) = self.block_op_index_for_instruction_address(block_handle, instruction_address)?;
        let remaining_block_op_count = header.op_count.saturating_sub(op_offset);
        let graph_effect_op_count = usize::from(max_effect_op_count).min(usize::from(remaining_block_op_count));
        let end_op_index = first_effect_op_index.checked_add(graph_effect_op_count)?;
        for block_op_index in first_effect_op_index..end_op_index {
            let runtime_safe_op_count = self.ops.runtime_safe_active_tail_op_count(block_op_index)?;
            if runtime_safe_op_count == 0 {
                continue;
            }
            let remaining_graph_effect_op_count = u16::try_from(end_op_index.checked_sub(block_op_index)?).ok()?;
            self.ops
                .mark_graph_runtime_safe_run_op_count(block_op_index, runtime_safe_op_count.min(remaining_graph_effect_op_count))?;
        }

        Some(())
    }

    fn mark_shared_rom_block_entry_graph_runtime_safe_run_op_counts(
        &self,
        lane_selector: Arm7tdmiBlockLaneSelector,
        start_address: u32,
        max_effect_op_count: u16,
    ) -> Option<u16> {
        let shared_rom = self.shared_rom.as_deref()?;
        let shared_rom_block_lane = match lane_selector {
            Arm7tdmiBlockLaneSelector::ArmRom => &shared_rom.arm_rom,
            Arm7tdmiBlockLaneSelector::ThumbRom => &shared_rom.thumb_rom,
            _ => return None,
        };
        shared_rom_block_lane.mark_graph_runtime_safe_run_op_count(start_address, max_effect_op_count)
    }

    fn block_header_and_op_offset_for_instruction_address(
        &self,
        block_handle: ArenaHandle,
        instruction_address: u32,
    ) -> Option<(DecodedBlockHeader, u16)> {
        if !self.headers.is_valid_handle(block_handle) {
            return None;
        }

        let header = *self.headers.get(block_handle);
        if header.op_count == 0 || !self.execution_region_proof_is_current(header.execution_region_proof) {
            return None;
        }

        let address_delta = instruction_address.checked_sub(header.start_address)?;
        let instruction_width_bytes = header.execution_mode.instruction_width_bytes();
        if address_delta % instruction_width_bytes != 0 {
            return None;
        }

        let op_offset = u16::try_from(address_delta / instruction_width_bytes).ok()?;
        if op_offset >= header.op_count {
            return None;
        }

        Some((header, op_offset))
    }

    fn block_op_index_for_instruction_address(
        &self,
        block_handle: ArenaHandle,
        instruction_address: u32,
    ) -> Option<(DecodedBlockHeader, usize, u16)> {
        let (header, op_offset) = self.block_header_and_op_offset_for_instruction_address(block_handle, instruction_address)?;
        let block_op_index = usize::try_from(header.first_op_index)
            .ok()?
            .checked_add(usize::from(op_offset))?;
        if self.ops.instruction_address(block_op_index)? != instruction_address {
            return None;
        }

        Some((header, block_op_index, op_offset))
    }

    fn page_generation(
        &self,
        lane_selector: Arm7tdmiBlockLaneSelector,
        local_address: u32,
    ) -> Option<u32> {
        self.lane(lane_selector).page_generation(local_address)
    }

    fn page_end_local_address(
        &self,
        lane_selector: Arm7tdmiBlockLaneSelector,
        local_address: u32,
    ) -> Option<u32> {
        self.lane(lane_selector).page_end_local_address(local_address)
    }

    pub(super) fn work_ram_code_generation_stamp(
        &self,
        address: u32,
    ) -> Option<Arm7tdmiWorkRamCodeGenerationStamp> {
        if let Some(ewram_local_address) = ewram_local_address(address) {
            return Some(Arm7tdmiWorkRamCodeGenerationStamp::new(
                self.arm_ewram.page_generation(ewram_local_address)?,
                self.thumb_ewram.page_generation(ewram_local_address)?,
            ));
        }

        if let Some(iwram_local_address) = iwram_local_address(address) {
            return Some(Arm7tdmiWorkRamCodeGenerationStamp::new(
                self.arm_iwram.page_generation(iwram_local_address)?,
                self.thumb_iwram.page_generation(iwram_local_address)?,
            ));
        }

        None
    }

    fn reset_rom_lanes(&mut self) {
        self.thumb_rom.reset();
        self.arm_rom.reset();
        self.graph_memory_tail_direct_safe_runs.clear();
        self.shared_rom = None;
    }

    fn set_shared_rom_block_cache(
        &mut self,
        shared_rom: Arc<GbaMachineArm7tdmiSharedRomBlockCache>,
    ) {
        self.thumb_rom.reset();
        self.arm_rom.reset();
        self.graph_memory_tail_direct_safe_runs.clear();
        self.shared_rom = Some(shared_rom);
    }

    pub(super) fn invalidate_work_ram_write(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) {
        let byte_count = access_width.byte_count();
        if let Some(ewram_local_address) = ewram_local_address(address) {
            self.thumb_ewram
                .invalidate_local_address_range(ewram_local_address, byte_count);
            self.arm_ewram
                .invalidate_local_address_range(ewram_local_address, byte_count);
            return;
        }

        if let Some(iwram_local_address) = iwram_local_address(address) {
            self.thumb_iwram
                .invalidate_local_address_range(iwram_local_address, byte_count);
            self.arm_iwram
                .invalidate_local_address_range(iwram_local_address, byte_count);
        }
    }

    pub(super) fn invalidate_work_ram_write_and_preserve_current_active_cursor(
        &mut self,
        active_block_cursor: &mut GbaMachineArm7tdmiActiveBlockCursor,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) {
        self.invalidate_work_ram_write(address, access_width);
        if !self.active_block_cursor_is_current(*active_block_cursor) {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
        }
    }

    fn reset_builder(&mut self) {
        self.builder_ops.reset();
    }

    fn push_builder_op(
        &mut self,
        builder_op: DecodedBlockOp,
    ) {
        self.builder_ops.push(builder_op);
    }

    fn builder_len(&self) -> usize {
        self.builder_ops.len()
    }

    fn commit_builder_block(
        &mut self,
        start_address: u32,
        execution_mode: ArmExecutionMode,
        lane_selector: Arm7tdmiBlockLaneSelector,
        local_start_address: u32,
        generation_stamp: u32,
        exit_kind: Arm7tdmiBlockExitKind,
    ) -> Result<ArenaHandle, DolrusError> {
        let first_op_index = u32::try_from(self.ops.len()).map_err(|_| DolrusError::new("ARM7TDMI block cache op storage index overflowed"))?;
        let op_count = u16::try_from(self.builder_ops.len()).map_err(|_| DolrusError::new("ARM7TDMI block cache op count overflowed"))?;
        let prefix_metadata = DecodedBlockPrefixMetadata::from_ops(self.builder_ops.as_slice())?;
        let execution_region_proof = Arm7tdmiBlockExecutionRegionProof::new(
            lane_selector,
            local_start_address,
            u32::from(op_count).saturating_mul(execution_mode.instruction_width_bytes()),
            generation_stamp,
        );
        self.ops
            .extend_from_slice(self.builder_ops.as_slice(), execution_mode, prefix_metadata);
        self.builder_ops.reset();
        self.cached_block_count = self.cached_block_count.saturating_add(1);

        Ok(self.headers.insert(DecodedBlockHeader {
            start_address,
            execution_mode,
            first_op_index,
            op_count,
            generation_stamp,
            exit_kind,
            prefix_metadata,
            execution_region_proof,
        }))
    }

    fn commit_shared_rom_block_metadata(
        &mut self,
        metadata: &Arm7tdmiSharedRomBlockMetadata,
        lane_selector: Arm7tdmiBlockLaneSelector,
        local_start_address: u32,
        generation_stamp: u32,
    ) -> Result<ArenaHandle, DolrusError> {
        let first_op_index = u32::try_from(self.ops.len()).map_err(|_| DolrusError::new("ARM7TDMI block cache op storage index overflowed"))?;
        let op_count = u16::try_from(metadata.ops.len()).map_err(|_| DolrusError::new("ARM7TDMI block cache op count overflowed"))?;
        let execution_region_proof = Arm7tdmiBlockExecutionRegionProof::new(
            lane_selector,
            local_start_address,
            u32::from(op_count).saturating_mul(metadata.execution_mode.instruction_width_bytes()),
            generation_stamp,
        );
        self.ops
            .extend_from_prepared_slice(&metadata.ops, &metadata.prepared_metadata);
        for (block_op, &graph_memory_tail_direct_safe_run_op_count) in metadata.ops.iter().zip(
            metadata
                .prepared_metadata
                .graph_memory_tail_direct_safe_run_op_counts
                .iter(),
        ) {
            self.record_graph_memory_tail_direct_safe_run_op_count(
                block_op.instruction_address,
                metadata.execution_mode,
                graph_memory_tail_direct_safe_run_op_count,
            );
        }
        self.cached_block_count = self.cached_block_count.saturating_add(1);

        Ok(self.headers.insert(DecodedBlockHeader {
            start_address: metadata.start_address,
            execution_mode: metadata.execution_mode,
            first_op_index,
            op_count,
            generation_stamp,
            exit_kind: metadata.exit_kind,
            prefix_metadata: metadata.prefix_metadata,
            execution_region_proof,
        }))
    }

    fn mark_shared_rom_block_entry_graph_memory_tail_direct_safe_run_op_count(
        &self,
        lane_selector: Arm7tdmiBlockLaneSelector,
        start_address: u32,
        direct_safe_memory_plan_run_op_count: u16,
    ) -> Option<u16> {
        if direct_safe_memory_plan_run_op_count == 0 {
            return None;
        }
        let shared_rom = self.shared_rom.as_deref()?;
        let shared_rom_block_lane = match lane_selector {
            Arm7tdmiBlockLaneSelector::ArmRom => &shared_rom.arm_rom,
            Arm7tdmiBlockLaneSelector::ThumbRom => &shared_rom.thumb_rom,
            _ => return None,
        };
        shared_rom_block_lane.mark_graph_memory_tail_direct_safe_run_op_count(start_address, direct_safe_memory_plan_run_op_count)
    }

    fn record_graph_memory_tail_direct_safe_run_op_count(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        direct_safe_memory_plan_run_op_count: u16,
    ) {
        if direct_safe_memory_plan_run_op_count == 0 {
            return;
        }
        let key = graph_memory_tail_direct_safe_run_key(execution_mode, instruction_address);
        match self
            .graph_memory_tail_direct_safe_runs
            .binary_search_by(|run| run.key().cmp(&key))
        {
            Ok(index) => {
                self.graph_memory_tail_direct_safe_runs[index].direct_safe_memory_plan_run_op_count = self.graph_memory_tail_direct_safe_runs[index]
                    .direct_safe_memory_plan_run_op_count
                    .max(direct_safe_memory_plan_run_op_count);
            }
            Err(index) => self.graph_memory_tail_direct_safe_runs.insert(
                index,
                Arm7tdmiGraphMemoryTailDirectSafeRun::new(instruction_address, execution_mode, direct_safe_memory_plan_run_op_count),
            ),
        }
    }

    fn graph_memory_tail_direct_safe_run_op_count(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u16 {
        let key = graph_memory_tail_direct_safe_run_key(execution_mode, instruction_address);
        self.graph_memory_tail_direct_safe_runs
            .binary_search_by(|run| run.key().cmp(&key))
            .ok()
            .map(|index| self.graph_memory_tail_direct_safe_runs[index].direct_safe_memory_plan_run_op_count)
            .unwrap_or_default()
    }

    fn execution_region_proof_is_current(
        &self,
        proof: Arm7tdmiBlockExecutionRegionProof,
    ) -> bool {
        self.page_generation(proof.lane_selector(), proof.local_start_address()) == Some(proof.generation_stamp())
    }

    fn active_block_cursor_is_current(
        &self,
        active_block_cursor: GbaMachineArm7tdmiActiveBlockCursor,
    ) -> bool {
        if !active_block_cursor.is_active() {
            return true;
        }
        if !self.headers.is_valid_handle(active_block_cursor.header_handle) {
            return false;
        }

        let header = self.headers.get(active_block_cursor.header_handle);
        active_block_cursor.next_op_offset < header.op_count && self.execution_region_proof_is_current(header.execution_region_proof)
    }

    #[cfg(test)]
    fn begin_block_cursor(
        &self,
        active_block_cursor: &mut GbaMachineArm7tdmiActiveBlockCursor,
        block_handle: ArenaHandle,
    ) -> Option<DecodedBlockOp> {
        if !self.headers.is_valid_handle(block_handle) {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        }

        let header = self.headers.get(block_handle);
        if header.op_count == 0 || !self.execution_region_proof_is_current(header.execution_region_proof) {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        }

        let first_op_index = usize::try_from(header.first_op_index).ok()?;
        let first_block_op = self.ops.block_op(first_op_index)?;
        if header.op_count > 1 {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor {
                header_handle: block_handle,
                next_op_offset: 1,
            };
        } else {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
        }

        Some(first_block_op)
    }

    fn begin_block_cursor_for_instruction_address(
        &self,
        active_block_cursor: &mut GbaMachineArm7tdmiActiveBlockCursor,
        block_handle: ArenaHandle,
        instruction_address: u32,
    ) -> Option<DecodedBlockOp> {
        let Some((header, block_op_index, op_offset)) = self.block_op_index_for_instruction_address(block_handle, instruction_address) else {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        };

        let block_op = self.ops.block_op(block_op_index)?;
        let next_op_offset = op_offset.saturating_add(1);
        if next_op_offset < header.op_count {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor {
                header_handle: block_handle,
                next_op_offset,
            };
        } else {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
        }

        Some(block_op)
    }

    fn begin_block_tail_cursor_for_instruction_address(
        &self,
        active_block_cursor: &mut GbaMachineArm7tdmiActiveBlockCursor,
        block_handle: ArenaHandle,
        instruction_address: u32,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        let Some((header, block_op_index, op_offset)) = self.block_op_index_for_instruction_address(block_handle, instruction_address) else {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        };
        if !self.execution_region_proof_is_current(header.execution_region_proof) {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        }

        *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor {
            header_handle: block_handle,
            next_op_offset: op_offset,
        };
        self.ops
            .active_block_tail_cursor(*active_block_cursor, block_op_index, op_offset, &header)
    }

    fn consume_active_block_op(
        &self,
        active_block_cursor: &mut GbaMachineArm7tdmiActiveBlockCursor,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Option<DecodedBlockOp> {
        if !active_block_cursor.is_active() || !self.headers.is_valid_handle(active_block_cursor.header_handle) {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        }

        let header = self.headers.get(active_block_cursor.header_handle);
        if header.execution_mode != execution_mode
            || active_block_cursor.next_op_offset >= header.op_count
            || !self.execution_region_proof_is_current(header.execution_region_proof)
        {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        }

        let block_op_index = usize::try_from(header.first_op_index)
            .ok()?
            .checked_add(active_block_cursor.next_op_offset as usize)?;
        let block_op = self.ops.block_op(block_op_index)?;
        if block_op.instruction_address != instruction_address {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        }

        let next_op_offset = active_block_cursor.next_op_offset.saturating_add(1);
        if next_op_offset >= header.op_count {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
        } else {
            active_block_cursor.next_op_offset = next_op_offset;
        }

        Some(block_op)
    }

    fn consume_active_block_tail_cursor_with_next(
        &self,
        active_block_cursor: &mut GbaMachineArm7tdmiActiveBlockCursor,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Option<GbaMachineArm7tdmiConsumedActiveBlockTailCursor> {
        if *active_block_cursor != active_block_tail_cursor.active_block_cursor {
            return None;
        }
        if !active_block_cursor.is_active() || !self.headers.is_valid_handle(active_block_cursor.header_handle) {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        }

        let header = self.headers.get(active_block_cursor.header_handle);
        if header.execution_mode != active_block_tail_cursor.execution_mode
            || active_block_cursor.next_op_offset >= header.op_count
            || !self.execution_region_proof_is_current(header.execution_region_proof)
        {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        }

        let next_op_offset = active_block_cursor.next_op_offset.saturating_add(1);
        let next_tail_cursor = if next_op_offset < header.op_count {
            let next_block_op_index = active_block_tail_cursor.block_op_index.checked_add(1)?;
            let carried_next_tail_cursor = active_block_tail_cursor.trusted_next_tail_cursor_after_one_op();
            #[cfg(debug_assertions)]
            if let Some(carried_next_tail_cursor) = carried_next_tail_cursor {
                debug_assert!(
                    self.ops
                        .active_block_tail_cursor(*active_block_cursor, next_block_op_index, next_op_offset, header)
                        .is_some_and(|slab_next_tail_cursor| carried_next_tail_cursor.debug_execution_equivalent_to(slab_next_tail_cursor))
                );
            }
            carried_next_tail_cursor.or_else(|| {
                self.ops
                    .active_block_tail_cursor(*active_block_cursor, next_block_op_index, next_op_offset, header)
            })
        } else {
            None
        };

        if next_op_offset >= header.op_count {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
        } else {
            active_block_cursor.next_op_offset = next_op_offset;
        }

        Some(GbaMachineArm7tdmiConsumedActiveBlockTailCursor {
            decoded_instruction: active_block_tail_cursor.decoded_instruction,
            instruction_fetch_timing_plan: active_block_tail_cursor.instruction_fetch_timing_plan,
            execution_mode: active_block_tail_cursor.execution_mode,
            instruction_address: active_block_tail_cursor.instruction_address,
            next_tail_cursor,
        })
    }

    fn peek_active_block_tail_run(
        &self,
        active_block_cursor: GbaMachineArm7tdmiActiveBlockCursor,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        max_op_count: u16,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailRun> {
        if active_block_cursor != active_block_tail_cursor.active_block_cursor || max_op_count == 0 {
            return None;
        }
        if !active_block_cursor.is_active() || !self.headers.is_valid_handle(active_block_cursor.header_handle) {
            return None;
        }

        let header = self.headers.get(active_block_cursor.header_handle);
        if header.execution_mode != active_block_tail_cursor.execution_mode
            || active_block_cursor.next_op_offset >= header.op_count
            || !self.execution_region_proof_is_current(header.execution_region_proof)
        {
            return None;
        }

        let max_run_op_count = usize::from(max_op_count).min(usize::from(active_block_tail_cursor.remaining_register_only_run_op_count));
        if max_run_op_count == 0 {
            return None;
        }

        let final_op_offset = active_block_cursor
            .next_op_offset
            .checked_add(u16::try_from(max_run_op_count).ok()?)?;
        if final_op_offset > header.op_count {
            return None;
        }

        let final_block_op_index = active_block_tail_cursor
            .block_op_index
            .checked_add(max_run_op_count.saturating_sub(1))?;
        if final_block_op_index >= self.ops.len() {
            return None;
        }

        let next_tail_cursor_after_full_run = if final_op_offset < header.op_count {
            let next_active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor {
                header_handle: active_block_cursor.header_handle,
                next_op_offset: final_op_offset,
            };
            let next_block_op_index = active_block_tail_cursor
                .block_op_index
                .checked_add(max_run_op_count)?;
            Some(
                self.ops
                    .active_block_tail_cursor(next_active_block_cursor, next_block_op_index, final_op_offset, header)?,
            )
        } else {
            None
        };

        Some(GbaMachineArm7tdmiActiveBlockTailRun {
            first_block_op_index: active_block_tail_cursor.block_op_index,
            first_run_op: active_block_tail_cursor.register_only_run_op(),
            second_run_op: if max_run_op_count > 1 {
                Some(active_block_tail_cursor.second_register_only_run_op?)
            } else {
                None
            },
            trusted_next_tail_cursor_after_full_run: true,
            next_tail_cursor_after_full_run,
            op_count: max_run_op_count,
            execution_mode: header.execution_mode,
            handler_kind: active_block_tail_cursor.decoded_instruction.handler_kind,
        })
    }

    fn advance_active_block_tail_cursor_after_trusted_run(
        &self,
        active_block_cursor: &mut GbaMachineArm7tdmiActiveBlockCursor,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        executed_op_count: usize,
    ) -> Option<Option<GbaMachineArm7tdmiActiveBlockTailCursor>> {
        if executed_op_count == 0 || *active_block_cursor != active_block_tail_cursor.active_block_cursor {
            return None;
        }
        if !active_block_cursor.is_active() || !self.headers.is_valid_handle(active_block_cursor.header_handle) {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        }

        let header = self.headers.get(active_block_cursor.header_handle);
        debug_assert!(self.execution_region_proof_is_current(header.execution_region_proof));
        if header.execution_mode != active_block_tail_cursor.execution_mode || active_block_cursor.next_op_offset >= header.op_count {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        }

        let executed_op_count = u16::try_from(executed_op_count).ok()?;
        let next_op_offset = active_block_cursor
            .next_op_offset
            .checked_add(executed_op_count)?;
        if next_op_offset >= header.op_count {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return Some(None);
        }

        active_block_cursor.next_op_offset = next_op_offset;
        let next_block_op_index = active_block_tail_cursor
            .block_op_index
            .checked_add(usize::from(executed_op_count))?;
        if executed_op_count == 1 {
            let carried_next_tail_cursor = active_block_tail_cursor.trusted_next_tail_cursor_after_one_op();
            #[cfg(debug_assertions)]
            if let Some(carried_next_tail_cursor) = carried_next_tail_cursor {
                debug_assert!(
                    self.ops
                        .active_block_tail_cursor(*active_block_cursor, next_block_op_index, next_op_offset, header)
                        .is_some_and(|slab_next_tail_cursor| carried_next_tail_cursor.debug_execution_equivalent_to(slab_next_tail_cursor))
                );
            }
            if let Some(carried_next_tail_cursor) = carried_next_tail_cursor {
                return Some(Some(carried_next_tail_cursor));
            }
        }
        self.ops
            .active_block_tail_cursor(*active_block_cursor, next_block_op_index, next_op_offset, header)
            .map(Some)
    }

    fn advance_active_block_tail_cursor_after_trusted_full_run(
        &self,
        active_block_cursor: &mut GbaMachineArm7tdmiActiveBlockCursor,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        executed_op_count: usize,
        next_tail_cursor_after_full_run: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Option<Option<GbaMachineArm7tdmiActiveBlockTailCursor>> {
        if executed_op_count == 0 || *active_block_cursor != active_block_tail_cursor.active_block_cursor {
            return None;
        }
        if !active_block_cursor.is_active() || !self.headers.is_valid_handle(active_block_cursor.header_handle) {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        }

        let header = self.headers.get(active_block_cursor.header_handle);
        debug_assert!(self.execution_region_proof_is_current(header.execution_region_proof));
        if header.execution_mode != active_block_tail_cursor.execution_mode || active_block_cursor.next_op_offset >= header.op_count {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return None;
        }

        let executed_op_count = u16::try_from(executed_op_count).ok()?;
        let next_op_offset = active_block_cursor
            .next_op_offset
            .checked_add(executed_op_count)?;
        if next_op_offset >= header.op_count {
            debug_assert!(next_tail_cursor_after_full_run.is_none());
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return Some(None);
        }

        active_block_cursor.next_op_offset = next_op_offset;
        debug_assert_eq!(
            next_tail_cursor_after_full_run,
            active_block_tail_cursor
                .block_op_index
                .checked_add(usize::from(executed_op_count))
                .and_then(|next_block_op_index| self
                    .ops
                    .active_block_tail_cursor(*active_block_cursor, next_block_op_index, next_op_offset, header))
        );
        next_tail_cursor_after_full_run.map(Some)
    }

    fn active_block_tail_cursor(
        &self,
        active_block_cursor: GbaMachineArm7tdmiActiveBlockCursor,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        if !active_block_cursor.is_active() || !self.headers.is_valid_handle(active_block_cursor.header_handle) {
            return None;
        }

        let header = self.headers.get(active_block_cursor.header_handle);
        if header.execution_mode != execution_mode
            || active_block_cursor.next_op_offset >= header.op_count
            || !self.execution_region_proof_is_current(header.execution_region_proof)
        {
            return None;
        }

        let block_op_index = usize::try_from(header.first_op_index)
            .ok()?
            .checked_add(active_block_cursor.next_op_offset as usize)?;
        if self.ops.instruction_address(block_op_index)? != instruction_address {
            return None;
        }

        self.ops
            .active_block_tail_cursor(active_block_cursor, block_op_index, active_block_cursor.next_op_offset, header)
    }

    #[cfg(test)]
    fn active_block_prefix_metadata(
        &self,
        active_block_cursor: GbaMachineArm7tdmiActiveBlockCursor,
    ) -> Option<DecodedBlockPrefixMetadata> {
        if !active_block_cursor.is_active() || !self.headers.is_valid_handle(active_block_cursor.header_handle) {
            return None;
        }

        Some(
            self.headers
                .get(active_block_cursor.header_handle)
                .prefix_metadata,
        )
    }

    #[cfg(test)]
    pub(super) const fn cached_block_count(&self) -> usize {
        self.cached_block_count
    }

    pub(super) fn reserve_rom_capacity(
        &mut self,
        visible_rom_byte_count: u32,
    ) {
        let reserved_byte_count = visible_rom_byte_count.min(GBA_ARM7TDMI_INITIAL_ROM_BLOCK_RESERVE_BYTE_COUNT);
        self.thumb_rom
            .reserve_slot_capacity_for_byte_len(reserved_byte_count);
        self.arm_rom
            .reserve_slot_capacity_for_byte_len(reserved_byte_count);

        let reserved_page_count = self.thumb_rom.page_count_for_byte_len(reserved_byte_count) + self.arm_rom.page_count_for_byte_len(reserved_byte_count);
        self.reserve_block_storage_for_page_count(
            self.work_ram_reserved_page_count()
                .saturating_add(reserved_page_count),
        );
    }

    fn reserve_work_ram_capacity(&mut self) {
        self.thumb_iwram
            .reserve_slot_capacity_for_byte_len(GBA_IWRAM_BYTE_COUNT);
        self.arm_iwram
            .reserve_slot_capacity_for_byte_len(GBA_IWRAM_BYTE_COUNT);
        self.thumb_ewram
            .reserve_slot_capacity_for_byte_len(GBA_EWRAM_BYTE_COUNT);
        self.arm_ewram
            .reserve_slot_capacity_for_byte_len(GBA_EWRAM_BYTE_COUNT);

        self.reserve_block_storage_for_page_count(self.work_ram_reserved_page_count());
    }

    fn work_ram_reserved_page_count(&self) -> usize {
        self.thumb_iwram.page_count_for_byte_len(GBA_IWRAM_BYTE_COUNT)
            + self.arm_iwram.page_count_for_byte_len(GBA_IWRAM_BYTE_COUNT)
            + self.thumb_ewram.page_count_for_byte_len(GBA_EWRAM_BYTE_COUNT)
            + self.arm_ewram.page_count_for_byte_len(GBA_EWRAM_BYTE_COUNT)
    }

    fn reserve_block_storage_for_page_count(
        &mut self,
        reserved_page_count: usize,
    ) {
        let minimum_header_capacity = reserved_page_count.saturating_add(1);
        let minimum_op_capacity = reserved_page_count.saturating_mul(GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT);
        self.headers.ensure_min_capacity(minimum_header_capacity);
        self.ops.reserve_min_capacity(minimum_op_capacity);
        self.builder_ops
            .ensure_min_capacity(GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT);
    }
}

fn reserve_vec_min_capacity<T>(
    values: &mut Vec<T>,
    min_capacity: usize,
) {
    if values.capacity() < min_capacity {
        values.reserve(min_capacity - values.capacity());
    }
}

impl GbaMachine {
    pub fn set_shared_arm7tdmi_rom_block_cache(
        &mut self,
        shared_rom: Arc<GbaMachineArm7tdmiSharedRomBlockCache>,
    ) {
        self.arm7tdmi_block_store.set_shared_rom_block_cache(shared_rom);
    }

    pub(super) fn reset_arm7tdmi_rom_block_store(&mut self) {
        self.arm7tdmi_active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
        self.arm7tdmi_block_store.reset_rom_lanes();
    }

    pub(super) fn invalidate_arm7tdmi_work_ram_block_store_write(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) {
        self.arm7tdmi_block_store
            .invalidate_work_ram_write_and_preserve_current_active_cursor(&mut self.arm7tdmi_active_block_cursor, address, access_width);
    }

    pub(super) fn clear_active_arm7tdmi_block_cursor(&mut self) {
        self.arm7tdmi_active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
    }

    pub(super) fn consume_active_arm7tdmi_block_decoded_instruction_for_execution(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) -> Result<Option<CachedDecodedInstruction>, DolrusError> {
        Ok(self
            .arm7tdmi_block_store
            .consume_active_block_op(&mut self.arm7tdmi_active_block_cursor, instruction_address, execution_mode)
            .map(DecodedBlockOp::decoded_instruction))
    }

    pub(super) fn consume_active_arm7tdmi_block_tail_cursor_with_next(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Option<GbaMachineArm7tdmiConsumedActiveBlockTailCursor> {
        self.arm7tdmi_block_store
            .consume_active_block_tail_cursor_with_next(&mut self.arm7tdmi_active_block_cursor, active_block_tail_cursor)
    }

    pub(super) fn peek_active_arm7tdmi_block_tail_run(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        max_op_count: u16,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailRun> {
        self.arm7tdmi_block_store
            .peek_active_block_tail_run(self.arm7tdmi_active_block_cursor, active_block_tail_cursor, max_op_count)
    }

    pub(super) fn peek_trusted_active_arm7tdmi_block_tail_run(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        max_op_count: u16,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailRun> {
        #[cfg(debug_assertions)]
        {
            let checked_run = self.peek_active_arm7tdmi_block_tail_run(active_block_tail_cursor, max_op_count);
            let trusted_run = active_block_tail_cursor.trusted_register_only_run(max_op_count);
            debug_assert_eq!(checked_run.is_some(), trusted_run.is_some());
            if let (Some(checked_run), Some(trusted_run)) = (checked_run, trusted_run) {
                debug_assert!(checked_run.debug_execution_equivalent_to(trusted_run));
            }
        }

        active_block_tail_cursor.trusted_register_only_run(max_op_count)
    }

    pub(super) fn active_arm7tdmi_block_tail_run_op(
        &self,
        run: GbaMachineArm7tdmiActiveBlockTailRun,
        run_op_offset: usize,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailRunOp> {
        if run_op_offset >= run.op_count() {
            return None;
        }
        if let Some(run_op) = run.run_op(run_op_offset) {
            return Some(run_op);
        }

        self.arm7tdmi_block_store
            .ops
            .register_only_run_op(run.first_block_op_index().checked_add(run_op_offset)?)
    }

    pub(super) fn advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        executed_op_count: usize,
    ) -> Option<Option<GbaMachineArm7tdmiActiveBlockTailCursor>> {
        self.arm7tdmi_block_store
            .advance_active_block_tail_cursor_after_trusted_run(&mut self.arm7tdmi_active_block_cursor, active_block_tail_cursor, executed_op_count)
    }

    pub(super) fn advance_active_arm7tdmi_block_tail_cursor_after_trusted_full_run(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        executed_op_count: usize,
        next_tail_cursor_after_full_run: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Option<Option<GbaMachineArm7tdmiActiveBlockTailCursor>> {
        self.arm7tdmi_block_store
            .advance_active_block_tail_cursor_after_trusted_full_run(
                &mut self.arm7tdmi_active_block_cursor,
                active_block_tail_cursor,
                executed_op_count,
                next_tail_cursor_after_full_run,
            )
    }

    pub(super) fn active_arm7tdmi_block_tail_cursor_for_execution(
        &self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        self.arm7tdmi_block_store
            .active_block_tail_cursor(self.arm7tdmi_active_block_cursor, instruction_address, execution_mode)
    }

    pub(super) fn activate_arm7tdmi_block_tail_cursor_for_execution(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailCursor>, DolrusError> {
        let Some((lane_selector, local_address)) = arm7tdmi_block_lane_selector_for_execution_address(&self.memory_map, instruction_address, execution_mode)?
        else {
            return Ok(None);
        };
        let block_handle = if let Some(cached_block_slot_state) = self
            .arm7tdmi_block_store
            .cached_block_slot_state(lane_selector, local_address)?
        {
            let Some(block_handle) = cached_block_slot_state else {
                return Ok(None);
            };
            block_handle
        } else {
            let rom_lane = lane_selector.is_rom();
            let block_lookup = compile_conservative_block_for_execution_address(
                &mut self.arm7tdmi_block_store,
                &mut self.arm7tdmi_decode_cache,
                &mut self.memory_map,
                instruction_address,
                execution_mode,
                lane_selector,
                local_address,
                GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT,
            )?;
            if block_lookup.attempted_compile {
                self.arm7tdmi_performance_counters
                    .record_block_compile_attempt(rom_lane);
                self.arm7tdmi_performance_counters
                    .record_block_compile_result(block_lookup.block_handle.is_some(), rom_lane);
            }
            let Some(block_handle) = block_lookup.block_handle else {
                return Ok(None);
            };
            block_handle
        };

        Ok(self
            .arm7tdmi_block_store
            .begin_block_tail_cursor_for_instruction_address(&mut self.arm7tdmi_active_block_cursor, block_handle, instruction_address))
    }

    #[cfg(test)]
    pub(crate) fn active_arm7tdmi_block_prefix_metadata(&self) -> Option<DecodedBlockPrefixMetadata> {
        self.arm7tdmi_block_store
            .active_block_prefix_metadata(self.arm7tdmi_active_block_cursor)
    }

    #[cfg(test)]
    pub(crate) fn runtime_safe_active_arm7tdmi_block_tail_op_count_for_test(&self) -> u16 {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let instruction_width_bytes = execution_mode.instruction_width_bytes();
        let Ok(biased_program_counter) = self
            .arm7tdmi_register_file
            .read_register(emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX)
        else {
            return 0;
        };
        let instruction_address = biased_program_counter.wrapping_sub(instruction_width_bytes.wrapping_mul(2));

        self.active_arm7tdmi_block_tail_cursor_for_execution(execution_mode, instruction_address)
            .map(GbaMachineArm7tdmiActiveBlockTailCursor::remaining_runtime_safe_op_count)
            .unwrap_or(0)
    }

    pub(super) fn cached_arm7tdmi_block_decoded_instruction_for_execution(
        &mut self,
        synthetic_no_bios_irq_handler_opcode_bits: Option<u32>,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) -> Result<Option<CachedDecodedInstruction>, DolrusError> {
        if synthetic_no_bios_irq_handler_opcode_bits.is_some() {
            return Ok(None);
        }

        let rom_lookup = self
            .memory_map
            .common_visible_rom_local_address(instruction_address)
            .is_some();
        if let Some(active_block_op) = self.consume_active_arm7tdmi_block_decoded_instruction_for_execution(execution_mode, instruction_address)? {
            self.arm7tdmi_performance_counters
                .record_block_cache_lookup(true, rom_lookup);
            return Ok(Some(active_block_op));
        }

        let Some((lane_selector, local_address)) = arm7tdmi_block_lane_selector_for_execution_address(&self.memory_map, instruction_address, execution_mode)?
        else {
            return Ok(None);
        };

        let cached_block_slot_state = self
            .arm7tdmi_block_store
            .cached_block_slot_state(lane_selector, local_address)?;
        let rom_lane = lane_selector.is_rom();
        self.arm7tdmi_performance_counters
            .record_block_cache_lookup(cached_block_slot_state.flatten().is_some(), rom_lane);
        match cached_block_slot_state {
            Some(Some(block_handle)) => {
                let Some(first_block_op) = self
                    .arm7tdmi_block_store
                    .begin_block_cursor_for_instruction_address(&mut self.arm7tdmi_active_block_cursor, block_handle, instruction_address)
                else {
                    return Ok(None);
                };
                return Ok(Some(first_block_op.decoded_instruction()));
            }
            Some(None) => return Ok(None),
            None => {}
        }

        let block_lookup = compile_conservative_block_for_execution_address(
            &mut self.arm7tdmi_block_store,
            &mut self.arm7tdmi_decode_cache,
            &mut self.memory_map,
            instruction_address,
            execution_mode,
            lane_selector,
            local_address,
            GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT,
        )?;
        if block_lookup.attempted_compile {
            self.arm7tdmi_performance_counters
                .record_block_compile_attempt(rom_lane);
            self.arm7tdmi_performance_counters
                .record_block_compile_result(block_lookup.block_handle.is_some(), rom_lane);
        }
        let Some(compiled_block_handle) = block_lookup.block_handle else {
            return Ok(None);
        };

        let first_block_op = self
            .arm7tdmi_block_store
            .begin_block_cursor_for_instruction_address(&mut self.arm7tdmi_active_block_cursor, compiled_block_handle, instruction_address);
        Ok(first_block_op.map(DecodedBlockOp::decoded_instruction))
    }

    pub fn warm_arm7tdmi_rom_block_cache_for_execution_candidate(
        &mut self,
        candidate: GbaMachineArm7tdmiRomBlockWarmupCandidate,
    ) -> Result<bool, DolrusError> {
        Ok(self
            .warm_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(candidate)?
            .warmed())
    }

    pub fn warm_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
        &mut self,
        candidate: GbaMachineArm7tdmiRomBlockWarmupCandidate,
    ) -> Result<GbaMachineArm7tdmiRomBlockWarmupOutcome, DolrusError> {
        let instruction_address = candidate.instruction_address();
        let execution_mode = candidate.execution_mode();
        let compile_op_limit = candidate.compile_op_limit();
        let Some((lane_selector, local_address)) = arm7tdmi_block_lane_selector_for_execution_address(&self.memory_map, instruction_address, execution_mode)?
        else {
            return Ok(GbaMachineArm7tdmiRomBlockWarmupOutcome::default());
        };
        if !lane_selector.is_rom() {
            return Ok(GbaMachineArm7tdmiRomBlockWarmupOutcome::default());
        }
        if let Some(cached_block_slot_state) = self
            .arm7tdmi_block_store
            .cached_block_slot_state(lane_selector, local_address)?
        {
            match cached_block_slot_state {
                Some(block_handle)
                    if self
                        .arm7tdmi_block_store
                        .cached_block_satisfies_compile_request(block_handle, instruction_address, compile_op_limit) =>
                {
                    let direct_safe_memory_plan_run_op_count =
                        self.warmup_candidate_direct_safe_memory_plan_run_op_count(candidate, lane_selector, block_handle);
                    return Ok(GbaMachineArm7tdmiRomBlockWarmupOutcome::success(direct_safe_memory_plan_run_op_count));
                }
                None => return Ok(GbaMachineArm7tdmiRomBlockWarmupOutcome::default()),
                Some(_) => {}
            }
        }

        let block_lookup = compile_conservative_block_for_execution_address(
            &mut self.arm7tdmi_block_store,
            &mut self.arm7tdmi_decode_cache,
            &mut self.memory_map,
            instruction_address,
            execution_mode,
            lane_selector,
            local_address,
            compile_op_limit,
        )?;

        let Some(block_handle) = block_lookup.block_handle else {
            return Ok(GbaMachineArm7tdmiRomBlockWarmupOutcome::default());
        };
        let direct_safe_memory_plan_run_op_count = self.warmup_candidate_direct_safe_memory_plan_run_op_count(candidate, lane_selector, block_handle);
        Ok(GbaMachineArm7tdmiRomBlockWarmupOutcome::success(direct_safe_memory_plan_run_op_count))
    }

    fn warmup_candidate_direct_safe_memory_plan_run_op_count(
        &mut self,
        candidate: GbaMachineArm7tdmiRomBlockWarmupCandidate,
        lane_selector: Arm7tdmiBlockLaneSelector,
        block_handle: ArenaHandle,
    ) -> u16 {
        let instruction_address = candidate.instruction_address();
        self.arm7tdmi_block_store
            .mark_cached_block_graph_runtime_safe_run_op_counts(block_handle, instruction_address, candidate.effect_instruction_count());
        self.arm7tdmi_block_store
            .mark_shared_rom_block_entry_graph_runtime_safe_run_op_counts(lane_selector, instruction_address, candidate.effect_instruction_count());
        if candidate.starts_at_memory_effect() {
            let direct_safe_memory_plan_run_op_count = self
                .arm7tdmi_block_store
                .mark_cached_block_graph_memory_tail_direct_safe_run_op_count(block_handle, instruction_address)
                .unwrap_or_default();
            self.arm7tdmi_block_store
                .mark_shared_rom_block_entry_graph_memory_tail_direct_safe_run_op_count(
                    lane_selector,
                    instruction_address,
                    direct_safe_memory_plan_run_op_count,
                );
            self.arm7tdmi_block_store
                .record_graph_memory_tail_direct_safe_run_op_count(instruction_address, candidate.execution_mode(), direct_safe_memory_plan_run_op_count);
            self.arm7tdmi_block_store
                .record_cached_block_graph_memory_tail_direct_safe_run_op_counts(block_handle);
            direct_safe_memory_plan_run_op_count
        } else {
            self.arm7tdmi_block_store
                .cached_block_direct_safe_memory_plan_run_op_count(block_handle, instruction_address)
                .unwrap_or_default()
        }
    }

    pub(super) fn graph_memory_tail_direct_safe_run_op_count_for_active_tail_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> u16 {
        let local_run_limit = active_block_tail_cursor
            .remaining_direct_safe_memory_plan_run_op_count()
            .min(active_block_tail_cursor.remaining_runtime_safe_op_count());
        if local_run_limit == 0 {
            return 0;
        }

        let carried_run_op_count = active_block_tail_cursor.graph_memory_tail_direct_safe_run_op_count();
        if carried_run_op_count != 0 {
            return carried_run_op_count.min(local_run_limit);
        }

        self.arm7tdmi_block_store
            .graph_memory_tail_direct_safe_run_op_count(active_block_tail_cursor.instruction_address(), active_block_tail_cursor.execution_mode())
            .min(local_run_limit)
    }

    pub(super) fn graph_memory_tail_direct_safe_run_op_count_for_execution_address(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u16 {
        self.arm7tdmi_block_store
            .graph_memory_tail_direct_safe_run_op_count(instruction_address, execution_mode)
    }

    pub fn graph_warmup_probe_for_execution_address(
        &self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) -> Result<GbaMachineArm7tdmiGraphWarmupProbe, DolrusError> {
        let recorded_graph_memory_tail_direct_safe_run_op_count = self
            .arm7tdmi_block_store
            .graph_memory_tail_direct_safe_run_op_count(instruction_address, execution_mode);
        let Some((lane_selector, local_address)) = arm7tdmi_block_lane_selector_for_execution_address(&self.memory_map, instruction_address, execution_mode)?
        else {
            return Ok(GbaMachineArm7tdmiGraphWarmupProbe::with_recorded_graph_memory_tail_direct_safe_run_op_count(
                recorded_graph_memory_tail_direct_safe_run_op_count,
            ));
        };
        let Some(Some(block_handle)) = self
            .arm7tdmi_block_store
            .cached_block_slot_state(lane_selector, local_address)?
        else {
            return Ok(GbaMachineArm7tdmiGraphWarmupProbe::with_recorded_graph_memory_tail_direct_safe_run_op_count(
                recorded_graph_memory_tail_direct_safe_run_op_count,
            ));
        };

        Ok(self
            .arm7tdmi_block_store
            .cached_block_graph_warmup_probe(
                block_handle,
                instruction_address,
                execution_mode,
                recorded_graph_memory_tail_direct_safe_run_op_count,
            )
            .unwrap_or_else(|| {
                GbaMachineArm7tdmiGraphWarmupProbe::with_recorded_graph_memory_tail_direct_safe_run_op_count(
                    recorded_graph_memory_tail_direct_safe_run_op_count,
                )
            }))
    }

    pub(super) fn graph_runtime_safe_run_op_count_for_active_tail_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> u16 {
        active_block_tail_cursor
            .graph_runtime_safe_run_op_count()
            .min(active_block_tail_cursor.remaining_runtime_safe_op_count())
    }

    #[cfg(test)]
    pub(crate) fn cached_arm7tdmi_block_count(&self) -> usize {
        self.arm7tdmi_block_store.cached_block_count()
    }

    pub(super) fn active_arm7tdmi_block_cursor_is_active(&self) -> bool {
        self.arm7tdmi_active_block_cursor.is_active()
    }

    #[cfg(test)]
    pub(crate) fn arm7tdmi_has_active_block_cursor(&self) -> bool {
        self.arm7tdmi_active_block_cursor.is_active()
    }
}

struct Arm7tdmiBlockCompileLookup {
    block_handle: Option<ArenaHandle>,
    attempted_compile: bool,
}

fn arm7tdmi_block_lane_selector_for_execution_address(
    memory_map: &GbaMemoryMap,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> Result<Option<(Arm7tdmiBlockLaneSelector, u32)>, DolrusError> {
    if let Some(cartridge_local_address) = memory_map.common_visible_rom_local_address(instruction_address) {
        let lane_selector = match execution_mode {
            ArmExecutionMode::Arm => Arm7tdmiBlockLaneSelector::ArmRom,
            ArmExecutionMode::Thumb => Arm7tdmiBlockLaneSelector::ThumbRom,
        };
        return Ok(Some((lane_selector, cartridge_local_address)));
    }

    if let Some(ewram_local_address) = ewram_local_address(instruction_address) {
        let lane_selector = match execution_mode {
            ArmExecutionMode::Arm => Arm7tdmiBlockLaneSelector::ArmEwram,
            ArmExecutionMode::Thumb => Arm7tdmiBlockLaneSelector::ThumbEwram,
        };
        return Ok(Some((lane_selector, ewram_local_address)));
    }

    if let Some(iwram_local_address) = iwram_local_address(instruction_address) {
        let lane_selector = match execution_mode {
            ArmExecutionMode::Arm => Arm7tdmiBlockLaneSelector::ArmIwram,
            ArmExecutionMode::Thumb => Arm7tdmiBlockLaneSelector::ThumbIwram,
        };
        return Ok(Some((lane_selector, iwram_local_address)));
    }

    Ok(None)
}

fn compile_conservative_block_for_execution_address(
    block_store: &mut GbaMachineArm7tdmiBlockStore,
    decode_cache: &mut GbaMachineArm7tdmiDecodeCache,
    memory_map: &mut GbaMemoryMap,
    start_address: u32,
    execution_mode: ArmExecutionMode,
    lane_selector: Arm7tdmiBlockLaneSelector,
    start_local_address: u32,
    max_op_count: usize,
) -> Result<Arm7tdmiBlockCompileLookup, DolrusError> {
    let max_op_count = max_op_count.clamp(2, usize::from(u16::MAX));
    let page_generation = block_store
        .page_generation(lane_selector, start_local_address)
        .ok_or_else(|| DolrusError::new("ARM7TDMI block cache page generation lookup failed"))?;
    let page_end_local_address = block_store
        .page_end_local_address(lane_selector, start_local_address)
        .ok_or_else(|| DolrusError::new("ARM7TDMI block cache page end lookup failed"))?;
    let shared_rom = block_store.shared_rom.clone();
    let shared_rom_block_lane = match (shared_rom.as_deref(), lane_selector) {
        (Some(shared_rom), Arm7tdmiBlockLaneSelector::ArmRom) => Some(&shared_rom.arm_rom),
        (Some(shared_rom), Arm7tdmiBlockLaneSelector::ThumbRom) => Some(&shared_rom.thumb_rom),
        _ => None,
    };
    if let Some(shared_rom_block_lane) = shared_rom_block_lane {
        let shared_access = shared_rom_block_lane.get_or_build_block(start_address, max_op_count, || {
            compile_conservative_rom_block_metadata_for_execution_address(
                decode_cache,
                memory_map,
                start_address,
                execution_mode,
                start_local_address,
                page_end_local_address,
                max_op_count,
            )
        })?;
        let attempted_compile = matches!(
            shared_access,
            Arm7tdmiSharedRomBlockAccess::Published(_) | Arm7tdmiSharedRomBlockAccess::Replaced(_)
        );
        return match shared_access {
            Arm7tdmiSharedRomBlockAccess::Hit(metadata)
            | Arm7tdmiSharedRomBlockAccess::Published(Some(metadata))
            | Arm7tdmiSharedRomBlockAccess::Replaced(metadata) => {
                let block_handle = block_store.commit_shared_rom_block_metadata(&metadata, lane_selector, start_local_address, page_generation)?;
                block_store.cache_committed_block_handle_aliases(lane_selector, start_local_address, block_handle)?;
                Ok(Arm7tdmiBlockCompileLookup {
                    block_handle: Some(block_handle),
                    attempted_compile,
                })
            }
            Arm7tdmiSharedRomBlockAccess::NegativeHit | Arm7tdmiSharedRomBlockAccess::Published(None) => {
                block_store.cache_block_handle(lane_selector, start_local_address, None)?;
                Ok(Arm7tdmiBlockCompileLookup {
                    block_handle: None,
                    attempted_compile,
                })
            }
        };
    }

    let instruction_width_bytes = execution_mode.instruction_width_bytes();
    let mut current_instruction_address = start_address;
    let mut current_local_address = start_local_address;
    let mut block_exit_kind = Arm7tdmiBlockExitKind::ConservativeBoundary;

    block_store.reset_builder();
    loop {
        let Some(decoded_instruction) =
            decode_cache.cached_decoded_instruction_for_execution_address(memory_map, current_instruction_address, execution_mode)?
        else {
            block_exit_kind = Arm7tdmiBlockExitKind::DecodeCacheMiss;
            break;
        };
        if !is_conservative_block_candidate(decoded_instruction) {
            break;
        }

        block_store.push_builder_op(DecodedBlockOp::from_decoded_instruction(current_instruction_address, decoded_instruction));
        if block_store.builder_len() >= max_op_count {
            block_exit_kind = Arm7tdmiBlockExitKind::MaxOpCount;
            break;
        }

        let Some(next_local_address) = current_local_address.checked_add(instruction_width_bytes) else {
            break;
        };
        if next_local_address >= page_end_local_address {
            block_exit_kind = Arm7tdmiBlockExitKind::PageBoundary;
            break;
        }

        current_instruction_address = current_instruction_address.wrapping_add(instruction_width_bytes);
        current_local_address = next_local_address;
    }

    if block_store.builder_len() < 2 {
        block_store.cache_block_handle(lane_selector, start_local_address, None)?;
        block_store.reset_builder();
        return Ok(Arm7tdmiBlockCompileLookup {
            block_handle: None,
            attempted_compile: true,
        });
    }

    let block_handle = block_store.commit_builder_block(
        start_address,
        execution_mode,
        lane_selector,
        start_local_address,
        page_generation,
        block_exit_kind,
    )?;
    block_store.cache_block_handle(lane_selector, start_local_address, Some(block_handle))?;
    block_store.cache_committed_block_handle_aliases(lane_selector, start_local_address, block_handle)?;
    Ok(Arm7tdmiBlockCompileLookup {
        block_handle: Some(block_handle),
        attempted_compile: true,
    })
}

fn compile_conservative_rom_block_metadata_for_execution_address(
    decode_cache: &mut GbaMachineArm7tdmiDecodeCache,
    memory_map: &mut GbaMemoryMap,
    start_address: u32,
    execution_mode: ArmExecutionMode,
    start_local_address: u32,
    page_end_local_address: u32,
    max_op_count: usize,
) -> Result<Option<Arm7tdmiSharedRomBlockMetadata>, DolrusError> {
    let instruction_width_bytes = execution_mode.instruction_width_bytes();
    let mut current_instruction_address = start_address;
    let mut current_local_address = start_local_address;
    let mut block_exit_kind = Arm7tdmiBlockExitKind::ConservativeBoundary;
    let mut block_ops = Vec::with_capacity(max_op_count);

    loop {
        let Some(decoded_instruction) =
            decode_cache.cached_decoded_instruction_for_execution_address(memory_map, current_instruction_address, execution_mode)?
        else {
            block_exit_kind = Arm7tdmiBlockExitKind::DecodeCacheMiss;
            break;
        };
        if !is_conservative_block_candidate(decoded_instruction) {
            break;
        }

        block_ops.push(DecodedBlockOp::from_decoded_instruction(current_instruction_address, decoded_instruction));
        if block_ops.len() >= max_op_count {
            block_exit_kind = Arm7tdmiBlockExitKind::MaxOpCount;
            break;
        }

        let Some(next_local_address) = current_local_address.checked_add(instruction_width_bytes) else {
            break;
        };
        if next_local_address >= page_end_local_address {
            block_exit_kind = Arm7tdmiBlockExitKind::PageBoundary;
            break;
        }

        current_instruction_address = current_instruction_address.wrapping_add(instruction_width_bytes);
        current_local_address = next_local_address;
    }

    if block_ops.len() < 2 {
        return Ok(None);
    }

    Ok(Some(Arm7tdmiSharedRomBlockMetadata::new(
        start_address,
        execution_mode,
        block_exit_kind,
        block_ops,
    )?))
}

fn is_conservative_block_candidate(decoded_instruction: CachedDecodedInstruction) -> bool {
    if decoded_instruction.flags.writes_program_counter_candidate()
        || decoded_instruction.flags.control_transfer_candidate()
        || decoded_instruction.flags.slow_path_required()
    {
        return false;
    }

    match decoded_instruction.handler_kind {
        DecodedHandlerKind::ArmMultiply
        | DecodedHandlerKind::ArmProgramStatusTransfer
        | DecodedHandlerKind::ArmDataProcessingImmediate
        | DecodedHandlerKind::ArmDataProcessingRegister
        | DecodedHandlerKind::ThumbRegisterOperation
        | DecodedHandlerKind::ThumbAddressOperation
        | DecodedHandlerKind::ThumbDataProcessing => true,
        DecodedHandlerKind::ArmSingleDataTransfer => is_arm_single_data_transfer_load_store_candidate(decoded_instruction.raw_opcode_bits),
        DecodedHandlerKind::ArmHalfwordSignedDataTransfer => is_arm_halfword_signed_data_transfer_load_store_candidate(decoded_instruction.raw_opcode_bits),
        DecodedHandlerKind::ArmBlockDataTransfer => arm_block_data_transfer_can_attempt_direct_safe_memory_plan(decoded_instruction.raw_opcode_bits),
        DecodedHandlerKind::ThumbLoadStore => is_thumb_load_store_block_candidate(decoded_instruction.raw_opcode_bits as u16),
        DecodedHandlerKind::ThumbBlockDataTransfer => thumb_block_data_transfer_can_attempt_direct_safe_memory_plan(decoded_instruction.raw_opcode_bits as u16),
        _ => false,
    }
}

fn is_arm_single_data_transfer_load_store_candidate(raw_opcode_bits: u32) -> bool {
    matches!(
        decode_arm7tdmi_arm_single_data_transfer_opcode(raw_opcode_bits),
        Some(Arm7tdmiArmSingleDataTransferOpcode::Load { .. } | Arm7tdmiArmSingleDataTransferOpcode::Store { .. })
    )
}

fn arm_single_data_transfer_memory_plan_kind(raw_opcode_bits: u32) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
    match decode_arm7tdmi_arm_single_data_transfer_opcode(raw_opcode_bits) {
        Some(Arm7tdmiArmSingleDataTransferOpcode::Load { offset, .. }) => match offset {
            Arm7tdmiArmSingleDataTransferOffset::Immediate(_) => GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate,
            Arm7tdmiArmSingleDataTransferOffset::Register(_) => GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset,
        },
        Some(Arm7tdmiArmSingleDataTransferOpcode::Store { offset, .. }) => match offset {
            Arm7tdmiArmSingleDataTransferOffset::Immediate(_) => GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate,
            Arm7tdmiArmSingleDataTransferOffset::Register(_) => GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset,
        },
        _ => GbaMachineArm7tdmiBlockMemoryPlanKind::None,
    }
}

fn is_arm_halfword_signed_data_transfer_load_store_candidate(raw_opcode_bits: u32) -> bool {
    matches!(
        decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(raw_opcode_bits),
        Some(
            Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword { .. }
                | Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte { .. }
                | Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword { .. }
                | Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword { .. }
        )
    )
}

fn arm_halfword_signed_data_transfer_memory_plan_kind(raw_opcode_bits: u32) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
    match decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(raw_opcode_bits) {
        Some(
            Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword { offset, .. }
            | Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte { offset, .. }
            | Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword { offset, .. },
        ) => match offset {
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_) => GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate,
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(_) => GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset,
        },
        Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword { offset, .. }) => match offset {
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_) => GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate,
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(_) => GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset,
        },
        _ => GbaMachineArm7tdmiBlockMemoryPlanKind::None,
    }
}

fn is_thumb_load_store_block_candidate(raw_opcode_bits: u16) -> bool {
    match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
        Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { .. }) => true,
        Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset { operation, .. }) | Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset { operation, .. }) => {
            thumb_load_store_operation_is_load(operation) || thumb_load_store_operation_is_store(operation)
        }
        None => false,
    }
}

fn thumb_load_store_memory_plan_kind(raw_opcode_bits: u16) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
    match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
        Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { .. }) => GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad,
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset { operation, .. }) if thumb_load_store_operation_is_load(operation) => {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
        }
        Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset { operation, .. }) if thumb_load_store_operation_is_load(operation) => {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset
        }
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset { operation, .. }) if thumb_load_store_operation_is_store(operation) => {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
        }
        Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset { operation, .. }) if thumb_load_store_operation_is_store(operation) => {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
        }
        _ => GbaMachineArm7tdmiBlockMemoryPlanKind::None,
    }
}

const fn thumb_load_store_operation_is_load(operation: Arm7tdmiThumbLoadStoreOperation) -> bool {
    matches!(
        operation,
        Arm7tdmiThumbLoadStoreOperation::LoadWord
            | Arm7tdmiThumbLoadStoreOperation::LoadByte
            | Arm7tdmiThumbLoadStoreOperation::LoadHalfword
            | Arm7tdmiThumbLoadStoreOperation::LoadSignedByte
            | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword
    )
}

const fn thumb_load_store_operation_is_store(operation: Arm7tdmiThumbLoadStoreOperation) -> bool {
    matches!(
        operation,
        Arm7tdmiThumbLoadStoreOperation::StoreWord | Arm7tdmiThumbLoadStoreOperation::StoreByte | Arm7tdmiThumbLoadStoreOperation::StoreHalfword
    )
}

#[cfg(test)]
const fn maybe_block_op_offset(op_offset: u16) -> Option<u16> {
    if op_offset == GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET {
        None
    } else {
        Some(op_offset)
    }
}

fn block_op_requires_runtime_fence(block_op: DecodedBlockOp) -> bool {
    block_op.flags.writes_program_counter_candidate()
        || block_op.flags.control_transfer_candidate()
        || block_op.flags.hle_software_interrupt_candidate()
        || block_op.flags.slow_path_required()
        || block_op.memory_kind != DecodedMemoryKind::RegisterOnly
}

fn block_op_can_attempt_direct_safe_runtime_memory_plan(block_op: DecodedBlockOp) -> bool {
    if block_op.flags.writes_program_counter_candidate()
        || block_op.flags.control_transfer_candidate()
        || block_op.flags.hle_software_interrupt_candidate()
        || block_op.flags.slow_path_required()
    {
        return false;
    }

    match GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op) {
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate => {
            arm_single_immediate_load_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits)
        }
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset => {
            arm_single_register_offset_load_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits)
        }
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate => {
            arm_single_immediate_store_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits)
        }
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset => {
            arm_single_register_offset_store_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits)
        }
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate => {
            arm_halfword_signed_immediate_load_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits)
        }
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset => {
            arm_halfword_signed_register_offset_load_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits)
        }
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate => {
            arm_halfword_immediate_store_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits)
        }
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset => {
            arm_halfword_register_offset_store_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits)
        }
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmBlockDataTransfer => arm_block_data_transfer_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad => true,
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset => thumb_load_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits as u16),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset => thumb_load_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits as u16),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset => thumb_store_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits as u16),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset => thumb_store_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits as u16),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer => {
            thumb_block_data_transfer_can_attempt_direct_safe_memory_plan(block_op.raw_opcode_bits as u16)
        }
        _ => false,
    }
}

fn block_op_can_continue_runtime_safe_active_tail(block_op: DecodedBlockOp) -> bool {
    !block_op_requires_runtime_fence(block_op) || block_op_can_attempt_direct_safe_runtime_memory_plan(block_op)
}

fn arm_single_immediate_load_can_attempt_direct_safe_memory_plan(raw_opcode_bits: u32) -> bool {
    matches!(
        decode_arm7tdmi_arm_single_data_transfer_opcode(raw_opcode_bits),
        Some(Arm7tdmiArmSingleDataTransferOpcode::Load {
            base_register_index,
            destination_register_index,
            access_width,
            writeback,
            offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(_),
            ..
        }) if destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && (!writeback || (base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX && base_register_index != destination_register_index))
            && matches!(access_width, Arm7tdmiMemoryAccessWidth::Word | Arm7tdmiMemoryAccessWidth::Byte)
    )
}

fn arm_single_register_offset_load_can_attempt_direct_safe_memory_plan(raw_opcode_bits: u32) -> bool {
    matches!(
        decode_arm7tdmi_arm_single_data_transfer_opcode(raw_opcode_bits),
        Some(Arm7tdmiArmSingleDataTransferOpcode::Load {
            base_register_index,
            destination_register_index,
            access_width,
            writeback,
            offset: Arm7tdmiArmSingleDataTransferOffset::Register(_),
            ..
        }) if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && (!writeback || base_register_index != destination_register_index)
            && matches!(access_width, Arm7tdmiMemoryAccessWidth::Word | Arm7tdmiMemoryAccessWidth::Byte)
    )
}

fn arm_single_immediate_store_can_attempt_direct_safe_memory_plan(raw_opcode_bits: u32) -> bool {
    matches!(
        decode_arm7tdmi_arm_single_data_transfer_opcode(raw_opcode_bits),
        Some(Arm7tdmiArmSingleDataTransferOpcode::Store {
            base_register_index,
            offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(_),
            ..
        }) if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
    )
}

fn arm_single_register_offset_store_can_attempt_direct_safe_memory_plan(raw_opcode_bits: u32) -> bool {
    matches!(
        decode_arm7tdmi_arm_single_data_transfer_opcode(raw_opcode_bits),
        Some(Arm7tdmiArmSingleDataTransferOpcode::Store {
            base_register_index,
            offset: Arm7tdmiArmSingleDataTransferOffset::Register(_),
            ..
        }) if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
    )
}

fn arm_halfword_signed_immediate_load_can_attempt_direct_safe_memory_plan(raw_opcode_bits: u32) -> bool {
    matches!(
        decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(raw_opcode_bits),
        Some(
            Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
                base_register_index,
                destination_register_index,
                writeback,
                offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
                ..
            }
                | Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
                    base_register_index,
                    destination_register_index,
                    writeback,
                    offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
                    ..
                }
                | Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
                    base_register_index,
                    destination_register_index,
                    writeback,
                    offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
                    ..
                }
        ) if destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && (!writeback
                || (base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    && base_register_index != destination_register_index))
    )
}

fn arm_halfword_signed_register_offset_load_can_attempt_direct_safe_memory_plan(raw_opcode_bits: u32) -> bool {
    matches!(
        decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(raw_opcode_bits),
        Some(
            Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
                base_register_index,
                destination_register_index,
                writeback,
                offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(_),
                ..
            }
                | Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
                    base_register_index,
                    destination_register_index,
                    writeback,
                    offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(_),
                    ..
                }
                | Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
                    base_register_index,
                    destination_register_index,
                    writeback,
                    offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(_),
                    ..
                }
        ) if destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && (!writeback
                || (base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    && base_register_index != destination_register_index))
    )
}

fn arm_halfword_immediate_store_can_attempt_direct_safe_memory_plan(raw_opcode_bits: u32) -> bool {
    matches!(
        decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(raw_opcode_bits),
        Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            writeback,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
            ..
        }) if !writeback || base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
    )
}

fn arm_halfword_register_offset_store_can_attempt_direct_safe_memory_plan(raw_opcode_bits: u32) -> bool {
    matches!(
        decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(raw_opcode_bits),
        Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            writeback,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(_),
            ..
        }) if !writeback || base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
    )
}

fn thumb_load_can_attempt_direct_safe_memory_plan(raw_opcode_bits: u16) -> bool {
    matches!(
        decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits),
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            operation: Arm7tdmiThumbLoadStoreOperation::LoadWord | Arm7tdmiThumbLoadStoreOperation::LoadByte | Arm7tdmiThumbLoadStoreOperation::LoadHalfword,
            ..
        }) | Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            operation: Arm7tdmiThumbLoadStoreOperation::LoadWord
                | Arm7tdmiThumbLoadStoreOperation::LoadByte
                | Arm7tdmiThumbLoadStoreOperation::LoadHalfword
                | Arm7tdmiThumbLoadStoreOperation::LoadSignedByte
                | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword,
            ..
        })
    )
}

fn thumb_store_can_attempt_direct_safe_memory_plan(raw_opcode_bits: u16) -> bool {
    matches!(
        decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits),
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            operation: Arm7tdmiThumbLoadStoreOperation::StoreWord | Arm7tdmiThumbLoadStoreOperation::StoreByte | Arm7tdmiThumbLoadStoreOperation::StoreHalfword,
            ..
        }) | Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            operation: Arm7tdmiThumbLoadStoreOperation::StoreWord | Arm7tdmiThumbLoadStoreOperation::StoreByte | Arm7tdmiThumbLoadStoreOperation::StoreHalfword,
            ..
        })
    )
}

fn thumb_block_data_transfer_can_attempt_direct_safe_memory_plan(raw_opcode_bits: u16) -> bool {
    match decode_arm7tdmi_thumb_block_data_transfer_opcode(raw_opcode_bits) {
        Some(Arm7tdmiThumbBlockDataTransferOpcode::Load {
            base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
            register_list,
            increment_address: true,
            pre_index: false,
        }) => register_list != 0 && register_list & (1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) == 0,
        Some(Arm7tdmiThumbBlockDataTransferOpcode::Load {
            base_register_index,
            register_list,
            increment_address: true,
            pre_index: false,
        }) => register_list != 0 && register_list & (1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) == 0 && register_list & (1 << base_register_index) == 0,
        Some(Arm7tdmiThumbBlockDataTransferOpcode::Store {
            base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
            register_list,
            increment_address: false,
            pre_index: true,
        }) => register_list != 0,
        Some(Arm7tdmiThumbBlockDataTransferOpcode::Store {
            register_list,
            increment_address: true,
            pre_index: false,
            ..
        }) => register_list != 0,
        _ => false,
    }
}

fn arm_block_data_transfer_can_attempt_direct_safe_memory_plan(raw_opcode_bits: u32) -> bool {
    match decode_arm7tdmi_arm_block_data_transfer_opcode(raw_opcode_bits) {
        Some(Arm7tdmiArmBlockDataTransferOpcode::Load {
            base_register_index,
            register_list,
            special_register_bank: false,
            writeback,
            ..
        }) => {
            register_list != 0
                && register_list & (1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) == 0
                && (!writeback || register_list & (1 << base_register_index) == 0)
        }
        Some(Arm7tdmiArmBlockDataTransferOpcode::Store {
            register_list,
            special_register_bank: false,
            ..
        }) => register_list != 0 && register_list & (1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) == 0,
        _ => false,
    }
}

fn block_op_is_register_only_run_candidate(block_op: DecodedBlockOp) -> bool {
    if block_op_requires_runtime_fence(block_op) {
        return false;
    }

    matches!(
        block_op.handler_kind,
        DecodedHandlerKind::ArmMultiply
            | DecodedHandlerKind::ArmProgramStatusTransfer
            | DecodedHandlerKind::ArmDataProcessingImmediate
            | DecodedHandlerKind::ArmDataProcessingRegister
            | DecodedHandlerKind::ThumbRegisterOperation
            | DecodedHandlerKind::ThumbAddressOperation
            | DecodedHandlerKind::ThumbDataProcessing
    ) && (block_op.handler_kind != DecodedHandlerKind::ArmProgramStatusTransfer
        || arm_program_status_transfer_register_only_run_candidate(block_op.raw_opcode_bits))
}

fn block_op_is_register_only_run_candidate_for_execution_mode(
    block_op: DecodedBlockOp,
    execution_mode: ArmExecutionMode,
) -> bool {
    block_op_is_register_only_run_candidate(block_op) && register_only_handler_kind_allowed_for_execution_mode(block_op.handler_kind, execution_mode)
}

const fn arm_opcode_has_register_shift_wait_shape(opcode_bits: u32) -> bool {
    if opcode_bits & ARM_DATA_PROCESSING_REGISTER_CLASS_MASK != ARM_DATA_PROCESSING_REGISTER_CLASS_BITS
        || opcode_bits & ARM_SHIFT_BY_REGISTER_BIT == 0
        || opcode_bits & ARM_REGISTER_SHIFT_RESERVED_BIT != 0
    {
        return false;
    }

    let operation_code = ((opcode_bits & ARM_DATA_PROCESSING_OPERATION_CODE_MASK) >> 21) as u8;
    if matches!(operation_code, 0x0..=0x7 | 0xC..=0xF) {
        return true;
    }

    matches!(operation_code, 0x8..=0xB) && opcode_bits & ARM_DATA_PROCESSING_SET_FLAGS_BIT != 0
}

const fn thumb_opcode_has_register_shift_wait_shape(opcode_bits: u16) -> bool {
    opcode_bits & THUMB_REGISTER_ALU_CLASS_MASK == THUMB_REGISTER_ALU_CLASS_BITS
        && matches!(((opcode_bits & THUMB_REGISTER_ALU_OPERATION_MASK) >> 6) as u8, 0x2..=0x4 | 0x7)
}

const fn thumb_opcode_has_multiply_wait_shape(opcode_bits: u16) -> bool {
    opcode_bits & THUMB_MULTIPLY_CLASS_MASK == THUMB_MULTIPLY_CLASS_BITS
}

const fn register_only_handler_kind_allowed_for_execution_mode(
    handler_kind: DecodedHandlerKind,
    execution_mode: ArmExecutionMode,
) -> bool {
    match execution_mode {
        ArmExecutionMode::Arm => matches!(
            handler_kind,
            DecodedHandlerKind::ArmMultiply
                | DecodedHandlerKind::ArmProgramStatusTransfer
                | DecodedHandlerKind::ArmDataProcessingImmediate
                | DecodedHandlerKind::ArmDataProcessingRegister
        ),
        ArmExecutionMode::Thumb => matches!(
            handler_kind,
            DecodedHandlerKind::ThumbRegisterOperation | DecodedHandlerKind::ThumbAddressOperation | DecodedHandlerKind::ThumbDataProcessing
        ),
    }
}

fn block_op_execution_mode_change_candidate(block_op: DecodedBlockOp) -> bool {
    if block_op.handler_kind != DecodedHandlerKind::ArmProgramStatusTransfer {
        return false;
    }
    if block_op.raw_opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_MASK != ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_BITS {
        return false;
    }
    if block_op.raw_opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_SAVED_STATUS_REGISTER_BIT != 0 {
        return false;
    }

    block_op.raw_opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_CONTROL_FIELD_BIT != 0
}

const fn arm_program_status_transfer_register_only_run_candidate(opcode_bits: u32) -> bool {
    opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_BITS
        || arm_program_status_transfer_flag_only_write_register_only_run_candidate(opcode_bits)
}

const fn arm_program_status_transfer_flag_only_write_register_only_run_candidate(opcode_bits: u32) -> bool {
    let register_write =
        opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_WRITE_ANY_FIELD_REGISTER_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_WRITE_ANY_FIELD_REGISTER_CLASS_BITS;
    let immediate_write = opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_BITS;
    (register_write || immediate_write)
        && opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_CONTROL_FIELD_BIT == 0
        && opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_FLAGS_FIELD_BIT != 0
}

const fn ewram_local_address(address: u32) -> Option<u32> {
    if ((address >> 24) & 0xF) != (GBA_EWRAM_START_ADDRESS >> 24) {
        return None;
    }

    Some(address.wrapping_sub(GBA_EWRAM_START_ADDRESS) % GBA_EWRAM_BYTE_COUNT)
}

const fn iwram_local_address(address: u32) -> Option<u32> {
    if ((address >> 24) & 0xF) != (GBA_IWRAM_START_ADDRESS >> 24) {
        return None;
    }

    Some(address.wrapping_sub(GBA_IWRAM_START_ADDRESS) % GBA_IWRAM_BYTE_COUNT)
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;
    use std::sync::Arc;

    use super::{
        Arm7tdmiBlockExitKind, Arm7tdmiBlockLaneSelector, CachedDecodedInstruction, DecodedArmBlockDataTransferOpcode, DecodedBlockOp, DecodedHandlerKind,
        DecodedInstructionFlags, DecodedMemoryKind, DecodedThumbBlockDataTransferOpcode, DecodedTimingKind, GBA_ARM7TDMI_INITIAL_ROM_BLOCK_RESERVE_BYTE_COUNT,
        GBA_EWRAM_BYTE_COUNT, GBA_IWRAM_BYTE_COUNT, GbaMachine, GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiBlockMemoryPlanKind,
        GbaMachineArm7tdmiBlockStore, GbaMachineArm7tdmiInstructionFetchTimingPlan, GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
        GbaMachineArm7tdmiRomBlockWarmupCandidate, GbaMachineArm7tdmiSharedRomBlockCache, arm7tdmi_block_lane_selector_for_execution_address,
    };

    fn build_test_cartridge_rom() -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; 0x0002_0000];
        rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00BC] = 3;
        let header_sum = rom_bytes[0x00A0..=0x00BC]
            .iter()
            .fold(0u8, |running_sum, header_byte| running_sum.wrapping_add(*header_byte));
        rom_bytes[0x00BD] = 0u8.wrapping_sub(header_sum).wrapping_sub(0x19);
        rom_bytes
    }

    fn build_test_cartridge_rom_with_entry_word(entry_word: u32) -> Vec<u8> {
        let mut rom_bytes = build_test_cartridge_rom();
        rom_bytes[0x0000..0x0004].copy_from_slice(&entry_word.to_le_bytes());
        rom_bytes
    }

    fn cached_rom_block_op_count(
        machine: &GbaMachine,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u16 {
        let (lane_selector, local_address) = arm7tdmi_block_lane_selector_for_execution_address(&machine.memory_map, instruction_address, execution_mode)
            .unwrap()
            .unwrap();
        let block_handle = machine
            .arm7tdmi_block_store
            .cached_block_slot_state(lane_selector, local_address)
            .unwrap()
            .flatten()
            .unwrap();
        machine.arm7tdmi_block_store.headers.get(block_handle).op_count
    }

    fn cached_rom_block_graph_memory_tail_direct_safe_run_count(
        machine: &GbaMachine,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        block_op_offset: usize,
    ) -> u16 {
        let (lane_selector, local_address) = arm7tdmi_block_lane_selector_for_execution_address(&machine.memory_map, instruction_address, execution_mode)
            .unwrap()
            .unwrap();
        let block_handle = machine
            .arm7tdmi_block_store
            .cached_block_slot_state(lane_selector, local_address)
            .unwrap()
            .flatten()
            .unwrap();
        let header = machine.arm7tdmi_block_store.headers.get(block_handle);
        let first_op_index = usize::try_from(header.first_op_index)
            .unwrap()
            .checked_add(block_op_offset)
            .unwrap();
        machine
            .arm7tdmi_block_store
            .ops
            .graph_memory_tail_direct_safe_run_op_count(first_op_index)
            .unwrap()
    }

    #[test]
    fn work_ram_block_lookup_lanes_reserve_full_slot_capacity_up_front() {
        let block_store = GbaMachineArm7tdmiBlockStore::new();

        assert!(
            block_store.thumb_iwram.block_handles.capacity()
                >= block_store
                    .thumb_iwram
                    .slot_count_for_byte_len(GBA_IWRAM_BYTE_COUNT)
        );
        assert!(
            block_store.arm_iwram.block_handles.capacity()
                >= block_store
                    .arm_iwram
                    .slot_count_for_byte_len(GBA_IWRAM_BYTE_COUNT)
        );
        assert!(
            block_store.thumb_ewram.block_handles.capacity()
                >= block_store
                    .thumb_ewram
                    .slot_count_for_byte_len(GBA_EWRAM_BYTE_COUNT)
        );
        assert!(
            block_store.arm_ewram.block_handles.capacity()
                >= block_store
                    .arm_ewram
                    .slot_count_for_byte_len(GBA_EWRAM_BYTE_COUNT)
        );
        assert!(block_store.headers.capacity() >= block_store.work_ram_reserved_page_count().saturating_add(1));
        assert!(
            block_store.ops.capacity()
                >= block_store
                    .work_ram_reserved_page_count()
                    .saturating_mul(super::GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT)
        );
        assert!(block_store.builder_ops.capacity() >= super::GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT);
    }

    #[test]
    fn cartridge_load_reserves_bounded_rom_block_capacity() {
        let mut machine = GbaMachine::new().unwrap();
        let rom_bytes = build_test_cartridge_rom();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        let reserved_byte_count = (rom_bytes.len() as u32).min(GBA_ARM7TDMI_INITIAL_ROM_BLOCK_RESERVE_BYTE_COUNT);
        assert!(
            machine.arm7tdmi_block_store.thumb_rom.block_handles.capacity()
                >= machine
                    .arm7tdmi_block_store
                    .thumb_rom
                    .slot_count_for_byte_len(reserved_byte_count)
        );
        assert!(
            machine.arm7tdmi_block_store.arm_rom.block_handles.capacity()
                >= machine
                    .arm7tdmi_block_store
                    .arm_rom
                    .slot_count_for_byte_len(reserved_byte_count)
        );
    }

    #[test]
    fn shared_common_visible_rom_block_cache_reuses_conservative_block_metadata_across_machines() {
        let shared_rom_block_cache = Arc::new(GbaMachineArm7tdmiSharedRomBlockCache::new());
        let rom_bytes = build_test_cartridge_rom_with_entry_word(0x1C49_1C00);
        let mut first_machine = GbaMachine::new().unwrap();
        let mut second_machine = GbaMachine::new().unwrap();
        first_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        second_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        first_machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));
        second_machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));
        first_machine.set_arm7tdmi_performance_counters_enabled(true);
        second_machine.set_arm7tdmi_performance_counters_enabled(true);

        let first_instruction = first_machine
            .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
            .unwrap();
        let second_instruction = second_machine
            .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
            .unwrap();

        assert_eq!(first_instruction.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_1C00));
        assert_eq!(second_instruction.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_1C00));
        assert_eq!(shared_rom_block_cache.thumb_rom.cached_entry_count(), 1);
        assert_eq!(first_machine.cached_arm7tdmi_block_count(), 1);
        assert_eq!(second_machine.cached_arm7tdmi_block_count(), 1);
        assert_eq!(
            first_machine
                .arm7tdmi_performance_counters()
                .rom_block_compile_attempt_count(),
            1
        );
        assert_eq!(
            second_machine
                .arm7tdmi_performance_counters()
                .rom_block_compile_attempt_count(),
            0
        );
    }

    #[test]
    fn graph_warmup_candidate_can_upgrade_existing_shared_rom_block_past_default_compile_limit() {
        let shared_rom_block_cache = Arc::new(GbaMachineArm7tdmiSharedRomBlockCache::new());
        let mut rom_bytes = build_test_cartridge_rom();
        for instruction_offset in (0..96).step_by(2) {
            rom_bytes[instruction_offset..instruction_offset + 2].copy_from_slice(&0x1C00u16.to_le_bytes());
        }
        let mut machine = GbaMachine::new().unwrap();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));

        machine
            .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
            .unwrap();
        assert_eq!(
            cached_rom_block_op_count(&machine, 0x0800_0000, ArmExecutionMode::Thumb),
            super::GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT as u16
        );

        let warmed = machine
            .warm_arm7tdmi_rom_block_cache_for_execution_candidate(GbaMachineArm7tdmiRomBlockWarmupCandidate::new(0x0800_0000, ArmExecutionMode::Thumb, 32))
            .unwrap();

        assert!(warmed);
        assert_eq!(cached_rom_block_op_count(&machine, 0x0800_0000, ArmExecutionMode::Thumb), 32);
        assert_eq!(shared_rom_block_cache.thumb_rom.cached_entry_count(), 1);
    }

    #[test]
    fn committed_rom_block_cache_aliases_can_enter_at_interior_instruction_addresses() {
        let mut rom_bytes = build_test_cartridge_rom();
        rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x1C49u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0x1C92u16.to_le_bytes());
        let mut machine = GbaMachine::new().unwrap();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        machine
            .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
            .unwrap();
        machine.arm7tdmi_active_block_cursor = Default::default();
        let interior_instruction = machine
            .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0004)
            .unwrap();

        assert_eq!(interior_instruction.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_1C92));
        assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
    }

    #[test]
    fn graph_warmup_candidate_marks_existing_aliased_block_from_candidate_address() {
        let mut rom_bytes = build_test_cartridge_rom();
        for instruction_offset in (0..16).step_by(2) {
            rom_bytes[instruction_offset..instruction_offset + 2].copy_from_slice(&0x1C00u16.to_le_bytes());
        }
        let mut machine = GbaMachine::new().unwrap();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        machine
            .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
            .unwrap();
        assert_eq!(machine.cached_arm7tdmi_block_count(), 1);

        let warmed = machine
            .warm_arm7tdmi_rom_block_cache_for_execution_candidate(GbaMachineArm7tdmiRomBlockWarmupCandidate::new(0x0800_0002, ArmExecutionMode::Thumb, 2))
            .unwrap();

        assert!(warmed);
        assert_eq!(machine.cached_arm7tdmi_block_count(), 1);
        assert_eq!(
            machine
                .arm7tdmi_block_store
                .ops
                .graph_runtime_safe_run_op_counts[0..3],
            [0, 2, 1]
        );
    }

    #[test]
    fn graph_memory_tail_warmup_reports_entry_direct_safe_memory_run_count() {
        let shared_rom_block_cache = Arc::new(GbaMachineArm7tdmiSharedRomBlockCache::new());
        let mut rom_bytes = build_test_cartridge_rom();
        rom_bytes[0..2].copy_from_slice(&0x6800u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x6001u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0x1C49u16.to_le_bytes());
        let mut machine = GbaMachine::new().unwrap();
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));

        let outcome = machine
            .warm_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
                GbaMachineArm7tdmiRomBlockWarmupCandidate::new(0x0800_0000, ArmExecutionMode::Thumb, 2).with_memory_effect_start(),
            )
            .unwrap();

        assert!(outcome.warmed());
        assert_eq!(outcome.direct_safe_memory_plan_run_op_count(), 2);
        assert_eq!(
            cached_rom_block_graph_memory_tail_direct_safe_run_count(&machine, 0x0800_0000, ArmExecutionMode::Thumb, 0),
            2
        );
        assert_eq!(
            machine
                .arm7tdmi_block_store
                .graph_memory_tail_direct_safe_run_op_count(0x0800_0000, ArmExecutionMode::Thumb),
            2
        );
        assert_eq!(
            machine
                .arm7tdmi_block_store
                .graph_memory_tail_direct_safe_run_op_count(0x0800_0002, ArmExecutionMode::Thumb),
            1
        );
        assert_eq!(
            machine
                .arm7tdmi_block_store
                .ops
                .graph_runtime_safe_run_op_counts[0..3],
            [2, 1, 0]
        );
        let entry_probe = machine
            .graph_warmup_probe_for_execution_address(ArmExecutionMode::Thumb, 0x0800_0000)
            .unwrap();
        assert!(entry_probe.cached_block_present());
        assert_eq!(entry_probe.runtime_safe_active_tail_op_count(), 3);
        assert_eq!(entry_probe.direct_safe_memory_plan_run_op_count(), 2);
        assert_eq!(entry_probe.graph_runtime_safe_run_op_count(), 2);
        assert_eq!(entry_probe.graph_memory_tail_direct_safe_run_op_count(), 2);
        assert_eq!(entry_probe.recorded_graph_memory_tail_direct_safe_run_op_count(), 2);
        machine.clear_active_arm7tdmi_block_cursor();
        let activated_tail_cursor = machine
            .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, 0x0800_0000)
            .unwrap()
            .unwrap();
        assert_eq!(activated_tail_cursor.instruction_address(), 0x0800_0000);
        assert_eq!(activated_tail_cursor.remaining_runtime_safe_op_count(), 3);
        assert_eq!(activated_tail_cursor.graph_runtime_safe_run_op_count(), 2);
        assert_eq!(activated_tail_cursor.graph_memory_tail_direct_safe_run_op_count(), 2);
        assert_eq!(
            cached_rom_block_graph_memory_tail_direct_safe_run_count(&machine, 0x0800_0000, ArmExecutionMode::Thumb, 1),
            1
        );
        assert_eq!(
            cached_rom_block_graph_memory_tail_direct_safe_run_count(&machine, 0x0800_0000, ArmExecutionMode::Thumb, 2),
            0
        );

        let mut second_machine = GbaMachine::new().unwrap();
        second_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        second_machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));
        second_machine
            .cached_arm7tdmi_block_decoded_instruction_for_execution(None, ArmExecutionMode::Thumb, 0x0800_0000)
            .unwrap();

        assert_eq!(
            cached_rom_block_graph_memory_tail_direct_safe_run_count(&second_machine, 0x0800_0000, ArmExecutionMode::Thumb, 0),
            2
        );
        assert_eq!(
            second_machine
                .arm7tdmi_block_store
                .graph_memory_tail_direct_safe_run_op_count(0x0800_0000, ArmExecutionMode::Thumb),
            2
        );
        assert_eq!(
            second_machine
                .arm7tdmi_block_store
                .graph_memory_tail_direct_safe_run_op_count(0x0800_0002, ArmExecutionMode::Thumb),
            1
        );
        assert_eq!(
            cached_rom_block_graph_memory_tail_direct_safe_run_count(&second_machine, 0x0800_0000, ArmExecutionMode::Thumb, 1),
            1
        );
        assert_eq!(
            second_machine
                .arm7tdmi_block_store
                .ops
                .graph_runtime_safe_run_op_counts[0..3],
            [2, 1, 0]
        );

        second_machine
            .arm7tdmi_block_store
            .ops
            .graph_memory_tail_direct_safe_run_op_counts[1] = 99;
        let active_tail_cursor = second_machine
            .active_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, 0x0800_0002)
            .unwrap();
        assert_eq!(
            second_machine.graph_memory_tail_direct_safe_run_op_count_for_active_tail_cursor(active_tail_cursor),
            1
        );
    }

    #[test]
    fn committed_block_ops_live_in_parallel_slabs() {
        let mut block_store = GbaMachineArm7tdmiBlockStore::new();
        block_store.push_builder_op(DecodedBlockOp::from_decoded_instruction(
            0x0200_0000,
            CachedDecodedInstruction {
                raw_opcode_bits: 0xE280_0001,
                handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
                flags: DecodedInstructionFlags::default(),
                timing_kind: DecodedTimingKind::Ordinary,
                memory_kind: DecodedMemoryKind::RegisterOnly,
                arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
            },
        ));
        block_store.push_builder_op(DecodedBlockOp::from_decoded_instruction(
            0x0200_0004,
            CachedDecodedInstruction {
                raw_opcode_bits: 0xE281_1001,
                handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
                flags: DecodedInstructionFlags::default(),
                timing_kind: DecodedTimingKind::Ordinary,
                memory_kind: DecodedMemoryKind::RegisterOnly,
                arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
            },
        ));

        let handle = block_store
            .commit_builder_block(
                0x0200_0000,
                ArmExecutionMode::Arm,
                Arm7tdmiBlockLaneSelector::ArmEwram,
                0,
                1,
                Arm7tdmiBlockExitKind::ConservativeBoundary,
            )
            .unwrap();
        let header = *block_store.headers.get(handle);

        assert_eq!(header.first_op_index, 0);
        assert_eq!(header.op_count, 2);
        assert_eq!(block_store.ops.instruction_addresses.len(), 2);
        assert_eq!(block_store.ops.raw_opcode_bits.len(), 2);
        assert_eq!(block_store.ops.handler_kinds.len(), 2);
        assert_eq!(block_store.ops.register_only_internal_wait_kinds.len(), 2);
        assert_eq!(block_store.ops.memory_plan_kinds.len(), 2);
        assert_eq!(block_store.ops.instruction_fetch_timing_plans.len(), 2);
        assert_eq!(block_store.ops.flags.len(), 2);
        assert_eq!(block_store.ops.timing_kinds.len(), 2);
        assert_eq!(block_store.ops.memory_kinds.len(), 2);
        assert_eq!(block_store.ops.arm_block_data_transfer_opcodes.len(), 2);
        assert_eq!(block_store.ops.thumb_block_data_transfer_opcodes.len(), 2);
        assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts.len(), 2);
        assert_eq!(block_store.ops.register_only_run_op_counts.len(), 2);
        assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts.len(), 2);
        assert_eq!(block_store.ops.graph_runtime_safe_run_op_counts.len(), 2);
        assert_eq!(block_store.ops.instruction_addresses[0], 0x0200_0000);
        assert_eq!(block_store.ops.instruction_addresses[1], 0x0200_0004);
        assert_eq!(block_store.ops.raw_opcode_bits[0], 0xE280_0001);
        assert_eq!(block_store.ops.raw_opcode_bits[1], 0xE281_1001);
        assert_eq!(
            block_store.ops.register_only_internal_wait_kinds[0],
            GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::None
        );
        assert_eq!(
            block_store.ops.register_only_internal_wait_kinds[1],
            GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::None
        );
        assert_eq!(block_store.ops.memory_plan_kinds[0], GbaMachineArm7tdmiBlockMemoryPlanKind::None);
        assert_eq!(block_store.ops.memory_plan_kinds[1], GbaMachineArm7tdmiBlockMemoryPlanKind::None);
        assert_eq!(
            block_store.ops.instruction_fetch_timing_plans[0],
            GbaMachineArm7tdmiInstructionFetchTimingPlan::new(GbaMachineArm7tdmiAccessRegion::Ewram, ArmExecutionMode::Arm)
        );
        assert_eq!(
            block_store.ops.instruction_fetch_timing_plans[1],
            GbaMachineArm7tdmiInstructionFetchTimingPlan::new(GbaMachineArm7tdmiAccessRegion::Ewram, ArmExecutionMode::Arm)
        );
        assert_eq!(block_store.ops.register_only_run_op_counts[0], 2);
        assert_eq!(block_store.ops.register_only_run_op_counts[1], 1);
        assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts[0], 0);
        assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts[1], 0);
        assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[0], 2);
        assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[1], 1);
        assert_eq!(header.execution_region_proof.generation_stamp(), 1);
        assert_eq!(
            header
                .execution_region_proof
                .local_address_range()
                .start_address(),
            0
        );
        assert_eq!(header.execution_region_proof.local_address_range().byte_count(), 8);
        assert!(header.execution_region_proof.flags().direct_instruction_fetch());
        assert!(
            header
                .execution_region_proof
                .flags()
                .side_effect_free_instruction_fetch()
        );
        assert!(
            header
                .execution_region_proof
                .flags()
                .invalidated_by_work_ram_write()
        );
        assert!(!header.execution_region_proof.flags().waitstate_sensitive());
    }

    #[test]
    fn committed_block_execution_region_proof_rejects_stale_work_ram_generation() {
        let mut block_store = GbaMachineArm7tdmiBlockStore::new();
        block_store.push_builder_op(DecodedBlockOp::from_decoded_instruction(
            0x0200_0000,
            CachedDecodedInstruction {
                raw_opcode_bits: 0xE280_0001,
                handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
                flags: DecodedInstructionFlags::default(),
                timing_kind: DecodedTimingKind::Ordinary,
                memory_kind: DecodedMemoryKind::RegisterOnly,
                arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
            },
        ));
        block_store.push_builder_op(DecodedBlockOp::from_decoded_instruction(
            0x0200_0004,
            CachedDecodedInstruction {
                raw_opcode_bits: 0xE281_1001,
                handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
                flags: DecodedInstructionFlags::default(),
                timing_kind: DecodedTimingKind::Ordinary,
                memory_kind: DecodedMemoryKind::RegisterOnly,
                arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
            },
        ));

        let handle = block_store
            .commit_builder_block(
                0x0200_0000,
                ArmExecutionMode::Arm,
                Arm7tdmiBlockLaneSelector::ArmEwram,
                0,
                1,
                Arm7tdmiBlockExitKind::ConservativeBoundary,
            )
            .unwrap();

        let mut active_block_cursor = Default::default();
        assert!(
            block_store
                .begin_block_cursor(&mut active_block_cursor, handle)
                .is_some()
        );

        block_store.invalidate_work_ram_write(0x0200_0000, emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth::Word);

        assert!(
            block_store
                .begin_block_cursor(&mut active_block_cursor, handle)
                .is_none()
        );
        assert!(!active_block_cursor.is_active());
    }

    #[test]
    fn trusted_run_advance_carries_validated_active_tail_cursor() {
        let mut block_store = GbaMachineArm7tdmiBlockStore::new();
        let block_op = |instruction_address, raw_opcode_bits| {
            DecodedBlockOp::from_decoded_instruction(
                instruction_address,
                CachedDecodedInstruction {
                    raw_opcode_bits,
                    handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
                    flags: DecodedInstructionFlags::default(),
                    timing_kind: DecodedTimingKind::Ordinary,
                    memory_kind: DecodedMemoryKind::RegisterOnly,
                    arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                    thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
                },
            )
        };
        block_store.push_builder_op(block_op(0x0200_0000, 0xE280_0001));
        block_store.push_builder_op(block_op(0x0200_0004, 0xE281_1001));
        block_store.push_builder_op(block_op(0x0200_0008, 0xE282_2001));
        block_store.push_builder_op(block_op(0x0200_000C, 0xE283_3001));

        let handle = block_store
            .commit_builder_block(
                0x0200_0000,
                ArmExecutionMode::Arm,
                Arm7tdmiBlockLaneSelector::ArmEwram,
                0,
                1,
                Arm7tdmiBlockExitKind::ConservativeBoundary,
            )
            .unwrap();

        let mut active_block_cursor = Default::default();
        assert!(
            block_store
                .begin_block_cursor(&mut active_block_cursor, handle)
                .is_some()
        );
        assert_eq!(active_block_cursor.next_op_offset, 1);
        let header = block_store.headers.get(handle);
        let active_block_tail_cursor = block_store
            .ops
            .active_block_tail_cursor(active_block_cursor, 1, active_block_cursor.next_op_offset, header)
            .unwrap();
        let carried_one_step_tail_cursor = active_block_tail_cursor
            .trusted_next_tail_cursor_after_one_op()
            .unwrap();
        assert_eq!(carried_one_step_tail_cursor.instruction_address(), 0x0200_0008);
        let carried_two_step_tail_cursor = carried_one_step_tail_cursor
            .trusted_next_tail_cursor_after_one_op()
            .unwrap();
        assert_eq!(carried_two_step_tail_cursor.instruction_address(), 0x0200_000C);
        let mut partial_active_block_cursor = active_block_cursor;
        let partial_next_tail_cursor = block_store
            .advance_active_block_tail_cursor_after_trusted_run(&mut partial_active_block_cursor, active_block_tail_cursor, 1)
            .unwrap()
            .unwrap();
        assert_eq!(partial_active_block_cursor.next_op_offset, 2);
        assert_eq!(partial_next_tail_cursor.instruction_address(), 0x0200_0008);
        assert_eq!(
            partial_next_tail_cursor
                .trusted_next_tail_cursor_after_one_op()
                .unwrap()
                .instruction_address(),
            0x0200_000C
        );
        let one_op_run = block_store
            .peek_active_block_tail_run(active_block_cursor, active_block_tail_cursor, 1)
            .unwrap();
        assert_eq!(one_op_run.op_count(), 1);
        let trusted_next_tail_cursor = one_op_run
            .trusted_next_tail_cursor_after_full_run()
            .unwrap()
            .unwrap();
        assert_eq!(trusted_next_tail_cursor.instruction_address(), 0x0200_0008);
        let run = block_store
            .peek_active_block_tail_run(active_block_cursor, active_block_tail_cursor, 2)
            .unwrap();
        assert_eq!(run.op_count(), 2);
        assert_eq!(run.run_op(1).unwrap().raw_opcode_bits(), 0xE282_2001);
        assert_eq!(
            run.trusted_next_tail_cursor_after_full_run()
                .unwrap()
                .unwrap()
                .instruction_address(),
            0x0200_000C
        );

        let next_tail_cursor = block_store
            .advance_active_block_tail_cursor_after_trusted_full_run(
                &mut active_block_cursor,
                active_block_tail_cursor,
                one_op_run.op_count(),
                Some(trusted_next_tail_cursor),
            )
            .unwrap()
            .unwrap();
        assert_eq!(active_block_cursor.next_op_offset, 2);
        assert_eq!(next_tail_cursor.instruction_address(), 0x0200_0008);

        let final_tail_cursor = block_store
            .advance_active_block_tail_cursor_after_trusted_run(&mut active_block_cursor, next_tail_cursor, 1)
            .unwrap()
            .unwrap();
        assert_eq!(final_tail_cursor.instruction_address(), 0x0200_000C);
        assert!(
            block_store
                .advance_active_block_tail_cursor_after_trusted_run(&mut active_block_cursor, final_tail_cursor, 1)
                .unwrap()
                .is_none()
        );
        assert!(!active_block_cursor.is_active());
    }

    #[test]
    fn trusted_register_only_run_uses_carried_tail_cursor_metadata() {
        let mut block_store = GbaMachineArm7tdmiBlockStore::new();
        let block_op = |instruction_address, raw_opcode_bits| {
            DecodedBlockOp::from_decoded_instruction(
                instruction_address,
                CachedDecodedInstruction {
                    raw_opcode_bits,
                    handler_kind: DecodedHandlerKind::ArmDataProcessingImmediate,
                    flags: DecodedInstructionFlags::default(),
                    timing_kind: DecodedTimingKind::Ordinary,
                    memory_kind: DecodedMemoryKind::RegisterOnly,
                    arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                    thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
                },
            )
        };
        block_store.push_builder_op(block_op(0x0200_0000, 0xE280_0001));
        block_store.push_builder_op(block_op(0x0200_0004, 0xE281_1001));
        block_store.push_builder_op(block_op(0x0200_0008, 0xE282_2001));

        let handle = block_store
            .commit_builder_block(
                0x0200_0000,
                ArmExecutionMode::Arm,
                Arm7tdmiBlockLaneSelector::ArmEwram,
                0,
                1,
                Arm7tdmiBlockExitKind::ConservativeBoundary,
            )
            .unwrap();
        let mut active_block_cursor = Default::default();
        assert!(
            block_store
                .begin_block_cursor(&mut active_block_cursor, handle)
                .is_some()
        );
        let header = block_store.headers.get(handle);
        let active_block_tail_cursor = block_store
            .ops
            .active_block_tail_cursor(active_block_cursor, 1, active_block_cursor.next_op_offset, header)
            .unwrap();

        let trusted_run = active_block_tail_cursor.trusted_register_only_run(8).unwrap();
        assert_eq!(trusted_run.first_block_op_index(), 1);
        assert_eq!(trusted_run.op_count(), 2);
        assert_eq!(trusted_run.run_op(0).unwrap().raw_opcode_bits(), 0xE281_1001);
        assert_eq!(trusted_run.run_op(1).unwrap().raw_opcode_bits(), 0xE282_2001);
        assert_eq!(trusted_run.trusted_next_tail_cursor_after_full_run(), None);
        assert_eq!(trusted_run.execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(trusted_run.handler_kind(), DecodedHandlerKind::ArmDataProcessingImmediate);
    }

    #[test]
    fn register_only_run_counts_stop_at_handler_family_changes() {
        let mut block_store = GbaMachineArm7tdmiBlockStore::new();
        let block_op = |instruction_address, raw_opcode_bits, handler_kind| {
            DecodedBlockOp::from_decoded_instruction(
                instruction_address,
                CachedDecodedInstruction {
                    raw_opcode_bits,
                    handler_kind,
                    flags: DecodedInstructionFlags::default(),
                    timing_kind: DecodedTimingKind::Ordinary,
                    memory_kind: DecodedMemoryKind::RegisterOnly,
                    arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                    thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
                },
            )
        };

        block_store.push_builder_op(block_op(0x0200_0000, 0xE280_0001, DecodedHandlerKind::ArmDataProcessingImmediate));
        block_store.push_builder_op(block_op(0x0200_0004, 0xE081_1002, DecodedHandlerKind::ArmDataProcessingRegister));
        block_store.push_builder_op(block_op(0x0200_0008, 0xE082_2003, DecodedHandlerKind::ArmDataProcessingRegister));

        block_store
            .commit_builder_block(
                0x0200_0000,
                ArmExecutionMode::Arm,
                Arm7tdmiBlockLaneSelector::ArmEwram,
                0,
                1,
                Arm7tdmiBlockExitKind::ConservativeBoundary,
            )
            .unwrap();

        assert_eq!(block_store.ops.register_only_run_op_counts[0], 1);
        assert_eq!(block_store.ops.register_only_run_op_counts[1], 2);
        assert_eq!(block_store.ops.register_only_run_op_counts[2], 1);
    }

    #[test]
    fn runtime_safe_active_tail_counts_are_preclassified_per_block_op() {
        let mut block_store = GbaMachineArm7tdmiBlockStore::new();
        let block_op = |instruction_address, raw_opcode_bits, handler_kind, memory_kind| {
            DecodedBlockOp::from_decoded_instruction(
                instruction_address,
                CachedDecodedInstruction {
                    raw_opcode_bits,
                    handler_kind,
                    flags: DecodedInstructionFlags::default(),
                    timing_kind: DecodedTimingKind::Ordinary,
                    memory_kind,
                    arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                    thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
                },
            )
        };

        block_store.push_builder_op(block_op(
            0x0800_0000,
            0x1C00,
            DecodedHandlerKind::ThumbDataProcessing,
            DecodedMemoryKind::RegisterOnly,
        ));
        block_store.push_builder_op(block_op(
            0x0800_0002,
            0x6800,
            DecodedHandlerKind::ThumbLoadStore,
            DecodedMemoryKind::SingleMemoryAccess,
        ));
        block_store.push_builder_op(block_op(
            0x0800_0004,
            0x1C49,
            DecodedHandlerKind::ThumbDataProcessing,
            DecodedMemoryKind::RegisterOnly,
        ));
        block_store.push_builder_op(block_op(
            0x0800_0006,
            0x6001,
            DecodedHandlerKind::ThumbLoadStore,
            DecodedMemoryKind::SingleMemoryAccess,
        ));
        block_store.push_builder_op(block_op(
            0x0800_0008,
            0x1C92,
            DecodedHandlerKind::ThumbDataProcessing,
            DecodedMemoryKind::RegisterOnly,
        ));

        block_store
            .commit_builder_block(
                0x0800_0000,
                ArmExecutionMode::Thumb,
                Arm7tdmiBlockLaneSelector::ThumbRom,
                0,
                1,
                Arm7tdmiBlockExitKind::ConservativeBoundary,
            )
            .unwrap();

        assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[0], 5);
        assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[1], 4);
        assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[2], 3);
        assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[3], 2);
        assert_eq!(block_store.ops.runtime_safe_active_tail_op_counts[4], 1);
    }

    #[test]
    fn direct_safe_memory_plan_run_counts_preclassify_contiguous_supported_memory_plans() {
        let mut block_store = GbaMachineArm7tdmiBlockStore::new();
        let block_op = |instruction_address, raw_opcode_bits, handler_kind, memory_kind| {
            DecodedBlockOp::from_decoded_instruction(
                instruction_address,
                CachedDecodedInstruction {
                    raw_opcode_bits,
                    handler_kind,
                    flags: DecodedInstructionFlags::default(),
                    timing_kind: DecodedTimingKind::Ordinary,
                    memory_kind,
                    arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
                    thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
                },
            )
        };

        block_store.push_builder_op(block_op(
            0x0800_0000,
            0x6800,
            DecodedHandlerKind::ThumbLoadStore,
            DecodedMemoryKind::SingleMemoryAccess,
        ));
        block_store.push_builder_op(block_op(
            0x0800_0002,
            0x6001,
            DecodedHandlerKind::ThumbLoadStore,
            DecodedMemoryKind::SingleMemoryAccess,
        ));
        block_store.push_builder_op(block_op(
            0x0800_0004,
            0x1C49,
            DecodedHandlerKind::ThumbDataProcessing,
            DecodedMemoryKind::RegisterOnly,
        ));
        block_store.push_builder_op(block_op(
            0x0800_0006,
            0xC306,
            DecodedHandlerKind::ThumbBlockDataTransfer,
            DecodedMemoryKind::BlockMemoryAccess,
        ));

        block_store
            .commit_builder_block(
                0x0800_0000,
                ArmExecutionMode::Thumb,
                Arm7tdmiBlockLaneSelector::ThumbRom,
                0,
                1,
                Arm7tdmiBlockExitKind::ConservativeBoundary,
            )
            .unwrap();

        assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts[0], 2);
        assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts[1], 1);
        assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts[2], 0);
        assert_eq!(block_store.ops.direct_safe_memory_plan_run_op_counts[3], 1);
    }

    #[test]
    fn register_only_internal_wait_kinds_preclassify_opcode_shapes() {
        let block_op = |raw_opcode_bits, handler_kind| DecodedBlockOp {
            raw_opcode_bits,
            handler_kind,
            flags: DecodedInstructionFlags::default(),
            timing_kind: DecodedTimingKind::Ordinary,
            memory_kind: DecodedMemoryKind::RegisterOnly,
            arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
            thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
            instruction_address: 0x0800_0000,
        };

        assert_eq!(
            GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op(block_op(0xE1A0_1210, DecodedHandlerKind::ArmDataProcessingRegister)),
            GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ArmRegisterShift
        );
        assert_eq!(
            GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op(block_op(0xE001_0392, DecodedHandlerKind::ArmMultiply)),
            GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ArmMultiply
        );
        assert_eq!(
            GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op(block_op(0x4091, DecodedHandlerKind::ThumbRegisterOperation)),
            GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ThumbRegisterShift
        );
        assert_eq!(
            GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op(block_op(0x4351, DecodedHandlerKind::ThumbRegisterOperation)),
            GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ThumbMultiply
        );
        assert_eq!(
            GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op(block_op(0xE280_0001, DecodedHandlerKind::ArmDataProcessingImmediate)),
            GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::None
        );
    }

    #[test]
    fn memory_plan_kinds_preclassify_load_shapes_without_allocating_side_plans() {
        let block_op = |raw_opcode_bits, handler_kind| DecodedBlockOp {
            raw_opcode_bits,
            handler_kind,
            flags: DecodedInstructionFlags::default(),
            timing_kind: DecodedTimingKind::Ordinary,
            memory_kind: DecodedMemoryKind::SingleMemoryAccess,
            arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode::default(),
            thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode::default(),
            instruction_address: 0x0800_0000,
        };

        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0xE590_1000, DecodedHandlerKind::ArmSingleDataTransfer)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
        );
        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0xE792_1003, DecodedHandlerKind::ArmSingleDataTransfer)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
        );
        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0xE1D0_10F0, DecodedHandlerKind::ArmHalfwordSignedDataTransfer)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
        );
        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0xE195_60D7, DecodedHandlerKind::ArmHalfwordSignedDataTransfer)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset
        );
        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x4902, DecodedHandlerKind::ThumbLoadStore)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad
        );
        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x69D1, DecodedHandlerKind::ThumbLoadStore)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
        );
        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x58D1, DecodedHandlerKind::ThumbLoadStore)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset
        );
        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x6051, DecodedHandlerKind::ThumbLoadStore)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
        );
        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x71D1, DecodedHandlerKind::ThumbLoadStore)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
        );
        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x81D1, DecodedHandlerKind::ThumbLoadStore)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
        );
        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x50D1, DecodedHandlerKind::ThumbLoadStore)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
        );
        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x54D1, DecodedHandlerKind::ThumbLoadStore)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
        );
        assert_eq!(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op(0x52D1, DecodedHandlerKind::ThumbLoadStore)),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
        );
    }
}
