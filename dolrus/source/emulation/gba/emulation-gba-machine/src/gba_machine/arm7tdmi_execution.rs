use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmBlockDataTransferBaseWriteback, Arm7tdmiArmBlockDataTransferExecutionOutcome, Arm7tdmiArmBlockDataTransferOpcode,
    Arm7tdmiArmBlockDataTransferRegisterWalkPlan, Arm7tdmiArmHalfwordSignedDataTransferOffset, Arm7tdmiArmHalfwordSignedDataTransferOpcode,
    Arm7tdmiArmLoadStoreExecutionOutcome, Arm7tdmiArmOpcodeExecutionOutcome, Arm7tdmiArmOpcodeFamily, Arm7tdmiArmSingleDataTransferOffset,
    Arm7tdmiArmSingleDataTransferOpcode, Arm7tdmiDecodedArmBlockDataTransferOpcode, Arm7tdmiDecodedThumbBlockDataTransferOpcode, Arm7tdmiMemory,
    Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferBaseWriteback, Arm7tdmiThumbBlockDataTransferExecutionOutcome,
    Arm7tdmiThumbBlockDataTransferOpcode, Arm7tdmiThumbBlockDataTransferRegisterWalkPlan, Arm7tdmiThumbLoadStoreExecutionOutcome, Arm7tdmiThumbLoadStoreOpcode,
    Arm7tdmiThumbLoadStoreOperation, Arm7tdmiThumbOpcodeExecutionOutcome, Arm7tdmiThumbOpcodeFamily, decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode,
    decode_arm7tdmi_arm_single_data_transfer_opcode, decode_arm7tdmi_thumb_load_store_opcode, execute_decoded_arm7tdmi_arm_block_data_transfer_opcode,
    execute_decoded_arm7tdmi_thumb_block_data_transfer_opcode, try_execute_arm7tdmi_arm_opcode, try_execute_arm7tdmi_arm_opcode_in_family,
    try_execute_arm7tdmi_thumb_opcode, try_execute_arm7tdmi_thumb_opcode_in_family,
};
use emulation_arm_core::{
    ARM_GENERAL_REGISTER_COUNT, ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmCondition, ArmExecutionMode,
    ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile,
};
use emulation_arm_interpreter::{
    ArmBranchExecutionOutcome, ArmDataProcessingExecutionOutcome, ArmExceptionKind, ThumbBranchExecutionOutcome, ThumbRegisterOperationExecutionOutcome,
    evaluate_arm_shifted_register_operand, prepare_program_counter_for_control_transfer, should_execute_arm_opcode, try_execute_arm_branch_opcode,
    try_execute_arm_data_processing_immediate_opcode, try_execute_arm_data_processing_register_opcode, try_execute_arm_multiply_opcode,
    try_execute_arm_program_status_transfer_opcode, try_execute_thumb_address_operation_opcode, try_execute_thumb_branch_opcode,
    try_execute_thumb_data_processing_opcode, try_execute_thumb_register_operation_opcode,
};
use emulation_common_effect_graph::EffectGraphBulkMemoryPlanKind;
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaControl, GbaDmaTransferTiming};
use emulation_gba_firmware::{GBA_FIRMWARE_HLE_IRQ_HANDLER_PREFETCH_WORD, GBA_FIRMWARE_HLE_IRQ_RETURN_PREFETCH_WORD};
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};
use emulation_gba_memory::GbaMemoryMapDirectSafeLoadSurface;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::{
    GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiActiveBlockTailRun, GbaMachineArm7tdmiActiveBlockTailRunOp,
    GbaMachineArm7tdmiConsumedActiveBlockTailCursor,
};
use super::arm7tdmi_block_memory_plan::{
    GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies, GbaMachineArm7tdmiDirectSafeBlockMemoryEffect, GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind,
    GbaMachineArm7tdmiDirectSafeBlockMemoryPlan,
};
use super::arm7tdmi_block_store::{
    GbaMachineArm7tdmiArmRegisterOnlyEffect, GbaMachineArm7tdmiBlockMemoryPlanKind, GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
    GbaMachineArm7tdmiThumbRegisterOnlyEffect,
};
use super::arm7tdmi_bulk_memory_plan_execution::{
    GbaMachineArm7tdmiBulkMemoryPlanExecutionResult, GbaMachineArm7tdmiPreparedBulkCopyExecution, GbaMachineArm7tdmiPreparedBulkCopyRunContract,
    GbaMachineArm7tdmiPreparedBulkFillExecution, GbaMachineArm7tdmiPreparedBulkFillRunContract,
};
use super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardResult;
use super::arm7tdmi_decode_cache::{CachedDecodedInstruction, DecodedHandlerKind, DecodedMemoryKind};
use super::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedMemoryEntryKind;
use super::arm7tdmi_execution_region_facts::GbaMachineDirectSafeLoadProof;
use super::arm7tdmi_sequential_fetch_queue::GbaMachineArm7tdmiPrefetchedOpcodeState;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiGamePakPrefetchState, GbaMachineArm7tdmiInstructionCycleCounter,
    GbaMachineArm7tdmiInstructionFetchTimingPlan, GbaMachineArm7tdmiTimingSurface, arm_instruction_multiply_wait_cycle_count,
    arm_instruction_register_shift_wait_cycle_count, direct_safe_load_block_transfer_materialized_instruction_timing_outcome,
    direct_safe_load_materialized_instruction_timing_outcome, direct_safe_store_block_transfer_materialized_instruction_timing_outcome,
    direct_safe_store_materialized_instruction_timing_outcome, register_only_materialized_instruction_timing_outcome,
    thumb_instruction_multiply_wait_cycle_count, thumb_instruction_register_shift_wait_cycle_count,
};
use super::hle_software_interrupt::{decode_hle_arm_software_interrupt, decode_hle_thumb_software_interrupt};
use super::mmio_ownership::{GbaMachineOwnedMmioHalfwordKind, machine_owned_mmio_halfword_kind};
use crate::gba_machine_arm7tdmi_instruction_step::{GbaMachineArm7tdmiInstructionExecutionOutcome, GbaMachineArm7tdmiInstructionStep};
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiBlockFallbackReason, GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind, GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason,
    GbaMachineArm7tdmiPerformanceHandlerKind, GbaMachineArm7tdmiPreparedEffectBlockFallbackReason,
};

const ARM_BLOCK_DATA_TRANSFER_CLASS_MASK: u32 = 0x0E00_0000;
const ARM_BLOCK_DATA_TRANSFER_CLASS_BITS: u32 = 0x0800_0000;
const ARM_BLOCK_DATA_TRANSFER_PRE_INDEX_BIT: u32 = 1 << 24;
const ARM_BLOCK_DATA_TRANSFER_INCREMENT_ADDRESS_BIT: u32 = 1 << 23;
const ARM_BLOCK_DATA_TRANSFER_SPECIAL_REGISTER_BANK_BIT: u32 = 1 << 22;
const ARM_BLOCK_DATA_TRANSFER_WRITEBACK_BIT: u32 = 1 << 21;
const ARM_BLOCK_DATA_TRANSFER_LOAD_BIT: u32 = 1 << 20;
const ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_SHIFT: u32 = 16;
const ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_BLOCK_DATA_TRANSFER_REGISTER_LIST_MASK: u32 = 0x0000_FFFF;
const GBA_BIOS_END_ADDRESS: u32 = 0x0000_3FFF;
const GBA_HLE_BIOS_NOP_CALL_ENTRY_ADDRESS: u32 = 0x0000_0000;
const GBA_HLE_BIOS_SOFTWARE_INTERRUPT_RETURN_ADDRESS: u32 = 0x0000_01A0;
const GBA_HLE_IRQ_DISPATCH_INSTRUCTION_ADDRESS: u32 = 0x0000_0190;
const GBA_HLE_IRQ_HANDLER_ENTRY_ADDRESS: u32 = 0x0000_0184;
const GBA_HLE_IRQ_RETURN_INSTRUCTION_ADDRESS: u32 = 0x0000_0198;
const GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS: u32 = 0x0300_004C;
const GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS: u32 = 0x03FF_FFFC;
const GBA_NO_BIOS_IRQ_HANDLER_WINDOW_WORD_COUNT: u32 = 8;
const GBA_SHARED_CALLBACK_ENTRY_WORD_ADDRESS: u32 = 0x0300_0C78;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_PUSH_LINK_REGISTER_OPCODE: u32 = 0xE92D_4000;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_LINK_REGISTER_CALLBACK_RETURN_OPCODE: u32 = 0xE28F_E004;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_LOAD_CALLBACK_POINTER_OPCODE: u32 = 0xE59F_0008;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_BRANCH_TO_CALLBACK_OPCODE: u32 = 0xE12F_FF10;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_POP_LINK_REGISTER_OPCODE: u32 = 0xE8BD_4000;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_RETURN_OPCODE: u32 = 0xE12F_FF1E;
const GBA_SYNTHETIC_NO_BIOS_NOP_CALL_OPCODE: u32 = 0xE12F_FF1E;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_CALLBACK_LITERAL_OFFSET: u32 = 24;
const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_REGISTER_IE_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IE_OFFSET as u32;
const GBA_IO_REGISTER_IF_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IF_OFFSET as u32;
const GBA_IO_REGISTER_IME_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IME_OFFSET as u32;
const GBA_IO_REGISTER_WAITCNT_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_WAITCNT_OFFSET as u32;
const GBA_IO_INTERRUPT_MASK: u16 = 0x3FFF;
const GBA_IO_IME_MASK: u16 = 0x0001;
const ARM_NO_OPERATION_OPCODE: u32 = 0xE1A0_0000;
const ARM_BRANCH_EXCHANGE_LINK_REGISTER_OPCODE: u32 = 0xE12F_FF1E;
const ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_MASK: u32 = 0x0FBF_0FFF;
const ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_BITS: u32 = 0x010F_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_ANY_FIELD_REGISTER_CLASS_MASK: u32 = 0x0FB0_0FF0;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_ANY_FIELD_REGISTER_CLASS_BITS: u32 = 0x0120_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_MASK: u32 = 0x0FB0_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_BITS: u32 = 0x0320_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_MASK: u32 = 0x0FB0_FFF0;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_BITS: u32 = 0x0120_F000;
const THUMB_CONDITIONAL_BRANCH_CLASS_MASK: u32 = 0x0000_F000;
const THUMB_CONDITIONAL_BRANCH_CLASS_BITS: u32 = 0x0000_D000;
const THUMB_CONDITIONAL_BRANCH_CONDITION_MASK: u32 = 0x0000_0F00;
const ARM_PROGRAM_STATUS_TRANSFER_SAVED_STATUS_REGISTER_BIT: u32 = 1 << 22;
const ARM_PROGRAM_STATUS_TRANSFER_CONTROL_FIELD_BIT: u32 = 1 << 16;
const ARM_PROGRAM_STATUS_TRANSFER_FLAGS_FIELD_BIT: u32 = 1 << 19;
const THUMB_REGISTER_OFFSET_LOAD_STORE_CLASS_MASK: u16 = 0xF200;
const THUMB_REGISTER_OFFSET_HALFWORD_SIGNED_CLASS_BITS: u16 = 0x5200;
const THUMB_REGISTER_OFFSET_SIGNED_HALFWORD_BIT: u16 = 1 << 11;
const THUMB_REGISTER_OFFSET_SIGNED_LOAD_BIT: u16 = 1 << 10;
const ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT: usize = 16;
const THUMB_BLOCK_TRANSFER_MAX_REGISTER_COUNT: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic {
    reason: GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason,
    address: Option<u32>,
    access_width: Option<Arm7tdmiMemoryAccessWidth>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan {
    base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback,
    load_proofs: [Option<GbaMachineDirectSafeLoadProof>; THUMB_BLOCK_TRANSFER_MAX_REGISTER_COUNT],
    operation: GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation,
    register_list: u16,
    register_walk_plan: Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
    start_address: u32,
    transfer_word_count: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation {
    Load,
    Store,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiSafeIoThumbBlockStorePlan {
    base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback,
    register_list: u16,
    register_walk_plan: Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
    requires_post_instruction_dma_service: bool,
    requires_runtime_flush_after_store: bool,
    start_address: u32,
    transfer_word_count: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan {
    base_register_index: usize,
    base_writeback: Option<Arm7tdmiArmBlockDataTransferBaseWriteback>,
    load_proofs: [Option<GbaMachineDirectSafeLoadProof>; ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT],
    operation: GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation,
    register_list: u16,
    register_walk_plan: Arm7tdmiArmBlockDataTransferRegisterWalkPlan,
    start_address: u32,
    transfer_word_count: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation {
    Load,
    Store,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiSafeIoArmHalfwordStorePlan {
    address: u32,
    base_writeback: Option<GbaMachineArm7tdmiSafeIoArmBaseWriteback>,
    dependencies: GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies,
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    requires_runtime_flush_after_store: bool,
    source_register_index: usize,
    stored_value: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiSafeIoArmBaseWriteback {
    register_index: usize,
    value: u32,
}

impl GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic {
    const fn new(
        reason: GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason,
        address: Option<u32>,
        access_width: Option<Arm7tdmiMemoryAccessWidth>,
    ) -> Self {
        Self { reason, address, access_width }
    }
}

impl GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan {
    pub(super) const fn effect(self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        let effect_kind = match self.operation {
            GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation::Load => GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load,
            GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation::Store => GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
        };
        GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer,
            effect_kind,
            self.start_address,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(direct_safe_thumb_block_transfer_register_mask(self.base_writeback.register_index), false),
            self.base_writeback.register_index,
            self.written_register_mask(),
        )
    }

    const fn written_register_mask(self) -> u16 {
        let base_and_pc_mask = direct_safe_thumb_block_transfer_register_mask(self.base_writeback.register_index)
            | direct_safe_thumb_block_transfer_register_mask(ARM_PROGRAM_COUNTER_REGISTER_INDEX);
        match self.operation {
            GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation::Load => base_and_pc_mask | self.register_list,
            GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation::Store => base_and_pc_mask,
        }
    }

    fn load_proof_for_transfer(
        &self,
        transfer_index: u8,
    ) -> Result<GbaMachineDirectSafeLoadProof, DolrusError> {
        self.load_proofs
            .get(usize::from(transfer_index))
            .copied()
            .flatten()
            .ok_or_else(|| DolrusError::new("gba machine direct-safe Thumb block-transfer load plan was missing a cached load proof"))
    }
}

impl GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan {
    pub(super) const fn effect(self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        let effect_kind = match self.operation {
            GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Load => GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load,
            GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Store => GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
        };
        GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmBlockDataTransfer,
            effect_kind,
            self.start_address,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(direct_safe_block_transfer_register_mask(self.base_register_index), false),
            self.base_register_index,
            self.written_register_mask(),
        )
    }

    const fn written_register_mask(self) -> u16 {
        let pc_mask = direct_safe_block_transfer_register_mask(ARM_PROGRAM_COUNTER_REGISTER_INDEX);
        let base_writeback_mask = match self.base_writeback {
            Some(base_writeback) => direct_safe_block_transfer_register_mask(base_writeback.register_index),
            None => 0,
        };
        match self.operation {
            GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Load => pc_mask | base_writeback_mask | self.register_list,
            GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Store => pc_mask | base_writeback_mask,
        }
    }

    fn load_proof_for_transfer(
        &self,
        transfer_index: u8,
    ) -> Result<GbaMachineDirectSafeLoadProof, DolrusError> {
        self.load_proofs
            .get(usize::from(transfer_index))
            .copied()
            .flatten()
            .ok_or_else(|| DolrusError::new("gba machine direct-safe ARM block-transfer load plan was missing a cached load proof"))
    }
}

const fn empty_direct_safe_thumb_block_transfer_load_proofs() -> [Option<GbaMachineDirectSafeLoadProof>; THUMB_BLOCK_TRANSFER_MAX_REGISTER_COUNT] {
    [None; THUMB_BLOCK_TRANSFER_MAX_REGISTER_COUNT]
}

const fn empty_direct_safe_arm_block_transfer_load_proofs() -> [Option<GbaMachineDirectSafeLoadProof>; ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT] {
    [None; ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT]
}

const fn direct_safe_thumb_block_transfer_register_mask(register_index: usize) -> u16 {
    if register_index < u16::BITS as usize { 1u16 << register_index } else { 0 }
}

const fn direct_safe_block_transfer_register_mask(register_index: usize) -> u16 {
    if register_index < u16::BITS as usize { 1u16 << register_index } else { 0 }
}

const fn safe_io_thumb_register_mask(register_index: usize) -> u16 {
    if register_index < u16::BITS as usize { 1u16 << register_index } else { 0 }
}

const fn safe_io_arm_register_mask(register_index: usize) -> u16 {
    if register_index < u16::BITS as usize { 1u16 << register_index } else { 0 }
}

fn direct_safe_thumb_register_offset_load_value(
    opcode_bits: u16,
    loaded_value: u32,
) -> u32 {
    if opcode_bits & THUMB_REGISTER_OFFSET_LOAD_STORE_CLASS_MASK != THUMB_REGISTER_OFFSET_HALFWORD_SIGNED_CLASS_BITS
        || opcode_bits & THUMB_REGISTER_OFFSET_SIGNED_LOAD_BIT == 0
    {
        return loaded_value;
    }

    if opcode_bits & THUMB_REGISTER_OFFSET_SIGNED_HALFWORD_BIT == 0 {
        sign_extend_direct_safe_byte(loaded_value as u8)
    } else {
        sign_extend_direct_safe_halfword(loaded_value as u16)
    }
}

fn direct_safe_arm_halfword_signed_load_value(
    opcode_bits: u32,
    load_address: u32,
    loaded_value: u32,
) -> Result<u32, DolrusError> {
    let Some(opcode) = decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits) else {
        return Err(DolrusError::new(
            "gba machine direct-safe ARM halfword/signed load plan could not decode during execution",
        ));
    };
    Ok(match opcode {
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword { .. } => loaded_value,
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte { .. } => sign_extend_direct_safe_byte(loaded_value as u8),
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword { .. } => {
            if load_address & 1 != 0 {
                sign_extend_direct_safe_byte(loaded_value as u8)
            } else {
                sign_extend_direct_safe_halfword(loaded_value as u16)
            }
        }
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword { .. } => {
            return Err(DolrusError::new(
                "gba machine direct-safe ARM halfword/signed load plan decoded as a store during execution",
            ));
        }
    })
}

const fn direct_safe_memory_plan_missing_effect_kind(
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind
) -> Option<GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind> {
    match memory_plan_kind {
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset => Some(GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind::Load),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset => Some(GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind::Store),
        GbaMachineArm7tdmiBlockMemoryPlanKind::None
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmBlockDataTransfer
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer => None,
    }
}

pub(super) fn active_tail_cursor_is_condition_failed_arm_memory_plan(
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    program_status_register: ArmProgramStatusRegister,
) -> bool {
    if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Arm {
        return false;
    }
    if !matches!(
        active_block_tail_cursor.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset
    ) {
        return false;
    }

    !should_execute_arm_opcode(active_block_tail_cursor.decoded_instruction().raw_opcode_bits, program_status_register)
}

fn condition_failed_branch_execution_outcome(
    cached_decoded_instruction: CachedDecodedInstruction,
    execution_mode: ArmExecutionMode,
    program_status_register: ArmProgramStatusRegister,
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionOutcome>, DolrusError> {
    match (execution_mode, cached_decoded_instruction.handler_kind) {
        (ArmExecutionMode::Arm, DecodedHandlerKind::ArmBranch)
            if !should_execute_arm_opcode(cached_decoded_instruction.raw_opcode_bits, program_status_register) =>
        {
            Ok(Some(GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(
                Arm7tdmiArmOpcodeExecutionOutcome::Branch(ArmBranchExecutionOutcome::ConditionFailed),
            )))
        }
        (ArmExecutionMode::Thumb, DecodedHandlerKind::ThumbBranch)
            if thumb_branch_condition_failed(cached_decoded_instruction.raw_opcode_bits, program_status_register)? =>
        {
            Ok(Some(GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(
                Arm7tdmiThumbOpcodeExecutionOutcome::Branch(ThumbBranchExecutionOutcome::ConditionFailed),
            )))
        }
        _ => Ok(None),
    }
}

fn thumb_branch_condition_failed(
    raw_opcode_bits: u32,
    program_status_register: ArmProgramStatusRegister,
) -> Result<bool, DolrusError> {
    if raw_opcode_bits & THUMB_CONDITIONAL_BRANCH_CLASS_MASK != THUMB_CONDITIONAL_BRANCH_CLASS_BITS {
        return Ok(false);
    }

    let raw_condition_bits = ((raw_opcode_bits & THUMB_CONDITIONAL_BRANCH_CONDITION_MASK) >> 8) as u8;
    if raw_condition_bits >= ArmCondition::Always.bits() {
        return Ok(false);
    }

    Ok(!ArmCondition::from_bits(raw_condition_bits)?.is_met(program_status_register))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiSafeIoThumbStorePlan {
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    data_register_index: usize,
    dependencies: GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies,
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    requires_post_instruction_dma_service: bool,
    requires_runtime_flush_after_store: bool,
    stored_value: u32,
}

impl GbaMachineArm7tdmiSafeIoThumbBlockStorePlan {
    pub(super) const fn can_execute_in_span(self) -> bool {
        true
    }

    pub(super) const fn requires_post_instruction_dma_service(self) -> bool {
        self.requires_post_instruction_dma_service
    }

    pub(super) const fn effect(self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer,
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
            self.start_address,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(safe_io_thumb_register_mask(self.base_writeback.register_index), false),
            self.base_writeback.register_index,
            safe_io_thumb_register_mask(self.base_writeback.register_index) | safe_io_thumb_register_mask(ARM_PROGRAM_COUNTER_REGISTER_INDEX),
        )
    }
}

impl GbaMachineArm7tdmiSafeIoThumbStorePlan {
    pub(super) const fn can_execute_in_span(self) -> bool {
        true
    }

    pub(super) const fn requires_post_instruction_dma_service(self) -> bool {
        self.requires_post_instruction_dma_service
    }

    pub(super) const fn memory_plan_kind(self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        self.memory_plan_kind
    }

    pub(super) const fn effect(self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            self.memory_plan_kind(),
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
            self.address,
            self.access_width,
            self.dependencies,
            self.data_register_index,
            safe_io_thumb_register_mask(ARM_PROGRAM_COUNTER_REGISTER_INDEX),
        )
    }
}

impl GbaMachineArm7tdmiSafeIoArmHalfwordStorePlan {
    pub(super) const fn can_execute_in_span(self) -> bool {
        true
    }

    pub(super) const fn memory_plan_kind(self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        self.memory_plan_kind
    }

    pub(super) const fn effect(self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        let base_writeback_mask = match self.base_writeback {
            Some(base_writeback) => safe_io_arm_register_mask(base_writeback.register_index),
            None => 0,
        };
        GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            self.memory_plan_kind(),
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
            self.address,
            Arm7tdmiMemoryAccessWidth::Halfword,
            self.dependencies,
            self.source_register_index,
            safe_io_arm_register_mask(ARM_PROGRAM_COUNTER_REGISTER_INDEX) | base_writeback_mask,
        )
    }
}

fn direct_safe_arm_store_value(
    source_register_index: usize,
    register_value: u32,
) -> u32 {
    if source_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        register_value.wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes())
    } else {
        register_value
    }
}

fn prepared_arm_block_transfer_layout_matches_current_instruction(
    cached_decoded_instruction: CachedDecodedInstruction,
    base_register_index: u8,
    memory_effect_layout: emulation_common_effect_graph::EffectGraphMemoryEffectLayout,
) -> bool {
    if cached_decoded_instruction.handler_kind != DecodedHandlerKind::ArmBlockDataTransfer {
        return false;
    }
    let opcode_bits = cached_decoded_instruction.raw_opcode_bits;
    if opcode_bits & ARM_BLOCK_DATA_TRANSFER_CLASS_MASK != ARM_BLOCK_DATA_TRANSFER_CLASS_BITS {
        return false;
    }
    if opcode_bits & ARM_BLOCK_DATA_TRANSFER_SPECIAL_REGISTER_BANK_BIT != 0 {
        return false;
    }
    let opcode_base_register_index = ((opcode_bits & ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_MASK) >> ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_SHIFT) as u8;
    if opcode_base_register_index != base_register_index {
        return false;
    }
    if (opcode_bits & ARM_BLOCK_DATA_TRANSFER_REGISTER_LIST_MASK) as u16 != memory_effect_layout.data_register_mask() {
        return false;
    }
    let opcode_is_load = opcode_bits & ARM_BLOCK_DATA_TRANSFER_LOAD_BIT != 0;
    if opcode_is_load != memory_effect_layout.is_read_effect() {
        return false;
    }
    if (opcode_bits & ARM_BLOCK_DATA_TRANSFER_INCREMENT_ADDRESS_BIT != 0) != memory_effect_layout.block_transfer_increments_address() {
        return false;
    }
    if (opcode_bits & ARM_BLOCK_DATA_TRANSFER_PRE_INDEX_BIT != 0) != memory_effect_layout.block_transfer_pre_indexes() {
        return false;
    }
    (opcode_bits & ARM_BLOCK_DATA_TRANSFER_WRITEBACK_BIT != 0) == memory_effect_layout.block_transfer_writes_back()
}

fn prepared_thumb_block_transfer_layout_matches_current_instruction(
    cached_decoded_instruction: CachedDecodedInstruction,
    base_register_index: u8,
    memory_effect_layout: emulation_common_effect_graph::EffectGraphMemoryEffectLayout,
) -> bool {
    if cached_decoded_instruction.handler_kind != DecodedHandlerKind::ThumbBlockDataTransfer {
        return false;
    }
    let Some(decoded_block_data_transfer_opcode) = cached_decoded_instruction
        .thumb_block_data_transfer_opcode
        .decoded_opcode()
    else {
        return false;
    };
    let (opcode_is_load, opcode_base_register_index, opcode_register_list, opcode_increments_address, opcode_pre_indexes) =
        match decoded_block_data_transfer_opcode.opcode() {
            Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
            } => (true, base_register_index, register_list, increment_address, pre_index),
            Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
            } => (false, base_register_index, register_list, increment_address, pre_index),
        };

    opcode_is_load == memory_effect_layout.is_read_effect()
        && opcode_base_register_index == usize::from(base_register_index)
        && opcode_register_list == memory_effect_layout.data_register_mask()
        && opcode_increments_address == memory_effect_layout.block_transfer_increments_address()
        && opcode_pre_indexes == memory_effect_layout.block_transfer_pre_indexes()
        && (!decoded_block_data_transfer_opcode.load_skips_base_writeback()) == memory_effect_layout.block_transfer_writes_back()
}

fn sign_extend_direct_safe_byte(value: u8) -> u32 {
    i32::from(value as i8) as u32
}

fn sign_extend_direct_safe_halfword(value: u16) -> u32 {
    i32::from(value as i16) as u32
}

const fn interrupt_control_halfword_store_can_execute_in_active_tail(store_address: u32) -> bool {
    matches!(
        store_address,
        GBA_IO_REGISTER_IE_ADDRESS | GBA_IO_REGISTER_IF_ADDRESS | GBA_IO_REGISTER_IME_ADDRESS
    )
}

const fn waitcnt_halfword_store_can_execute_in_active_tail(store_address: u32) -> bool {
    store_address == GBA_IO_REGISTER_WAITCNT_ADDRESS
}

fn ppu_halfword_store_can_execute_in_active_tail(store_address: u32) -> bool {
    matches!(machine_owned_mmio_halfword_kind(store_address), Some(GbaMachineOwnedMmioHalfwordKind::Ppu))
}

fn ppu_word_store_can_execute_in_active_tail(store_address: u32) -> bool {
    let Some(upper_halfword_address) = store_address.checked_add(Arm7tdmiMemoryAccessWidth::Halfword.byte_count()) else {
        return false;
    };

    let lower_kind = machine_owned_mmio_halfword_kind(store_address);
    let upper_kind = machine_owned_mmio_halfword_kind(upper_halfword_address);
    matches!(
        (lower_kind, upper_kind),
        (Some(GbaMachineOwnedMmioHalfwordKind::Ppu), Some(GbaMachineOwnedMmioHalfwordKind::Ppu))
            | (Some(GbaMachineOwnedMmioHalfwordKind::Ppu), None)
            | (None, Some(GbaMachineOwnedMmioHalfwordKind::Ppu))
    )
}

fn safe_io_thumb_store_requires_runtime_flush_after_store(
    store_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    stored_value: u32,
) -> bool {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Halfword => {
            waitcnt_halfword_store_can_execute_in_active_tail(store_address)
                || ppu_halfword_store_can_execute_in_active_tail(store_address)
                || dma_halfword_store_requires_runtime_flush_after_store(store_address, stored_value as u16)
        }
        Arm7tdmiMemoryAccessWidth::Word => {
            ppu_word_store_can_execute_in_active_tail(store_address) || dma_word_store_requires_runtime_flush_after_store(store_address, stored_value)
        }
        Arm7tdmiMemoryAccessWidth::Byte => false,
    }
}

fn safe_io_thumb_store_requires_post_instruction_dma_service(
    store_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    stored_value: u32,
) -> bool {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Halfword => dma_halfword_store_requires_post_instruction_dma_service(store_address, stored_value as u16),
        Arm7tdmiMemoryAccessWidth::Word => dma_word_store_requires_post_instruction_dma_service(store_address, stored_value),
        Arm7tdmiMemoryAccessWidth::Byte => false,
    }
}

fn dma_halfword_store_requires_post_instruction_dma_service(
    store_address: u32,
    stored_value: u16,
) -> bool {
    let Some((channel_id, target)) = dma_halfword_store_target(store_address) else {
        return false;
    };
    if target != DmaRegisterStoreTarget::Control {
        return false;
    }
    let stored_control = GbaDmaControl::new(stored_value).masked_for_channel(channel_id);
    stored_control.enabled() && stored_control.timing() == GbaDmaTransferTiming::Immediate
}

fn dma_word_store_requires_post_instruction_dma_service(
    store_address: u32,
    stored_value: u32,
) -> bool {
    let Some((channel_id, target)) = dma_word_store_target(store_address) else {
        return false;
    };
    if target != DmaRegisterStoreTarget::Control {
        return false;
    }
    let stored_control = GbaDmaControl::new((stored_value >> 16) as u16).masked_for_channel(channel_id);
    stored_control.enabled() && stored_control.timing() == GbaDmaTransferTiming::Immediate
}

fn dma_halfword_store_requires_runtime_flush_after_store(
    store_address: u32,
    stored_value: u16,
) -> bool {
    let Some((channel_id, target)) = dma_halfword_store_target(store_address) else {
        return false;
    };
    if target == DmaRegisterStoreTarget::Setup {
        return true;
    }
    let stored_control = GbaDmaControl::new(stored_value).masked_for_channel(channel_id);
    stored_control.enabled() && stored_control.timing() != GbaDmaTransferTiming::Immediate
}

fn dma_word_store_requires_runtime_flush_after_store(
    store_address: u32,
    stored_value: u32,
) -> bool {
    let Some((channel_id, target)) = dma_word_store_target(store_address) else {
        return false;
    };
    if target == DmaRegisterStoreTarget::Setup {
        return true;
    }
    let stored_control = GbaDmaControl::new((stored_value >> 16) as u16).masked_for_channel(channel_id);
    stored_control.enabled() && stored_control.timing() != GbaDmaTransferTiming::Immediate
}

const THUMB_BLOCK_DATA_TRANSFER_CLASS_MASK: u16 = 0xF000;
const THUMB_BLOCK_DATA_TRANSFER_CLASS_BITS: u16 = 0xC000;
const THUMB_PUSH_POP_CLASS_MASK: u16 = 0xF600;
const THUMB_PUSH_POP_CLASS_BITS: u16 = 0xB400;
const THUMB_BLOCK_DATA_TRANSFER_TARGET_MASK: u32 = 0xFFFF_FFFE;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CachedDecodedInstructionExecutionSource {
    decoded_instruction: CachedDecodedInstruction,
    fetch_facts: Option<CachedDecodedInstructionFetchFacts>,
}

impl CachedDecodedInstructionExecutionSource {
    #[inline]
    const fn from_consumed_active_block_tail_cursor(consumed_tail_cursor: GbaMachineArm7tdmiConsumedActiveBlockTailCursor) -> Self {
        Self {
            decoded_instruction: consumed_tail_cursor.decoded_instruction(),
            fetch_facts: Some(CachedDecodedInstructionFetchFacts {
                instruction_address: consumed_tail_cursor.instruction_address(),
                instruction_access_width: consumed_tail_cursor.instruction_access_width(),
                instruction_access_region: consumed_tail_cursor.instruction_access_region(),
                execution_mode: consumed_tail_cursor.execution_mode(),
            }),
        }
    }

    #[inline]
    fn fetch_facts_for(
        self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Option<CachedDecodedInstructionFetchFacts> {
        let Some(fetch_facts) = self.fetch_facts else {
            return None;
        };
        if fetch_facts.instruction_address == instruction_address && fetch_facts.execution_mode == execution_mode {
            Some(fetch_facts)
        } else {
            None
        }
    }
}

fn prepared_static_register_only_decoded_instruction_is_supported(cached_decoded_instruction: CachedDecodedInstruction) -> bool {
    cached_decoded_instruction.memory_kind == DecodedMemoryKind::RegisterOnly
        && !cached_decoded_instruction
            .flags
            .writes_program_counter_candidate()
        && !cached_decoded_instruction.flags.control_transfer_candidate()
        && !cached_decoded_instruction
            .flags
            .hle_software_interrupt_candidate()
        && !cached_decoded_instruction.flags.slow_path_required()
}

fn prepared_static_block_memory_decoded_instruction_is_supported(cached_decoded_instruction: CachedDecodedInstruction) -> bool {
    matches!(
        cached_decoded_instruction.handler_kind,
        DecodedHandlerKind::ArmBlockDataTransfer
            | DecodedHandlerKind::ArmHalfwordSignedDataTransfer
            | DecodedHandlerKind::ArmSingleDataTransfer
            | DecodedHandlerKind::ThumbBlockDataTransfer
            | DecodedHandlerKind::ThumbLoadStore
    ) && !cached_decoded_instruction
        .flags
        .writes_program_counter_candidate()
        && !cached_decoded_instruction.flags.control_transfer_candidate()
        && !cached_decoded_instruction
            .flags
            .hle_software_interrupt_candidate()
}

const fn standard_execution_source_from_consumed_active_block_tail_cursor(
    consumed_tail_cursor: GbaMachineArm7tdmiConsumedActiveBlockTailCursor
) -> GbaMachineArm7tdmiStandardExecutionSource {
    GbaMachineArm7tdmiStandardExecutionSource::new(consumed_tail_cursor.instruction_address(), consumed_tail_cursor.execution_mode())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CachedDecodedInstructionFetchFacts {
    instruction_address: u32,
    instruction_access_width: Arm7tdmiMemoryAccessWidth,
    instruction_access_region: GbaMachineArm7tdmiAccessRegion,
    execution_mode: ArmExecutionMode,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiStandardExecutionSource {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
}

impl GbaMachineArm7tdmiStandardExecutionSource {
    const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Self {
        Self {
            instruction_address,
            execution_mode,
        }
    }

    pub(super) const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RegisterOnlyCachedArm7tdmiInstructionOutcome {
    cycle_count: u32,
    execution_mode: ArmExecutionMode,
    execution_outcome: GbaMachineArm7tdmiInstructionExecutionOutcome,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    instruction_address: u32,
    opcode_bits: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RegisterOnlyCachedArm7tdmiRunInstructionOutcome {
    cycle_count: u32,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    instruction_address: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RegisterOnlyCachedArm7tdmiBlockRunOutcome {
    executed_instruction_count: u32,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    last_instruction_address: u32,
    last_execution_mode: ArmExecutionMode,
    total_cycle_count: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ArmRegisterOnlyEffectTapeOp {
    run_op: GbaMachineArm7tdmiActiveBlockTailRunOp,
    effect: GbaMachineArm7tdmiArmRegisterOnlyEffect,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ThumbRegisterOnlyEffectTapeOp {
    run_op: GbaMachineArm7tdmiActiveBlockTailRunOp,
    effect: GbaMachineArm7tdmiThumbRegisterOnlyEffect,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveBlockTailRunStep {
    cycle_count: u32,
    executed_instruction_count: u32,
    next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    requires_post_instruction_dma_service: bool,
    requires_runtime_flush_after_read: bool,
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

    pub(super) const fn requires_post_instruction_dma_service(&self) -> bool {
        self.requires_post_instruction_dma_service
    }
}

impl CachedDecodedInstructionFetchFacts {
    #[inline]
    const fn for_cached_standard_execution(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Self {
        Self {
            instruction_address,
            instruction_access_width: access_width_for_execution_mode(execution_mode),
            instruction_access_region: GbaMachineArm7tdmiAccessRegion::from_address(instruction_address),
            execution_mode,
        }
    }
}

impl RegisterOnlyCachedArm7tdmiInstructionOutcome {
    const fn instruction_step(self) -> GbaMachineArm7tdmiInstructionStep {
        GbaMachineArm7tdmiInstructionStep::new(
            self.cycle_count,
            self.execution_mode,
            self.instruction_address,
            self.opcode_bits,
            self.execution_outcome,
            None,
        )
    }
}

const fn prepared_direct_memory_load_surface_is_runtime_quiet(load_surface: GbaMemoryMapDirectSafeLoadSurface) -> bool {
    !matches!(
        load_surface,
        GbaMemoryMapDirectSafeLoadSurface::IoByte { .. }
            | GbaMemoryMapDirectSafeLoadSurface::IoDispstatHalfword
            | GbaMemoryMapDirectSafeLoadSurface::IoDmaHalfword { .. }
            | GbaMemoryMapDirectSafeLoadSurface::IoDmaWord { .. }
            | GbaMemoryMapDirectSafeLoadSurface::IoIeHalfword
            | GbaMemoryMapDirectSafeLoadSurface::IoIfHalfword
            | GbaMemoryMapDirectSafeLoadSurface::IoImeHalfword
            | GbaMemoryMapDirectSafeLoadSurface::IoKeyinputHalfword
            | GbaMemoryMapDirectSafeLoadSurface::IoVcountHalfword
            | GbaMemoryMapDirectSafeLoadSurface::IoWaitcntHalfword
    )
}

impl GbaMachine {
    fn latch_external_bios_prefetch_after_bios_control_transfer(
        &mut self,
        instruction_address: u32,
    ) -> Result<(), DolrusError> {
        if !is_bios_address(instruction_address) {
            return Ok(());
        }
        if !self.memory_map.bios_loaded()? {
            if let Some(hle_irq_prefetch_word) = hle_irq_prefetch_word_for_control_transfer(instruction_address) {
                return self.memory_map.latch_bios_prefetch_word(hle_irq_prefetch_word);
            }
        }

        let target_execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let target_instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, target_execution_mode)?;
        if is_bios_address(target_instruction_address) {
            return Ok(());
        }

        let access_width = access_width_for_execution_mode(target_execution_mode);
        let prefetched_instruction_address = target_instruction_address.wrapping_add(target_execution_mode.instruction_width_bytes());
        let prefetched_instruction_bits = self
            .memory_map
            .load(prefetched_instruction_address, access_width)?;
        self.memory_map
            .latch_bios_prefetch_word(prefetched_instruction_bits)
    }

    pub const fn arm7tdmi_register_file(&self) -> &ArmRegisterFile {
        &self.arm7tdmi_register_file
    }

    #[cfg(test)]
    pub(crate) fn with_arm7tdmi_register_file_mut<ResultValue>(
        &mut self,
        callback: impl FnOnce(&mut ArmRegisterFile) -> Result<ResultValue, DolrusError>,
    ) -> Result<ResultValue, DolrusError> {
        callback(&mut self.arm7tdmi_register_file)
    }

    #[cfg(test)]
    pub(crate) fn execute_next_arm7tdmi_instruction(&mut self) -> Result<GbaMachineArm7tdmiInstructionStep, DolrusError> {
        self.execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_source_and_hint(None, None, None)
            .map(|(instruction_step, _)| instruction_step)
    }

    pub(super) fn execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_hint(
        &mut self,
        cached_decoded_instruction_hint: Option<CachedDecodedInstruction>,
    ) -> Result<GbaMachineArm7tdmiInstructionStep, DolrusError> {
        self.execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_source_and_hint(None, cached_decoded_instruction_hint, None)
            .map(|(instruction_step, _)| instruction_step)
    }

    pub(super) fn execute_next_arm7tdmi_instruction_with_standard_execution_source_and_cached_decoded_instruction_hint(
        &mut self,
        standard_execution_source: GbaMachineArm7tdmiStandardExecutionSource,
        cached_decoded_instruction_hint: Option<CachedDecodedInstruction>,
    ) -> Result<GbaMachineArm7tdmiInstructionStep, DolrusError> {
        self.execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_source_and_hint(
            None,
            cached_decoded_instruction_hint,
            Some(standard_execution_source),
        )
        .map(|(instruction_step, _)| instruction_step)
    }

    pub(super) fn execute_next_arm7tdmi_instruction_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(consumed_tail_cursor) = self.consume_active_arm7tdmi_block_tail_cursor_with_next_for_current_execution(active_block_tail_cursor)? else {
            return Ok(None);
        };
        let cached_decoded_instruction = consumed_tail_cursor.decoded_instruction();
        let next_tail_cursor = consumed_tail_cursor.next_tail_cursor();
        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
        }

        let cached_decoded_instruction_source = CachedDecodedInstructionExecutionSource::from_consumed_active_block_tail_cursor(consumed_tail_cursor);
        debug_assert_eq!(cached_decoded_instruction_source.decoded_instruction, cached_decoded_instruction);

        let standard_execution_source = standard_execution_source_from_consumed_active_block_tail_cursor(consumed_tail_cursor);
        let (instruction_step, _) = self.execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_source_and_hint(
            Some(cached_decoded_instruction_source),
            None,
            Some(standard_execution_source),
        )?;
        self.arm7tdmi_performance_counters
            .record_active_block_tail_generic_instruction();
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor)))
    }

    pub(super) fn execute_next_trusted_arm7tdmi_instruction_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            return Ok(None);
        };
        let cached_decoded_instruction = consumed_tail_cursor.decoded_instruction();
        let next_tail_cursor = consumed_tail_cursor.next_tail_cursor();
        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
        }

        let cached_decoded_instruction_source = CachedDecodedInstructionExecutionSource::from_consumed_active_block_tail_cursor(consumed_tail_cursor);
        debug_assert_eq!(cached_decoded_instruction_source.decoded_instruction, cached_decoded_instruction);

        let standard_execution_source = standard_execution_source_from_consumed_active_block_tail_cursor(consumed_tail_cursor);
        let (instruction_step, _) = self.execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_source_and_hint(
            Some(cached_decoded_instruction_source),
            None,
            Some(standard_execution_source),
        )?;
        self.arm7tdmi_performance_counters
            .record_active_block_tail_generic_instruction();
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor)))
    }

    pub(super) fn execute_next_runtime_safe_arm7tdmi_instruction_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            return Ok(None);
        };
        let cached_decoded_instruction = consumed_tail_cursor.decoded_instruction();
        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_access_region = consumed_tail_cursor.instruction_access_region();
        let execution_mode = consumed_tail_cursor.execution_mode();
        let next_tail_cursor = consumed_tail_cursor.next_tail_cursor();
        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
        }

        if !self.execution_diagnostics_enabled() {
            if let Some(condition_failed_branch_step) = self.execute_condition_failed_branch_from_consumed_tail_cursor(consumed_tail_cursor)? {
                return Ok(Some(condition_failed_branch_step));
            }
        }

        if register_only_cached_entry_is_allowed(cached_decoded_instruction) && !self.execution_diagnostics_enabled() {
            #[cfg(test)]
            {
                self.arm7tdmi_register_only_cached_execution_count = self
                    .arm7tdmi_register_only_cached_execution_count
                    .saturating_add(1);
            }
            self.arm7tdmi_performance_counters
                .record_register_only_cached_instruction();
            return self
                .execute_next_register_only_cached_arm7tdmi_instruction(
                    cached_decoded_instruction,
                    instruction_address,
                    instruction_access_region,
                    execution_mode,
                    true,
                )
                .map(|instruction_step| Some(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor)));
        }

        let cached_decoded_instruction_source = CachedDecodedInstructionExecutionSource::from_consumed_active_block_tail_cursor(consumed_tail_cursor);
        let standard_execution_source = standard_execution_source_from_consumed_active_block_tail_cursor(consumed_tail_cursor);
        let (instruction_step, _) = self.execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_source_and_hint(
            Some(cached_decoded_instruction_source),
            None,
            Some(standard_execution_source),
        )?;
        self.arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_generic_instruction();
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor)))
    }

    fn execute_condition_failed_branch_from_consumed_tail_cursor(
        &mut self,
        consumed_tail_cursor: GbaMachineArm7tdmiConsumedActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let cached_decoded_instruction = consumed_tail_cursor.decoded_instruction();
        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let execution_mode = consumed_tail_cursor.execution_mode();

        self.execute_condition_failed_branch_from_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
        )
        .map(|instruction_step| {
            instruction_step
                .map(|instruction_step| GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, consumed_tail_cursor.next_tail_cursor()))
        })
    }

    fn execute_condition_failed_branch_from_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        let Some(execution_outcome) = condition_failed_branch_execution_outcome(
            cached_decoded_instruction,
            execution_mode,
            self.arm7tdmi_register_file.program_status_register(),
        )?
        else {
            return Ok(None);
        };

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        let timing_outcome = register_only_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            game_pak_prefetch_state,
            timing_surface,
            0,
        )?;
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            cached_decoded_instruction.raw_opcode_bits,
            execution_outcome,
            None,
        );
        Ok(Some(instruction_step))
    }

    fn execute_cached_branch_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        let execution_outcome = match (execution_mode, cached_decoded_instruction.handler_kind) {
            (ArmExecutionMode::Arm, DecodedHandlerKind::ArmBranch) => {
                let Some(branch_outcome) = try_execute_arm_branch_opcode(&mut self.arm7tdmi_register_file, cached_decoded_instruction.raw_opcode_bits)? else {
                    return Ok(None);
                };
                GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::Branch(branch_outcome))
            }
            (ArmExecutionMode::Thumb, DecodedHandlerKind::ThumbBranch) => {
                let Some(branch_outcome) =
                    try_execute_thumb_branch_opcode(&mut self.arm7tdmi_register_file, cached_decoded_instruction.raw_opcode_bits as u16)?
                else {
                    return Ok(None);
                };
                GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::Branch(branch_outcome))
            }
            (ArmExecutionMode::Thumb, DecodedHandlerKind::ThumbRegisterOperation) if cached_decoded_instruction.flags.control_transfer_candidate() => {
                let Some(register_operation_outcome) =
                    try_execute_thumb_register_operation_opcode(&mut self.arm7tdmi_register_file, cached_decoded_instruction.raw_opcode_bits as u16)?
                else {
                    return Ok(None);
                };
                let execution_outcome =
                    GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::RegisterOperation(register_operation_outcome));
                if !execution_outcome.writes_program_counter() {
                    return Err(DolrusError::new(
                        "gba machine cached Thumb register-operation control transfer did not write the program counter",
                    ));
                }
                execution_outcome
            }
            _ => return Ok(None),
        };

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new_with_timing_surface(
            fetch_kind,
            instruction_address,
            execution_mode,
            instruction_fetch_timing_plan.access_width(),
            instruction_fetch_timing_plan.access_region(),
            game_pak_prefetch_state,
            timing_surface,
        );
        cycle_counter.record_current_instruction_fetch_with_current_timing_surface()?;

        if !execution_outcome.writes_program_counter() {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        } else {
            let target_execution_mode = self
                .arm7tdmi_register_file
                .program_status_register()
                .execution_mode();
            let target_instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, target_execution_mode)?;
            cycle_counter.record_control_transfer_pipeline_refill_with_current_timing_surface(target_instruction_address, target_execution_mode)?;
        }
        let timing_outcome = cycle_counter.finish();
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;

        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            cached_decoded_instruction.raw_opcode_bits,
            execution_outcome,
            None,
        );
        if instruction_step.writes_program_counter() {
            self.clear_active_arm7tdmi_block_cursor();
            self.latch_external_bios_prefetch_after_bios_control_transfer(instruction_step.instruction_address())?;
            self.arm7tdmi_sequential_fetch_queue.clear();
        } else {
            self.arm7tdmi_sequential_fetch_queue
                .advance_after_sequential_execution(&mut self.memory_map, instruction_step.execution_mode(), instruction_step.instruction_address());
        }

        Ok(Some(instruction_step))
    }

    pub(super) fn execute_direct_safe_arm7tdmi_memory_plan_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        if active_block_tail_cursor.memory_plan_kind() == GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer {
            if let Some(safe_io_block_store_step) = self.execute_safe_io_thumb_block_store_from_active_block_tail_cursor(active_block_tail_cursor)? {
                return Ok(Some(safe_io_block_store_step));
            }
            return self.execute_direct_safe_thumb_block_data_transfer_from_active_block_tail_cursor(active_block_tail_cursor);
        }
        if active_block_tail_cursor.memory_plan_kind() == GbaMachineArm7tdmiBlockMemoryPlanKind::ArmBlockDataTransfer {
            return self.execute_direct_safe_arm_block_data_transfer_from_active_block_tail_cursor(active_block_tail_cursor);
        }
        if let Some(condition_failed_step) = self.execute_condition_failed_arm_memory_plan_from_active_block_tail_cursor(active_block_tail_cursor)? {
            return Ok(Some(condition_failed_step));
        }
        if let Some(safe_io_store_step) = self.execute_safe_io_arm_halfword_store_from_active_block_tail_cursor(active_block_tail_cursor)? {
            return Ok(Some(safe_io_store_step));
        }
        if let Some(safe_io_store_step) = self.execute_safe_io_thumb_store_from_active_block_tail_cursor(active_block_tail_cursor)? {
            return Ok(Some(safe_io_store_step));
        }

        let Some(direct_safe_plan) = self.prove_current_executable_direct_safe_arm7tdmi_memory_plan_for_cursor(active_block_tail_cursor)? else {
            return Ok(None);
        };

        self.execute_proven_direct_safe_arm7tdmi_memory_plan_from_active_block_tail_cursor(active_block_tail_cursor, direct_safe_plan)
    }

    fn execute_condition_failed_arm_memory_plan_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        if !active_tail_cursor_is_condition_failed_arm_memory_plan(active_block_tail_cursor, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(None);
        }

        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };

        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let execution_mode = consumed_tail_cursor.execution_mode();

        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
            self.arm7tdmi_direct_safe_memory_plan_execution_count = self
                .arm7tdmi_direct_safe_memory_plan_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_instruction();

        self.execute_condition_failed_arm_memory_plan_from_cached_instruction(
            consumed_tail_cursor.decoded_instruction(),
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
        )
        .map(|instruction_step| {
            instruction_step
                .map(|instruction_step| GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, consumed_tail_cursor.next_tail_cursor()))
        })
    }

    fn execute_condition_failed_arm_memory_plan_from_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        if execution_mode != ArmExecutionMode::Arm {
            return Ok(None);
        }
        if !matches!(
            cached_decoded_instruction.handler_kind,
            DecodedHandlerKind::ArmSingleDataTransfer | DecodedHandlerKind::ArmHalfwordSignedDataTransfer
        ) {
            return Ok(None);
        }
        if should_execute_arm_opcode(
            cached_decoded_instruction.raw_opcode_bits,
            self.arm7tdmi_register_file.program_status_register(),
        ) {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        let timing_outcome = register_only_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            game_pak_prefetch_state,
            timing_surface,
            0,
        )?;
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            cached_decoded_instruction.raw_opcode_bits,
            GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::ConditionFailed),
            None,
        );
        Ok(Some(instruction_step))
    }

    pub(super) fn execute_safe_io_arm_halfword_store_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(safe_io_store_plan) = self.safe_io_arm_halfword_store_plan_for_active_tail_cursor(active_block_tail_cursor)? else {
            return Ok(None);
        };

        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };

        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        let execution_mode = consumed_tail_cursor.execution_mode();
        if execution_mode != ArmExecutionMode::Arm {
            return Err(DolrusError::new("gba machine safe IO ARM halfword store execution mode mismatch"));
        }

        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
            self.arm7tdmi_direct_safe_memory_plan_execution_count = self
                .arm7tdmi_direct_safe_memory_plan_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_instruction();

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        {
            let mut execution_context = self.begin_arm7tdmi_execution_context();
            execution_context
                .memory_view
                .store(safe_io_store_plan.address, Arm7tdmiMemoryAccessWidth::Halfword, safe_io_store_plan.stored_value)?;
        }
        if let Some(base_writeback) = safe_io_store_plan.base_writeback {
            self.arm7tdmi_register_file
                .write_register(base_writeback.register_index, base_writeback.value)?;
        }
        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
            consumed_tail_cursor.next_tail_cursor()
        } else {
            None
        };

        let timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            instruction_access_width,
            safe_io_store_plan.address,
            Arm7tdmiMemoryAccessWidth::Halfword,
            game_pak_prefetch_state,
            timing_surface,
        )?;
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let load_store_outcome = match safe_io_store_plan.base_writeback {
            Some(base_writeback) => Arm7tdmiArmLoadStoreExecutionOutcome::StoreWithWriteback {
                base_register_index: base_writeback.register_index,
                value: base_writeback.value,
            },
            None => Arm7tdmiArmLoadStoreExecutionOutcome::Store,
        };
        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            consumed_tail_cursor.decoded_instruction().raw_opcode_bits,
            GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::HalfwordSignedDataTransfer(load_store_outcome)),
            None,
        );
        let active_tail_step = if safe_io_store_plan.requires_runtime_flush_after_store {
            GbaMachineArm7tdmiActiveBlockTailInstructionStep::new_with_runtime_flush_after_read(instruction_step, next_tail_cursor)
        } else {
            GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor)
        };
        Ok(Some(active_tail_step))
    }

    pub(super) fn execute_safe_io_thumb_store_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(safe_io_store_plan) = self.safe_io_thumb_store_plan_for_active_tail_cursor(active_block_tail_cursor)? else {
            return Ok(None);
        };

        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };

        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        let execution_mode = consumed_tail_cursor.execution_mode();
        if execution_mode != ArmExecutionMode::Thumb {
            return Err(DolrusError::new("gba machine safe IO Thumb store execution mode mismatch"));
        }

        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
            self.arm7tdmi_direct_safe_memory_plan_execution_count = self
                .arm7tdmi_direct_safe_memory_plan_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_instruction();

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        {
            let mut execution_context = self.begin_arm7tdmi_execution_context();
            execution_context
                .memory_view
                .store(safe_io_store_plan.address, safe_io_store_plan.access_width, safe_io_store_plan.stored_value)?;
        }
        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
            consumed_tail_cursor.next_tail_cursor()
        } else {
            None
        };

        let timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            instruction_access_width,
            safe_io_store_plan.address,
            safe_io_store_plan.access_width,
            game_pak_prefetch_state,
            timing_surface,
        )?;
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            consumed_tail_cursor.decoded_instruction().raw_opcode_bits,
            GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::LoadStore(Arm7tdmiThumbLoadStoreExecutionOutcome::Store)),
            None,
        );
        let active_tail_step = if safe_io_store_plan.requires_runtime_flush_after_store {
            GbaMachineArm7tdmiActiveBlockTailInstructionStep::new_with_runtime_flush_after_read(instruction_step, next_tail_cursor)
        } else {
            GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor)
        };
        Ok(Some(active_tail_step))
    }

    pub(super) fn execute_safe_io_thumb_block_store_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(block_store_plan) = self.safe_io_thumb_block_store_plan_for_active_tail_cursor(active_block_tail_cursor)? else {
            return Ok(None);
        };

        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };

        let cached_decoded_instruction = consumed_tail_cursor.decoded_instruction();
        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        let execution_mode = consumed_tail_cursor.execution_mode();
        if execution_mode != ArmExecutionMode::Thumb {
            return Err(DolrusError::new("gba machine safe IO Thumb block-store execution mode mismatch"));
        }

        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
            self.arm7tdmi_direct_safe_memory_plan_execution_count = self
                .arm7tdmi_direct_safe_memory_plan_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_instruction();

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        for transfer_index in 0..block_store_plan.register_walk_plan.register_count() {
            let transfer_address = checked_thumb_block_transfer_word_address(block_store_plan.start_address, transfer_index)
                .ok_or_else(|| DolrusError::new("gba machine safe IO Thumb block-store address overflowed after proof"))?;
            let register_index = block_store_plan
                .register_walk_plan
                .register_index_at(transfer_index);
            let stored_value = self.arm7tdmi_register_file.read_register(register_index)?;
            let mut execution_context = self.begin_arm7tdmi_execution_context();
            execution_context
                .memory_view
                .store(transfer_address, Arm7tdmiMemoryAccessWidth::Word, stored_value)?;
        }
        self.arm7tdmi_register_file
            .write_register(block_store_plan.base_writeback.register_index, block_store_plan.base_writeback.value)?;
        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
            consumed_tail_cursor.next_tail_cursor()
        } else {
            None
        };

        let timing_outcome = direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            instruction_access_width,
            block_store_plan.start_address,
            block_store_plan.transfer_word_count,
            game_pak_prefetch_state,
            timing_surface,
        )?;
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            cached_decoded_instruction.raw_opcode_bits,
            GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer(
                Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple {
                    register_list: block_store_plan.register_list,
                    base_writeback: block_store_plan.base_writeback,
                },
            )),
            None,
        );

        let active_tail_step = if block_store_plan.requires_runtime_flush_after_store {
            GbaMachineArm7tdmiActiveBlockTailInstructionStep::new_with_runtime_flush_after_read(instruction_step, next_tail_cursor)
        } else {
            GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor)
        };
        Ok(Some(active_tail_step))
    }

    pub(super) fn execute_proven_direct_safe_arm7tdmi_memory_plan_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        direct_safe_plan: GbaMachineArm7tdmiDirectSafeBlockMemoryPlan,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };

        self.execute_proven_direct_safe_arm7tdmi_memory_plan_from_consumed_tail_cursor(consumed_tail_cursor, direct_safe_plan)
            .map(Some)
    }

    pub(super) fn prove_current_executable_direct_safe_arm7tdmi_memory_plan_for_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DiagnosticsEnabled);
            return Ok(None);
        }

        let Some(direct_safe_plan) = self.prove_direct_safe_arm7tdmi_block_memory_plan_for_trusted_cursor(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DirectSafeMemoryPlanMissing);
            self.arm7tdmi_performance_counters
                .record_direct_safe_memory_plan_missing_handler(performance_handler_kind(active_block_tail_cursor.decoded_instruction().handler_kind));
            if active_block_tail_cursor.decoded_instruction().handler_kind == DecodedHandlerKind::ThumbLoadStore {
                self.arm7tdmi_performance_counters
                    .record_direct_safe_memory_plan_missing_thumb_load_store_shape(active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16);
                let diagnostic = self.direct_safe_thumb_load_store_memory_plan_miss_diagnostic(active_block_tail_cursor)?;
                self.arm7tdmi_performance_counters
                    .record_direct_safe_memory_plan_missing_thumb_load_store_shape_diagnostic(
                        active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16,
                        diagnostic.reason,
                        diagnostic.address,
                    );
                self.record_direct_safe_memory_plan_missing_diagnostic(active_block_tail_cursor.memory_plan_kind(), diagnostic);
            } else if active_block_tail_cursor.decoded_instruction().handler_kind == DecodedHandlerKind::ThumbBlockDataTransfer {
                self.arm7tdmi_performance_counters
                    .record_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape(
                        active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16,
                    );
            } else if active_block_tail_cursor.decoded_instruction().handler_kind == DecodedHandlerKind::ArmSingleDataTransfer {
                let diagnostic = self.direct_safe_arm_single_data_transfer_memory_plan_miss_diagnostic(active_block_tail_cursor)?;
                self.record_direct_safe_memory_plan_missing_diagnostic(active_block_tail_cursor.memory_plan_kind(), diagnostic);
            } else if active_block_tail_cursor.decoded_instruction().handler_kind == DecodedHandlerKind::ArmHalfwordSignedDataTransfer {
                let diagnostic = self.direct_safe_arm_halfword_signed_data_transfer_memory_plan_miss_diagnostic(active_block_tail_cursor)?;
                self.record_direct_safe_memory_plan_missing_diagnostic(active_block_tail_cursor.memory_plan_kind(), diagnostic);
            }
            return Ok(None);
        };
        if !matches!(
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
        ) {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DirectSafeMemoryPlanUnsupported);
            return Ok(None);
        }
        if !direct_safe_plan.proof_is_current(self)? {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DirectSafeMemoryPlanStale);
            return Ok(None);
        }

        Ok(Some(direct_safe_plan))
    }

    fn execute_proven_direct_safe_arm7tdmi_memory_plan_from_consumed_tail_cursor(
        &mut self,
        consumed_tail_cursor: GbaMachineArm7tdmiConsumedActiveBlockTailCursor,
        direct_safe_plan: GbaMachineArm7tdmiDirectSafeBlockMemoryPlan,
    ) -> Result<GbaMachineArm7tdmiActiveBlockTailInstructionStep, DolrusError> {
        self.execute_proven_direct_safe_arm7tdmi_memory_plan_from_cached_instruction(
            consumed_tail_cursor.decoded_instruction(),
            consumed_tail_cursor.instruction_address(),
            consumed_tail_cursor.instruction_fetch_timing_plan(),
            consumed_tail_cursor.execution_mode(),
            consumed_tail_cursor.next_tail_cursor(),
            direct_safe_plan,
        )
    }

    fn execute_direct_safe_arm7tdmi_memory_plan_from_standard_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        let Some(direct_safe_plan) = self.prove_direct_safe_arm7tdmi_block_memory_plan_for_cached_instruction(cached_decoded_instruction)? else {
            return Ok(None);
        };
        if !matches!(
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
        ) {
            return Ok(None);
        }
        if !direct_safe_plan.proof_is_current(self)? {
            return Ok(None);
        }
        let executable_direct_memory_plan_run_op_count = self
            .executable_effect_block_runs_for_execution_address(instruction_address, execution_mode)
            .direct_memory_plan()
            .map(|run| run.op_count())
            .unwrap_or_default();
        self.arm7tdmi_performance_counters
            .record_standard_direct_safe_preproved_memory_tail_hit(executable_direct_memory_plan_run_op_count);

        let (instruction_step, _) = self
            .execute_proven_direct_safe_arm7tdmi_memory_plan_from_cached_instruction(
                cached_decoded_instruction,
                instruction_address,
                instruction_fetch_timing_plan,
                execution_mode,
                None,
                direct_safe_plan,
            )?
            .into_parts();
        Ok(Some(instruction_step))
    }

    fn execute_proven_direct_safe_arm7tdmi_memory_plan_from_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
        direct_safe_plan: GbaMachineArm7tdmiDirectSafeBlockMemoryPlan,
    ) -> Result<GbaMachineArm7tdmiActiveBlockTailInstructionStep, DolrusError> {
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        let expected_execution_mode = match direct_safe_plan.memory_plan_kind() {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset => {
                ArmExecutionMode::Arm
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset => {
                ArmExecutionMode::Arm
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset => ArmExecutionMode::Arm,
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset => {
                ArmExecutionMode::Arm
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset => ArmExecutionMode::Thumb,
            _ => return Err(DolrusError::new("gba machine proven direct-safe memory plan kind was not executable")),
        };
        if execution_mode != expected_execution_mode {
            return Err(DolrusError::new("gba machine direct-safe memory plan execution mode mismatch"));
        }

        let opcode_bits = cached_decoded_instruction.raw_opcode_bits;
        let destination_register_index = direct_safe_plan.destination_register_index();

        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
            self.arm7tdmi_direct_safe_memory_plan_execution_count = self
                .arm7tdmi_direct_safe_memory_plan_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_instruction();

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        let (timing_outcome, execution_outcome, next_tail_cursor) = match direct_safe_plan.memory_plan_kind() {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset => {
                let load_surface = direct_safe_plan
                    .load_surface()
                    .ok_or_else(|| DolrusError::new("gba machine direct-safe load plan had no load surface"))?;
                let loaded_value = self
                    .memory_map
                    .load_direct_safe_value(load_surface, direct_safe_plan.access_width())?;
                let loaded_value = match direct_safe_plan.memory_plan_kind() {
                    GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
                    | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset => {
                        direct_safe_arm_halfword_signed_load_value(opcode_bits, direct_safe_plan.address(), loaded_value)?
                    }
                    GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset => {
                        direct_safe_thumb_register_offset_load_value(opcode_bits as u16, loaded_value)
                    }
                    _ => loaded_value,
                };
                if let Some(base_writeback) = direct_safe_plan.base_writeback() {
                    self.arm7tdmi_register_file
                        .write_register(base_writeback.register_index(), base_writeback.value())?;
                }
                self.arm7tdmi_register_file
                    .write_register(destination_register_index, loaded_value)?;
                advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;

                let timing_outcome = direct_safe_load_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    instruction_access_width,
                    direct_safe_plan.address(),
                    direct_safe_plan.access_width(),
                    game_pak_prefetch_state,
                    timing_surface,
                )?;
                let execution_outcome = match execution_mode {
                    ArmExecutionMode::Arm => {
                        let load_store_outcome = match direct_safe_plan.base_writeback() {
                            Some(base_writeback) => Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegisterWithWriteback {
                                register_index: destination_register_index,
                                value: loaded_value,
                                base_register_index: base_writeback.register_index(),
                                base_value: base_writeback.value(),
                            },
                            None => Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegister {
                                register_index: destination_register_index,
                                value: loaded_value,
                            },
                        };
                        match direct_safe_plan.memory_plan_kind() {
                            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
                            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset => GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(
                                Arm7tdmiArmOpcodeExecutionOutcome::HalfwordSignedDataTransfer(load_store_outcome),
                            ),
                            _ => GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::SingleDataTransfer(load_store_outcome)),
                        }
                    }
                    ArmExecutionMode::Thumb => GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::LoadStore(
                        Arm7tdmiThumbLoadStoreExecutionOutcome::LoadRegister {
                            register_index: destination_register_index,
                            value: loaded_value,
                        },
                    )),
                };

                (timing_outcome, execution_outcome, next_tail_cursor)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset => {
                let store_surface = direct_safe_plan
                    .store_surface()
                    .ok_or_else(|| DolrusError::new("gba machine direct-safe store plan had no store surface"))?;
                let mut stored_value = self
                    .arm7tdmi_register_file
                    .read_register(destination_register_index)?;
                if execution_mode == ArmExecutionMode::Arm {
                    stored_value = direct_safe_arm_store_value(destination_register_index, stored_value);
                }
                self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(direct_safe_plan.address(), direct_safe_plan.access_width());
                self.memory_map
                    .store_direct_safe_value(store_surface, direct_safe_plan.access_width(), stored_value)?;
                if let Some(base_writeback) = direct_safe_plan.base_writeback() {
                    self.arm7tdmi_register_file
                        .write_register(base_writeback.register_index(), base_writeback.value())?;
                }
                advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
                let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
                    next_tail_cursor
                } else {
                    None
                };

                let timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    instruction_access_width,
                    direct_safe_plan.address(),
                    direct_safe_plan.access_width(),
                    game_pak_prefetch_state,
                    timing_surface,
                )?;
                let execution_outcome = match execution_mode {
                    ArmExecutionMode::Arm => {
                        let load_store_outcome = match direct_safe_plan.base_writeback() {
                            Some(base_writeback) => Arm7tdmiArmLoadStoreExecutionOutcome::StoreWithWriteback {
                                base_register_index: base_writeback.register_index(),
                                value: base_writeback.value(),
                            },
                            None => Arm7tdmiArmLoadStoreExecutionOutcome::Store,
                        };
                        match direct_safe_plan.memory_plan_kind() {
                            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
                            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset => GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(
                                Arm7tdmiArmOpcodeExecutionOutcome::HalfwordSignedDataTransfer(load_store_outcome),
                            ),
                            _ => GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::SingleDataTransfer(load_store_outcome)),
                        }
                    }
                    ArmExecutionMode::Thumb => GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::LoadStore(
                        Arm7tdmiThumbLoadStoreExecutionOutcome::Store,
                    )),
                };

                (timing_outcome, execution_outcome, next_tail_cursor)
            }
            _ => return Err(DolrusError::new("gba machine proven direct-safe memory plan kind was not executable")),
        };

        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            opcode_bits,
            execution_outcome,
            None,
        );
        if direct_safe_plan.requires_runtime_flush_after_read() {
            Ok(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new_with_runtime_flush_after_read(
                instruction_step,
                next_tail_cursor,
            ))
        } else {
            Ok(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor))
        }
    }

    fn execute_direct_safe_thumb_block_data_transfer_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(block_transfer_plan) = self.prove_current_executable_direct_safe_thumb_block_transfer_plan_for_cursor(active_block_tail_cursor)? else {
            return Ok(None);
        };

        self.execute_proven_direct_safe_thumb_block_transfer_from_active_block_tail_cursor(active_block_tail_cursor, block_transfer_plan)
    }

    pub(super) fn prove_current_executable_direct_safe_thumb_block_transfer_plan_for_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DiagnosticsEnabled);
            return Ok(None);
        }

        let block_transfer_plan =
            if let Some(block_transfer_plan) = self.prove_direct_safe_thumb_pop_no_program_counter_block_transfer(active_block_tail_cursor, true)? {
                block_transfer_plan
            } else if let Some(block_transfer_plan) =
                self.prove_direct_safe_thumb_load_multiple_writeback_no_program_counter_block_transfer(active_block_tail_cursor, true)?
            {
                block_transfer_plan
            } else if let Some(block_transfer_plan) = self.prove_direct_safe_thumb_push_block_transfer(active_block_tail_cursor, true)? {
                block_transfer_plan
            } else if let Some(block_transfer_plan) =
                self.prove_direct_safe_thumb_store_multiple_no_program_counter_block_transfer(active_block_tail_cursor, true)?
            {
                block_transfer_plan
            } else {
                self.arm7tdmi_performance_counters
                    .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DirectSafeMemoryPlanMissing);
                self.arm7tdmi_performance_counters
                    .record_direct_safe_memory_plan_missing_handler(performance_handler_kind(active_block_tail_cursor.decoded_instruction().handler_kind));
                let raw_opcode_bits = active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16;
                self.arm7tdmi_performance_counters
                    .record_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape(raw_opcode_bits);
                let diagnostic = self.direct_safe_thumb_block_data_transfer_memory_plan_miss_diagnostic(active_block_tail_cursor)?;
                self.arm7tdmi_performance_counters
                    .record_direct_safe_memory_plan_missing_thumb_block_data_transfer_shape_diagnostic(raw_opcode_bits, diagnostic.reason, diagnostic.address);
                self.record_direct_safe_memory_plan_missing_diagnostic(active_block_tail_cursor.memory_plan_kind(), diagnostic);
                return Ok(None);
            };
        Ok(Some(block_transfer_plan))
    }

    fn prove_direct_safe_thumb_block_transfer_plan_for_cached_instruction(
        &self,
        cached_decoded_instruction: CachedDecodedInstruction,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan>, DolrusError> {
        if cached_decoded_instruction.handler_kind != DecodedHandlerKind::ThumbBlockDataTransfer {
            return Ok(None);
        }
        let Some(decoded_block_data_transfer_opcode) = cached_decoded_instruction
            .thumb_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };

        if let Some(block_transfer_plan) = self.prove_direct_safe_thumb_pop_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)? {
            return Ok(Some(block_transfer_plan));
        }
        if let Some(block_transfer_plan) =
            self.prove_direct_safe_thumb_load_multiple_writeback_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)?
        {
            return Ok(Some(block_transfer_plan));
        }
        if let Some(block_transfer_plan) = self.prove_direct_safe_thumb_push_decoded_block_transfer(decoded_block_data_transfer_opcode)? {
            return Ok(Some(block_transfer_plan));
        }
        self.prove_direct_safe_thumb_store_multiple_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)
    }

    pub(super) fn prove_trusted_executable_direct_safe_thumb_block_transfer_plan_for_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            return Ok(None);
        }

        let block_transfer_plan =
            if let Some(block_transfer_plan) = self.prove_direct_safe_thumb_pop_no_program_counter_block_transfer(active_block_tail_cursor, false)? {
                block_transfer_plan
            } else if let Some(block_transfer_plan) =
                self.prove_direct_safe_thumb_load_multiple_writeback_no_program_counter_block_transfer(active_block_tail_cursor, false)?
            {
                block_transfer_plan
            } else if let Some(block_transfer_plan) = self.prove_direct_safe_thumb_push_block_transfer(active_block_tail_cursor, false)? {
                block_transfer_plan
            } else if let Some(block_transfer_plan) =
                self.prove_direct_safe_thumb_store_multiple_no_program_counter_block_transfer(active_block_tail_cursor, false)?
            {
                block_transfer_plan
            } else {
                return Ok(None);
            };
        Ok(Some(block_transfer_plan))
    }

    pub(super) fn execute_proven_direct_safe_thumb_block_transfer_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        block_transfer_plan: GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };
        let cached_decoded_instruction = consumed_tail_cursor.decoded_instruction();
        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let execution_mode = consumed_tail_cursor.execution_mode();
        let next_tail_cursor = consumed_tail_cursor.next_tail_cursor();
        self.execute_proven_direct_safe_thumb_block_transfer_from_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
            next_tail_cursor,
            block_transfer_plan,
        )
        .map(Some)
    }

    fn execute_direct_safe_thumb_block_transfer_from_standard_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        let Some(block_transfer_plan) = self.prove_direct_safe_thumb_block_transfer_plan_for_cached_instruction(cached_decoded_instruction)? else {
            return Ok(None);
        };
        let (instruction_step, _) = self
            .execute_proven_direct_safe_thumb_block_transfer_from_cached_instruction(
                cached_decoded_instruction,
                instruction_address,
                instruction_fetch_timing_plan,
                execution_mode,
                None,
                block_transfer_plan,
            )?
            .into_parts();
        Ok(Some(instruction_step))
    }

    fn execute_proven_direct_safe_thumb_block_transfer_from_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
        block_transfer_plan: GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan,
    ) -> Result<GbaMachineArm7tdmiActiveBlockTailInstructionStep, DolrusError> {
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        if execution_mode != ArmExecutionMode::Thumb {
            return Err(DolrusError::new("gba machine direct-safe Thumb block-transfer execution mode mismatch"));
        }

        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
            self.arm7tdmi_direct_safe_memory_plan_execution_count = self
                .arm7tdmi_direct_safe_memory_plan_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_instruction();

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        let (timing_outcome, execution_outcome, next_tail_cursor) = match block_transfer_plan.operation {
            GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation::Load => {
                for transfer_index in 0..block_transfer_plan.register_walk_plan.register_count() {
                    let load_proof = block_transfer_plan.load_proof_for_transfer(transfer_index)?;
                    let loaded_value = self
                        .memory_map
                        .load_direct_safe_word(load_proof.load_surface())?;
                    let register_index = block_transfer_plan
                        .register_walk_plan
                        .register_index_at(transfer_index);
                    self.arm7tdmi_register_file
                        .write_register(register_index, loaded_value)?;
                }
                self.arm7tdmi_register_file
                    .write_register(block_transfer_plan.base_writeback.register_index, block_transfer_plan.base_writeback.value)?;
                advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;

                let timing_outcome = direct_safe_load_block_transfer_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    instruction_access_width,
                    block_transfer_plan.start_address,
                    block_transfer_plan.transfer_word_count,
                    game_pak_prefetch_state,
                    timing_surface,
                )?;
                let execution_outcome = GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer(
                    Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple {
                        register_list: block_transfer_plan.register_list,
                        base_writeback: Some(block_transfer_plan.base_writeback),
                        loaded_program_counter: None,
                    },
                ));

                (timing_outcome, execution_outcome, next_tail_cursor)
            }
            GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation::Store => {
                for transfer_index in 0..block_transfer_plan.register_walk_plan.register_count() {
                    let transfer_address = checked_thumb_block_transfer_word_address(block_transfer_plan.start_address, transfer_index)
                        .ok_or_else(|| DolrusError::new("gba machine direct-safe Thumb block-transfer address overflowed after proof"))?;
                    let store_surface = self
                        .memory_map
                        .direct_safe_store_surface(transfer_address, Arm7tdmiMemoryAccessWidth::Word)
                        .ok_or_else(|| DolrusError::new("gba machine direct-safe Thumb block-transfer store surface was no longer available"))?;
                    let register_index = block_transfer_plan
                        .register_walk_plan
                        .register_index_at(transfer_index);
                    let stored_value = self.arm7tdmi_register_file.read_register(register_index)?;
                    self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(transfer_address, Arm7tdmiMemoryAccessWidth::Word);
                    self.memory_map
                        .store_direct_safe_word(store_surface, stored_value)?;
                }
                self.arm7tdmi_register_file
                    .write_register(block_transfer_plan.base_writeback.register_index, block_transfer_plan.base_writeback.value)?;
                advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
                let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
                    next_tail_cursor
                } else {
                    None
                };

                let timing_outcome = direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    instruction_access_width,
                    block_transfer_plan.start_address,
                    block_transfer_plan.transfer_word_count,
                    game_pak_prefetch_state,
                    timing_surface,
                )?;
                let execution_outcome = GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer(
                    Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple {
                        register_list: block_transfer_plan.register_list,
                        base_writeback: block_transfer_plan.base_writeback,
                    },
                ));

                (timing_outcome, execution_outcome, next_tail_cursor)
            }
        };
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);
        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            cached_decoded_instruction.raw_opcode_bits,
            execution_outcome,
            None,
        );

        Ok(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor))
    }

    fn prove_direct_safe_thumb_pop_no_program_counter_block_transfer(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        require_current_execution: bool,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan>, DolrusError> {
        if require_current_execution && !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }

        let Some(decoded_block_data_transfer_opcode) = active_block_tail_cursor
            .decoded_instruction()
            .thumb_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };
        self.prove_direct_safe_thumb_pop_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)
    }

    fn prove_direct_safe_thumb_pop_no_program_counter_decoded_block_transfer(
        &self,
        decoded_block_data_transfer_opcode: Arm7tdmiDecodedThumbBlockDataTransferOpcode,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan>, DolrusError> {
        let Arm7tdmiThumbBlockDataTransferOpcode::Load {
            base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
            register_list,
            increment_address: true,
            pre_index: false,
        } = decoded_block_data_transfer_opcode.opcode()
        else {
            return Ok(None);
        };
        if register_list == 0 || decoded_block_data_transfer_opcode.loads_program_counter() || decoded_block_data_transfer_opcode.load_skips_base_writeback() {
            return Ok(None);
        }

        let base_address = self
            .arm7tdmi_register_file
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)?;
        if base_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_address) {
            return Ok(None);
        }

        let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();
        let mut load_proofs = empty_direct_safe_thumb_block_transfer_load_proofs();
        for transfer_index in 0..register_walk_plan.register_count() {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(base_address, transfer_index) else {
                return Ok(None);
            };
            let Some(load_proof) = self.prove_direct_safe_work_ram_load_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)? else {
                return Ok(None);
            };
            load_proofs[usize::from(transfer_index)] = Some(load_proof);
        }

        Ok(Some(GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan {
            base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                value: base_address.wrapping_add(decoded_block_data_transfer_opcode.transferred_bytes()),
            },
            load_proofs,
            operation: GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation::Load,
            register_list,
            register_walk_plan,
            start_address: base_address,
            transfer_word_count: register_walk_plan.register_count(),
        }))
    }

    fn prove_direct_safe_thumb_push_block_transfer(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        require_current_execution: bool,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan>, DolrusError> {
        if require_current_execution && !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }

        let Some(decoded_block_data_transfer_opcode) = active_block_tail_cursor
            .decoded_instruction()
            .thumb_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };
        self.prove_direct_safe_thumb_push_decoded_block_transfer(decoded_block_data_transfer_opcode)
    }

    fn prove_direct_safe_thumb_push_decoded_block_transfer(
        &self,
        decoded_block_data_transfer_opcode: Arm7tdmiDecodedThumbBlockDataTransferOpcode,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan>, DolrusError> {
        let Arm7tdmiThumbBlockDataTransferOpcode::Store {
            base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
            register_list,
            increment_address: false,
            pre_index: true,
        } = decoded_block_data_transfer_opcode.opcode()
        else {
            return Ok(None);
        };
        if register_list == 0 {
            return Ok(None);
        }

        let base_address = self
            .arm7tdmi_register_file
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)?;
        if base_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_address) {
            return Ok(None);
        }

        let start_address = base_address.wrapping_sub(decoded_block_data_transfer_opcode.transferred_bytes());
        let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();
        for transfer_index in 0..register_walk_plan.register_count() {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(None);
            };
            if self
                .memory_map
                .direct_safe_word_store_surface(transfer_address)
                .is_none()
            {
                return Ok(None);
            }
        }

        Ok(Some(GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan {
            base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                value: start_address,
            },
            load_proofs: empty_direct_safe_thumb_block_transfer_load_proofs(),
            operation: GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation::Store,
            register_list,
            register_walk_plan,
            start_address,
            transfer_word_count: register_walk_plan.register_count(),
        }))
    }

    fn prove_direct_safe_thumb_load_multiple_writeback_no_program_counter_block_transfer(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        require_current_execution: bool,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan>, DolrusError> {
        if require_current_execution && !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }

        let Some(decoded_block_data_transfer_opcode) = active_block_tail_cursor
            .decoded_instruction()
            .thumb_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };
        self.prove_direct_safe_thumb_load_multiple_writeback_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)
    }

    fn prove_direct_safe_thumb_load_multiple_writeback_no_program_counter_decoded_block_transfer(
        &self,
        decoded_block_data_transfer_opcode: Arm7tdmiDecodedThumbBlockDataTransferOpcode,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan>, DolrusError> {
        let Arm7tdmiThumbBlockDataTransferOpcode::Load {
            base_register_index,
            register_list,
            increment_address: true,
            pre_index: false,
        } = decoded_block_data_transfer_opcode.opcode()
        else {
            return Ok(None);
        };
        if register_list == 0 || decoded_block_data_transfer_opcode.loads_program_counter() || decoded_block_data_transfer_opcode.load_skips_base_writeback() {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        if base_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_address) {
            return Ok(None);
        }

        let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();
        let mut load_proofs = empty_direct_safe_thumb_block_transfer_load_proofs();
        for transfer_index in 0..register_walk_plan.register_count() {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(base_address, transfer_index) else {
                return Ok(None);
            };
            let Some(load_proof) = self.prove_direct_safe_load_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)? else {
                return Ok(None);
            };
            load_proofs[usize::from(transfer_index)] = Some(load_proof);
        }

        Ok(Some(GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan {
            base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                register_index: base_register_index,
                value: base_address.wrapping_add(decoded_block_data_transfer_opcode.transferred_bytes()),
            },
            load_proofs,
            operation: GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation::Load,
            register_list,
            register_walk_plan,
            start_address: base_address,
            transfer_word_count: register_walk_plan.register_count(),
        }))
    }

    fn prove_direct_safe_thumb_store_multiple_no_program_counter_block_transfer(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        require_current_execution: bool,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan>, DolrusError> {
        if require_current_execution && !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }

        let Some(decoded_block_data_transfer_opcode) = active_block_tail_cursor
            .decoded_instruction()
            .thumb_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };
        self.prove_direct_safe_thumb_store_multiple_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)
    }

    fn prove_direct_safe_thumb_store_multiple_no_program_counter_decoded_block_transfer(
        &self,
        decoded_block_data_transfer_opcode: Arm7tdmiDecodedThumbBlockDataTransferOpcode,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan>, DolrusError> {
        let Arm7tdmiThumbBlockDataTransferOpcode::Store {
            base_register_index,
            register_list,
            increment_address: true,
            pre_index: false,
        } = decoded_block_data_transfer_opcode.opcode()
        else {
            return Ok(None);
        };
        if register_list == 0 {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        if base_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_address) {
            return Ok(None);
        }

        let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();
        for transfer_index in 0..register_walk_plan.register_count() {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(base_address, transfer_index) else {
                return Ok(None);
            };
            if self
                .memory_map
                .direct_safe_word_store_surface(transfer_address)
                .is_none()
            {
                return Ok(None);
            }
        }

        Ok(Some(GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan {
            base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                register_index: base_register_index,
                value: base_address.wrapping_add(decoded_block_data_transfer_opcode.transferred_bytes()),
            },
            load_proofs: empty_direct_safe_thumb_block_transfer_load_proofs(),
            operation: GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation::Store,
            register_list,
            register_walk_plan,
            start_address: base_address,
            transfer_word_count: register_walk_plan.register_count(),
        }))
    }

    pub(super) fn direct_safe_thumb_block_transfer_plan_is_current(
        &self,
        block_transfer_plan: &GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan,
    ) -> Result<bool, DolrusError> {
        if !matches!(block_transfer_plan.operation, GbaMachineArm7tdmiDirectSafeThumbBlockTransferOperation::Load) {
            return Ok(true);
        }

        for transfer_index in 0..block_transfer_plan.register_walk_plan.register_count() {
            if !self.direct_safe_load_proof_is_current(block_transfer_plan.load_proof_for_transfer(transfer_index)?)? {
                return Ok(false);
            }
        }

        Ok(true)
    }

    fn execute_direct_safe_arm_block_data_transfer_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(block_transfer_plan) = self.prove_current_executable_direct_safe_arm_block_transfer_plan_for_cursor(active_block_tail_cursor)? else {
            return Ok(None);
        };

        self.execute_proven_direct_safe_arm_block_transfer_from_active_block_tail_cursor(active_block_tail_cursor, block_transfer_plan)
    }

    pub(super) fn prove_current_executable_direct_safe_arm_block_transfer_plan_for_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DiagnosticsEnabled);
            return Ok(None);
        }

        let block_transfer_plan = if let Some(block_transfer_plan) =
            self.prove_direct_safe_arm_load_multiple_no_program_counter_block_transfer(active_block_tail_cursor, true)?
        {
            block_transfer_plan
        } else if let Some(block_transfer_plan) = self.prove_direct_safe_arm_store_multiple_no_program_counter_block_transfer(active_block_tail_cursor, true)? {
            block_transfer_plan
        } else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DirectSafeMemoryPlanMissing);
            self.arm7tdmi_performance_counters
                .record_direct_safe_memory_plan_missing_handler(performance_handler_kind(active_block_tail_cursor.decoded_instruction().handler_kind));
            return Ok(None);
        };
        Ok(Some(block_transfer_plan))
    }

    pub(super) fn prove_direct_safe_arm_block_transfer_plan_for_cached_instruction(
        &self,
        cached_decoded_instruction: CachedDecodedInstruction,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        if cached_decoded_instruction.handler_kind != DecodedHandlerKind::ArmBlockDataTransfer {
            return Ok(None);
        }
        if !should_execute_arm_opcode(
            cached_decoded_instruction.raw_opcode_bits,
            self.arm7tdmi_register_file.program_status_register(),
        ) {
            return Ok(None);
        }
        let Some(decoded_block_data_transfer_opcode) = cached_decoded_instruction
            .arm_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };

        if let Some(block_transfer_plan) =
            self.prove_direct_safe_arm_load_multiple_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)?
        {
            return Ok(Some(block_transfer_plan));
        }
        self.prove_direct_safe_arm_store_multiple_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)
    }

    pub(super) fn prove_trusted_executable_direct_safe_arm_block_transfer_plan_for_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            return Ok(None);
        }

        let block_transfer_plan =
            if let Some(block_transfer_plan) = self.prove_direct_safe_arm_load_multiple_no_program_counter_block_transfer(active_block_tail_cursor, false)? {
                block_transfer_plan
            } else if let Some(block_transfer_plan) =
                self.prove_direct_safe_arm_store_multiple_no_program_counter_block_transfer(active_block_tail_cursor, false)?
            {
                block_transfer_plan
            } else {
                return Ok(None);
            };
        Ok(Some(block_transfer_plan))
    }

    pub(super) fn execute_proven_direct_safe_arm_block_transfer_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        block_transfer_plan: GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };
        let cached_decoded_instruction = consumed_tail_cursor.decoded_instruction();
        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let execution_mode = consumed_tail_cursor.execution_mode();
        let next_tail_cursor = consumed_tail_cursor.next_tail_cursor();
        self.execute_proven_direct_safe_arm_block_transfer_from_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
            next_tail_cursor,
            block_transfer_plan,
        )
        .map(Some)
    }

    fn execute_direct_safe_arm_block_transfer_from_standard_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        let Some(block_transfer_plan) = self.prove_direct_safe_arm_block_transfer_plan_for_cached_instruction(cached_decoded_instruction)? else {
            return Ok(None);
        };
        let (instruction_step, _) = self
            .execute_proven_direct_safe_arm_block_transfer_from_cached_instruction(
                cached_decoded_instruction,
                instruction_address,
                instruction_fetch_timing_plan,
                execution_mode,
                None,
                block_transfer_plan,
            )?
            .into_parts();
        Ok(Some(instruction_step))
    }

    fn execute_proven_direct_safe_arm_block_transfer_from_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
        block_transfer_plan: GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan,
    ) -> Result<GbaMachineArm7tdmiActiveBlockTailInstructionStep, DolrusError> {
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        if execution_mode != ArmExecutionMode::Arm {
            return Err(DolrusError::new("gba machine direct-safe ARM block-transfer execution mode mismatch"));
        }

        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
            self.arm7tdmi_direct_safe_memory_plan_execution_count = self
                .arm7tdmi_direct_safe_memory_plan_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_instruction();

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        let (timing_outcome, execution_outcome, next_tail_cursor) = match block_transfer_plan.operation {
            GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Load => {
                for transfer_index in 0..block_transfer_plan.register_walk_plan.register_count() {
                    let load_proof = block_transfer_plan.load_proof_for_transfer(transfer_index)?;
                    let loaded_value = self
                        .memory_map
                        .load_direct_safe_word(load_proof.load_surface())?;
                    let register_index = block_transfer_plan
                        .register_walk_plan
                        .register_index_at(transfer_index);
                    self.arm7tdmi_register_file
                        .write_register(register_index, loaded_value)?;
                }
                if let Some(base_writeback) = block_transfer_plan.base_writeback {
                    self.arm7tdmi_register_file
                        .write_register(base_writeback.register_index, base_writeback.value)?;
                }
                advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;

                let timing_outcome = direct_safe_load_block_transfer_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    instruction_access_width,
                    block_transfer_plan.start_address,
                    block_transfer_plan.transfer_word_count,
                    game_pak_prefetch_state,
                    timing_surface,
                )?;
                let execution_outcome = GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer(
                    Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple {
                        register_list: block_transfer_plan.register_list,
                        base_writeback: block_transfer_plan.base_writeback,
                        used_user_register_bank: false,
                        restored_program_status_register: None,
                        loaded_program_counter: None,
                    },
                ));

                (timing_outcome, execution_outcome, next_tail_cursor)
            }
            GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Store => {
                for transfer_index in 0..block_transfer_plan.register_walk_plan.register_count() {
                    let transfer_address = checked_block_transfer_word_address(block_transfer_plan.start_address, transfer_index)
                        .ok_or_else(|| DolrusError::new("gba machine direct-safe ARM block-transfer address overflowed after proof"))?;
                    let store_surface = self
                        .memory_map
                        .direct_safe_store_surface(transfer_address, Arm7tdmiMemoryAccessWidth::Word)
                        .ok_or_else(|| DolrusError::new("gba machine direct-safe ARM block-transfer store surface was no longer available"))?;
                    let register_index = block_transfer_plan
                        .register_walk_plan
                        .register_index_at(transfer_index);
                    let stored_value = direct_safe_arm_store_value(register_index, self.arm7tdmi_register_file.read_register(register_index)?);
                    self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(transfer_address, Arm7tdmiMemoryAccessWidth::Word);
                    self.memory_map
                        .store_direct_safe_word(store_surface, stored_value)?;
                }
                if let Some(base_writeback) = block_transfer_plan.base_writeback {
                    self.arm7tdmi_register_file
                        .write_register(base_writeback.register_index, base_writeback.value)?;
                }
                advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
                let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
                    next_tail_cursor
                } else {
                    None
                };

                let timing_outcome = direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    instruction_access_width,
                    block_transfer_plan.start_address,
                    block_transfer_plan.transfer_word_count,
                    game_pak_prefetch_state,
                    timing_surface,
                )?;
                let execution_outcome = GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer(
                    Arm7tdmiArmBlockDataTransferExecutionOutcome::StoreMultiple {
                        register_list: block_transfer_plan.register_list,
                        base_writeback: block_transfer_plan.base_writeback,
                        used_user_register_bank: false,
                    },
                ));

                (timing_outcome, execution_outcome, next_tail_cursor)
            }
        };
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);
        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            cached_decoded_instruction.raw_opcode_bits,
            execution_outcome,
            None,
        );

        Ok(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor))
    }

    fn prove_direct_safe_arm_load_multiple_no_program_counter_block_transfer(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        require_current_execution: bool,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        if require_current_execution && !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }
        if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Arm {
            return Ok(None);
        }
        if !should_execute_arm_opcode(
            active_block_tail_cursor.decoded_instruction().raw_opcode_bits,
            self.arm7tdmi_register_file.program_status_register(),
        ) {
            return Ok(None);
        }

        let Some(decoded_block_data_transfer_opcode) = active_block_tail_cursor
            .decoded_instruction()
            .arm_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };
        self.prove_direct_safe_arm_load_multiple_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)
    }

    fn prove_direct_safe_arm_load_multiple_no_program_counter_decoded_block_transfer(
        &self,
        decoded_block_data_transfer_opcode: Arm7tdmiDecodedArmBlockDataTransferOpcode,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        let Arm7tdmiArmBlockDataTransferOpcode::Load {
            base_register_index,
            register_list,
            increment_address,
            pre_index,
            special_register_bank: false,
            writeback,
        } = decoded_block_data_transfer_opcode.opcode()
        else {
            return Ok(None);
        };
        if register_list == 0
            || base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
            || decoded_block_data_transfer_opcode.loads_program_counter()
            || decoded_block_data_transfer_opcode.load_skips_base_writeback()
        {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            decoded_block_data_transfer_opcode.transferred_bytes(),
            increment_address,
            pre_index,
        ) else {
            return Ok(None);
        };
        if start_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address) {
            return Ok(None);
        }

        let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();
        let mut load_proofs = empty_direct_safe_arm_block_transfer_load_proofs();
        for transfer_index in 0..register_walk_plan.register_count() {
            let Some(transfer_address) = checked_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(None);
            };
            let Some(load_proof) = self.prove_direct_safe_load_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)? else {
                return Ok(None);
            };
            load_proofs[usize::from(transfer_index)] = Some(load_proof);
        }

        let base_writeback = if writeback {
            Some(Arm7tdmiArmBlockDataTransferBaseWriteback {
                register_index: base_register_index,
                value: direct_safe_arm_block_transfer_writeback_value(base_address, decoded_block_data_transfer_opcode.transferred_bytes(), increment_address),
            })
        } else {
            None
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan {
            base_register_index,
            base_writeback,
            load_proofs,
            operation: GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Load,
            register_list,
            register_walk_plan,
            start_address,
            transfer_word_count: register_walk_plan.register_count(),
        }))
    }

    fn prove_direct_safe_arm_store_multiple_no_program_counter_block_transfer(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        require_current_execution: bool,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        if require_current_execution && !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }
        if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Arm {
            return Ok(None);
        }
        if !should_execute_arm_opcode(
            active_block_tail_cursor.decoded_instruction().raw_opcode_bits,
            self.arm7tdmi_register_file.program_status_register(),
        ) {
            return Ok(None);
        }

        let Some(decoded_block_data_transfer_opcode) = active_block_tail_cursor
            .decoded_instruction()
            .arm_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };
        self.prove_direct_safe_arm_store_multiple_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)
    }

    fn prove_direct_safe_arm_store_multiple_no_program_counter_decoded_block_transfer(
        &self,
        decoded_block_data_transfer_opcode: Arm7tdmiDecodedArmBlockDataTransferOpcode,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        let Arm7tdmiArmBlockDataTransferOpcode::Store {
            base_register_index,
            register_list,
            increment_address,
            pre_index,
            special_register_bank: false,
            writeback,
        } = decoded_block_data_transfer_opcode.opcode()
        else {
            return Ok(None);
        };
        if register_list == 0 || base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX || register_list & (1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0 {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            decoded_block_data_transfer_opcode.transferred_bytes(),
            increment_address,
            pre_index,
        ) else {
            return Ok(None);
        };
        if start_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address) {
            return Ok(None);
        }

        let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();
        for transfer_index in 0..register_walk_plan.register_count() {
            let Some(transfer_address) = checked_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(None);
            };
            if self
                .memory_map
                .direct_safe_word_store_surface(transfer_address)
                .is_none()
            {
                return Ok(None);
            }
        }
        let base_writeback = if writeback {
            Some(Arm7tdmiArmBlockDataTransferBaseWriteback {
                register_index: base_register_index,
                value: direct_safe_arm_block_transfer_writeback_value(base_address, decoded_block_data_transfer_opcode.transferred_bytes(), increment_address),
            })
        } else {
            None
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan {
            base_register_index,
            base_writeback,
            load_proofs: empty_direct_safe_arm_block_transfer_load_proofs(),
            operation: GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Store,
            register_list,
            register_walk_plan,
            start_address,
            transfer_word_count: register_walk_plan.register_count(),
        }))
    }

    pub(super) fn direct_safe_arm_block_transfer_plan_is_current(
        &self,
        block_transfer_plan: &GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan,
    ) -> Result<bool, DolrusError> {
        if !matches!(block_transfer_plan.operation, GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Load) {
            return Ok(true);
        }

        for transfer_index in 0..block_transfer_plan.register_walk_plan.register_count() {
            if !self.direct_safe_load_proof_is_current(block_transfer_plan.load_proof_for_transfer(transfer_index)?)? {
                return Ok(false);
            }
        }

        Ok(true)
    }

    fn direct_safe_active_tail_cursor_matches_current_execution(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<bool, DolrusError> {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        if active_block_tail_cursor.execution_mode() != execution_mode {
            return Ok(false);
        }

        let program_counter_value = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        let current_instruction_address = match execution_mode {
            ArmExecutionMode::Arm => program_counter_value.wrapping_sub(Arm7tdmiMemoryAccessWidth::Word.byte_count().wrapping_mul(2)),
            ArmExecutionMode::Thumb => program_counter_value.wrapping_sub(Arm7tdmiMemoryAccessWidth::Halfword.byte_count().wrapping_mul(2)),
        };

        Ok(active_block_tail_cursor.instruction_address() == current_instruction_address)
    }

    pub(super) fn safe_io_thumb_store_plan_for_active_tail_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiSafeIoThumbStorePlan>, DolrusError> {
        if self.execution_diagnostics_enabled() || !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }
        if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Thumb {
            return Ok(None);
        }
        if !matches!(
            active_block_tail_cursor.memory_plan_kind(),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset
        ) {
            return Ok(None);
        }

        let raw_opcode_bits = active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16;
        let (base_register_index, offset_value, data_register_index, operation, dependencies, memory_plan_kind) =
            match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
                Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                    base_register_index,
                    data_register_index,
                    immediate_offset,
                    operation,
                }) => (
                    base_register_index,
                    immediate_offset,
                    data_register_index,
                    operation,
                    GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(safe_io_thumb_register_mask(base_register_index), false),
                    GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset,
                ),
                Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                    base_register_index,
                    offset_register_index,
                    data_register_index,
                    operation,
                }) => {
                    let offset_value = self
                        .arm7tdmi_register_file
                        .read_register(offset_register_index)?;
                    (
                        base_register_index,
                        offset_value,
                        data_register_index,
                        operation,
                        GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(
                            safe_io_thumb_register_mask(base_register_index) | safe_io_thumb_register_mask(offset_register_index),
                            false,
                        ),
                        GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset,
                    )
                }
                _ => return Ok(None),
            };
        if !thumb_load_store_operation_is_direct_safe_store(operation) || operation == Arm7tdmiThumbLoadStoreOperation::StoreByte {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let store_address = base_address.wrapping_add(offset_value);
        let access_width = thumb_load_store_operation_access_width(operation);
        let aligned_store_address = access_width.aligned_address(store_address);

        let stored_value = self.arm7tdmi_register_file.read_register(data_register_index)?;
        if !self.safe_io_thumb_store_can_execute_in_active_tail(aligned_store_address, access_width, stored_value)? {
            return Ok(None);
        }

        Ok(Some(GbaMachineArm7tdmiSafeIoThumbStorePlan {
            address: aligned_store_address,
            access_width,
            data_register_index,
            dependencies,
            memory_plan_kind,
            requires_post_instruction_dma_service: safe_io_thumb_store_requires_post_instruction_dma_service(aligned_store_address, access_width, stored_value),
            requires_runtime_flush_after_store: safe_io_thumb_store_requires_runtime_flush_after_store(aligned_store_address, access_width, stored_value),
            stored_value,
        }))
    }

    pub(super) fn safe_io_arm_halfword_store_plan_for_active_tail_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiSafeIoArmHalfwordStorePlan>, DolrusError> {
        if self.execution_diagnostics_enabled() || !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }
        if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Arm {
            return Ok(None);
        }
        if !matches!(
            active_block_tail_cursor.memory_plan_kind(),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset
        ) {
            return Ok(None);
        }
        if !should_execute_arm_opcode(
            active_block_tail_cursor.decoded_instruction().raw_opcode_bits,
            self.arm7tdmi_register_file.program_status_register(),
        ) {
            return Ok(None);
        }

        let Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            source_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        }) = decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(active_block_tail_cursor.decoded_instruction().raw_opcode_bits)
        else {
            return Ok(None);
        };
        if writeback && base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let (offset_value, dependencies, memory_plan_kind) = match offset {
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset) => (
                immediate_offset,
                GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(safe_io_arm_register_mask(base_register_index), false),
                GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate,
            ),
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index) => (
                self.arm7tdmi_register_file
                    .read_register(offset_register_index)?,
                GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(
                    safe_io_arm_register_mask(base_register_index) | safe_io_arm_register_mask(offset_register_index),
                    false,
                ),
                GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset,
            ),
        };
        let indexed_address = if add_offset {
            base_address.wrapping_add(offset_value)
        } else {
            base_address.wrapping_sub(offset_value)
        };
        let store_address = if pre_index { indexed_address } else { base_address };
        if store_address != Arm7tdmiMemoryAccessWidth::Halfword.aligned_address(store_address) {
            return Ok(None);
        }
        if !interrupt_control_halfword_store_can_execute_in_active_tail(store_address) {
            return Ok(None);
        }

        let stored_value = direct_safe_arm_store_value(
            source_register_index,
            self.arm7tdmi_register_file
                .read_register(source_register_index)?,
        );
        if !self.interrupt_control_halfword_store_leaves_no_serviceable_pending_irq(store_address, stored_value as u16)? {
            return Ok(None);
        }
        Ok(Some(GbaMachineArm7tdmiSafeIoArmHalfwordStorePlan {
            address: store_address,
            base_writeback: writeback.then_some(GbaMachineArm7tdmiSafeIoArmBaseWriteback {
                register_index: base_register_index,
                value: indexed_address,
            }),
            dependencies,
            memory_plan_kind,
            requires_runtime_flush_after_store: false,
            source_register_index,
            stored_value,
        }))
    }

    fn interrupt_control_halfword_store_leaves_no_serviceable_pending_irq(
        &self,
        store_address: u32,
        stored_value: u16,
    ) -> Result<bool, DolrusError> {
        let register_bank = self.memory_map.io_register_bank()?;
        let mut interrupt_enable = register_bank.interrupt_enable();
        let mut interrupt_request = register_bank.interrupt_request();
        let mut master_interrupt_enable = register_bank.master_interrupt_enable();

        match store_address {
            GBA_IO_REGISTER_IE_ADDRESS => interrupt_enable = stored_value & GBA_IO_INTERRUPT_MASK,
            GBA_IO_REGISTER_IF_ADDRESS => interrupt_request &= !(stored_value & GBA_IO_INTERRUPT_MASK),
            GBA_IO_REGISTER_IME_ADDRESS => master_interrupt_enable = stored_value & GBA_IO_IME_MASK,
            _ => return Ok(false),
        }

        Ok(master_interrupt_enable == 0 || (interrupt_enable & interrupt_request) == 0)
    }

    fn safe_io_thumb_store_can_execute_in_active_tail(
        &self,
        store_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        stored_value: u32,
    ) -> Result<bool, DolrusError> {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let stored_halfword = stored_value as u16;
                if interrupt_control_halfword_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }
                if ppu_halfword_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }
                if waitcnt_halfword_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }

                self.dma_halfword_store_can_execute_in_active_tail(store_address, stored_halfword)
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                if ppu_word_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }

                self.dma_word_store_can_execute_in_active_tail(store_address, stored_value)
            }
            Arm7tdmiMemoryAccessWidth::Byte => Ok(false),
        }
    }

    pub(super) fn safe_io_thumb_block_store_plan_for_active_tail_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiSafeIoThumbBlockStorePlan>, DolrusError> {
        if self.execution_diagnostics_enabled() || !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }
        if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Thumb {
            return Ok(None);
        }

        let Some(decoded_block_data_transfer_opcode) = active_block_tail_cursor
            .decoded_instruction()
            .thumb_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };
        let Arm7tdmiThumbBlockDataTransferOpcode::Store {
            base_register_index,
            register_list,
            increment_address: true,
            pre_index: false,
        } = decoded_block_data_transfer_opcode.opcode()
        else {
            return Ok(None);
        };
        if register_list == 0 {
            return Ok(None);
        }

        let start_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        if start_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address) {
            return Ok(None);
        }
        let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();

        let mut requires_post_instruction_dma_service = false;
        let mut requires_runtime_flush_after_store = false;
        for transfer_index in 0..register_walk_plan.register_count() {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(None);
            };
            let register_index = register_walk_plan.register_index_at(transfer_index);
            let stored_value = self.arm7tdmi_register_file.read_register(register_index)?;
            if !self.safe_io_thumb_store_can_execute_in_active_tail(transfer_address, Arm7tdmiMemoryAccessWidth::Word, stored_value)? {
                return Ok(None);
            }
            requires_post_instruction_dma_service |=
                safe_io_thumb_store_requires_post_instruction_dma_service(transfer_address, Arm7tdmiMemoryAccessWidth::Word, stored_value);
            requires_runtime_flush_after_store |=
                safe_io_thumb_store_requires_runtime_flush_after_store(transfer_address, Arm7tdmiMemoryAccessWidth::Word, stored_value);
        }

        Ok(Some(GbaMachineArm7tdmiSafeIoThumbBlockStorePlan {
            base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                register_index: base_register_index,
                value: start_address.wrapping_add(decoded_block_data_transfer_opcode.transferred_bytes()),
            },
            register_list,
            register_walk_plan,
            requires_post_instruction_dma_service,
            requires_runtime_flush_after_store,
            start_address,
            transfer_word_count: register_walk_plan.register_count(),
        }))
    }

    fn dma_halfword_store_can_execute_in_active_tail(
        &self,
        store_address: u32,
        stored_value: u16,
    ) -> Result<bool, DolrusError> {
        if self.dma_controller.pending_channel().is_some() {
            return Ok(false);
        }
        let Some((channel_id, target)) = dma_halfword_store_target(store_address) else {
            return Ok(false);
        };
        match target {
            DmaRegisterStoreTarget::Control => {
                let stored_control = GbaDmaControl::new(stored_value).masked_for_channel(channel_id);
                Ok(!stored_control.enabled()
                    || stored_control.timing() == GbaDmaTransferTiming::Immediate
                    || self.dma_delayed_control_store_can_execute_in_active_tail(channel_id)?)
            }
            DmaRegisterStoreTarget::Setup => self.dma_setup_store_can_execute_in_active_tail(channel_id),
        }
    }

    fn dma_word_store_can_execute_in_active_tail(
        &self,
        store_address: u32,
        stored_value: u32,
    ) -> Result<bool, DolrusError> {
        if self.dma_controller.pending_channel().is_some() {
            return Ok(false);
        }
        let Some((channel_id, target)) = dma_word_store_target(store_address) else {
            return Ok(false);
        };

        match target {
            DmaRegisterStoreTarget::Control => {
                let stored_control = GbaDmaControl::new((stored_value >> 16) as u16).masked_for_channel(channel_id);
                Ok(!stored_control.enabled()
                    || stored_control.timing() == GbaDmaTransferTiming::Immediate
                    || self.dma_delayed_control_store_can_execute_in_active_tail(channel_id)?)
            }
            DmaRegisterStoreTarget::Setup => self.dma_setup_store_can_execute_in_active_tail(channel_id),
        }
    }

    fn dma_setup_store_can_execute_in_active_tail(
        &self,
        channel_id: GbaDmaChannelId,
    ) -> Result<bool, DolrusError> {
        let control = self.dma_channel_control(channel_id)?;
        Ok(!control.enabled() || control.timing() != GbaDmaTransferTiming::Immediate)
    }

    fn dma_delayed_control_store_can_execute_in_active_tail(
        &self,
        channel_id: GbaDmaChannelId,
    ) -> Result<bool, DolrusError> {
        self.dma_channel_is_disabled(channel_id)
    }

    fn dma_channel_is_disabled(
        &self,
        channel_id: GbaDmaChannelId,
    ) -> Result<bool, DolrusError> {
        Ok(!self.dma_channel_control(channel_id)?.enabled())
    }

    fn dma_channel_control(
        &self,
        channel_id: GbaDmaChannelId,
    ) -> Result<GbaDmaControl, DolrusError> {
        let register_bank = self.memory_map.io_register_bank()?;
        let control_value = register_bank.read_halfword(u32::from(channel_id.control_register_offset()))?;
        Ok(GbaDmaControl::new(control_value).masked_for_channel(channel_id))
    }

    fn record_direct_safe_memory_plan_missing_diagnostic(
        &mut self,
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        diagnostic: GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic,
    ) {
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_missing_reason(diagnostic.reason);
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_missing_address_region(diagnostic.address);
        let effect_kind = direct_safe_memory_plan_missing_effect_kind(memory_plan_kind);
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_missing_io_halfword_address_effect_kind(diagnostic.address, effect_kind);
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_missing_store_fence_class(diagnostic.address, effect_kind);
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_missing_access_width(diagnostic.access_width);
    }

    fn direct_safe_arm_single_data_transfer_memory_plan_miss_diagnostic(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic, DolrusError> {
        if !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::CursorMismatch,
                None,
                None,
            ));
        }

        let raw_opcode_bits = active_block_tail_cursor.decoded_instruction().raw_opcode_bits;
        if !should_execute_arm_opcode(raw_opcode_bits, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::ConditionFailed,
                None,
                None,
            ));
        }

        match decode_arm7tdmi_arm_single_data_transfer_opcode(raw_opcode_bits) {
            Some(Arm7tdmiArmSingleDataTransferOpcode::Load {
                base_register_index,
                destination_register_index,
                access_width,
                add_offset,
                pre_index,
                writeback,
                offset,
            }) => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let transfer_address = self.direct_safe_arm_single_data_transfer_address(base_address, add_offset, pre_index, offset)?;
                let reason = if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    || base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    || (writeback && base_register_index == destination_register_index)
                {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(false, transfer_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(access_width),
                ))
            }
            Some(Arm7tdmiArmSingleDataTransferOpcode::Store {
                base_register_index,
                access_width,
                add_offset,
                pre_index,
                offset,
                ..
            }) => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let transfer_address = self.direct_safe_arm_single_data_transfer_address(base_address, add_offset, pre_index, offset)?;
                let reason = if base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(true, transfer_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(access_width),
                ))
            }
            None => Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                None,
                None,
            )),
        }
    }

    fn direct_safe_arm_halfword_signed_data_transfer_memory_plan_miss_diagnostic(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic, DolrusError> {
        if !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::CursorMismatch,
                None,
                None,
            ));
        }

        let raw_opcode_bits = active_block_tail_cursor.decoded_instruction().raw_opcode_bits;
        if !should_execute_arm_opcode(raw_opcode_bits, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::ConditionFailed,
                None,
                None,
            ));
        }

        match decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(raw_opcode_bits) {
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            }) => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let transfer_address = self.direct_safe_arm_halfword_signed_transfer_address(base_address, add_offset, pre_index, offset)?;
                let access_width = Arm7tdmiMemoryAccessWidth::Halfword;
                let reason = if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    || (writeback && (base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX || base_register_index == destination_register_index))
                {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(false, transfer_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(access_width),
                ))
            }
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            }) => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let transfer_address = self.direct_safe_arm_halfword_signed_transfer_address(base_address, add_offset, pre_index, offset)?;
                let access_width = Arm7tdmiMemoryAccessWidth::Byte;
                let reason = if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    || (writeback && (base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX || base_register_index == destination_register_index))
                {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(false, transfer_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(access_width),
                ))
            }
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
                base_register_index,
                destination_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
            }) => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let transfer_address = self.direct_safe_arm_halfword_signed_transfer_address(base_address, add_offset, pre_index, offset)?;
                let access_width = Arm7tdmiMemoryAccessWidth::Halfword;
                let reason = if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    || (writeback && (base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX || base_register_index == destination_register_index))
                {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(false, transfer_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(access_width),
                ))
            }
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
                base_register_index,
                add_offset,
                pre_index,
                writeback,
                offset,
                ..
            }) => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let transfer_address = self.direct_safe_arm_halfword_signed_transfer_address(base_address, add_offset, pre_index, offset)?;
                let reason = if writeback && base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(true, transfer_address, Arm7tdmiMemoryAccessWidth::Halfword)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(Arm7tdmiMemoryAccessWidth::Halfword),
                ))
            }
            None => Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                None,
                None,
            )),
        }
    }

    fn direct_safe_arm_single_data_transfer_address(
        &self,
        base_address: u32,
        add_offset: bool,
        pre_index: bool,
        offset: Arm7tdmiArmSingleDataTransferOffset,
    ) -> Result<u32, DolrusError> {
        let offset_value = match offset {
            Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset) => immediate_offset,
            Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec) => {
                evaluate_arm_shifted_register_operand(&self.arm7tdmi_register_file, offset_operand_spec)?.value
            }
        };
        let indexed_address = direct_safe_arm_indexed_transfer_address(base_address, offset_value, add_offset);
        Ok(if pre_index { indexed_address } else { base_address })
    }

    fn direct_safe_arm_halfword_signed_transfer_address(
        &self,
        base_address: u32,
        add_offset: bool,
        pre_index: bool,
        offset: Arm7tdmiArmHalfwordSignedDataTransferOffset,
    ) -> Result<u32, DolrusError> {
        let offset_value = match offset {
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset) => immediate_offset,
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index) => self
                .arm7tdmi_register_file
                .read_register(offset_register_index)?,
        };
        let indexed_address = direct_safe_arm_indexed_transfer_address(base_address, offset_value, add_offset);
        Ok(if pre_index { indexed_address } else { base_address })
    }

    fn direct_safe_thumb_load_store_memory_plan_miss_diagnostic(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic, DolrusError> {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, execution_mode)?;
        if active_block_tail_cursor.execution_mode() != execution_mode || active_block_tail_cursor.instruction_address() != instruction_address {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::CursorMismatch,
                None,
                None,
            ));
        }

        let raw_opcode_bits = active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16;
        match active_block_tail_cursor.memory_plan_kind() {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad => {
                let Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { immediate_offset, .. }) = decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) else {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                        None,
                        Some(Arm7tdmiMemoryAccessWidth::Word),
                    ));
                };
                let program_counter_value = self
                    .arm7tdmi_register_file
                    .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
                let load_address = (program_counter_value & 0xFFFF_FFFC).wrapping_add(immediate_offset);
                let reason = self.direct_safe_load_plan_surface_miss_reason(load_address, Arm7tdmiMemoryAccessWidth::Word)?;
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(load_address),
                    Some(Arm7tdmiMemoryAccessWidth::Word),
                ))
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset => {
                let Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                    base_register_index,
                    immediate_offset,
                    operation,
                    ..
                }) = decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits)
                else {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                        None,
                        None,
                    ));
                };
                let access_width = thumb_load_store_operation_access_width(operation);
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let load_address = base_address.wrapping_add(immediate_offset);
                let reason = if !thumb_load_store_operation_is_direct_safe_load(operation) {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(false, load_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(load_address),
                    Some(access_width),
                ))
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset => {
                let Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                    base_register_index,
                    offset_register_index,
                    operation,
                    ..
                }) = decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits)
                else {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                        None,
                        None,
                    ));
                };
                let access_width = thumb_load_store_operation_access_width(operation);
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let offset_value = self
                    .arm7tdmi_register_file
                    .read_register(offset_register_index)?;
                let load_address = base_address.wrapping_add(offset_value);
                let reason = if !thumb_load_store_operation_is_direct_safe_load(operation) {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(false, load_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(load_address),
                    Some(access_width),
                ))
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset => {
                let Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                    base_register_index,
                    immediate_offset,
                    operation,
                    ..
                }) = decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits)
                else {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                        None,
                        None,
                    ));
                };
                let access_width = thumb_load_store_operation_access_width(operation);
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let store_address = base_address.wrapping_add(immediate_offset);
                let reason = if !thumb_load_store_operation_is_direct_safe_store(operation) {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(true, store_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(store_address),
                    Some(access_width),
                ))
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset => {
                let Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                    base_register_index,
                    offset_register_index,
                    operation,
                    ..
                }) = decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits)
                else {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                        None,
                        None,
                    ));
                };
                let access_width = thumb_load_store_operation_access_width(operation);
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                let offset_value = self
                    .arm7tdmi_register_file
                    .read_register(offset_register_index)?;
                let store_address = base_address.wrapping_add(offset_value);
                let reason = if !thumb_load_store_operation_is_direct_safe_store(operation) {
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation
                } else {
                    self.direct_safe_load_store_miss_reason(true, store_address, access_width)?
                };
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(store_address),
                    Some(access_width),
                ))
            }
            _ => Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::Unknown,
                None,
                None,
            )),
        }
    }

    fn direct_safe_thumb_block_data_transfer_memory_plan_miss_diagnostic(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic, DolrusError> {
        if !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::CursorMismatch,
                None,
                None,
            ));
        }

        let Some(decoded_block_data_transfer_opcode) = active_block_tail_cursor
            .decoded_instruction()
            .thumb_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::DecodeMismatch,
                None,
                Some(Arm7tdmiMemoryAccessWidth::Word),
            ));
        };

        match decoded_block_data_transfer_opcode.opcode() {
            Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                register_list,
                increment_address: true,
                pre_index: false,
            } => {
                let base_address = self
                    .arm7tdmi_register_file
                    .read_register(ARM_STACK_POINTER_REGISTER_INDEX)?;
                if register_list == 0
                    || decoded_block_data_transfer_opcode.loads_program_counter()
                    || decoded_block_data_transfer_opcode.load_skips_base_writeback()
                {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation,
                        Some(base_address),
                        Some(Arm7tdmiMemoryAccessWidth::Word),
                    ));
                }
                self.direct_safe_thumb_block_transfer_surface_miss_diagnostic(
                    false,
                    base_address,
                    decoded_block_data_transfer_opcode
                        .register_walk_plan()
                        .register_count(),
                )
            }
            Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                register_list,
                increment_address: false,
                pre_index: true,
            } => {
                let base_address = self
                    .arm7tdmi_register_file
                    .read_register(ARM_STACK_POINTER_REGISTER_INDEX)?;
                if register_list == 0 {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation,
                        Some(base_address),
                        Some(Arm7tdmiMemoryAccessWidth::Word),
                    ));
                }
                self.direct_safe_thumb_block_transfer_surface_miss_diagnostic(
                    true,
                    base_address.wrapping_sub(decoded_block_data_transfer_opcode.transferred_bytes()),
                    decoded_block_data_transfer_opcode
                        .register_walk_plan()
                        .register_count(),
                )
            }
            Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                increment_address: true,
                pre_index: false,
            } => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                if register_list == 0
                    || decoded_block_data_transfer_opcode.loads_program_counter()
                    || decoded_block_data_transfer_opcode.load_skips_base_writeback()
                {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation,
                        Some(base_address),
                        Some(Arm7tdmiMemoryAccessWidth::Word),
                    ));
                }
                self.direct_safe_thumb_block_transfer_surface_miss_diagnostic(
                    false,
                    base_address,
                    decoded_block_data_transfer_opcode
                        .register_walk_plan()
                        .register_count(),
                )
            }
            Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                increment_address: true,
                pre_index: false,
            } => {
                let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
                if register_list == 0 {
                    return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                        GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation,
                        Some(base_address),
                        Some(Arm7tdmiMemoryAccessWidth::Word),
                    ));
                }
                self.direct_safe_thumb_block_transfer_surface_miss_diagnostic(
                    true,
                    base_address,
                    decoded_block_data_transfer_opcode
                        .register_walk_plan()
                        .register_count(),
                )
            }
            _ => Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedOperation,
                None,
                Some(Arm7tdmiMemoryAccessWidth::Word),
            )),
        }
    }

    fn direct_safe_thumb_block_transfer_surface_miss_diagnostic(
        &self,
        store: bool,
        start_address: u32,
        transfer_word_count: u8,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic, DolrusError> {
        for transfer_index in 0..transfer_word_count {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::Unknown,
                    None,
                    Some(Arm7tdmiMemoryAccessWidth::Word),
                ));
            };
            let reason = self.direct_safe_load_store_miss_reason(store, transfer_address, Arm7tdmiMemoryAccessWidth::Word)?;
            if reason != GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::Unknown {
                return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
                    reason,
                    Some(transfer_address),
                    Some(Arm7tdmiMemoryAccessWidth::Word),
                ));
            }
        }

        Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic::new(
            GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::Unknown,
            Some(start_address),
            Some(Arm7tdmiMemoryAccessWidth::Word),
        ))
    }

    fn direct_safe_load_store_miss_reason(
        &self,
        store: bool,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason, DolrusError> {
        if address != access_width.aligned_address(address) {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnalignedAddress);
        }

        if store {
            if self
                .prove_direct_safe_store_region(address, access_width)?
                .is_some()
            {
                Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::Unknown)
            } else {
                Ok(classify_direct_safe_store_plan_surface_miss_reason(address))
            }
        } else {
            self.direct_safe_load_plan_surface_miss_reason(address, access_width)
        }
    }

    fn direct_safe_load_plan_surface_miss_reason(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason, DolrusError> {
        if self
            .prove_direct_safe_load_region(address, access_width)?
            .is_some()
        {
            return Ok(GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::Unknown);
        }

        Ok(classify_direct_safe_load_plan_surface_miss_reason(address, access_width))
    }

    pub(super) fn execute_register_only_cached_arm7tdmi_active_block_tail_run(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        max_cycle_count: u32,
        max_op_count: u16,
        run_setup_is_trusted: bool,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if max_cycle_count == 0 || max_op_count == 0 || self.execution_diagnostics_enabled() {
            let fallback_reason = if self.execution_diagnostics_enabled() {
                GbaMachineArm7tdmiBlockFallbackReason::DiagnosticsEnabled
            } else {
                GbaMachineArm7tdmiBlockFallbackReason::RuntimeBudgetEmpty
            };
            self.arm7tdmi_performance_counters
                .record_fallback_reason(fallback_reason);
            return Ok(None);
        }

        // The runtime-safe loop only enters this run path with a current or carried cursor.
        #[cfg(debug_assertions)]
        {
            let execution_mode = self
                .arm7tdmi_register_file
                .program_status_register()
                .execution_mode();
            let instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, execution_mode)?;
            if active_block_tail_cursor.execution_mode() != execution_mode || active_block_tail_cursor.instruction_address() != instruction_address {
                self.clear_active_arm7tdmi_block_cursor();
                self.arm7tdmi_performance_counters
                    .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMismatch);
                return Ok(None);
            }
        }

        let register_only_max_op_count = max_op_count.min(active_block_tail_cursor.remaining_register_only_run_op_count());
        let run = if run_setup_is_trusted {
            self.peek_trusted_active_arm7tdmi_block_tail_run(active_block_tail_cursor, register_only_max_op_count)
        } else {
            self.peek_active_arm7tdmi_block_tail_run(active_block_tail_cursor, register_only_max_op_count)
        };
        let Some(run) = run else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::RegisterOnlyRunUnavailable);
            self.arm7tdmi_performance_counters
                .record_register_only_run_unavailable_handler(performance_handler_kind(active_block_tail_cursor.decoded_instruction().handler_kind));
            if active_block_tail_cursor.decoded_instruction().handler_kind == DecodedHandlerKind::ThumbLoadStore {
                self.arm7tdmi_performance_counters
                    .record_register_only_run_unavailable_thumb_load_store_shape(active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16);
            } else if active_block_tail_cursor.decoded_instruction().handler_kind == DecodedHandlerKind::ThumbBlockDataTransfer {
                self.arm7tdmi_performance_counters
                    .record_register_only_run_unavailable_thumb_block_data_transfer_shape(
                        active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16,
                    );
            }
            return Ok(None);
        };

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let run_outcome = match run.execution_mode() {
            ArmExecutionMode::Arm => {
                self.execute_register_only_cached_active_block_tail_arm_run_core(run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)?
            }
            ArmExecutionMode::Thumb => {
                self.execute_register_only_cached_active_block_tail_thumb_run_core(run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)?
            }
        };

        self.arm7tdmi_game_pak_prefetch_state = run_outcome.game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, run_outcome.last_execution_mode, run_outcome.last_instruction_address);
        #[cfg(test)]
        {
            self.arm7tdmi_register_only_cached_block_run_fetch_queue_refresh_count = self
                .arm7tdmi_register_only_cached_block_run_fetch_queue_refresh_count
                .saturating_add(1);
        }

        let executed_instruction_count = run_outcome.executed_instruction_count as usize;
        let next_tail_cursor = if executed_instruction_count == run.op_count() {
            if let Some(next_tail_cursor_after_full_run) = run.trusted_next_tail_cursor_after_full_run() {
                self.advance_active_arm7tdmi_block_tail_cursor_after_trusted_full_run(
                    active_block_tail_cursor,
                    executed_instruction_count,
                    next_tail_cursor_after_full_run,
                )
            } else {
                self.advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(active_block_tail_cursor, executed_instruction_count)
            }
        } else {
            self.advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(active_block_tail_cursor, executed_instruction_count)
        };
        let Some(next_tail_cursor) = next_tail_cursor else {
            return Ok(None);
        };
        #[cfg(test)]
        {
            self.arm7tdmi_register_only_cached_block_run_count = self
                .arm7tdmi_register_only_cached_block_run_count
                .saturating_add(1);
            self.arm7tdmi_register_only_cached_block_run_instruction_count = self
                .arm7tdmi_register_only_cached_block_run_instruction_count
                .saturating_add(run_outcome.executed_instruction_count);
        }
        self.arm7tdmi_performance_counters
            .record_register_only_cached_block_run(run_outcome.executed_instruction_count);

        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            run_outcome.total_cycle_count,
            run_outcome.executed_instruction_count,
            next_tail_cursor,
        )))
    }

    pub(super) fn execute_prepared_static_register_only_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_register_run_op_count: u16,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if max_cycle_count == 0 || prepared_register_run_op_count == 0 {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback();
            return Ok(None);
        }

        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        for op_index in 0..prepared_register_run_op_count {
            let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
            let expected_instruction_address = instruction_address.wrapping_add(u32::from(op_index).saturating_mul(execution_mode.instruction_width_bytes()));
            if standard_execution_source.instruction_address() != expected_instruction_address || standard_execution_source.execution_mode() != execution_mode {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback();
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count);
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            }

            let cached_decoded_instruction = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)?;
            if !cached_decoded_instruction.is_some_and(prepared_static_register_only_decoded_instruction_is_supported) {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback();
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count);
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            }

            let instruction_step = self.execute_next_arm7tdmi_instruction_with_standard_execution_source_and_cached_decoded_instruction_hint(
                standard_execution_source,
                cached_decoded_instruction,
            )?;
            if instruction_step.writes_program_counter() {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count.saturating_add(1));
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count.saturating_add(instruction_step.cycle_count()),
                    executed_instruction_count.saturating_add(1),
                    None,
                )));
            }
            total_cycle_count = total_cycle_count
                .checked_add(instruction_step.cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static register-only effect block cycle count overflowed"))?;
            executed_instruction_count = executed_instruction_count.saturating_add(1);
        }

        if executed_instruction_count == u32::from(prepared_register_run_op_count) {
            let actual_exit_address = self
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
            if actual_exit_address != static_exit_program_counter {
                return Err(DolrusError::new(format!(
                    "gba machine prepared static register-only effect block exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
                )));
            }
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            None,
        )))
    }

    pub(super) fn execute_prepared_static_block_memory_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if max_cycle_count == 0 || prepared_block_memory_op_count == 0 {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::EmptyRun);
            return Ok(None);
        }
        if self.dma_controller.pending_channel().is_some() {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::PendingDma);
            return Ok(None);
        }
        if !matches!(memory_entry_kind, GbaMachineArm7tdmiPreparedMemoryEntryKind::None) {
            let prepared_memory_payload = self.prepared_memory_effect_payload_for_execution_address(instruction_address, execution_mode);
            if prepared_memory_payload.op_count() != 0
                && (prepared_memory_payload.kind() != memory_entry_kind || prepared_memory_payload.op_count() != prepared_block_memory_op_count)
            {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch);
                return Ok(None);
            }
            let _prepared_memory_effect_layout_is_known = prepared_memory_payload.memory_effect_layout().is_known();
            if let Some(prepared_run_step) = self.try_execute_prepared_static_arm_block_transfer_layout_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
                prepared_memory_payload.memory_effect_layout(),
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_thumb_store_multiple_layout_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
                prepared_memory_payload.memory_effect_layout(),
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_thumb_load_multiple_layout_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
                prepared_memory_payload.memory_effect_layout(),
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_direct_memory_layout_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
                prepared_memory_payload.memory_effect_layout(),
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_table_init_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
                prepared_memory_payload.memory_effect_layout(),
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_bulk_memory_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
            )? {
                return Ok(Some(prepared_run_step));
            }
            if let Some(prepared_run_step) = self.try_execute_prepared_static_direct_memory_effect_block_entry_run(
                instruction_address,
                execution_mode,
                max_cycle_count,
                prepared_block_memory_op_count,
                static_exit_program_counter,
            )? {
                return Ok(Some(prepared_run_step));
            }
        }

        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        for op_index in 0..prepared_block_memory_op_count {
            let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
            let expected_instruction_address = instruction_address.wrapping_add(u32::from(op_index).saturating_mul(execution_mode.instruction_width_bytes()));
            if standard_execution_source.instruction_address() != expected_instruction_address || standard_execution_source.execution_mode() != execution_mode {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::SourceMismatch);
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count);
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            }

            let cached_decoded_instruction = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)?;
            let Some(cached_decoded_instruction) = cached_decoded_instruction else {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::DecodeMiss);
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count);
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            };
            if !prepared_static_block_memory_decoded_instruction_is_supported(cached_decoded_instruction) {
                if executed_instruction_count == 0 {
                    self.arm7tdmi_performance_counters
                        .record_prepared_effect_block_entry_fallback_reason(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::UnsupportedInstruction);
                    return Ok(None);
                }
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count);
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            }

            let instruction_step = self.execute_next_arm7tdmi_instruction_with_standard_execution_source_and_cached_decoded_instruction_hint(
                standard_execution_source,
                Some(cached_decoded_instruction),
            )?;
            if instruction_step.writes_program_counter() {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count.saturating_add(1));
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count.saturating_add(instruction_step.cycle_count()),
                    executed_instruction_count.saturating_add(1),
                    None,
                )));
            }
            total_cycle_count = total_cycle_count
                .checked_add(instruction_step.cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static block-memory effect block cycle count overflowed"))?;
            executed_instruction_count = executed_instruction_count.saturating_add(1);
        }

        if executed_instruction_count == u32::from(prepared_block_memory_op_count) {
            let actual_exit_address = self
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
            if actual_exit_address != static_exit_program_counter {
                return Err(DolrusError::new(format!(
                    "gba machine prepared static block-memory effect block exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
                )));
            }
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            None,
        )))
    }

    fn try_execute_prepared_static_arm_block_transfer_layout_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
        memory_effect_layout: emulation_common_effect_graph::EffectGraphMemoryEffectLayout,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled()
            || execution_mode != ArmExecutionMode::Arm
            || max_cycle_count == 0
            || prepared_block_memory_op_count != 1
            || !memory_effect_layout.is_block_effect()
            || memory_effect_layout.is_read_effect() == memory_effect_layout.is_write_effect()
            || memory_effect_layout.access_byte_width() != 4
            || memory_effect_layout.transfer_count() == 0
            || memory_effect_layout.transfer_count() > u32::from(ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT as u8)
            || memory_effect_layout.source_start_offset() != 0
            || memory_effect_layout.destination_start_offset() != 0
            || memory_effect_layout.data_register_mask() == 0
            || memory_effect_layout.data_register_mask() & (1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0
        {
            return Ok(None);
        }
        let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
            return Ok(None);
        };
        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return Ok(None);
        };
        if source_base_register_index != destination_base_register_index || source_base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return Ok(None);
        }
        if memory_effect_layout.is_read_effect() && memory_effect_layout.data_register_mask() & (1u16 << source_base_register_index) != 0 {
            return Ok(None);
        }

        let transfer_word_count =
            u8::try_from(memory_effect_layout.transfer_count()).map_err(|_| DolrusError::new("gba machine prepared ARM block-transfer count exceeded u8"))?;
        let register_walk_plan = Arm7tdmiArmBlockDataTransferRegisterWalkPlan::new(memory_effect_layout.data_register_mask());
        if register_walk_plan.register_count() != transfer_word_count {
            return Ok(None);
        }
        for transfer_index in 0..transfer_word_count {
            let register_index = u8::try_from(register_walk_plan.register_index_at(transfer_index))
                .map_err(|_| DolrusError::new("gba machine prepared ARM block-transfer register index exceeded u8"))?;
            if memory_effect_layout.ordered_data_register_index(u32::from(transfer_index)) != Some(register_index) {
                return Ok(None);
            }
        }

        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }
        let Some(cached_decoded_instruction) = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)? else {
            return Ok(None);
        };
        if !prepared_arm_block_transfer_layout_matches_current_instruction(cached_decoded_instruction, source_base_register_index, memory_effect_layout)
            || !should_execute_arm_opcode(
                cached_decoded_instruction.raw_opcode_bits,
                self.arm7tdmi_register_file.program_status_register(),
            )
        {
            return Ok(None);
        }

        let base_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(source_base_register_index))?;
        let transfer_byte_count = u32::try_from(memory_effect_layout.transfer_byte_count())
            .map_err(|_| DolrusError::new("gba machine prepared ARM block-transfer byte count exceeded u32"))?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            transfer_byte_count,
            memory_effect_layout.block_transfer_increments_address(),
            memory_effect_layout.block_transfer_pre_indexes(),
        ) else {
            return Ok(None);
        };
        if start_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address) {
            return Ok(None);
        }

        let mut load_proofs = empty_direct_safe_arm_block_transfer_load_proofs();
        if memory_effect_layout.is_read_effect() {
            for transfer_index in 0..transfer_word_count {
                let Some(transfer_address) = checked_block_transfer_word_address(start_address, transfer_index) else {
                    return Ok(None);
                };
                let Some(load_proof) = self.prove_direct_safe_load_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)? else {
                    return Ok(None);
                };
                load_proofs[usize::from(transfer_index)] = Some(load_proof);
            }
        } else {
            for transfer_index in 0..transfer_word_count {
                let Some(transfer_address) = checked_block_transfer_word_address(start_address, transfer_index) else {
                    return Ok(None);
                };
                if self
                    .memory_map
                    .direct_safe_word_store_surface(transfer_address)
                    .is_none()
                {
                    return Ok(None);
                }
            }
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
        let timing_outcome = if memory_effect_layout.is_read_effect() {
            direct_safe_load_block_transfer_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                start_address,
                transfer_word_count,
                self.arm7tdmi_game_pak_prefetch_state,
                self.arm7tdmi_timing_surface,
            )?
        } else {
            direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                start_address,
                transfer_word_count,
                self.arm7tdmi_game_pak_prefetch_state,
                self.arm7tdmi_timing_surface,
            )?
        };
        let total_cycle_count = timing_outcome.total_cycle_count();
        if total_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared ARM block-transfer instruction",
            ));
        }
        if total_cycle_count > max_cycle_count {
            return Ok(None);
        }

        if memory_effect_layout.is_read_effect() {
            for transfer_index in 0..transfer_word_count {
                let load_proof = load_proofs[usize::from(transfer_index)]
                    .ok_or_else(|| DolrusError::new("gba machine prepared ARM block-transfer proof was missing during execution"))?;
                let loaded_value = self
                    .memory_map
                    .load_direct_safe_word(load_proof.load_surface())?;
                let register_index = register_walk_plan.register_index_at(transfer_index);
                self.arm7tdmi_register_file
                    .write_register(register_index, loaded_value)?;
            }
        } else {
            for transfer_index in 0..transfer_word_count {
                let transfer_address = checked_block_transfer_word_address(start_address, transfer_index)
                    .ok_or_else(|| DolrusError::new("gba machine prepared ARM block-transfer address overflowed during execution"))?;
                let store_surface = self
                    .memory_map
                    .direct_safe_word_store_surface(transfer_address)
                    .ok_or_else(|| DolrusError::new("gba machine prepared ARM block-transfer store surface was no longer available"))?;
                let register_index = register_walk_plan.register_index_at(transfer_index);
                let stored_value = direct_safe_arm_store_value(register_index, self.arm7tdmi_register_file.read_register(register_index)?);
                self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(transfer_address, Arm7tdmiMemoryAccessWidth::Word);
                self.memory_map
                    .store_direct_safe_word(store_surface, stored_value)?;
            }
        }
        if memory_effect_layout.block_transfer_writes_back() {
            let base_writeback_value =
                direct_safe_arm_block_transfer_writeback_value(base_address, transfer_byte_count, memory_effect_layout.block_transfer_increments_address());
            self.arm7tdmi_register_file
                .write_register(usize::from(source_base_register_index), base_writeback_value)?;
        }
        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;

        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let actual_exit_address = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine prepared ARM block-transfer exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(1);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_block_transfer_execution(u64::from(transfer_byte_count));
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(total_cycle_count, 1, None)))
    }

    fn try_execute_prepared_static_thumb_load_multiple_layout_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
        memory_effect_layout: emulation_common_effect_graph::EffectGraphMemoryEffectLayout,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled()
            || execution_mode != ArmExecutionMode::Thumb
            || max_cycle_count == 0
            || prepared_block_memory_op_count != 1
            || !memory_effect_layout.is_block_effect()
            || !memory_effect_layout.is_read_effect()
            || memory_effect_layout.is_write_effect()
            || memory_effect_layout.access_byte_width() != 4
            || memory_effect_layout.transfer_count() == 0
            || memory_effect_layout.transfer_count() > u32::from(ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT as u8)
            || memory_effect_layout.source_start_offset() != 0
            || memory_effect_layout.destination_start_offset() != 0
            || !memory_effect_layout.block_transfer_increments_address()
            || memory_effect_layout.block_transfer_pre_indexes()
            || !memory_effect_layout.block_transfer_writes_back()
        {
            return Ok(None);
        }
        let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
            return Ok(None);
        };
        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return Ok(None);
        };
        if source_base_register_index != destination_base_register_index || memory_effect_layout.data_register_mask() == 0 {
            return Ok(None);
        }
        let loads_program_counter = memory_effect_layout.data_register_mask() & (1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0;
        let is_load_multiple = !loads_program_counter && destination_base_register_index <= 7 && memory_effect_layout.data_register_mask() & !0x00FF == 0;
        let is_pop = destination_base_register_index == ARM_STACK_POINTER_REGISTER_INDEX as u8
            && memory_effect_layout.data_register_mask() & !((1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) | 0x00FF) == 0;
        if (!is_load_multiple && !is_pop) || memory_effect_layout.data_register_mask() & (1u16 << destination_base_register_index) != 0 {
            return Ok(None);
        }

        let transfer_word_count = u8::try_from(memory_effect_layout.transfer_count())
            .map_err(|_| DolrusError::new("gba machine prepared Thumb load-multiple transfer count exceeded u8"))?;
        let register_walk_plan = Arm7tdmiThumbBlockDataTransferRegisterWalkPlan::new(memory_effect_layout.data_register_mask());
        if register_walk_plan.register_count() != transfer_word_count {
            return Ok(None);
        }
        for transfer_index in 0..transfer_word_count {
            let register_index = u8::try_from(register_walk_plan.register_index_at(transfer_index))
                .map_err(|_| DolrusError::new("gba machine prepared Thumb load-multiple register index exceeded u8"))?;
            if memory_effect_layout.ordered_data_register_index(u32::from(transfer_index)) != Some(register_index) {
                return Ok(None);
            }
        }

        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }
        let Some(cached_decoded_instruction) = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)? else {
            return Ok(None);
        };
        if !prepared_thumb_block_transfer_layout_matches_current_instruction(cached_decoded_instruction, destination_base_register_index, memory_effect_layout)
        {
            return Ok(None);
        }

        let base_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(destination_base_register_index))?;
        if base_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_address) {
            return Ok(None);
        }
        let transfer_byte_count = u32::try_from(memory_effect_layout.transfer_byte_count())
            .map_err(|_| DolrusError::new("gba machine prepared Thumb load-multiple transfer byte count exceeded u32"))?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            transfer_byte_count,
            memory_effect_layout.block_transfer_increments_address(),
            memory_effect_layout.block_transfer_pre_indexes(),
        ) else {
            return Ok(None);
        };
        if start_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address) {
            return Ok(None);
        }

        let mut load_proofs = empty_direct_safe_arm_block_transfer_load_proofs();
        for transfer_index in 0..transfer_word_count {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(None);
            };
            let Some(load_proof) = self.prove_direct_safe_load_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)? else {
                return Ok(None);
            };
            load_proofs[usize::from(transfer_index)] = Some(load_proof);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
        let timing_outcome = if loads_program_counter {
            let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new_with_timing_surface(
                fetch_kind,
                instruction_address,
                execution_mode,
                instruction_fetch_timing_plan.access_width(),
                instruction_fetch_timing_plan.access_region(),
                self.arm7tdmi_game_pak_prefetch_state,
                self.arm7tdmi_timing_surface,
            );
            cycle_counter.record_current_instruction_fetch_with_current_timing_surface()?;
            cycle_counter.buffer_block_transfer_prefetch_overlap();
            for transfer_index in 0..transfer_word_count {
                let transfer_address = checked_thumb_block_transfer_word_address(start_address, transfer_index)
                    .ok_or_else(|| DolrusError::new("gba machine prepared Thumb load-multiple transfer address overflowed during timing"))?;
                cycle_counter.record_data_load_with_current_timing_surface(transfer_address, Arm7tdmiMemoryAccessWidth::Word)?;
            }
            cycle_counter.record_block_data_transfer_timing_correction_with_current_timing_surface(true, transfer_word_count)?;
            cycle_counter.record_data_access_fetch_penalty_with_current_timing_surface()?;
            let target_instruction_address = self.memory_map.load_direct_safe_word(
                load_proofs[usize::from(transfer_word_count.saturating_sub(1))]
                    .ok_or_else(|| DolrusError::new("gba machine prepared Thumb PC load proof was missing during timing"))?
                    .load_surface(),
            )? & THUMB_BLOCK_DATA_TRANSFER_TARGET_MASK;
            cycle_counter.record_control_transfer_pipeline_refill_with_current_timing_surface(target_instruction_address, ArmExecutionMode::Thumb)?;
            cycle_counter.finish()
        } else {
            direct_safe_load_block_transfer_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                start_address,
                transfer_word_count,
                self.arm7tdmi_game_pak_prefetch_state,
                self.arm7tdmi_timing_surface,
            )?
        };
        let total_cycle_count = timing_outcome.total_cycle_count();
        if total_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb load-multiple instruction",
            ));
        }
        if total_cycle_count > max_cycle_count {
            return Ok(None);
        }

        for transfer_index in 0..transfer_word_count {
            let load_proof = load_proofs[usize::from(transfer_index)]
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb load-multiple proof was missing during execution"))?;
            let loaded_value = self
                .memory_map
                .load_direct_safe_word(load_proof.load_surface())?;
            let register_index = register_walk_plan.register_index_at(transfer_index);
            self.arm7tdmi_register_file
                .write_register(register_index, loaded_value)?;
        }
        let base_writeback_value =
            direct_safe_arm_block_transfer_writeback_value(base_address, transfer_byte_count, memory_effect_layout.block_transfer_increments_address());
        self.arm7tdmi_register_file
            .write_register(usize::from(destination_base_register_index), base_writeback_value)?;
        if loads_program_counter {
            let target_instruction_address = self
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
                & THUMB_BLOCK_DATA_TRANSFER_TARGET_MASK;
            prepare_program_counter_for_control_transfer(&mut self.arm7tdmi_register_file, target_instruction_address, ArmExecutionMode::Thumb)?;
        } else {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        }

        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if loads_program_counter {
            self.clear_active_arm7tdmi_block_cursor();
            self.latch_external_bios_prefetch_after_bios_control_transfer(instruction_address)?;
            self.arm7tdmi_sequential_fetch_queue.clear();
        } else {
            self.arm7tdmi_sequential_fetch_queue
                .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);
        }

        if !loads_program_counter {
            let actual_exit_address = self
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
            if actual_exit_address != static_exit_program_counter {
                return Err(DolrusError::new(format!(
                    "gba machine prepared Thumb load-multiple exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
                )));
            }
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(1);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_block_transfer_execution(u64::from(transfer_byte_count));
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(total_cycle_count, 1, None)))
    }

    fn try_execute_prepared_static_thumb_store_multiple_layout_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
        memory_effect_layout: emulation_common_effect_graph::EffectGraphMemoryEffectLayout,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled()
            || execution_mode != ArmExecutionMode::Thumb
            || max_cycle_count == 0
            || prepared_block_memory_op_count != 1
            || !memory_effect_layout.is_block_effect()
            || !memory_effect_layout.is_write_effect()
            || memory_effect_layout.is_read_effect()
            || memory_effect_layout.access_byte_width() != 4
            || memory_effect_layout.transfer_count() == 0
            || memory_effect_layout.transfer_count() > u32::from(ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT as u8)
            || memory_effect_layout.source_start_offset() != 0
            || memory_effect_layout.destination_start_offset() != 0
            || !memory_effect_layout.block_transfer_writes_back()
        {
            return Ok(None);
        }
        let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
            return Ok(None);
        };
        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return Ok(None);
        };
        if source_base_register_index != destination_base_register_index || memory_effect_layout.data_register_mask() == 0 {
            return Ok(None);
        }
        let is_store_multiple = destination_base_register_index <= 7
            && memory_effect_layout.block_transfer_increments_address()
            && !memory_effect_layout.block_transfer_pre_indexes()
            && memory_effect_layout.data_register_mask() & !0x00FF == 0
            && memory_effect_layout.data_register_mask() & (1u16 << destination_base_register_index) == 0;
        let is_push = destination_base_register_index == ARM_STACK_POINTER_REGISTER_INDEX as u8
            && !memory_effect_layout.block_transfer_increments_address()
            && memory_effect_layout.block_transfer_pre_indexes()
            && memory_effect_layout.data_register_mask() & !((1u16 << 14) | 0x00FF) == 0;
        if !is_store_multiple && !is_push {
            return Ok(None);
        }

        let transfer_word_count = u8::try_from(memory_effect_layout.transfer_count())
            .map_err(|_| DolrusError::new("gba machine prepared Thumb store-multiple transfer count exceeded u8"))?;
        let register_walk_plan = Arm7tdmiThumbBlockDataTransferRegisterWalkPlan::new(memory_effect_layout.data_register_mask());
        if register_walk_plan.register_count() != transfer_word_count {
            return Ok(None);
        }
        for transfer_index in 0..transfer_word_count {
            let register_index = u8::try_from(register_walk_plan.register_index_at(transfer_index))
                .map_err(|_| DolrusError::new("gba machine prepared Thumb store-multiple register index exceeded u8"))?;
            if memory_effect_layout.ordered_data_register_index(u32::from(transfer_index)) != Some(register_index) {
                return Ok(None);
            }
        }

        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }

        let base_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(destination_base_register_index))?;
        if base_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_address) {
            return Ok(None);
        }
        let transfer_byte_count = u32::try_from(memory_effect_layout.transfer_byte_count())
            .map_err(|_| DolrusError::new("gba machine prepared Thumb store-multiple transfer byte count exceeded u32"))?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            transfer_byte_count,
            memory_effect_layout.block_transfer_increments_address(),
            memory_effect_layout.block_transfer_pre_indexes(),
        ) else {
            return Ok(None);
        };
        if start_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address) {
            return Ok(None);
        }

        for transfer_index in 0..transfer_word_count {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(None);
            };
            if self
                .memory_map
                .direct_safe_word_store_surface(transfer_address)
                .is_none()
            {
                return Ok(None);
            }
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
        let timing_outcome = direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            instruction_fetch_timing_plan.access_width(),
            start_address,
            transfer_word_count,
            self.arm7tdmi_game_pak_prefetch_state,
            self.arm7tdmi_timing_surface,
        )?;
        let total_cycle_count = timing_outcome.total_cycle_count();
        if total_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb store-multiple instruction",
            ));
        }
        if total_cycle_count > max_cycle_count {
            return Ok(None);
        }

        for transfer_index in 0..transfer_word_count {
            let transfer_address = checked_thumb_block_transfer_word_address(start_address, transfer_index)
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb store-multiple transfer address overflowed during execution"))?;
            let store_surface = self
                .memory_map
                .direct_safe_word_store_surface(transfer_address)
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb store-multiple store surface was no longer available"))?;
            let register_index = register_walk_plan.register_index_at(transfer_index);
            let stored_value = self.arm7tdmi_register_file.read_register(register_index)?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(transfer_address, Arm7tdmiMemoryAccessWidth::Word);
            self.memory_map
                .store_direct_safe_word(store_surface, stored_value)?;
        }
        let base_writeback_value =
            direct_safe_arm_block_transfer_writeback_value(base_address, transfer_byte_count, memory_effect_layout.block_transfer_increments_address());
        self.arm7tdmi_register_file
            .write_register(usize::from(destination_base_register_index), base_writeback_value)?;
        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;

        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let actual_exit_address = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine prepared Thumb store-multiple exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(1);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_block_transfer_execution(u64::from(transfer_byte_count));
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(total_cycle_count, 1, None)))
    }

    fn try_execute_prepared_static_direct_memory_layout_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
        memory_effect_layout: emulation_common_effect_graph::EffectGraphMemoryEffectLayout,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled()
            || execution_mode != ArmExecutionMode::Thumb
            || max_cycle_count == 0
            || prepared_block_memory_op_count != 1
            || !memory_effect_layout.is_known()
            || memory_effect_layout.is_block_effect()
            || memory_effect_layout.transfer_count() != 1
            || memory_effect_layout.is_read_effect() == memory_effect_layout.is_write_effect()
        {
            return Ok(None);
        }
        let Some(data_register_index) = memory_effect_layout.data_register_index() else {
            return Ok(None);
        };
        if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return Ok(None);
        }
        let access_width = match memory_effect_layout.access_byte_width() {
            1 => Arm7tdmiMemoryAccessWidth::Byte,
            2 => Arm7tdmiMemoryAccessWidth::Halfword,
            4 => Arm7tdmiMemoryAccessWidth::Word,
            _ => return Ok(None),
        };
        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }

        let data_address = if memory_effect_layout.is_read_effect() {
            let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
                return Ok(None);
            };
            let source_base_address = self
                .arm7tdmi_register_file
                .read_register(usize::from(source_base_register_index))?;
            source_base_address.wrapping_add(memory_effect_layout.source_start_offset())
        } else {
            let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
                return Ok(None);
            };
            if destination_base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
                return Ok(None);
            }
            let destination_base_address = self
                .arm7tdmi_register_file
                .read_register(usize::from(destination_base_register_index))?;
            destination_base_address.wrapping_add(memory_effect_layout.destination_start_offset())
        };
        if data_address != access_width.aligned_address(data_address) {
            return Ok(None);
        }

        let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let timing_outcome = if memory_effect_layout.is_read_effect() {
            direct_safe_load_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_access_width,
                data_address,
                access_width,
                game_pak_prefetch_state,
                timing_surface,
            )?
        } else {
            direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_access_width,
                data_address,
                access_width,
                game_pak_prefetch_state,
                timing_surface,
            )?
        };
        if timing_outcome.total_cycle_count() == 0 || timing_outcome.total_cycle_count() > max_cycle_count {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }

        if memory_effect_layout.is_read_effect() {
            let Some(load_surface) = self
                .memory_map
                .direct_safe_load_surface(data_address, access_width)?
            else {
                return Ok(None);
            };
            if !prepared_direct_memory_load_surface_is_runtime_quiet(load_surface) {
                return Ok(None);
            }
            let loaded_value = self
                .memory_map
                .load_direct_safe_value(load_surface, access_width)?;
            self.arm7tdmi_register_file
                .write_register(usize::from(data_register_index), loaded_value)?;
        } else {
            let Some(store_surface) = self
                .memory_map
                .direct_safe_store_surface(data_address, access_width)
            else {
                return Ok(None);
            };
            let stored_value = self
                .arm7tdmi_register_file
                .read_register(usize::from(data_register_index))?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(data_address, access_width);
            self.memory_map
                .store_direct_safe_value(store_surface, access_width, stored_value)?;
        }
        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let actual_exit_address = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine prepared direct-memory exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(1);
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(timing_outcome.total_cycle_count(), 1, None)))
    }

    fn try_execute_prepared_static_table_init_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
        memory_effect_layout: emulation_common_effect_graph::EffectGraphMemoryEffectLayout,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled() || max_cycle_count == 0 {
            return Ok(None);
        }
        if memory_effect_layout.source_base_register_index().is_some()
            || memory_effect_layout.data_register_index().is_some()
            || memory_effect_layout.ordered_data_register_slots() == 0
            || memory_effect_layout.transfer_count() != u32::from(prepared_block_memory_op_count)
        {
            return Ok(None);
        }
        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return Ok(None);
        };
        if destination_base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return Ok(None);
        }
        let access_width = match memory_effect_layout.access_byte_width() {
            1 => Arm7tdmiMemoryAccessWidth::Byte,
            2 => Arm7tdmiMemoryAccessWidth::Halfword,
            4 => Arm7tdmiMemoryAccessWidth::Word,
            _ => return Ok(None),
        };

        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }

        let destination_base_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(destination_base_register_index))?;
        let destination_start_address = destination_base_address.wrapping_add(memory_effect_layout.destination_start_offset());
        if destination_start_address != access_width.aligned_address(destination_start_address) {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;
        let access_byte_width = access_width.byte_count();

        for transfer_index in 0..memory_effect_layout.transfer_count() {
            let Some(data_register_index) = memory_effect_layout.ordered_data_register_index(transfer_index) else {
                return Ok(None);
            };
            if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
                return Ok(None);
            }
            let data_address = destination_start_address
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static table-init data address overflowed during proof"))?;
            if data_address != access_width.aligned_address(data_address)
                || self
                    .memory_map
                    .direct_safe_store_surface(data_address, access_width)
                    .is_none()
            {
                return Ok(None);
            }
            let instruction_address = static_instruction_address_for_op(instruction_address, execution_mode, transfer_index)?;
            let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
            let timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                data_address,
                access_width,
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared static table-init instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static table-init run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(instruction_address);
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };

        for transfer_index in 0..memory_effect_layout.transfer_count() {
            let data_address = destination_start_address
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static table-init data address overflowed during execution"))?;
            let store_surface = self
                .memory_map
                .direct_safe_store_surface(data_address, access_width)
                .ok_or_else(|| DolrusError::new("gba machine prepared static table-init store surface was no longer available"))?;
            let data_register_index = memory_effect_layout
                .ordered_data_register_index(transfer_index)
                .ok_or_else(|| DolrusError::new("gba machine prepared static table-init register slot disappeared during execution"))?;
            let stored_value = self
                .arm7tdmi_register_file
                .read_register(usize::from(data_register_index))?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(data_address, access_width);
            self.memory_map
                .store_direct_safe_value(store_surface, access_width, stored_value)?;
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, execution_mode, last_instruction_address);

        let actual_exit_address = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine prepared static table-init exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        let executed_instruction_count = memory_effect_layout.transfer_count();
        let transfer_byte_count = u64::from(executed_instruction_count).saturating_mul(u64::from(access_byte_width));
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_table_init_execution(transfer_byte_count);
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            None,
        )))
    }

    fn try_execute_prepared_static_direct_memory_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        _max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            return Ok(None);
        }
        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }

        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        for op_index in 0..prepared_block_memory_op_count {
            let expected_instruction_address = static_instruction_address_for_op(instruction_address, execution_mode, u32::from(op_index))?;
            let standard_execution_source = GbaMachineArm7tdmiStandardExecutionSource::new(expected_instruction_address, execution_mode);
            let Some(cached_decoded_instruction) = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)?
            else {
                break;
            };
            if !prepared_static_block_memory_decoded_instruction_is_supported(cached_decoded_instruction) {
                break;
            }

            let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(expected_instruction_address, execution_mode);
            let Some(instruction_step) = self.try_execute_prepared_static_direct_memory_instruction(
                cached_decoded_instruction,
                expected_instruction_address,
                instruction_fetch_timing_plan,
                execution_mode,
            )?
            else {
                break;
            };
            if instruction_step.writes_program_counter() {
                executed_instruction_count = executed_instruction_count.saturating_add(1);
                total_cycle_count = total_cycle_count.saturating_add(instruction_step.cycle_count());
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count);
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            }
            total_cycle_count = total_cycle_count
                .checked_add(instruction_step.cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static direct-memory effect block cycle count overflowed"))?;
            executed_instruction_count = executed_instruction_count.saturating_add(1);
        }

        if executed_instruction_count == 0 {
            return Ok(None);
        }
        if executed_instruction_count == u32::from(prepared_block_memory_op_count) {
            let actual_exit_address = self
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
            if actual_exit_address != static_exit_program_counter {
                return Err(DolrusError::new(format!(
                    "gba machine prepared static direct-memory effect block exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
                )));
            }
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            None,
        )))
    }

    fn try_execute_prepared_static_direct_memory_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        if let Some(instruction_step) = self.execute_condition_failed_arm_memory_plan_from_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
        )? {
            self.arm7tdmi_performance_counters
                .record_direct_safe_memory_plan_instruction();
            return Ok(Some(instruction_step));
        }
        if let Some(instruction_step) = self.execute_direct_safe_arm7tdmi_memory_plan_from_standard_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
        )? {
            return Ok(Some(instruction_step));
        }
        if let Some(instruction_step) = self.execute_direct_safe_arm_block_transfer_from_standard_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
        )? {
            return Ok(Some(instruction_step));
        }
        self.execute_direct_safe_thumb_block_transfer_from_standard_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
        )
    }

    fn try_execute_prepared_static_bulk_memory_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            return Ok(None);
        }
        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }

        let bulk_memory_plan = self.static_arm7tdmi_bulk_memory_plan_for_execution_address(instruction_address, execution_mode);
        if bulk_memory_plan.is_noop() {
            return Ok(None);
        }
        let prepared_op_count = u32::from(prepared_block_memory_op_count);
        match bulk_memory_plan.kind() {
            EffectGraphBulkMemoryPlanKind::Fill if prepared_op_count != bulk_memory_plan.transfer_count() => return Ok(None),
            EffectGraphBulkMemoryPlanKind::Copy if prepared_op_count != bulk_memory_plan.transfer_count().saturating_mul(2) => return Ok(None),
            EffectGraphBulkMemoryPlanKind::Noop => return Ok(None),
            _ => {}
        }
        let guard_snapshot = match self.guard_active_tail_bulk_memory_plan(bulk_memory_plan) {
            GbaMachineArm7tdmiBulkMemoryPlanGuardResult::NoPlan | GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(_) => return Ok(None),
            GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(guard_snapshot) => guard_snapshot,
        };

        match self.try_execute_guarded_active_tail_bulk_memory_plan(bulk_memory_plan, guard_snapshot) {
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedFill(prepared_fill) => {
                if u32::from(prepared_block_memory_op_count) != prepared_fill.transfer_count() {
                    return Ok(None);
                }
                self.try_execute_prepared_static_bulk_fill_execution(
                    instruction_address,
                    execution_mode,
                    max_cycle_count,
                    prepared_fill,
                    static_exit_program_counter,
                )
            }
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedCopy(prepared_copy) => {
                if u32::from(prepared_block_memory_op_count) != prepared_copy.transfer_count().saturating_mul(2) {
                    return Ok(None);
                }
                self.try_execute_prepared_static_bulk_copy_execution(
                    instruction_address,
                    execution_mode,
                    max_cycle_count,
                    prepared_copy,
                    static_exit_program_counter,
                )
            }
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::Fallback => Ok(None),
        }
    }

    fn try_execute_prepared_static_bulk_fill_execution(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_fill: GbaMachineArm7tdmiPreparedBulkFillExecution,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let executed_instruction_count = prepared_fill.transfer_count();
        if max_cycle_count == 0 || executed_instruction_count == 0 {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;
        let access_byte_width = prepared_fill.access_width().byte_count();

        for transfer_index in 0..executed_instruction_count {
            let instruction_address = static_instruction_address_for_op(instruction_address, execution_mode, transfer_index)?;
            let data_address = prepared_fill
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk fill data address overflowed during timing"))?;
            let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
            let timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                data_address,
                prepared_fill.access_width(),
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared static bulk fill instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk fill run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(instruction_address);
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };

        self.memory_map.fill_direct_safe_bulk_value(
            prepared_fill.surface(),
            prepared_fill.access_width(),
            prepared_fill.transfer_count(),
            prepared_fill.data_value(),
        )?;
        for transfer_index in 0..executed_instruction_count {
            let data_address = prepared_fill
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk fill data address overflowed during invalidation"))?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(data_address, prepared_fill.access_width());
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, execution_mode, last_instruction_address);

        let actual_exit_address = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine prepared static bulk fill exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_fill_execution(prepared_fill.transfer_byte_count());
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            None,
        )))
    }

    fn try_execute_prepared_static_bulk_copy_execution(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_copy: GbaMachineArm7tdmiPreparedBulkCopyExecution,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let executed_instruction_count = prepared_copy.transfer_count().saturating_mul(2);
        if max_cycle_count == 0 || executed_instruction_count == 0 {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;
        let access_byte_width = prepared_copy.access_width().byte_count();

        for transfer_index in 0..prepared_copy.transfer_count() {
            let source_address = prepared_copy
                .source_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy source address overflowed during timing"))?;
            let destination_address = prepared_copy
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy destination address overflowed during timing"))?;

            let load_op_index = transfer_index.saturating_mul(2);
            let load_instruction_address = static_instruction_address_for_op(instruction_address, execution_mode, load_op_index)?;
            let load_fetch_timing_plan = static_instruction_fetch_timing_plan(load_instruction_address, execution_mode);
            let load_timing_outcome = direct_safe_load_materialized_instruction_timing_outcome(
                fetch_kind,
                load_instruction_address,
                load_fetch_timing_plan,
                load_fetch_timing_plan.access_width(),
                source_address,
                prepared_copy.access_width(),
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if load_timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared static bulk copy load instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(load_timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = load_timing_outcome.game_pak_prefetch_state();
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;

            let store_op_index = load_op_index
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy store op index overflowed"))?;
            let store_instruction_address = static_instruction_address_for_op(instruction_address, execution_mode, store_op_index)?;
            let store_fetch_timing_plan = static_instruction_fetch_timing_plan(store_instruction_address, execution_mode);
            let store_timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                store_instruction_address,
                store_fetch_timing_plan,
                store_fetch_timing_plan.access_width(),
                destination_address,
                prepared_copy.access_width(),
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if store_timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared static bulk copy store instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(store_timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = store_timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(store_instruction_address);
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };
        let final_source_address = prepared_copy
            .source_start_address()
            .checked_add(
                prepared_copy
                    .transfer_count()
                    .saturating_sub(1)
                    .saturating_mul(access_byte_width),
            )
            .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy final source address overflowed"))?;
        let final_data_value = self
            .memory_map
            .load(final_source_address, prepared_copy.access_width())?;

        self.memory_map
            .copy_direct_safe_bulk_value(prepared_copy.surface(), prepared_copy.access_width(), prepared_copy.transfer_count())?;
        for transfer_index in 0..prepared_copy.transfer_count() {
            let destination_address = prepared_copy
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy destination address overflowed during invalidation"))?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(destination_address, prepared_copy.access_width());
        }
        self.arm7tdmi_register_file
            .write_register(usize::from(prepared_copy.data_register_index()), final_data_value)?;
        for _ in 0..executed_instruction_count {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, execution_mode, last_instruction_address);

        let actual_exit_address = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine prepared static bulk copy exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_copy_execution(prepared_copy.transfer_byte_count());
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            None,
        )))
    }

    pub(super) fn try_execute_prepared_bulk_fill_active_block_tail_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedBulkFillRunContract,
        max_cycle_count: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if max_cycle_count == 0 || self.execution_diagnostics_enabled() {
            return Ok(None);
        }

        let first_tail_cursor = run_contract.first_tail_cursor();
        if !self.direct_safe_active_tail_cursor_matches_current_execution(first_tail_cursor)? {
            self.clear_active_arm7tdmi_block_cursor();
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMismatch);
            return Ok(None);
        }

        let prepared_fill = run_contract.prepared_fill();
        let consumed_op_count = run_contract.consumed_op_count();
        let executed_instruction_count = u32::from(consumed_op_count);
        if executed_instruction_count == 0 {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;
        let access_byte_width = prepared_fill.access_width().byte_count();

        for transfer_index in 0..consumed_op_count {
            let Some(tail_cursor) = self
                .trusted_active_arm7tdmi_block_tail_cursor_after_op_count(first_tail_cursor, transfer_index)
                .and_then(|cursor| cursor)
            else {
                return Ok(None);
            };
            let transfer_index = u32::from(transfer_index);
            let data_address = prepared_fill
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk fill data address overflowed during timing"))?;
            let instruction_fetch_timing_plan = tail_cursor.instruction_fetch_timing_plan;
            let timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                tail_cursor.instruction_address(),
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                data_address,
                prepared_fill.access_width(),
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared bulk fill instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk fill run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(tail_cursor.instruction_address());
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };

        self.memory_map.fill_direct_safe_bulk_value(
            prepared_fill.surface(),
            prepared_fill.access_width(),
            prepared_fill.transfer_count(),
            prepared_fill.data_value(),
        )?;
        for transfer_index in 0..executed_instruction_count {
            let data_address = prepared_fill
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk fill data address overflowed during invalidation"))?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(data_address, prepared_fill.access_width());
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, first_tail_cursor.execution_mode())?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, first_tail_cursor.execution_mode(), last_instruction_address);

        let executed_instruction_count_usize = usize::try_from(executed_instruction_count)
            .map_err(|_| DolrusError::new("gba machine prepared bulk fill executed instruction count exceeded host usize"))?;
        let Some(next_tail_cursor) = self.advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(first_tail_cursor, executed_instruction_count_usize)
        else {
            return Err(DolrusError::new(
                "gba machine prepared bulk fill could not advance active cursor after execution",
            ));
        };
        let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
            next_tail_cursor
        } else {
            None
        };

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_fill_execution(prepared_fill.transfer_byte_count());
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            next_tail_cursor,
        )))
    }

    pub(super) fn try_execute_prepared_bulk_copy_active_block_tail_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedBulkCopyRunContract,
        max_cycle_count: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if max_cycle_count == 0 || self.execution_diagnostics_enabled() {
            return Ok(None);
        }

        let first_tail_cursor = run_contract.first_tail_cursor();
        if !self.direct_safe_active_tail_cursor_matches_current_execution(first_tail_cursor)? {
            self.clear_active_arm7tdmi_block_cursor();
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMismatch);
            return Ok(None);
        }

        let prepared_copy = run_contract.prepared_copy();
        let consumed_op_count = run_contract.consumed_op_count();
        let executed_instruction_count = u32::from(consumed_op_count);
        if executed_instruction_count == 0 {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;
        let access_byte_width = prepared_copy.access_width().byte_count();

        for transfer_index in 0..prepared_copy.transfer_count() {
            let load_op_offset =
                u16::try_from(transfer_index.saturating_mul(2)).map_err(|_| DolrusError::new("gba machine prepared bulk copy load op offset exceeded u16"))?;
            let store_op_offset = load_op_offset
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy store op offset overflowed"))?;
            let Some(load_tail_cursor) = self
                .trusted_active_arm7tdmi_block_tail_cursor_after_op_count(first_tail_cursor, load_op_offset)
                .and_then(|cursor| cursor)
            else {
                return Ok(None);
            };
            let Some(store_tail_cursor) = self
                .trusted_active_arm7tdmi_block_tail_cursor_after_op_count(first_tail_cursor, store_op_offset)
                .and_then(|cursor| cursor)
            else {
                return Ok(None);
            };
            let source_address = prepared_copy
                .source_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy source address overflowed during timing"))?;
            let destination_address = prepared_copy
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy destination address overflowed during timing"))?;

            let load_fetch_timing_plan = load_tail_cursor.instruction_fetch_timing_plan;
            let load_timing_outcome = direct_safe_load_materialized_instruction_timing_outcome(
                fetch_kind,
                load_tail_cursor.instruction_address(),
                load_fetch_timing_plan,
                load_fetch_timing_plan.access_width(),
                source_address,
                prepared_copy.access_width(),
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if load_timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared bulk copy load instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(load_timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = load_timing_outcome.game_pak_prefetch_state();
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;

            let store_fetch_timing_plan = store_tail_cursor.instruction_fetch_timing_plan;
            let store_timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                store_tail_cursor.instruction_address(),
                store_fetch_timing_plan,
                store_fetch_timing_plan.access_width(),
                destination_address,
                prepared_copy.access_width(),
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if store_timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared bulk copy store instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(store_timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = store_timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(store_tail_cursor.instruction_address());
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };
        let final_source_address = prepared_copy
            .source_start_address()
            .checked_add(
                prepared_copy
                    .transfer_count()
                    .saturating_sub(1)
                    .saturating_mul(access_byte_width),
            )
            .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy final source address overflowed"))?;
        let final_data_value = self
            .memory_map
            .load(final_source_address, prepared_copy.access_width())?;

        self.memory_map
            .copy_direct_safe_bulk_value(prepared_copy.surface(), prepared_copy.access_width(), prepared_copy.transfer_count())?;
        for transfer_index in 0..prepared_copy.transfer_count() {
            let destination_address = prepared_copy
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy destination address overflowed during invalidation"))?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(destination_address, prepared_copy.access_width());
        }
        self.arm7tdmi_register_file
            .write_register(usize::from(prepared_copy.data_register_index()), final_data_value)?;
        for _ in 0..executed_instruction_count {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, first_tail_cursor.execution_mode())?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, first_tail_cursor.execution_mode(), last_instruction_address);

        let executed_instruction_count_usize = usize::try_from(executed_instruction_count)
            .map_err(|_| DolrusError::new("gba machine prepared bulk copy executed instruction count exceeded host usize"))?;
        let Some(next_tail_cursor) = self.advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(first_tail_cursor, executed_instruction_count_usize)
        else {
            return Err(DolrusError::new(
                "gba machine prepared bulk copy could not advance active cursor after execution",
            ));
        };
        let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
            next_tail_cursor
        } else {
            None
        };

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_copy_execution(prepared_copy.transfer_byte_count());
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            next_tail_cursor,
        )))
    }

    fn execute_register_only_cached_active_block_tail_arm_run_core(
        &mut self,
        run: GbaMachineArm7tdmiActiveBlockTailRun,
        max_cycle_count: u32,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiBlockRunOutcome, DolrusError> {
        match run.handler_kind() {
            DecodedHandlerKind::ArmMultiply => {
                self.execute_arm_register_only_effect_tape_active_block_tail_run(run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)
            }
            DecodedHandlerKind::ArmProgramStatusTransfer => {
                self.execute_arm_register_only_effect_tape_active_block_tail_run(run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)
            }
            DecodedHandlerKind::ArmDataProcessingImmediate => {
                self.execute_arm_register_only_effect_tape_active_block_tail_run(run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)
            }
            DecodedHandlerKind::ArmDataProcessingRegister => {
                self.execute_arm_register_only_effect_tape_active_block_tail_run(run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)
            }
            other_handler_kind => Err(DolrusError::new(format!(
                "gba machine register-only active-tail ARM run does not support handler kind {:?}",
                other_handler_kind
            ))),
        }
    }

    fn execute_arm_register_only_effect_tape_active_block_tail_run(
        &mut self,
        run: GbaMachineArm7tdmiActiveBlockTailRun,
        max_cycle_count: u32,
        mut fetch_kind: GbaMachineArm7tdmiFetchKind,
        mut game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiBlockRunOutcome, DolrusError> {
        let mut executed_instruction_count = 0u32;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;

        for run_op_offset in 0..run.op_count() {
            let Some(run_op) = self.active_arm7tdmi_block_tail_run_op(run, run_op_offset) else {
                return Err(DolrusError::new(
                    "gba machine register-only active-tail run op disappeared before ARM register-only effect execution",
                ));
            };
            let Some(effect) = run_op.arm_register_only_effect() else {
                return Err(unsupported_opcode_error(
                    ArmExecutionMode::Arm,
                    run_op.instruction_address(),
                    run_op.raw_opcode_bits(),
                ));
            };
            let tape_op = ArmRegisterOnlyEffectTapeOp { run_op, effect };
            #[cfg(test)]
            {
                self.arm7tdmi_active_block_burst_execution_count = self
                    .arm7tdmi_active_block_burst_execution_count
                    .saturating_add(1);
                self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                    .arm7tdmi_runtime_safe_active_block_fast_execution_count
                    .saturating_add(1);
                self.arm7tdmi_register_only_cached_execution_count = self
                    .arm7tdmi_register_only_cached_execution_count
                    .saturating_add(1);
            }
            self.arm7tdmi_performance_counters
                .record_register_only_cached_instruction();

            let instruction_outcome = self.execute_arm_register_only_effect_tape_op(tape_op, fetch_kind, game_pak_prefetch_state, timing_surface)?;
            if instruction_outcome.cycle_count == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle ARM register-only effect-tape instruction",
                ));
            }

            total_cycle_count = total_cycle_count
                .checked_add(instruction_outcome.cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine ARM register-only effect-tape run cycle count overflowed"))?;
            executed_instruction_count = executed_instruction_count
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("gba machine ARM register-only effect-tape run instruction count overflowed"))?;
            last_instruction_address = Some(instruction_outcome.instruction_address);
            game_pak_prefetch_state = instruction_outcome.game_pak_prefetch_state;
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
            if total_cycle_count >= max_cycle_count {
                break;
            }
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Err(DolrusError::new("gba machine ARM register-only effect-tape run executed no instructions"));
        };

        Ok(RegisterOnlyCachedArm7tdmiBlockRunOutcome {
            executed_instruction_count,
            game_pak_prefetch_state,
            last_instruction_address,
            last_execution_mode: ArmExecutionMode::Arm,
            total_cycle_count,
        })
    }

    fn execute_arm_register_only_effect_tape_op(
        &mut self,
        tape_op: ArmRegisterOnlyEffectTapeOp,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiRunInstructionOutcome, DolrusError> {
        let register_file = &mut self.arm7tdmi_register_file;
        let wait_cycle_count = register_only_internal_wait_cycle_count(
            register_file,
            tape_op.run_op.raw_opcode_bits(),
            tape_op.run_op.register_only_internal_wait_kind(),
        )?;
        let execution_writes_program_counter = match tape_op.effect {
            GbaMachineArm7tdmiArmRegisterOnlyEffect::DataProcessingImmediate(effect) => {
                matches!(effect.apply(register_file)?, ArmDataProcessingExecutionOutcome::ProgramCounterWrite { .. })
            }
            GbaMachineArm7tdmiArmRegisterOnlyEffect::DataProcessingRegister(effect) => {
                matches!(effect.apply(register_file)?, ArmDataProcessingExecutionOutcome::ProgramCounterWrite { .. })
            }
            GbaMachineArm7tdmiArmRegisterOnlyEffect::Multiply(effect) => {
                effect.apply(register_file)?;
                false
            }
            GbaMachineArm7tdmiArmRegisterOnlyEffect::ProgramStatusTransfer(effect) => {
                effect.apply(register_file)?;
                false
            }
        };

        finish_register_only_cached_arm7tdmi_run_instruction_outcome(
            register_file,
            tape_op.run_op.instruction_address(),
            tape_op.run_op.instruction_fetch_timing_plan(),
            ArmExecutionMode::Arm,
            fetch_kind,
            game_pak_prefetch_state,
            timing_surface,
            wait_cycle_count,
            execution_writes_program_counter,
        )
    }

    fn execute_register_only_cached_active_block_tail_thumb_run_core(
        &mut self,
        run: GbaMachineArm7tdmiActiveBlockTailRun,
        max_cycle_count: u32,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiBlockRunOutcome, DolrusError> {
        match run.handler_kind() {
            DecodedHandlerKind::ThumbRegisterOperation | DecodedHandlerKind::ThumbAddressOperation | DecodedHandlerKind::ThumbDataProcessing => {
                self.execute_thumb_register_only_effect_tape_active_block_tail_run(run, max_cycle_count, fetch_kind, game_pak_prefetch_state, timing_surface)
            }
            other_handler_kind => Err(DolrusError::new(format!(
                "gba machine register-only active-tail Thumb run does not support handler kind {:?}",
                other_handler_kind
            ))),
        }
    }

    fn execute_thumb_register_only_effect_tape_active_block_tail_run(
        &mut self,
        run: GbaMachineArm7tdmiActiveBlockTailRun,
        max_cycle_count: u32,
        mut fetch_kind: GbaMachineArm7tdmiFetchKind,
        mut game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiBlockRunOutcome, DolrusError> {
        let mut executed_instruction_count = 0u32;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;

        for run_op_offset in 0..run.op_count() {
            let Some(run_op) = self.active_arm7tdmi_block_tail_run_op(run, run_op_offset) else {
                return Err(DolrusError::new(
                    "gba machine register-only active-tail run op disappeared before Thumb register-only effect execution",
                ));
            };
            let Some(effect) = run_op.thumb_register_only_effect() else {
                return Err(unsupported_opcode_error(
                    ArmExecutionMode::Thumb,
                    run_op.instruction_address(),
                    run_op.raw_opcode_bits(),
                ));
            };
            let tape_op = ThumbRegisterOnlyEffectTapeOp { run_op, effect };
            #[cfg(test)]
            {
                self.arm7tdmi_active_block_burst_execution_count = self
                    .arm7tdmi_active_block_burst_execution_count
                    .saturating_add(1);
                self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                    .arm7tdmi_runtime_safe_active_block_fast_execution_count
                    .saturating_add(1);
                self.arm7tdmi_register_only_cached_execution_count = self
                    .arm7tdmi_register_only_cached_execution_count
                    .saturating_add(1);
            }
            self.arm7tdmi_performance_counters
                .record_register_only_cached_instruction();

            let instruction_outcome = self.execute_thumb_register_only_effect_tape_op(tape_op, fetch_kind, game_pak_prefetch_state, timing_surface)?;
            if instruction_outcome.cycle_count == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle Thumb register-only effect-tape instruction",
                ));
            }

            total_cycle_count = total_cycle_count
                .checked_add(instruction_outcome.cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine Thumb register-only effect-tape run cycle count overflowed"))?;
            executed_instruction_count = executed_instruction_count
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("gba machine Thumb register-only effect-tape run instruction count overflowed"))?;
            last_instruction_address = Some(instruction_outcome.instruction_address);
            game_pak_prefetch_state = instruction_outcome.game_pak_prefetch_state;
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
            if total_cycle_count >= max_cycle_count {
                break;
            }
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Err(DolrusError::new("gba machine Thumb register-only effect-tape run executed no instructions"));
        };

        Ok(RegisterOnlyCachedArm7tdmiBlockRunOutcome {
            executed_instruction_count,
            game_pak_prefetch_state,
            last_instruction_address,
            last_execution_mode: ArmExecutionMode::Thumb,
            total_cycle_count,
        })
    }

    fn execute_thumb_register_only_effect_tape_op(
        &mut self,
        tape_op: ThumbRegisterOnlyEffectTapeOp,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiRunInstructionOutcome, DolrusError> {
        let register_file = &mut self.arm7tdmi_register_file;
        let wait_cycle_count = register_only_internal_wait_cycle_count(
            register_file,
            tape_op.run_op.raw_opcode_bits(),
            tape_op.run_op.register_only_internal_wait_kind(),
        )?;
        let execution_writes_program_counter = match tape_op.effect {
            GbaMachineArm7tdmiThumbRegisterOnlyEffect::AddressOperation(effect) => {
                effect.apply(register_file)?;
                false
            }
            GbaMachineArm7tdmiThumbRegisterOnlyEffect::DataProcessing(effect) => {
                effect.apply(register_file)?;
                false
            }
            GbaMachineArm7tdmiThumbRegisterOnlyEffect::RegisterOperation(effect) => {
                let execution_outcome = effect.apply(register_file)?;
                matches!(
                    execution_outcome,
                    ThumbRegisterOperationExecutionOutcome::ProgramCounterWrite { .. } | ThumbRegisterOperationExecutionOutcome::BranchTaken { .. }
                )
            }
        };

        finish_register_only_cached_arm7tdmi_run_instruction_outcome(
            register_file,
            tape_op.run_op.instruction_address(),
            tape_op.run_op.instruction_fetch_timing_plan(),
            ArmExecutionMode::Thumb,
            fetch_kind,
            game_pak_prefetch_state,
            timing_surface,
            wait_cycle_count,
            execution_writes_program_counter,
        )
    }

    pub(super) fn standard_arm7tdmi_execution_source_for_current_execution(&self) -> Result<GbaMachineArm7tdmiStandardExecutionSource, DolrusError> {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, execution_mode)?;

        Ok(GbaMachineArm7tdmiStandardExecutionSource::new(instruction_address, execution_mode))
    }

    pub(super) fn peek_cached_arm7tdmi_decoded_instruction_for_current_execution(&mut self) -> Result<Option<CachedDecodedInstruction>, DolrusError> {
        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)
    }

    pub(super) fn peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(
        &mut self,
        standard_execution_source: GbaMachineArm7tdmiStandardExecutionSource,
    ) -> Result<Option<CachedDecodedInstruction>, DolrusError> {
        let execution_mode = standard_execution_source.execution_mode();
        let instruction_address = standard_execution_source.instruction_address();
        if is_bios_address(instruction_address) {
            return Ok(None);
        }

        self.cached_arm7tdmi_decoded_instruction_for_execution_address(instruction_address, execution_mode)
    }

    pub(super) fn active_arm7tdmi_block_tail_cursor_for_current_execution(&mut self) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailCursor>, DolrusError> {
        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        Ok(self.active_arm7tdmi_block_tail_cursor_for_standard_execution_source(standard_execution_source))
    }

    pub(super) fn active_arm7tdmi_block_tail_cursor_for_standard_execution_source(
        &mut self,
        standard_execution_source: GbaMachineArm7tdmiStandardExecutionSource,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        let execution_mode = standard_execution_source.execution_mode();
        let instruction_address = standard_execution_source.instruction_address();
        let active_block_tail_cursor = self.active_arm7tdmi_block_tail_cursor_for_execution(execution_mode, instruction_address);
        self.arm7tdmi_performance_counters
            .record_active_block_tail_cursor_lookup(active_block_tail_cursor.is_some());
        active_block_tail_cursor
    }

    pub(super) fn active_or_activated_arm7tdmi_block_tail_cursor_for_standard_execution_source(
        &mut self,
        standard_execution_source: GbaMachineArm7tdmiStandardExecutionSource,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailCursor>, DolrusError> {
        let execution_mode = standard_execution_source.execution_mode();
        let instruction_address = standard_execution_source.instruction_address();
        let active_block_tail_cursor = match self.active_arm7tdmi_block_tail_cursor_for_execution(execution_mode, instruction_address) {
            Some(active_block_tail_cursor) => Some(active_block_tail_cursor),
            None => self.activate_arm7tdmi_block_tail_cursor_for_execution(execution_mode, instruction_address)?,
        };
        self.arm7tdmi_performance_counters
            .record_active_block_tail_cursor_lookup(active_block_tail_cursor.is_some());
        Ok(active_block_tail_cursor)
    }

    pub(super) fn active_arm7tdmi_block_tail_cursor_for_sequential_fallthrough(
        &mut self,
        instruction_step: &GbaMachineArm7tdmiInstructionStep,
    ) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        if instruction_step.writes_program_counter() {
            return None;
        }

        let execution_mode = instruction_step.execution_mode();
        let instruction_address = instruction_step
            .instruction_address()
            .wrapping_add(execution_mode.instruction_width_bytes());
        let active_block_tail_cursor = self.active_arm7tdmi_block_tail_cursor_for_execution(execution_mode, instruction_address);
        self.arm7tdmi_performance_counters
            .record_active_block_tail_cursor_lookup(active_block_tail_cursor.is_some());
        active_block_tail_cursor
    }

    fn execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_source_and_hint(
        &mut self,
        cached_decoded_instruction_source: Option<CachedDecodedInstructionExecutionSource>,
        cached_decoded_instruction_hint: Option<CachedDecodedInstruction>,
        standard_execution_source: Option<GbaMachineArm7tdmiStandardExecutionSource>,
    ) -> Result<(GbaMachineArm7tdmiInstructionStep, Option<CachedDecodedInstruction>), DolrusError> {
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let diagnostics_enabled = self.execution_diagnostics_enabled();
        let previous_program_status_register = self.arm7tdmi_register_file.program_status_register();
        let caller_program_counter = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        let (instruction_sequence_number, previous_general_register_values, previous_saved_program_status_register) = if diagnostics_enabled {
            let previous_general_register_values = general_register_values_for_diagnostics(&self.arm7tdmi_register_file)?;
            let instruction_sequence_number = self
                .arm7tdmi_execution_diagnostics
                .begin_instruction(&previous_general_register_values);

            (
                Some(instruction_sequence_number),
                Some(previous_general_register_values),
                Some(self.arm7tdmi_register_file.saved_program_status_register().ok()),
            )
        } else {
            (None, None, None)
        };
        let bios_loaded = self.memory_map.bios_loaded()?;
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let standard_execution_source = match standard_execution_source {
            Some(standard_execution_source) => standard_execution_source,
            None => self.standard_arm7tdmi_execution_source_for_current_execution()?,
        };
        let current_execution_mode = standard_execution_source.execution_mode();
        let current_instruction_address = standard_execution_source.instruction_address();
        #[cfg(debug_assertions)]
        {
            let live_execution_mode = self
                .arm7tdmi_register_file
                .program_status_register()
                .execution_mode();
            let live_instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, live_execution_mode)?;
            debug_assert_eq!(live_execution_mode, current_execution_mode);
            debug_assert_eq!(live_instruction_address, current_instruction_address);
        }
        let synthetic_no_bios_irq_handler_opcode_bits =
            synthetic_no_bios_irq_handler_opcode_bits(self, bios_loaded, current_execution_mode, current_instruction_address)?;
        let previous_arm_opcode_bits = if !bios_loaded && current_execution_mode == ArmExecutionMode::Arm && current_instruction_address >= 4 {
            Some(
                self.memory_map
                    .load(current_instruction_address.wrapping_sub(4), Arm7tdmiMemoryAccessWidth::Word)?,
            )
        } else {
            None
        };
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, current_execution_mode, current_instruction_address);
        }
        let prefetched_opcode = self
            .arm7tdmi_sequential_fetch_queue
            .current_prefetched_opcode(current_execution_mode, current_instruction_address);
        let cached_decoded_instruction = if let Some(cached_decoded_instruction_source) = cached_decoded_instruction_source {
            Some(cached_decoded_instruction_source.decoded_instruction)
        } else {
            if let Some(cached_block_decoded_instruction) = self.cached_arm7tdmi_block_decoded_instruction_for_execution(
                synthetic_no_bios_irq_handler_opcode_bits,
                current_execution_mode,
                current_instruction_address,
            )? {
                Some(cached_block_decoded_instruction)
            } else if synthetic_no_bios_irq_handler_opcode_bits.is_none()
                && let Some(cached_decoded_instruction_hint) = cached_decoded_instruction_hint
            {
                Some(cached_decoded_instruction_hint)
            } else {
                cached_decoded_instruction_for_execution(
                    self,
                    synthetic_no_bios_irq_handler_opcode_bits,
                    prefetched_opcode,
                    current_execution_mode,
                    current_instruction_address,
                )?
            }
        };
        if !diagnostics_enabled
            && synthetic_no_bios_irq_handler_opcode_bits.is_none()
            && !is_bios_address(current_instruction_address)
            && let Some(cached_register_only_instruction) = cached_decoded_instruction
            && register_only_cached_entry_is_allowed(cached_register_only_instruction)
        {
            self.arm7tdmi_performance_counters
                .record_register_only_cached_instruction();
            let instruction_step = self.execute_next_register_only_cached_arm7tdmi_instruction(
                cached_register_only_instruction,
                current_instruction_address,
                GbaMachineArm7tdmiAccessRegion::from_address(current_instruction_address),
                current_execution_mode,
                true,
            )?;
            return Ok((instruction_step, cached_decoded_instruction));
        }
        if !diagnostics_enabled
            && synthetic_no_bios_irq_handler_opcode_bits.is_none()
            && !is_bios_address(current_instruction_address)
            && let Some(cached_branch_instruction) = cached_decoded_instruction
            && let Some(instruction_step) = self.execute_condition_failed_branch_from_cached_instruction(
                cached_branch_instruction,
                current_instruction_address,
                GbaMachineArm7tdmiInstructionFetchTimingPlan::new(
                    GbaMachineArm7tdmiAccessRegion::from_address(current_instruction_address),
                    current_execution_mode,
                ),
                current_execution_mode,
            )?
        {
            return Ok((instruction_step, cached_decoded_instruction));
        }
        if !diagnostics_enabled
            && synthetic_no_bios_irq_handler_opcode_bits.is_none()
            && !is_bios_address(current_instruction_address)
            && let Some(cached_branch_instruction) = cached_decoded_instruction
            && let Some(instruction_step) = self.execute_cached_branch_instruction(
                cached_branch_instruction,
                current_instruction_address,
                GbaMachineArm7tdmiInstructionFetchTimingPlan::new(
                    GbaMachineArm7tdmiAccessRegion::from_address(current_instruction_address),
                    current_execution_mode,
                ),
                current_execution_mode,
            )?
        {
            return Ok((instruction_step, cached_decoded_instruction));
        }
        if !diagnostics_enabled
            && synthetic_no_bios_irq_handler_opcode_bits.is_none()
            && !is_bios_address(current_instruction_address)
            && let Some(cached_memory_instruction) = cached_decoded_instruction
            && let Some(instruction_step) = self.execute_condition_failed_arm_memory_plan_from_cached_instruction(
                cached_memory_instruction,
                current_instruction_address,
                GbaMachineArm7tdmiInstructionFetchTimingPlan::new(
                    GbaMachineArm7tdmiAccessRegion::from_address(current_instruction_address),
                    current_execution_mode,
                ),
                current_execution_mode,
            )?
        {
            self.arm7tdmi_performance_counters
                .record_direct_safe_memory_plan_instruction();
            return Ok((instruction_step, cached_decoded_instruction));
        }
        if !diagnostics_enabled
            && synthetic_no_bios_irq_handler_opcode_bits.is_none()
            && !is_bios_address(current_instruction_address)
            && let Some(cached_memory_instruction) = cached_decoded_instruction
            && let Some(instruction_step) = self.execute_direct_safe_arm7tdmi_memory_plan_from_standard_cached_instruction(
                cached_memory_instruction,
                current_instruction_address,
                GbaMachineArm7tdmiInstructionFetchTimingPlan::new(
                    GbaMachineArm7tdmiAccessRegion::from_address(current_instruction_address),
                    current_execution_mode,
                ),
                current_execution_mode,
            )?
        {
            return Ok((instruction_step, cached_decoded_instruction));
        }
        if !diagnostics_enabled
            && synthetic_no_bios_irq_handler_opcode_bits.is_none()
            && !is_bios_address(current_instruction_address)
            && let Some(cached_block_transfer_instruction) = cached_decoded_instruction
            && let Some(instruction_step) = self.execute_direct_safe_arm_block_transfer_from_standard_cached_instruction(
                cached_block_transfer_instruction,
                current_instruction_address,
                GbaMachineArm7tdmiInstructionFetchTimingPlan::new(
                    GbaMachineArm7tdmiAccessRegion::from_address(current_instruction_address),
                    current_execution_mode,
                ),
                current_execution_mode,
            )?
        {
            return Ok((instruction_step, cached_decoded_instruction));
        }
        if !diagnostics_enabled
            && synthetic_no_bios_irq_handler_opcode_bits.is_none()
            && !is_bios_address(current_instruction_address)
            && let Some(cached_block_transfer_instruction) = cached_decoded_instruction
            && let Some(instruction_step) = self.execute_direct_safe_thumb_block_transfer_from_standard_cached_instruction(
                cached_block_transfer_instruction,
                current_instruction_address,
                GbaMachineArm7tdmiInstructionFetchTimingPlan::new(
                    GbaMachineArm7tdmiAccessRegion::from_address(current_instruction_address),
                    current_execution_mode,
                ),
                current_execution_mode,
            )?
        {
            return Ok((instruction_step, cached_decoded_instruction));
        }
        let execution_result: Result<_, DolrusError> = (|| {
            let mut execution_context = self.begin_arm7tdmi_execution_context();
            let register_file = &mut *execution_context.register_file;
            let memory = &mut execution_context.memory_view;
            let execution_mode = current_execution_mode;
            let instruction_address = current_instruction_address;
            debug_assert_eq!(register_file.program_status_register().execution_mode(), execution_mode);
            let source_fetch_facts = match cached_decoded_instruction_source {
                Some(source) => source.fetch_facts_for(instruction_address, execution_mode),
                None => None,
            };
            let materialized_fetch_facts = match source_fetch_facts {
                Some(fetch_facts) => Some(fetch_facts),
                None => standard_cached_instruction_fetch_facts(
                    cached_decoded_instruction,
                    synthetic_no_bios_irq_handler_opcode_bits,
                    diagnostics_enabled,
                    instruction_address,
                    execution_mode,
                ),
            };
            if let Some(materialized_fetch_facts) = materialized_fetch_facts {
                memory.begin_materialized_instruction_cycle_counting_with_fetch_facts(
                    fetch_kind,
                    instruction_address,
                    materialized_fetch_facts.instruction_access_width,
                    materialized_fetch_facts.instruction_access_region,
                    execution_mode,
                    game_pak_prefetch_state,
                )?;
            } else {
                memory.begin_instruction_cycle_counting(fetch_kind, instruction_address, execution_mode, game_pak_prefetch_state)?;
            }

            let (opcode_bits, execution_outcome, decoded_block_transfer_timing) = match execution_mode {
                ArmExecutionMode::Arm => {
                    let prefetched_opcode_state = selected_prefetched_opcode_state(
                        synthetic_no_bios_irq_handler_opcode_bits,
                        prefetched_opcode,
                        cached_decoded_instruction.map(|instruction| instruction.raw_opcode_bits),
                    );
                    let opcode_bits = if materialized_fetch_facts.is_some() {
                        let Some(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(opcode_bits)) = prefetched_opcode_state else {
                            return Err(DolrusError::new("GBA ARM7TDMI materialized cached ARM fetch requires materialized opcode bits"));
                        };
                        memory.record_materialized_current_opcode_fetch()?;
                        opcode_bits
                    } else {
                        memory.load_current_opcode_bits(instruction_address, execution_mode, prefetched_opcode_state)?
                    };
                    let matched_cached_decoded_instruction = cached_decoded_instruction_for_opcode(cached_decoded_instruction, opcode_bits);
                    let wait_cycle_count = arm_instruction_internal_wait_cycle_count(
                        register_file,
                        opcode_bits,
                        matched_cached_decoded_instruction.map(|instruction| instruction.handler_kind),
                    )?;
                    if matched_cached_decoded_instruction
                        .map(|instruction| instruction.flags.is_block_data_transfer())
                        .unwrap_or_else(|| arm_opcode_is_block_data_transfer(opcode_bits))
                    {
                        memory.buffer_block_transfer_prefetch_overlap();
                    }
                    let pending_hle_software_interrupt = if matched_cached_decoded_instruction
                        .map(|instruction| instruction.flags.hle_software_interrupt_candidate())
                        .unwrap_or(true)
                    {
                        decode_hle_arm_software_interrupt(bios_loaded, register_file, opcode_bits)?
                    } else {
                        None
                    };
                    let execution_outcome = if let Some(pending_hle_software_interrupt) = pending_hle_software_interrupt {
                        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(pending_hle_software_interrupt)
                    } else {
                        execute_arm_opcode_with_optional_cached_decoded_instruction(register_file, memory, opcode_bits, matched_cached_decoded_instruction)?
                            .map(GbaMachineArm7tdmiInstructionExecutionOutcome::Arm)
                            .ok_or_else(|| unsupported_opcode_error(execution_mode, instruction_address, opcode_bits))?
                    };
                    synthesize_no_bios_direct_irq_return_if_needed(
                        register_file,
                        bios_loaded,
                        instruction_address,
                        previous_program_status_register,
                        previous_arm_opcode_bits,
                        opcode_bits,
                    )?;
                    if wait_cycle_count != 0 {
                        memory.record_prefetchable_wait_cycles(wait_cycle_count)?;
                    }
                    let decoded_block_transfer_timing =
                        matched_cached_decoded_instruction.and_then(|instruction| instruction.arm_block_data_transfer_opcode.timing_correction());
                    (opcode_bits, execution_outcome, decoded_block_transfer_timing)
                }
                ArmExecutionMode::Thumb => {
                    let prefetched_opcode_state = selected_prefetched_opcode_state(
                        None,
                        prefetched_opcode,
                        cached_decoded_instruction.map(|instruction| instruction.raw_opcode_bits),
                    );
                    let opcode_bits = if materialized_fetch_facts.is_some() {
                        let Some(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(opcode_bits)) = prefetched_opcode_state else {
                            return Err(DolrusError::new(
                                "GBA ARM7TDMI materialized cached Thumb fetch requires materialized opcode bits",
                            ));
                        };
                        memory.record_materialized_current_opcode_fetch()?;
                        opcode_bits
                    } else {
                        memory.load_current_opcode_bits(instruction_address, execution_mode, prefetched_opcode_state)?
                    };
                    let matched_cached_decoded_instruction = cached_decoded_instruction_for_opcode(cached_decoded_instruction, opcode_bits);
                    let wait_cycle_count = thumb_instruction_internal_wait_cycle_count(
                        register_file,
                        opcode_bits as u16,
                        matched_cached_decoded_instruction.map(|instruction| instruction.handler_kind),
                    )?;
                    if matched_cached_decoded_instruction
                        .map(|instruction| instruction.flags.is_block_data_transfer())
                        .unwrap_or_else(|| thumb_opcode_is_block_data_transfer(opcode_bits as u16))
                    {
                        memory.buffer_block_transfer_prefetch_overlap();
                    }
                    let pending_hle_software_interrupt = if matched_cached_decoded_instruction
                        .map(|instruction| instruction.flags.hle_software_interrupt_candidate())
                        .unwrap_or(true)
                    {
                        decode_hle_thumb_software_interrupt(bios_loaded, register_file, opcode_bits as u16)
                    } else {
                        None
                    };
                    let execution_outcome = if let Some(pending_hle_software_interrupt) = pending_hle_software_interrupt {
                        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(pending_hle_software_interrupt)
                    } else if is_wii_u_virtual_console_thumb_no_op(opcode_bits as u16) {
                        GbaMachineArm7tdmiInstructionExecutionOutcome::WiiUVirtualConsoleNoOp
                    } else {
                        execute_thumb_opcode_with_optional_cached_decoded_instruction(
                            register_file,
                            memory,
                            opcode_bits as u16,
                            matched_cached_decoded_instruction,
                        )?
                        .map(GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb)
                        .ok_or_else(|| unsupported_opcode_error(execution_mode, instruction_address, opcode_bits))?
                    };
                    if wait_cycle_count != 0 {
                        memory.record_prefetchable_wait_cycles(wait_cycle_count)?;
                    }
                    let decoded_block_transfer_timing =
                        matched_cached_decoded_instruction.and_then(|instruction| instruction.thumb_block_data_transfer_opcode.timing_correction());
                    (opcode_bits, execution_outcome, decoded_block_transfer_timing)
                }
            };

            let decoded_block_transfer_timing = decoded_block_transfer_timing_for_execution_outcome(decoded_block_transfer_timing, &execution_outcome);
            if let Some((load_operation, transfer_word_count)) = decoded_block_transfer_timing.or_else(|| {
                execution_outcome
                    .block_transfer_timing()
                    .map(|timing| (timing.load_operation(), timing.transfer_word_count()))
            }) {
                memory.record_block_data_transfer_timing_correction(load_operation, transfer_word_count)?;
            }

            if execution_outcome.requires_data_access_fetch_penalty() {
                memory.record_data_access_fetch_penalty()?;
            }

            if !execution_outcome.writes_program_counter() {
                advance_program_counter_for_sequential_execution(register_file, execution_mode)?;
            } else {
                let target_execution_mode = register_file.program_status_register().execution_mode();
                let target_instruction_address = instruction_address_for_execution(register_file, target_execution_mode)?;
                memory.record_control_transfer_pipeline_refill(target_instruction_address, target_execution_mode)?;
            }
            let timing_outcome = memory.finish_instruction_cycle_counting()?;
            let audio_mmio_replay_plan = memory.finish_instruction_audio_mmio_replay_plan();

            Ok((
                GbaMachineArm7tdmiInstructionStep::new(
                    timing_outcome.total_cycle_count(),
                    execution_mode,
                    instruction_address,
                    opcode_bits,
                    execution_outcome,
                    audio_mmio_replay_plan,
                ),
                timing_outcome.game_pak_prefetch_state(),
            ))
        })();
        let (mut instruction_step, game_pak_prefetch_state) = match execution_result {
            Ok(execution_outcome) => {
                if diagnostics_enabled {
                    self.arm7tdmi_execution_diagnostics.finish_instruction();
                }

                execution_outcome
            }
            Err(error) => {
                if diagnostics_enabled {
                    let decorated_error = self.decorate_arm7tdmi_execution_error(error.message());
                    self.arm7tdmi_execution_diagnostics.finish_instruction();
                    return Err(DolrusError::new(decorated_error));
                }

                return Err(error);
            }
        };
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if instruction_step.writes_program_counter() {
            self.clear_active_arm7tdmi_block_cursor();
            self.latch_external_bios_prefetch_after_bios_control_transfer(instruction_step.instruction_address())?;
            self.arm7tdmi_sequential_fetch_queue.clear();
            if diagnostics_enabled {
                let target_execution_mode = self
                    .arm7tdmi_register_file
                    .program_status_register()
                    .execution_mode();
                if let Ok(target_instruction_address) = instruction_address_for_execution(&self.arm7tdmi_register_file, target_execution_mode) {
                    self.arm7tdmi_execution_diagnostics.record_control_transfer(
                        instruction_step.execution_mode(),
                        instruction_step.instruction_address(),
                        instruction_step.opcode_bits(),
                        target_execution_mode,
                        target_instruction_address,
                    );
                }
            }
        } else {
            self.arm7tdmi_sequential_fetch_queue
                .advance_after_sequential_execution(&mut self.memory_map, instruction_step.execution_mode(), instruction_step.instruction_address());
        }
        if let Some(pending_hle_software_interrupt) = instruction_step.hle_software_interrupt() {
            synthesize_hle_software_interrupt_exception_state(
                &mut self.arm7tdmi_register_file,
                previous_program_status_register,
                previous_general_register_values
                    .as_ref()
                    .map(|general_register_values| general_register_values[ARM_PROGRAM_COUNTER_REGISTER_INDEX])
                    .unwrap_or(caller_program_counter),
            )?;
            if diagnostics_enabled {
                self.arm7tdmi_execution_diagnostics.record_software_interrupt(
                    instruction_step.execution_mode(),
                    instruction_step.instruction_address(),
                    pending_hle_software_interrupt,
                );
                self.arm7tdmi_execution_diagnostics
                    .begin_hle_software_interrupt(
                        instruction_step.execution_mode(),
                        instruction_step.instruction_address(),
                        pending_hle_software_interrupt,
                    );
            }
            let hle_result = self.apply_hle_software_interrupt(pending_hle_software_interrupt);
            if diagnostics_enabled {
                self.arm7tdmi_execution_diagnostics
                    .clear_active_hle_software_interrupt();
            }
            hle_result?;
            if hle_software_interrupt_enters_no_bios_interrupt_wait(pending_hle_software_interrupt, self.pending_no_bios_intr_wait_interrupt_mask) {
                self.stage_no_bios_hle_interrupt_wait_return()?;
                self.clear_active_arm7tdmi_block_cursor();
                self.arm7tdmi_sequential_fetch_queue.clear();
                self.arm7tdmi_next_instruction_fetch_is_sequential = false;
            }
            let additional_hle_cycle_count = self.estimate_hle_software_interrupt_extra_cycle_count(
                instruction_step.execution_mode(),
                instruction_step.instruction_address(),
                pending_hle_software_interrupt,
            )?;
            if let Some(additional_hle_cycle_count) = additional_hle_cycle_count {
                instruction_step.try_add_cycle_count(additional_hle_cycle_count)?;
            }
        }
        if diagnostics_enabled {
            let current_program_status_register = self.arm7tdmi_register_file.program_status_register();
            let current_saved_program_status_register = self.arm7tdmi_register_file.saved_program_status_register().ok();
            self.arm7tdmi_execution_diagnostics
                .record_program_status_register_change(
                    instruction_step.execution_mode(),
                    instruction_step.instruction_address(),
                    instruction_step.opcode_bits(),
                    previous_program_status_register.bits(),
                    current_program_status_register.bits(),
                    previous_saved_program_status_register
                        .flatten()
                        .map(|saved_program_status_register| saved_program_status_register.bits()),
                    current_saved_program_status_register.map(|saved_program_status_register| saved_program_status_register.bits()),
                );
            let current_general_register_values = general_register_values_for_diagnostics(&self.arm7tdmi_register_file)?;
            self.arm7tdmi_execution_diagnostics.record_register_changes(
                instruction_sequence_number.expect("instruction sequence number should exist when diagnostics are enabled"),
                instruction_step.execution_mode(),
                instruction_step.instruction_address(),
                instruction_step.opcode_bits(),
                instruction_step.hle_software_interrupt(),
                previous_general_register_values
                    .as_ref()
                    .expect("register snapshots should exist when diagnostics are enabled"),
                &current_general_register_values,
            );
        }

        self.arm7tdmi_performance_counters
            .record_generic_cached_dispatch_instruction();
        if let Some(cached_decoded_instruction) = cached_decoded_instruction {
            self.arm7tdmi_performance_counters
                .record_generic_cached_dispatch_handler(performance_handler_kind(cached_decoded_instruction.handler_kind));
            if cached_decoded_instruction.handler_kind == DecodedHandlerKind::ThumbLoadStore {
                self.arm7tdmi_performance_counters
                    .record_generic_cached_dispatch_thumb_load_store_shape(cached_decoded_instruction.raw_opcode_bits as u16);
            } else if cached_decoded_instruction.handler_kind == DecodedHandlerKind::ThumbBlockDataTransfer {
                self.arm7tdmi_performance_counters
                    .record_generic_cached_dispatch_thumb_block_data_transfer_shape(cached_decoded_instruction.raw_opcode_bits as u16);
            }
        }
        Ok((instruction_step, cached_decoded_instruction))
    }

    fn execute_next_register_only_cached_arm7tdmi_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_access_region: GbaMachineArm7tdmiAccessRegion,
        execution_mode: ArmExecutionMode,
        maintain_sequential_fetch_queue: bool,
    ) -> Result<GbaMachineArm7tdmiInstructionStep, DolrusError> {
        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if maintain_sequential_fetch_queue && (fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty()) {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        let instruction_outcome = self.execute_register_only_cached_arm7tdmi_instruction_outcome(
            cached_decoded_instruction.raw_opcode_bits,
            cached_decoded_instruction.handler_kind,
            instruction_address,
            GbaMachineArm7tdmiInstructionFetchTimingPlan::new(instruction_access_region, execution_mode),
            execution_mode,
            fetch_kind,
            game_pak_prefetch_state,
            timing_surface,
        )?;
        let instruction_step = instruction_outcome.instruction_step();

        self.arm7tdmi_game_pak_prefetch_state = instruction_outcome.game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if maintain_sequential_fetch_queue {
            self.arm7tdmi_sequential_fetch_queue
                .advance_after_sequential_execution(&mut self.memory_map, instruction_step.execution_mode(), instruction_step.instruction_address());
        }

        Ok(instruction_step)
    }

    fn execute_register_only_cached_arm7tdmi_instruction_outcome(
        &mut self,
        opcode_bits: u32,
        handler_kind: DecodedHandlerKind,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiInstructionOutcome, DolrusError> {
        match execution_mode {
            ArmExecutionMode::Arm => self.execute_register_only_cached_arm_instruction_outcome(
                opcode_bits,
                handler_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                fetch_kind,
                game_pak_prefetch_state,
                timing_surface,
            ),
            ArmExecutionMode::Thumb => self.execute_register_only_cached_thumb_instruction_outcome(
                opcode_bits as u16,
                handler_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                fetch_kind,
                game_pak_prefetch_state,
                timing_surface,
            ),
        }
    }

    fn execute_register_only_cached_arm_instruction_outcome(
        &mut self,
        opcode_bits: u32,
        handler_kind: DecodedHandlerKind,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiInstructionOutcome, DolrusError> {
        let execution_mode = ArmExecutionMode::Arm;
        let register_file = &mut self.arm7tdmi_register_file;
        let wait_cycle_count = arm_instruction_internal_wait_cycle_count(register_file, opcode_bits, Some(handler_kind))?;
        let execution_outcome = execute_register_only_cached_arm_opcode(register_file, opcode_bits, handler_kind)?
            .map(GbaMachineArm7tdmiInstructionExecutionOutcome::Arm)
            .ok_or_else(|| unsupported_opcode_error(execution_mode, instruction_address, opcode_bits))?;

        finish_register_only_cached_arm7tdmi_instruction_outcome(
            register_file,
            opcode_bits,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
            fetch_kind,
            game_pak_prefetch_state,
            timing_surface,
            wait_cycle_count,
            execution_outcome,
        )
    }

    fn execute_register_only_cached_thumb_instruction_outcome(
        &mut self,
        opcode_bits: u16,
        handler_kind: DecodedHandlerKind,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiInstructionOutcome, DolrusError> {
        let execution_mode = ArmExecutionMode::Thumb;
        let register_file = &mut self.arm7tdmi_register_file;
        let wait_cycle_count = thumb_instruction_internal_wait_cycle_count(register_file, opcode_bits, Some(handler_kind))?;
        let execution_outcome = execute_register_only_cached_thumb_opcode(register_file, opcode_bits, handler_kind)?
            .map(GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb)
            .ok_or_else(|| unsupported_opcode_error(execution_mode, instruction_address, u32::from(opcode_bits)))?;

        finish_register_only_cached_arm7tdmi_instruction_outcome(
            register_file,
            u32::from(opcode_bits),
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
            fetch_kind,
            game_pak_prefetch_state,
            timing_surface,
            wait_cycle_count,
            execution_outcome,
        )
    }

    fn refresh_arm7tdmi_timing_surface_from_register_bank_if_needed(&mut self) -> Result<(), DolrusError> {
        let register_bank = self.memory_map.io_register_bank()?;
        let waitstate_timing_generation = register_bank.waitstate_timing_generation();
        if self.arm7tdmi_timing_surface_generation == waitstate_timing_generation {
            return Ok(());
        }

        self.arm7tdmi_timing_surface = GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank);
        self.arm7tdmi_timing_surface_generation = waitstate_timing_generation;
        Ok(())
    }

    fn consume_active_arm7tdmi_block_tail_cursor_with_next_for_current_execution(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiConsumedActiveBlockTailCursor>, DolrusError> {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, execution_mode)?;
        if active_block_tail_cursor.execution_mode() != execution_mode || active_block_tail_cursor.instruction_address() != instruction_address {
            self.clear_active_arm7tdmi_block_cursor();
            return Ok(None);
        }

        Ok(self.consume_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor))
    }

    fn consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiConsumedActiveBlockTailCursor>, DolrusError> {
        // Trusted tail execution only calls this with a current or carried cursor.
        #[cfg(debug_assertions)]
        {
            let execution_mode = self
                .arm7tdmi_register_file
                .program_status_register()
                .execution_mode();
            let instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, execution_mode)?;
            if active_block_tail_cursor.execution_mode() != execution_mode || active_block_tail_cursor.instruction_address() != instruction_address {
                self.clear_active_arm7tdmi_block_cursor();
                return Ok(None);
            }
        }

        Ok(self.consume_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor))
    }

    #[cfg(test)]
    pub(crate) const fn arm7tdmi_active_block_burst_execution_count(&self) -> u32 {
        self.arm7tdmi_active_block_burst_execution_count
    }

    #[cfg(test)]
    pub(crate) const fn arm7tdmi_runtime_safe_active_block_fast_execution_count(&self) -> u32 {
        self.arm7tdmi_runtime_safe_active_block_fast_execution_count
    }

    #[cfg(test)]
    pub(crate) const fn arm7tdmi_register_only_cached_execution_count(&self) -> u32 {
        self.arm7tdmi_register_only_cached_execution_count
    }

    #[cfg(test)]
    pub(crate) const fn arm7tdmi_runtime_safe_active_block_loop_instruction_count(&self) -> u32 {
        self.arm7tdmi_runtime_safe_active_block_loop_instruction_count
    }

    #[cfg(test)]
    pub(crate) const fn arm7tdmi_runtime_safe_active_block_active_cycle_flush_count(&self) -> u32 {
        self.arm7tdmi_runtime_safe_active_block_active_cycle_flush_count
    }

    #[cfg(test)]
    pub(crate) const fn arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count(&self) -> u32 {
        self.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count
    }

    #[cfg(test)]
    pub(crate) const fn arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count(&self) -> u32 {
        self.arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count
    }

    #[cfg(test)]
    pub(crate) const fn arm7tdmi_register_only_cached_block_run_count(&self) -> u32 {
        self.arm7tdmi_register_only_cached_block_run_count
    }

    #[cfg(test)]
    pub(crate) const fn arm7tdmi_register_only_cached_block_run_instruction_count(&self) -> u32 {
        self.arm7tdmi_register_only_cached_block_run_instruction_count
    }

    #[cfg(test)]
    pub(crate) const fn arm7tdmi_register_only_cached_block_run_fetch_queue_refresh_count(&self) -> u32 {
        self.arm7tdmi_register_only_cached_block_run_fetch_queue_refresh_count
    }

    #[cfg(test)]
    pub(crate) const fn arm7tdmi_direct_safe_memory_plan_execution_count(&self) -> u32 {
        self.arm7tdmi_direct_safe_memory_plan_execution_count
    }
}

fn finish_register_only_cached_arm7tdmi_instruction_outcome(
    register_file: &mut ArmRegisterFile,
    opcode_bits: u32,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    execution_mode: ArmExecutionMode,
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    wait_cycle_count: u32,
    execution_outcome: GbaMachineArm7tdmiInstructionExecutionOutcome,
) -> Result<RegisterOnlyCachedArm7tdmiInstructionOutcome, DolrusError> {
    if execution_outcome.writes_program_counter() {
        return Err(DolrusError::new(
            "gba machine register-only cached ARM7TDMI execution unexpectedly wrote the program counter",
        ));
    }
    advance_program_counter_for_sequential_execution(register_file, execution_mode)?;
    let timing_outcome = register_only_materialized_instruction_timing_outcome(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        game_pak_prefetch_state,
        timing_surface,
        wait_cycle_count,
    )?;

    Ok(RegisterOnlyCachedArm7tdmiInstructionOutcome {
        cycle_count: timing_outcome.total_cycle_count(),
        execution_outcome,
        execution_mode,
        game_pak_prefetch_state: timing_outcome.game_pak_prefetch_state(),
        instruction_address,
        opcode_bits,
    })
}

fn finish_register_only_cached_arm7tdmi_run_instruction_outcome(
    register_file: &mut ArmRegisterFile,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    execution_mode: ArmExecutionMode,
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    wait_cycle_count: u32,
    execution_writes_program_counter: bool,
) -> Result<RegisterOnlyCachedArm7tdmiRunInstructionOutcome, DolrusError> {
    if execution_writes_program_counter {
        return Err(DolrusError::new(
            "gba machine register-only cached ARM7TDMI run execution unexpectedly wrote the program counter",
        ));
    }
    advance_program_counter_for_sequential_execution(register_file, execution_mode)?;
    let timing_outcome = register_only_materialized_instruction_timing_outcome(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        game_pak_prefetch_state,
        timing_surface,
        wait_cycle_count,
    )?;

    Ok(RegisterOnlyCachedArm7tdmiRunInstructionOutcome {
        cycle_count: timing_outcome.total_cycle_count(),
        game_pak_prefetch_state: timing_outcome.game_pak_prefetch_state(),
        instruction_address,
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveBlockTailInstructionStep {
    instruction_step: GbaMachineArm7tdmiInstructionStep,
    next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    requires_runtime_flush_after_read: bool,
}

impl GbaMachineArm7tdmiActiveBlockTailInstructionStep {
    const fn new(
        instruction_step: GbaMachineArm7tdmiInstructionStep,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    ) -> Self {
        Self {
            instruction_step,
            next_tail_cursor,
            requires_runtime_flush_after_read: false,
        }
    }

    const fn new_with_runtime_flush_after_read(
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

#[inline]
fn instruction_address_for_execution(
    register_file: &ArmRegisterFile,
    execution_mode: ArmExecutionMode,
) -> Result<u32, DolrusError> {
    let biased_program_counter = register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
    let pipeline_bias = execution_mode.instruction_width_bytes().wrapping_mul(2);

    Ok(biased_program_counter.wrapping_sub(pipeline_bias))
}

const fn thumb_load_store_operation_access_width(operation: Arm7tdmiThumbLoadStoreOperation) -> Arm7tdmiMemoryAccessWidth {
    match operation {
        Arm7tdmiThumbLoadStoreOperation::LoadByte | Arm7tdmiThumbLoadStoreOperation::LoadSignedByte | Arm7tdmiThumbLoadStoreOperation::StoreByte => {
            Arm7tdmiMemoryAccessWidth::Byte
        }
        Arm7tdmiThumbLoadStoreOperation::LoadHalfword
        | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword
        | Arm7tdmiThumbLoadStoreOperation::StoreHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
        Arm7tdmiThumbLoadStoreOperation::LoadWord | Arm7tdmiThumbLoadStoreOperation::StoreWord => Arm7tdmiMemoryAccessWidth::Word,
    }
}

const fn thumb_load_store_operation_is_direct_safe_load(operation: Arm7tdmiThumbLoadStoreOperation) -> bool {
    matches!(
        operation,
        Arm7tdmiThumbLoadStoreOperation::LoadWord
            | Arm7tdmiThumbLoadStoreOperation::LoadByte
            | Arm7tdmiThumbLoadStoreOperation::LoadHalfword
            | Arm7tdmiThumbLoadStoreOperation::LoadSignedByte
            | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword
    )
}

const fn thumb_load_store_operation_is_direct_safe_store(operation: Arm7tdmiThumbLoadStoreOperation) -> bool {
    matches!(
        operation,
        Arm7tdmiThumbLoadStoreOperation::StoreWord | Arm7tdmiThumbLoadStoreOperation::StoreByte | Arm7tdmiThumbLoadStoreOperation::StoreHalfword
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DmaRegisterStoreTarget {
    Control,
    Setup,
}

fn dma_halfword_store_target(store_address: u32) -> Option<(GbaDmaChannelId, DmaRegisterStoreTarget)> {
    let register_offset = store_address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())?;
    for channel_id in GbaDmaChannelId::ALL {
        if register_offset == channel_id.control_register_offset() {
            return Some((channel_id, DmaRegisterStoreTarget::Control));
        }

        let (source_low_offset, source_high_offset) = channel_id.source_register_offsets();
        let (destination_low_offset, destination_high_offset) = channel_id.destination_register_offsets();
        if register_offset == source_low_offset
            || register_offset == source_high_offset
            || register_offset == destination_low_offset
            || register_offset == destination_high_offset
            || register_offset == channel_id.transfer_unit_count_register_offset()
        {
            return Some((channel_id, DmaRegisterStoreTarget::Setup));
        }
    }

    None
}

fn dma_word_store_target(store_address: u32) -> Option<(GbaDmaChannelId, DmaRegisterStoreTarget)> {
    let register_offset = store_address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())?;
    for channel_id in GbaDmaChannelId::ALL {
        let (source_low_offset, _) = channel_id.source_register_offsets();
        if register_offset == source_low_offset {
            return Some((channel_id, DmaRegisterStoreTarget::Setup));
        }

        let (destination_low_offset, _) = channel_id.destination_register_offsets();
        if register_offset == destination_low_offset {
            return Some((channel_id, DmaRegisterStoreTarget::Setup));
        }

        if register_offset == channel_id.transfer_unit_count_register_offset() {
            return Some((channel_id, DmaRegisterStoreTarget::Control));
        }
    }

    None
}

fn checked_thumb_block_transfer_word_address(
    start_address: u32,
    transfer_index: u8,
) -> Option<u32> {
    checked_block_transfer_word_address(start_address, transfer_index)
}

fn checked_block_transfer_word_address(
    start_address: u32,
    transfer_index: u8,
) -> Option<u32> {
    u32::from(transfer_index)
        .checked_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())
        .and_then(|transfer_byte_offset| start_address.checked_add(transfer_byte_offset))
}

fn direct_safe_arm_block_transfer_start_address(
    base_address: u32,
    transferred_bytes: u32,
    increment_address: bool,
    pre_index: bool,
) -> Option<u32> {
    Some(if increment_address {
        if pre_index {
            base_address.wrapping_add(Arm7tdmiMemoryAccessWidth::Word.byte_count())
        } else {
            base_address
        }
    } else if pre_index {
        base_address.wrapping_sub(transferred_bytes)
    } else {
        base_address
            .wrapping_sub(transferred_bytes)
            .wrapping_add(Arm7tdmiMemoryAccessWidth::Word.byte_count())
    })
}

fn direct_safe_arm_block_transfer_writeback_value(
    base_address: u32,
    transferred_bytes: u32,
    increment_address: bool,
) -> u32 {
    if increment_address {
        base_address.wrapping_add(transferred_bytes)
    } else {
        base_address.wrapping_sub(transferred_bytes)
    }
}

fn direct_safe_arm_indexed_transfer_address(
    base_address: u32,
    offset_value: u32,
    add_offset: bool,
) -> u32 {
    if add_offset {
        base_address.wrapping_add(offset_value)
    } else {
        base_address.wrapping_sub(offset_value)
    }
}

const fn classify_direct_safe_load_plan_surface_miss_reason(
    address: u32,
    _access_width: Arm7tdmiMemoryAccessWidth,
) -> GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason {
    match address >> 24 {
        0x02 | 0x03 => GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::SurfaceUnavailable,
        0x08..=0x0C => GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::SurfaceUnavailable,
        _ => GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedRegion,
    }
}

const fn classify_direct_safe_store_plan_surface_miss_reason(address: u32) -> GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason {
    match address >> 24 {
        0x02 | 0x03 => GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::SurfaceUnavailable,
        _ => GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedRegion,
    }
}

fn general_register_values_for_diagnostics(register_file: &ArmRegisterFile) -> Result<[u32; ARM_GENERAL_REGISTER_COUNT], DolrusError> {
    let mut general_register_values = [0; ARM_GENERAL_REGISTER_COUNT];
    for (register_index, register_value) in general_register_values.iter_mut().enumerate() {
        *register_value = register_file.read_register(register_index)?;
    }

    Ok(general_register_values)
}

fn execute_register_only_cached_arm_opcode(
    register_file: &mut ArmRegisterFile,
    opcode_bits: u32,
    handler_kind: DecodedHandlerKind,
) -> Result<Option<Arm7tdmiArmOpcodeExecutionOutcome>, DolrusError> {
    match handler_kind {
        DecodedHandlerKind::ArmMultiply => try_execute_arm_multiply_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::Multiply)),
        DecodedHandlerKind::ArmProgramStatusTransfer => try_execute_arm_program_status_transfer_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::ProgramStatusTransfer)),
        DecodedHandlerKind::ArmDataProcessingImmediate => try_execute_arm_data_processing_immediate_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::DataProcessingImmediate)),
        DecodedHandlerKind::ArmDataProcessingRegister => try_execute_arm_data_processing_register_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::DataProcessingRegister)),
        other_handler_kind => Err(DolrusError::new(format!(
            "gba machine register-only ARM cached execution does not support handler kind {:?}",
            other_handler_kind
        ))),
    }
}

fn execute_register_only_cached_thumb_opcode(
    register_file: &mut ArmRegisterFile,
    opcode_bits: u16,
    handler_kind: DecodedHandlerKind,
) -> Result<Option<emulation_arm_arm7tdmi::Arm7tdmiThumbOpcodeExecutionOutcome>, DolrusError> {
    match handler_kind {
        DecodedHandlerKind::ThumbRegisterOperation => try_execute_thumb_register_operation_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(emulation_arm_arm7tdmi::Arm7tdmiThumbOpcodeExecutionOutcome::RegisterOperation)),
        DecodedHandlerKind::ThumbAddressOperation => try_execute_thumb_address_operation_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(emulation_arm_arm7tdmi::Arm7tdmiThumbOpcodeExecutionOutcome::AddressOperation)),
        DecodedHandlerKind::ThumbDataProcessing => try_execute_thumb_data_processing_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(emulation_arm_arm7tdmi::Arm7tdmiThumbOpcodeExecutionOutcome::DataProcessing)),
        other_handler_kind => Err(DolrusError::new(format!(
            "gba machine register-only Thumb cached execution does not support handler kind {:?}",
            other_handler_kind
        ))),
    }
}

fn register_only_cached_entry_is_allowed(cached_decoded_instruction: CachedDecodedInstruction) -> bool {
    if cached_decoded_instruction.memory_kind != DecodedMemoryKind::RegisterOnly
        || cached_decoded_instruction
            .flags
            .writes_program_counter_candidate()
        || cached_decoded_instruction.flags.control_transfer_candidate()
        || cached_decoded_instruction
            .flags
            .hle_software_interrupt_candidate()
        || cached_decoded_instruction.flags.slow_path_required()
    {
        return false;
    }

    matches!(
        cached_decoded_instruction.handler_kind,
        DecodedHandlerKind::ArmMultiply
            | DecodedHandlerKind::ArmProgramStatusTransfer
            | DecodedHandlerKind::ArmDataProcessingImmediate
            | DecodedHandlerKind::ArmDataProcessingRegister
            | DecodedHandlerKind::ThumbRegisterOperation
            | DecodedHandlerKind::ThumbAddressOperation
            | DecodedHandlerKind::ThumbDataProcessing
    ) && (cached_decoded_instruction.handler_kind != DecodedHandlerKind::ArmProgramStatusTransfer
        || arm_program_status_transfer_cached_entry_is_allowed(cached_decoded_instruction.raw_opcode_bits))
}

const fn arm_program_status_transfer_cached_entry_is_allowed(opcode_bits: u32) -> bool {
    opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_BITS
        || arm_program_status_transfer_flag_only_write_cached_entry_is_allowed(opcode_bits)
}

const fn arm_program_status_transfer_flag_only_write_cached_entry_is_allowed(opcode_bits: u32) -> bool {
    let register_write =
        opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_WRITE_ANY_FIELD_REGISTER_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_WRITE_ANY_FIELD_REGISTER_CLASS_BITS;
    let immediate_write = opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_BITS;
    (register_write || immediate_write)
        && opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_CONTROL_FIELD_BIT == 0
        && opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_FLAGS_FIELD_BIT != 0
}

fn synthesize_hle_software_interrupt_exception_state(
    register_file: &mut ArmRegisterFile,
    caller_program_status_register: ArmProgramStatusRegister,
    caller_program_counter: u32,
) -> Result<(), DolrusError> {
    let current_program_status_register = register_file.program_status_register();
    let current_privilege_mode = current_program_status_register.try_privilege_mode()?;
    if current_privilege_mode == ArmPrivilegeMode::Supervisor {
        register_file.set_saved_program_status_register(caller_program_status_register)?;
        return register_file.write_register(
            ARM_LINK_REGISTER_INDEX,
            ArmExceptionKind::SoftwareInterrupt.return_link_register_value(caller_program_counter, caller_program_status_register.execution_mode()),
        );
    }

    register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
    register_file.set_saved_program_status_register(caller_program_status_register)?;
    register_file.write_register(
        ARM_LINK_REGISTER_INDEX,
        ArmExceptionKind::SoftwareInterrupt.return_link_register_value(caller_program_counter, caller_program_status_register.execution_mode()),
    )?;
    register_file.apply_cpsr(current_program_status_register)
}

fn hle_software_interrupt_enters_no_bios_interrupt_wait(
    software_interrupt: crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt,
    pending_no_bios_intr_wait_interrupt_mask: Option<u16>,
) -> bool {
    pending_no_bios_intr_wait_interrupt_mask.is_some()
        && matches!(
            software_interrupt,
            crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt::IntrWait { .. }
                | crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt::VBlankIntrWait
        )
}

fn advance_program_counter_for_sequential_execution(
    register_file: &mut ArmRegisterFile,
    execution_mode: ArmExecutionMode,
) -> Result<(), DolrusError> {
    let next_program_counter = register_file
        .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
        .wrapping_add(execution_mode.instruction_width_bytes());
    register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, next_program_counter)
}

fn static_instruction_address_for_op(
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    op_index: u32,
) -> Result<u32, DolrusError> {
    instruction_address
        .checked_add(op_index.saturating_mul(execution_mode.instruction_width_bytes()))
        .ok_or_else(|| DolrusError::new("gba machine prepared static bulk instruction address overflowed"))
}

fn static_instruction_fetch_timing_plan(
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> GbaMachineArm7tdmiInstructionFetchTimingPlan {
    GbaMachineArm7tdmiInstructionFetchTimingPlan::new(GbaMachineArm7tdmiAccessRegion::from_address(instruction_address), execution_mode)
}

fn accumulate_internal_wait_cycles(
    current_wait_cycle_count: u32,
    additional_wait_cycle_count: Option<u32>,
) -> Result<u32, DolrusError> {
    let Some(additional_wait_cycle_count) = additional_wait_cycle_count else {
        return Ok(current_wait_cycle_count);
    };

    current_wait_cycle_count
        .checked_add(additional_wait_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI internal wait cycle count overflowed"))
}

fn register_only_internal_wait_cycle_count(
    register_file: &ArmRegisterFile,
    opcode_bits: u32,
    internal_wait_kind: GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
) -> Result<u32, DolrusError> {
    match internal_wait_kind {
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::None => Ok(0),
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ArmRegisterShift => {
            Ok(arm_instruction_register_shift_wait_cycle_count(register_file, opcode_bits).unwrap_or(0))
        }
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ArmMultiply => {
            arm_instruction_multiply_wait_cycle_count(register_file, opcode_bits).map(|wait_cycle_count| wait_cycle_count.unwrap_or(0))
        }
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ThumbRegisterShift => {
            Ok(thumb_instruction_register_shift_wait_cycle_count(opcode_bits as u16).unwrap_or(0))
        }
        GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::ThumbMultiply => {
            thumb_instruction_multiply_wait_cycle_count(register_file, opcode_bits as u16).map(|wait_cycle_count| wait_cycle_count.unwrap_or(0))
        }
    }
}

fn arm_instruction_internal_wait_cycle_count(
    register_file: &ArmRegisterFile,
    opcode_bits: u32,
    decoded_handler_kind: Option<DecodedHandlerKind>,
) -> Result<u32, DolrusError> {
    match decoded_handler_kind {
        Some(DecodedHandlerKind::ArmDataProcessingRegister) => Ok(arm_instruction_register_shift_wait_cycle_count(register_file, opcode_bits).unwrap_or(0)),
        Some(DecodedHandlerKind::ArmMultiply) => {
            arm_instruction_multiply_wait_cycle_count(register_file, opcode_bits).map(|wait_cycle_count| wait_cycle_count.unwrap_or(0))
        }
        Some(DecodedHandlerKind::Unknown) | None => {
            let wait_cycle_count = arm_instruction_register_shift_wait_cycle_count(register_file, opcode_bits).unwrap_or(0);
            accumulate_internal_wait_cycles(wait_cycle_count, arm_instruction_multiply_wait_cycle_count(register_file, opcode_bits)?)
        }
        Some(_) => Ok(0),
    }
}

fn thumb_instruction_internal_wait_cycle_count(
    register_file: &ArmRegisterFile,
    opcode_bits: u16,
    decoded_handler_kind: Option<DecodedHandlerKind>,
) -> Result<u32, DolrusError> {
    match decoded_handler_kind {
        Some(DecodedHandlerKind::ThumbRegisterOperation) => {
            let wait_cycle_count = thumb_instruction_register_shift_wait_cycle_count(opcode_bits).unwrap_or(0);
            accumulate_internal_wait_cycles(wait_cycle_count, thumb_instruction_multiply_wait_cycle_count(register_file, opcode_bits)?)
        }
        Some(DecodedHandlerKind::Unknown) | None => {
            let wait_cycle_count = thumb_instruction_register_shift_wait_cycle_count(opcode_bits).unwrap_or(0);
            accumulate_internal_wait_cycles(wait_cycle_count, thumb_instruction_multiply_wait_cycle_count(register_file, opcode_bits)?)
        }
        Some(_) => Ok(0),
    }
}

#[inline]
fn cached_decoded_instruction_for_execution(
    machine: &mut GbaMachine,
    synthetic_no_bios_irq_handler_opcode_bits: Option<u32>,
    _prefetched_opcode: Option<GbaMachineArm7tdmiPrefetchedOpcodeState>,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> Result<Option<CachedDecodedInstruction>, DolrusError> {
    if synthetic_no_bios_irq_handler_opcode_bits.is_some() {
        return Ok(None);
    }

    machine.cached_arm7tdmi_decoded_instruction_for_execution_address(instruction_address, execution_mode)
}

#[inline]
fn standard_cached_instruction_fetch_facts(
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
    synthetic_no_bios_irq_handler_opcode_bits: Option<u32>,
    diagnostics_enabled: bool,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> Option<CachedDecodedInstructionFetchFacts> {
    if diagnostics_enabled
        || synthetic_no_bios_irq_handler_opcode_bits.is_some()
        || cached_decoded_instruction.is_none()
        || is_bios_address(instruction_address)
    {
        return None;
    }

    Some(CachedDecodedInstructionFetchFacts::for_cached_standard_execution(
        instruction_address,
        execution_mode,
    ))
}

#[inline]
fn selected_prefetched_opcode_state(
    synthetic_no_bios_irq_handler_opcode_bits: Option<u32>,
    prefetched_opcode: Option<GbaMachineArm7tdmiPrefetchedOpcodeState>,
    cached_common_visible_rom_opcode_bits: Option<u32>,
) -> Option<GbaMachineArm7tdmiPrefetchedOpcodeState> {
    if let Some(synthetic_no_bios_irq_handler_opcode_bits) = synthetic_no_bios_irq_handler_opcode_bits {
        return Some(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(synthetic_no_bios_irq_handler_opcode_bits));
    }

    match prefetched_opcode {
        Some(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(prefetched_opcode_bits)) => {
            Some(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(prefetched_opcode_bits))
        }
        Some(GbaMachineArm7tdmiPrefetchedOpcodeState::AddressOnly) => cached_common_visible_rom_opcode_bits
            .map(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized)
            .or(Some(GbaMachineArm7tdmiPrefetchedOpcodeState::AddressOnly)),
        None => cached_common_visible_rom_opcode_bits.map(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized),
    }
}

fn execute_arm_opcode_with_optional_cached_decoded_instruction(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode_bits: u32,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> Result<Option<emulation_arm_arm7tdmi::Arm7tdmiArmOpcodeExecutionOutcome>, DolrusError> {
    if let Some(decoded_block_data_transfer_opcode) =
        cached_decoded_instruction.and_then(|instruction| instruction.arm_block_data_transfer_opcode.decoded_opcode())
    {
        return execute_decoded_arm7tdmi_arm_block_data_transfer_opcode(register_file, memory, opcode_bits, decoded_block_data_transfer_opcode)
            .map(emulation_arm_arm7tdmi::Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer)
            .map(Some);
    }

    let cached_handler_kind = cached_decoded_instruction.map(|instruction| instruction.handler_kind);
    let Some(cached_handler_kind) = cached_handler_kind else {
        return try_execute_arm7tdmi_arm_opcode(register_file, memory, opcode_bits);
    };

    let Some(opcode_family) = arm_opcode_family_for_handler_kind(cached_handler_kind) else {
        return try_execute_arm7tdmi_arm_opcode(register_file, memory, opcode_bits);
    };

    try_execute_arm7tdmi_arm_opcode_in_family(register_file, memory, opcode_bits, opcode_family)
}

fn execute_thumb_opcode_with_optional_cached_decoded_instruction(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode_bits: u16,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> Result<Option<emulation_arm_arm7tdmi::Arm7tdmiThumbOpcodeExecutionOutcome>, DolrusError> {
    if let Some(decoded_block_data_transfer_opcode) =
        cached_decoded_instruction.and_then(|instruction| instruction.thumb_block_data_transfer_opcode.decoded_opcode())
    {
        return execute_decoded_arm7tdmi_thumb_block_data_transfer_opcode(register_file, memory, decoded_block_data_transfer_opcode)
            .map(emulation_arm_arm7tdmi::Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer)
            .map(Some);
    }

    let cached_handler_kind = cached_decoded_instruction.map(|instruction| instruction.handler_kind);
    let Some(cached_handler_kind) = cached_handler_kind else {
        return try_execute_arm7tdmi_thumb_opcode(register_file, memory, opcode_bits);
    };

    let Some(opcode_family) = thumb_opcode_family_for_handler_kind(cached_handler_kind) else {
        return try_execute_arm7tdmi_thumb_opcode(register_file, memory, opcode_bits);
    };

    try_execute_arm7tdmi_thumb_opcode_in_family(register_file, memory, opcode_bits, opcode_family)
}

fn decoded_block_transfer_timing_for_execution_outcome(
    decoded_block_transfer_timing: Option<(bool, u8)>,
    execution_outcome: &GbaMachineArm7tdmiInstructionExecutionOutcome,
) -> Option<(bool, u8)> {
    if matches!(
        execution_outcome,
        GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer(
            Arm7tdmiArmBlockDataTransferExecutionOutcome::ConditionFailed,
        ))
    ) {
        return None;
    }

    decoded_block_transfer_timing
}

#[inline]
const fn cached_decoded_instruction_for_opcode(
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
    opcode_bits: u32,
) -> Option<CachedDecodedInstruction> {
    match cached_decoded_instruction {
        Some(instruction) if instruction.raw_opcode_bits == opcode_bits => Some(instruction),
        _ => None,
    }
}

pub(super) const fn performance_handler_kind(handler_kind: DecodedHandlerKind) -> GbaMachineArm7tdmiPerformanceHandlerKind {
    match handler_kind {
        DecodedHandlerKind::Unknown => GbaMachineArm7tdmiPerformanceHandlerKind::Unknown,
        DecodedHandlerKind::ArmBranch => GbaMachineArm7tdmiPerformanceHandlerKind::ArmBranch,
        DecodedHandlerKind::ArmProgramStatusTransfer => GbaMachineArm7tdmiPerformanceHandlerKind::ArmProgramStatusTransfer,
        DecodedHandlerKind::ArmSingleDataSwap => GbaMachineArm7tdmiPerformanceHandlerKind::ArmSingleDataSwap,
        DecodedHandlerKind::ArmHalfwordSignedDataTransfer => GbaMachineArm7tdmiPerformanceHandlerKind::ArmHalfwordSignedDataTransfer,
        DecodedHandlerKind::ArmMultiply => GbaMachineArm7tdmiPerformanceHandlerKind::ArmMultiply,
        DecodedHandlerKind::ArmBlockDataTransfer => GbaMachineArm7tdmiPerformanceHandlerKind::ArmBlockDataTransfer,
        DecodedHandlerKind::ArmSingleDataTransfer => GbaMachineArm7tdmiPerformanceHandlerKind::ArmSingleDataTransfer,
        DecodedHandlerKind::ArmException => GbaMachineArm7tdmiPerformanceHandlerKind::ArmException,
        DecodedHandlerKind::ArmDataProcessingRegister => GbaMachineArm7tdmiPerformanceHandlerKind::ArmDataProcessingRegister,
        DecodedHandlerKind::ArmDataProcessingImmediate => GbaMachineArm7tdmiPerformanceHandlerKind::ArmDataProcessingImmediate,
        DecodedHandlerKind::ThumbDataProcessing => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbDataProcessing,
        DecodedHandlerKind::ThumbRegisterOperation => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbRegisterOperation,
        DecodedHandlerKind::ThumbLoadStore => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbLoadStore,
        DecodedHandlerKind::ThumbAddressOperation => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbAddressOperation,
        DecodedHandlerKind::ThumbBlockDataTransfer => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbBlockDataTransfer,
        DecodedHandlerKind::ThumbBranch => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbBranch,
        DecodedHandlerKind::ThumbException => GbaMachineArm7tdmiPerformanceHandlerKind::ThumbException,
    }
}

const fn is_wii_u_virtual_console_thumb_no_op(opcode_bits: u16) -> bool {
    opcode_bits & 0xFFC0 == 0xE800
}

const fn arm_opcode_family_for_handler_kind(handler_kind: DecodedHandlerKind) -> Option<Arm7tdmiArmOpcodeFamily> {
    match handler_kind {
        DecodedHandlerKind::ArmBranch => Some(Arm7tdmiArmOpcodeFamily::Branch),
        DecodedHandlerKind::ArmProgramStatusTransfer => Some(Arm7tdmiArmOpcodeFamily::ProgramStatusTransfer),
        DecodedHandlerKind::ArmSingleDataSwap => Some(Arm7tdmiArmOpcodeFamily::SingleDataSwap),
        DecodedHandlerKind::ArmHalfwordSignedDataTransfer => Some(Arm7tdmiArmOpcodeFamily::HalfwordSignedDataTransfer),
        DecodedHandlerKind::ArmMultiply => Some(Arm7tdmiArmOpcodeFamily::Multiply),
        DecodedHandlerKind::ArmBlockDataTransfer => Some(Arm7tdmiArmOpcodeFamily::BlockDataTransfer),
        DecodedHandlerKind::ArmSingleDataTransfer => Some(Arm7tdmiArmOpcodeFamily::SingleDataTransfer),
        DecodedHandlerKind::ArmException => Some(Arm7tdmiArmOpcodeFamily::Exception),
        DecodedHandlerKind::ArmDataProcessingRegister => Some(Arm7tdmiArmOpcodeFamily::DataProcessingRegister),
        DecodedHandlerKind::ArmDataProcessingImmediate => Some(Arm7tdmiArmOpcodeFamily::DataProcessingImmediate),
        _ => None,
    }
}

const fn thumb_opcode_family_for_handler_kind(handler_kind: DecodedHandlerKind) -> Option<Arm7tdmiThumbOpcodeFamily> {
    match handler_kind {
        DecodedHandlerKind::ThumbDataProcessing => Some(Arm7tdmiThumbOpcodeFamily::DataProcessing),
        DecodedHandlerKind::ThumbRegisterOperation => Some(Arm7tdmiThumbOpcodeFamily::RegisterOperation),
        DecodedHandlerKind::ThumbLoadStore => Some(Arm7tdmiThumbOpcodeFamily::LoadStore),
        DecodedHandlerKind::ThumbAddressOperation => Some(Arm7tdmiThumbOpcodeFamily::AddressOperation),
        DecodedHandlerKind::ThumbBlockDataTransfer => Some(Arm7tdmiThumbOpcodeFamily::BlockDataTransfer),
        DecodedHandlerKind::ThumbBranch => Some(Arm7tdmiThumbOpcodeFamily::Branch),
        DecodedHandlerKind::ThumbException => Some(Arm7tdmiThumbOpcodeFamily::Exception),
        _ => None,
    }
}

fn unsupported_opcode_error(
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
) -> DolrusError {
    let opcode_width_hex_digits = match execution_mode {
        ArmExecutionMode::Arm => 8,
        ArmExecutionMode::Thumb => 4,
    };

    DolrusError::new(format!(
        "gba machine ARM7TDMI does not yet support {:?} opcode 0x{:0opcode_width_hex_digits$X} at instruction address 0x{instruction_address:08X}",
        execution_mode, opcode_bits
    ))
}

fn synthesize_no_bios_direct_irq_return_if_needed(
    register_file: &mut ArmRegisterFile,
    bios_loaded: bool,
    instruction_address: u32,
    previous_program_status_register: ArmProgramStatusRegister,
    previous_arm_opcode_bits: Option<u32>,
    opcode_bits: u32,
) -> Result<(), DolrusError> {
    if bios_loaded || opcode_bits != ARM_BRANCH_EXCHANGE_LINK_REGISTER_OPCODE {
        return Ok(());
    }
    if previous_program_status_register.try_privilege_mode()? == ArmPrivilegeMode::Supervisor
        && instruction_address == GBA_HLE_BIOS_SOFTWARE_INTERRUPT_RETURN_ADDRESS
    {
        return synthesize_no_bios_direct_supervisor_return(register_file);
    }
    if !matches!(previous_arm_opcode_bits, Some(previous_opcode) if arm_opcode_writes_saved_program_status_register_control_bits(previous_opcode)) {
        return Ok(());
    }
    if previous_program_status_register.try_privilege_mode()? != ArmPrivilegeMode::Irq {
        return Ok(());
    }

    let branch_target_execution_mode = register_file.program_status_register().execution_mode();
    let target_instruction_address = instruction_address_for_execution(register_file, branch_target_execution_mode)?;
    if is_bios_address(target_instruction_address) {
        return Ok(());
    }

    let saved_program_status_register = register_file.saved_program_status_register()?;
    register_file.apply_cpsr(saved_program_status_register)?;
    prepare_program_counter_for_control_transfer(register_file, target_instruction_address, saved_program_status_register.execution_mode())?;
    Ok(())
}

fn synthesize_no_bios_direct_supervisor_return(register_file: &mut ArmRegisterFile) -> Result<(), DolrusError> {
    let branch_target_execution_mode = register_file.program_status_register().execution_mode();
    let target_instruction_address = instruction_address_for_execution(register_file, branch_target_execution_mode)?;
    if is_bios_address(target_instruction_address) {
        return Ok(());
    }

    let saved_program_status_register = register_file.saved_program_status_register()?;
    register_file.apply_cpsr(saved_program_status_register)?;
    prepare_program_counter_for_control_transfer(register_file, target_instruction_address, saved_program_status_register.execution_mode())?;
    Ok(())
}

fn arm_opcode_writes_saved_program_status_register_control_bits(opcode_bits: u32) -> bool {
    opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_BITS
        && opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_SAVED_STATUS_REGISTER_BIT != 0
        && opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_CONTROL_FIELD_BIT != 0
}

const fn arm_opcode_is_block_data_transfer(opcode_bits: u32) -> bool {
    opcode_bits & ARM_BLOCK_DATA_TRANSFER_CLASS_MASK == ARM_BLOCK_DATA_TRANSFER_CLASS_BITS
}

const fn access_width_for_execution_mode(execution_mode: ArmExecutionMode) -> Arm7tdmiMemoryAccessWidth {
    match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    }
}

const fn thumb_opcode_is_block_data_transfer(opcode_bits: u16) -> bool {
    opcode_bits & THUMB_BLOCK_DATA_TRANSFER_CLASS_MASK == THUMB_BLOCK_DATA_TRANSFER_CLASS_BITS
        || opcode_bits & THUMB_PUSH_POP_CLASS_MASK == THUMB_PUSH_POP_CLASS_BITS
}

const fn is_bios_address(address: u32) -> bool {
    address <= GBA_BIOS_END_ADDRESS
}

const fn hle_irq_prefetch_word_for_control_transfer(instruction_address: u32) -> Option<u32> {
    match instruction_address {
        GBA_HLE_IRQ_DISPATCH_INSTRUCTION_ADDRESS => Some(GBA_FIRMWARE_HLE_IRQ_HANDLER_PREFETCH_WORD),
        GBA_HLE_IRQ_RETURN_INSTRUCTION_ADDRESS => Some(GBA_FIRMWARE_HLE_IRQ_RETURN_PREFETCH_WORD),
        _ => None,
    }
}

fn synthetic_no_bios_irq_handler_opcode_bits(
    machine: &mut GbaMachine,
    bios_loaded: bool,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> Result<Option<u32>, DolrusError> {
    if bios_loaded || execution_mode != ArmExecutionMode::Arm {
        return Ok(None);
    }

    if hle_bios_irq_trampoline_contains(instruction_address)
        && machine
            .arm7tdmi_register_file
            .program_status_register()
            .try_privilege_mode()?
            != ArmPrivilegeMode::Irq
    {
        return Ok(Some(ARM_NO_OPERATION_OPCODE));
    }

    if instruction_address == GBA_HLE_BIOS_NOP_CALL_ENTRY_ADDRESS {
        return Ok(Some(GBA_SYNTHETIC_NO_BIOS_NOP_CALL_OPCODE));
    }

    if !no_bios_irq_handler_window_contains(instruction_address) {
        return Ok(None);
    }

    let handler_pointer = machine
        .memory_map
        .load(GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)?;
    if handler_pointer != GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS {
        return Ok(None);
    }

    let handler_window_is_cleared = no_bios_irq_handler_window_matches_fill_value(machine, 0x0000_0000)?;
    let handler_window_is_uninitialized = no_bios_irq_handler_window_matches_fill_value(machine, 0xFFFF_FFFF)?;
    if !handler_window_is_cleared && !handler_window_is_uninitialized {
        return Ok(None);
    }

    let callback_pointer = machine
        .memory_map
        .load(GBA_SHARED_CALLBACK_ENTRY_WORD_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)?;
    if callback_pointer == 0 {
        return Ok((instruction_address == GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS).then_some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_RETURN_OPCODE));
    }

    Ok(synthetic_no_bios_irq_callback_thunk_opcode_bits(instruction_address, callback_pointer))
}

const fn hle_bios_irq_trampoline_contains(instruction_address: u32) -> bool {
    instruction_address == 0x0000_0018
        || (instruction_address >= GBA_HLE_IRQ_HANDLER_ENTRY_ADDRESS && instruction_address <= GBA_HLE_IRQ_RETURN_INSTRUCTION_ADDRESS)
}

fn no_bios_irq_handler_window_contains(instruction_address: u32) -> bool {
    instruction_address >= GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
        && instruction_address
            < GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + GBA_NO_BIOS_IRQ_HANDLER_WINDOW_WORD_COUNT * Arm7tdmiMemoryAccessWidth::Word.byte_count()
}

fn no_bios_irq_handler_window_matches_fill_value(
    machine: &mut GbaMachine,
    expected_word: u32,
) -> Result<bool, DolrusError> {
    for window_word_index in 0..GBA_NO_BIOS_IRQ_HANDLER_WINDOW_WORD_COUNT {
        let window_word_address = GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + window_word_index * 4;
        if machine
            .memory_map
            .load(window_word_address, Arm7tdmiMemoryAccessWidth::Word)?
            != expected_word
        {
            return Ok(false);
        }
    }

    Ok(true)
}

fn synthetic_no_bios_irq_callback_thunk_opcode_bits(
    instruction_address: u32,
    callback_pointer: u32,
) -> Option<u32> {
    if callback_pointer == 0 {
        return None;
    }

    match instruction_address.wrapping_sub(GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS) {
        0 => Some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_PUSH_LINK_REGISTER_OPCODE),
        4 => Some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_LINK_REGISTER_CALLBACK_RETURN_OPCODE),
        8 => Some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_LOAD_CALLBACK_POINTER_OPCODE),
        12 => Some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_BRANCH_TO_CALLBACK_OPCODE),
        16 => Some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_POP_LINK_REGISTER_OPCODE),
        20 => Some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_RETURN_OPCODE),
        GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_CALLBACK_LITERAL_OFFSET => Some(callback_pointer),
        _ => None,
    }
}
