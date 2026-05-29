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
    ArmDataProcessingImmediateEffect, ArmDataProcessingRegisterEffect, ArmMultiplyEffect, ArmProgramStatusTransferEffect, ArmShiftAmount,
    ArmShiftedRegisterOperandSpec, ThumbAddressOperationEffect, ThumbDataProcessingEffect, ThumbHighRegisterEffectOperation, ThumbRegisterOperationEffect,
};
use emulation_common_effect_graph_representations::{
    EffectGraphBulkMemoryPlan, EffectGraphBulkMemoryPlanKind, EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract,
};
use emulation_gba_cartridge::GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT;
use emulation_gba_memory::GbaMemoryMap;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::{
    GbaMachineArm7tdmiActiveBlockCursor, GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiActiveBlockTailCursorAdvance,
    GbaMachineArm7tdmiActiveBlockTailCursorContinuation, GbaMachineArm7tdmiActiveBlockTailRun, GbaMachineArm7tdmiActiveBlockTailRunOp,
    GbaMachineArm7tdmiConsumedActiveBlockTailCursor,
};
use super::arm7tdmi_block_execution_region::{Arm7tdmiBlockExecutionRegionProof, Arm7tdmiBlockLaneSelector, Arm7tdmiWorkRamCodeGenerationStamp};
use super::arm7tdmi_block_lookup_lane::Arm7tdmiBlockLookupLane;
use super::arm7tdmi_bulk_memory_plan::{
    GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiBulkMemoryPlanImportSummary, GbaMachineArm7tdmiBulkMemoryPlanTable,
};
use super::arm7tdmi_decode_cache::{
    CachedDecodedInstruction, DecodedArmBlockDataTransferOpcode, DecodedHandlerKind, DecodedInstructionFlags, DecodedMemoryKind,
    DecodedThumbBlockDataTransferOpcode, DecodedTimingKind, GbaMachineArm7tdmiDecodeCache,
};
#[cfg(test)]
use super::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedMemoryEntry;
use super::arm7tdmi_effect_block::{
    GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT, GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT,
    GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns, GbaMachineArm7tdmiExecutableEffectBlockRun, GbaMachineArm7tdmiExecutableEffectBlockTable,
    GbaMachineArm7tdmiExecutionBlock, GbaMachineArm7tdmiImportedStaticPreparedImage, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
    GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport, GbaMachineArm7tdmiPreparedControlEntryImport, GbaMachineArm7tdmiPreparedControlPayloadImport,
    GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload, GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
    GbaMachineArm7tdmiPreparedExecutionBlockSpanMember, GbaMachineArm7tdmiPreparedMemoryEntryKind, GbaMachineArm7tdmiPreparedPayloadImportBatchGroup,
    GbaMachineArm7tdmiPreparedPayloadImportBuilder, GbaMachineArm7tdmiPreparedPayloadImportShardLayout, GbaMachineArm7tdmiPreparedPayloadImportSummary,
    GbaMachineArm7tdmiPreparedPayloadImports, GbaMachineArm7tdmiPreparedRegisterEffectOp, GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    GbaMachineArm7tdmiPreparedRegisterEntryImport, GbaMachineArm7tdmiPreparedRegisterPayloadImport, GbaMachineArm7tdmiPreparedStaticRuntimeSuppression,
    GbaMachineArm7tdmiStaticPreparedImageIdentity, prepared_register_entry_page_slot,
};
use super::arm7tdmi_prepared_static_entry_contract::{GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticEntryContract};
use super::arm7tdmi_rom_block_warmup::GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT;
#[cfg(test)]
use super::arm7tdmi_rom_block_warmup::{GbaMachineArm7tdmiRomBlockWarmupCandidate, GbaMachineArm7tdmiRomBlockWarmupOutcome};
use super::arm7tdmi_timing::{GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiInstructionFetchTimingPlan};
use super::step::prepared_static_execution_block_span_payload_for_source;
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass, GbaMachineArm7tdmiPreparedRuntimeSuppressionReason, GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
};

const GBA_ARM7TDMI_INITIAL_ROM_BLOCK_RESERVE_BYTE_COUNT: u32 = 0x0001_0000;
const GBA_ARM7TDMI_NO_BLOCK_OP_OFFSET: u16 = u16::MAX;
const GBA_EWRAM_BYTE_COUNT: u32 = 0x0004_0000;
const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_IWRAM_BYTE_COUNT: u32 = 0x0000_8000;
const GBA_IWRAM_START_ADDRESS: u32 = 0x0300_0000;
const GBA_GAME_PAK_ROM0_START_ADDRESS: u32 = 0x0800_0000;
const GBA_GAME_PAK_ROM1_START_ADDRESS: u32 = 0x0A00_0000;
const GBA_GAME_PAK_ROM2_START_ADDRESS: u32 = 0x0C00_0000;
const GBA_BUS_ADDRESS_MASK: u32 = 0x0FFF_FFFF;
const GBA_ROM_LOCAL_BASE_ADDRESS: u32 = 0;
const GBA_ARM7TDMI_STATIC_PREPARED_PAYLOAD_ENTRY_IMPORT_TARGET_BATCH_COUNT: usize = 256;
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
#[cfg(test)]
const THUMB_HIGH_REGISTER_CLASS_MASK: u16 = 0xFC00;
#[cfg(test)]
const THUMB_HIGH_REGISTER_CLASS_BITS: u16 = 0x4400;
#[cfg(test)]
const THUMB_HIGH_REGISTER_OPERATION_MASK: u16 = 0x0300;
#[cfg(test)]
const THUMB_HIGH_REGISTER_BRANCH_EXCHANGE_BITS: u16 = 0x0300;
#[cfg(test)]
const THUMB_HIGH_REGISTER_DESTINATION_HIGH_BIT: u16 = 1 << 7;

#[derive(Clone, Copy, Debug)]
pub struct GbaMachineArm7tdmiStaticPreparedPayloadSource<'a> {
    visible_rom_bytes: Option<&'a [u8]>,
    bulk_memory_plans: &'a GbaMachineArm7tdmiBulkMemoryPlanTable,
}

#[derive(Clone, Copy, Debug)]
pub struct GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShard<'a> {
    layout: GbaMachineArm7tdmiPreparedPayloadImportShardLayout,
    register_entry_imports: &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
    block_memory_entry_imports: &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    control_entry_imports: &'a [GbaMachineArm7tdmiPreparedControlEntryImport],
}

impl<'a> GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShard<'a> {
    const fn new(
        layout: GbaMachineArm7tdmiPreparedPayloadImportShardLayout,
        register_entry_imports: &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        control_entry_imports: &'a [GbaMachineArm7tdmiPreparedControlEntryImport],
    ) -> Self {
        Self {
            layout,
            register_entry_imports,
            block_memory_entry_imports,
            control_entry_imports,
        }
    }

    pub(super) const fn layout(self) -> GbaMachineArm7tdmiPreparedPayloadImportShardLayout {
        self.layout
    }

    pub const fn register_entry_imports(self) -> &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport] {
        self.register_entry_imports
    }

    pub const fn block_memory_entry_imports(self) -> &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport] {
        self.block_memory_entry_imports
    }

    pub const fn control_entry_imports(self) -> &'a [GbaMachineArm7tdmiPreparedControlEntryImport] {
        self.control_entry_imports
    }
}

fn prepared_thumb_direct_memory_opcode_matches_layout(
    opcode_bits: u16,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
) -> bool {
    let Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
        base_register_index,
        data_register_index,
        immediate_offset,
        operation,
    }) = decode_arm7tdmi_thumb_load_store_opcode(opcode_bits)
    else {
        return false;
    };
    let access_byte_width = match operation {
        Arm7tdmiThumbLoadStoreOperation::LoadByte | Arm7tdmiThumbLoadStoreOperation::StoreByte => 1,
        Arm7tdmiThumbLoadStoreOperation::LoadHalfword | Arm7tdmiThumbLoadStoreOperation::StoreHalfword => 2,
        Arm7tdmiThumbLoadStoreOperation::LoadWord | Arm7tdmiThumbLoadStoreOperation::StoreWord => 4,
        Arm7tdmiThumbLoadStoreOperation::LoadSignedByte | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => return false,
    };
    if memory_effect_layout.access_byte_width() != access_byte_width || memory_effect_layout.data_register_index() != Some(data_register_index as u8) {
        return false;
    }
    if memory_effect_layout.is_read_effect() {
        matches!(
            operation,
            Arm7tdmiThumbLoadStoreOperation::LoadWord | Arm7tdmiThumbLoadStoreOperation::LoadByte | Arm7tdmiThumbLoadStoreOperation::LoadHalfword
        ) && memory_effect_layout.source_base_register_index() == Some(base_register_index as u8)
            && memory_effect_layout.source_start_offset() == immediate_offset
    } else {
        matches!(
            operation,
            Arm7tdmiThumbLoadStoreOperation::StoreWord | Arm7tdmiThumbLoadStoreOperation::StoreByte | Arm7tdmiThumbLoadStoreOperation::StoreHalfword
        ) && memory_effect_layout.destination_base_register_index() == Some(base_register_index as u8)
            && memory_effect_layout.destination_start_offset() == immediate_offset
    }
}

fn prepared_thumb_direct_memory_opcode_is_static_preparable(opcode_bits: u16) -> bool {
    let Some(opcode) = decode_arm7tdmi_thumb_load_store_opcode(opcode_bits) else {
        return false;
    };
    let operation = match opcode {
        Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset { operation, .. } | Arm7tdmiThumbLoadStoreOpcode::RegisterOffset { operation, .. } => operation,
        Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { .. } => return true,
    };
    matches!(
        operation,
        Arm7tdmiThumbLoadStoreOperation::LoadWord
            | Arm7tdmiThumbLoadStoreOperation::LoadByte
            | Arm7tdmiThumbLoadStoreOperation::LoadHalfword
            | Arm7tdmiThumbLoadStoreOperation::LoadSignedByte
            | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword
            | Arm7tdmiThumbLoadStoreOperation::StoreWord
            | Arm7tdmiThumbLoadStoreOperation::StoreByte
            | Arm7tdmiThumbLoadStoreOperation::StoreHalfword
    )
}

fn prepared_thumb_direct_memory_opcode_requires_opcode_direct_execution(opcode_bits: u16) -> bool {
    match decode_arm7tdmi_thumb_load_store_opcode(opcode_bits) {
        Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { .. }) | Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset { .. }) => true,
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset { operation, .. }) => matches!(
            operation,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedByte | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword
        ),
        None => false,
    }
}

fn prepared_arm_direct_memory_opcode_matches_layout(
    opcode_bits: u32,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
) -> bool {
    let Some((base_register_index, data_register_index, access_width, immediate_offset, is_read_effect)) = prepared_arm_direct_memory_opcode_shape(opcode_bits)
    else {
        return false;
    };
    if u32::from(memory_effect_layout.access_byte_width()) != access_width.byte_count()
        || memory_effect_layout.data_register_index() != Some(data_register_index as u8)
    {
        return false;
    }
    if memory_effect_layout.is_read_effect() {
        is_read_effect
            && memory_effect_layout.source_base_register_index() == Some(base_register_index as u8)
            && memory_effect_layout.source_start_offset() == immediate_offset
    } else {
        !is_read_effect
            && memory_effect_layout.destination_base_register_index() == Some(base_register_index as u8)
            && memory_effect_layout.destination_start_offset() == immediate_offset
    }
}

fn prepared_arm_direct_memory_opcode_is_static_preparable(opcode_bits: u32) -> bool {
    prepared_arm_direct_memory_opcode_shape(opcode_bits).is_some() || prepared_arm_direct_memory_opcode_requires_opcode_direct_execution(opcode_bits)
}

fn prepared_arm_direct_memory_opcode_requires_opcode_direct_execution(opcode_bits: u32) -> bool {
    if prepared_arm_register_offset_direct_memory_opcode_is_static_preparable(opcode_bits) {
        return true;
    }
    if let Some(opcode) = decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits) {
        return match opcode {
            Arm7tdmiArmSingleDataTransferOpcode::Load {
                base_register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                destination_register_index,
                pre_index: true,
                writeback: false,
                offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(_),
                ..
            } => destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX,
            Arm7tdmiArmSingleDataTransferOpcode::Load {
                base_register_index,
                destination_register_index,
                pre_index: _,
                writeback: true,
                offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(_),
                ..
            } => {
                base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    && base_register_index != destination_register_index
            }
            Arm7tdmiArmSingleDataTransferOpcode::Load {
                base_register_index,
                destination_register_index,
                add_offset: false,
                pre_index: true,
                writeback: false,
                offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(_),
                ..
            } => base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX,
            Arm7tdmiArmSingleDataTransferOpcode::Store {
                base_register_index,
                source_register_index,
                pre_index: true,
                writeback: false,
                offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(_),
                ..
            } if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX && source_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX => true,
            Arm7tdmiArmSingleDataTransferOpcode::Store {
                base_register_index,
                writeback: true,
                offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(_),
                ..
            } => base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX,
            Arm7tdmiArmSingleDataTransferOpcode::Store {
                base_register_index,
                add_offset: false,
                pre_index: true,
                writeback: false,
                offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(_),
                ..
            } => base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX,
            _ => false,
        };
    }
    matches!(
        decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits),
        Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
            base_register_index,
            destination_register_index,
            add_offset: false,
            pre_index: true,
            writeback: false,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
        }) | Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            source_register_index: destination_register_index,
            add_offset: false,
            pre_index: true,
            writeback: false,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
        }) if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
    ) || matches!(
        decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits),
        Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
            base_register_index,
            destination_register_index,
            writeback: true,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
            ..
        }) | Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
            base_register_index,
            destination_register_index,
            writeback: true,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
            ..
        }) | Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
            base_register_index,
            destination_register_index,
            writeback: true,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
            ..
        }) if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && base_register_index != destination_register_index
    ) || matches!(
        decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits),
        Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            source_register_index,
            pre_index: true,
            writeback: false,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
            ..
        }) if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && source_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
    ) || matches!(
        decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits),
        Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            writeback: true,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
            ..
        }) if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
    ) || matches!(
        decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits),
        Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
            base_register_index,
            destination_register_index,
            add_offset: _,
            pre_index: true,
            writeback: false,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
        }) | Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
            base_register_index,
            destination_register_index,
            add_offset: _,
            pre_index: true,
            writeback: false,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_),
        }) if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
            && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
    )
}

fn prepared_arm_direct_memory_opcode_shape(opcode_bits: u32) -> Option<(usize, usize, Arm7tdmiMemoryAccessWidth, u32, bool)> {
    if opcode_bits >> 28 != 0xE {
        return None;
    }
    if let Some(shape) = prepared_arm_single_direct_memory_opcode_shape(opcode_bits) {
        return Some(shape);
    }
    match decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits)? {
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
            base_register_index,
            destination_register_index,
            add_offset: true,
            pre_index: true,
            writeback: false,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset),
        } if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX => Some((
            base_register_index,
            destination_register_index,
            Arm7tdmiMemoryAccessWidth::Halfword,
            immediate_offset,
            true,
        )),
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            source_register_index,
            add_offset: true,
            pre_index: true,
            writeback: false,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset),
        } if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX && source_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX => Some((
            base_register_index,
            source_register_index,
            Arm7tdmiMemoryAccessWidth::Halfword,
            immediate_offset,
            false,
        )),
        _ => None,
    }
}

fn prepared_arm_single_direct_memory_opcode_shape(opcode_bits: u32) -> Option<(usize, usize, Arm7tdmiMemoryAccessWidth, u32, bool)> {
    match decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits)? {
        Arm7tdmiArmSingleDataTransferOpcode::Load {
            base_register_index,
            destination_register_index,
            access_width,
            add_offset: true,
            pre_index: true,
            writeback: false,
            offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset),
        } if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX => {
            Some((base_register_index, destination_register_index, access_width, immediate_offset, true))
        }
        Arm7tdmiArmSingleDataTransferOpcode::Store {
            base_register_index,
            access_width,
            add_offset: true,
            pre_index: true,
            writeback: false,
            offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset),
            source_register_index,
        } if base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX && source_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX => {
            Some((base_register_index, source_register_index, access_width, immediate_offset, false))
        }
        _ => None,
    }
}

fn prepared_arm_register_offset_direct_memory_opcode_is_static_preparable(opcode_bits: u32) -> bool {
    if opcode_bits >> 28 != 0xE {
        return false;
    }
    if let Some(opcode) = decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits) {
        return match opcode {
            Arm7tdmiArmSingleDataTransferOpcode::Load {
                base_register_index,
                destination_register_index,
                add_offset: _,
                pre_index,
                writeback,
                offset: Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec),
                ..
            } => {
                (pre_index || writeback)
                    && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    && !(writeback && base_register_index == destination_register_index)
                    && arm_register_offset_operand_is_static_preparable(offset_operand_spec)
            }
            Arm7tdmiArmSingleDataTransferOpcode::Store {
                base_register_index,
                add_offset: _,
                pre_index,
                writeback,
                offset: Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec),
                ..
            } => {
                (pre_index || writeback)
                    && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
                    && arm_register_offset_operand_is_static_preparable(offset_operand_spec)
            }
            _ => false,
        };
    }
    match decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits) {
        Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
            base_register_index,
            destination_register_index,
            add_offset: _,
            pre_index,
            writeback,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index),
        })
        | Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
            base_register_index,
            destination_register_index,
            add_offset: _,
            pre_index,
            writeback,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index),
        })
        | Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
            base_register_index,
            destination_register_index,
            add_offset: _,
            pre_index,
            writeback,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index),
            ..
        }) => {
            (pre_index || writeback)
                && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
                && destination_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
                && !(writeback && base_register_index == destination_register_index)
                && offset_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
        }
        Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            add_offset: _,
            pre_index,
            writeback,
            offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index),
            ..
        }) => {
            (pre_index || writeback) && base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX && offset_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
        }
        _ => false,
    }
}

const fn arm_register_offset_operand_is_static_preparable(offset_operand_spec: ArmShiftedRegisterOperandSpec) -> bool {
    offset_operand_spec.source_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX
        && !matches!(offset_operand_spec.shift_amount, ArmShiftAmount::Register(ARM_PROGRAM_COUNTER_REGISTER_INDEX))
}

const fn direct_memory_effect_layout_is_static_preparable(memory_effect_layout: EffectGraphMemoryEffectLayout) -> bool {
    memory_effect_layout.is_known()
        && !memory_effect_layout.is_block_effect()
        && memory_effect_layout.transfer_count() == 1
        && memory_effect_layout.data_register_index().is_some()
        && memory_effect_layout.is_read_effect() != memory_effect_layout.is_write_effect()
        && (memory_effect_layout.source_base_register_index().is_some() || memory_effect_layout.destination_base_register_index().is_some())
}

fn prepared_thumb_register_operation_effect_is_static_register_only(effect: ThumbRegisterOperationEffect) -> bool {
    !matches!(
        effect,
        ThumbRegisterOperationEffect::BranchExchange { .. }
            | ThumbRegisterOperationEffect::HighRegister {
                destination_register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                operation: ThumbHighRegisterEffectOperation::Add | ThumbHighRegisterEffectOperation::Move,
                ..
            }
    )
}

fn prepared_thumb_register_effect_op_from_opcode_bits(opcode_bits: u16) -> Option<GbaMachineArm7tdmiPreparedRegisterEffectOp> {
    if let Some(effect) = ThumbAddressOperationEffect::from_opcode_bits(opcode_bits) {
        return Some(GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(effect));
    }
    if let Some(effect) = ThumbDataProcessingEffect::from_opcode_bits(opcode_bits) {
        return Some(GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbDataProcessing(effect));
    }
    let effect = ThumbRegisterOperationEffect::from_opcode_bits(opcode_bits)?;
    prepared_thumb_register_operation_effect_is_static_register_only(effect)
        .then_some(GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbRegisterOperation(effect))
}

fn prepared_arm_register_effect_op_from_opcode_bits(opcode_bits: u32) -> Option<GbaMachineArm7tdmiPreparedRegisterEffectOp> {
    if opcode_bits >> 28 != 0xE || ((opcode_bits >> 12) & 0xF) == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u32 {
        return None;
    }
    if let Some(effect) = ArmDataProcessingImmediateEffect::from_opcode_bits(opcode_bits) {
        return Some(GbaMachineArm7tdmiPreparedRegisterEffectOp::ArmDataProcessingImmediate(effect));
    }
    if opcode_bits & ARM_SHIFT_BY_REGISTER_BIT == 0
        && let Some(effect) = ArmDataProcessingRegisterEffect::from_opcode_bits(opcode_bits)
    {
        return Some(GbaMachineArm7tdmiPreparedRegisterEffectOp::ArmDataProcessingRegister(effect));
    }
    None
}

#[cfg(test)]
fn static_prepared_arm_register_terminal_branch_exit_contract(
    terminal_instruction_address: u32,
    opcode_bits: u32,
) -> Option<EffectGraphPreparedExitContract> {
    if opcode_bits & 0x0E00_0000 != 0x0A00_0000 || opcode_bits & (1 << 24) != 0 {
        return None;
    }
    let target_instruction_address = arm_branch_target_instruction_address(terminal_instruction_address, opcode_bits);
    let taken_program_counter = target_instruction_address.checked_add(ArmExecutionMode::Arm.instruction_width_bytes().checked_mul(2)?)?;
    let condition = opcode_bits >> 28;
    if condition == 0xE {
        return Some(EffectGraphPreparedExitContract::unconditional_branch(
            u64::from(terminal_instruction_address),
            opcode_bits,
            u64::from(taken_program_counter),
        ));
    }
    if condition == 0xF {
        return None;
    }
    Some(EffectGraphPreparedExitContract::conditional_branch(
        u64::from(terminal_instruction_address),
        opcode_bits,
        u64::from(terminal_instruction_address.checked_add(ArmExecutionMode::Arm.instruction_width_bytes().checked_mul(3)?)?),
        u64::from(taken_program_counter),
    ))
}

#[cfg(test)]
fn static_prepared_thumb_register_terminal_branch_exit_contract(
    terminal_instruction_address: u32,
    opcode_bits: u16,
) -> Option<EffectGraphPreparedExitContract> {
    if thumb_branch_exchange_opcode_can_import_as_indirect_exit(opcode_bits) {
        return Some(EffectGraphPreparedExitContract::indirect_branch(
            u64::from(terminal_instruction_address),
            u32::from(opcode_bits),
        ));
    }
    if opcode_bits & 0xF000 == 0xD000 && opcode_bits & 0x0F00 != 0x0F00 {
        let target_instruction_address = thumb_conditional_branch_target_instruction_address(terminal_instruction_address, opcode_bits);
        return Some(EffectGraphPreparedExitContract::conditional_branch(
            u64::from(terminal_instruction_address),
            u32::from(opcode_bits),
            u64::from(
                terminal_instruction_address.checked_add(
                    ArmExecutionMode::Thumb
                        .instruction_width_bytes()
                        .checked_mul(3)?,
                )?,
            ),
            u64::from(
                target_instruction_address.checked_add(
                    ArmExecutionMode::Thumb
                        .instruction_width_bytes()
                        .checked_mul(2)?,
                )?,
            ),
        ));
    }
    if opcode_bits & 0xF800 == 0xE000 {
        let target_instruction_address = thumb_unconditional_branch_target_instruction_address(terminal_instruction_address, opcode_bits);
        return Some(EffectGraphPreparedExitContract::unconditional_branch(
            u64::from(terminal_instruction_address),
            u32::from(opcode_bits),
            u64::from(
                target_instruction_address.checked_add(
                    ArmExecutionMode::Thumb
                        .instruction_width_bytes()
                        .checked_mul(2)?,
                )?,
            ),
        ));
    }
    None
}

#[cfg(test)]
const fn thumb_branch_exchange_opcode_can_import_as_indirect_exit(opcode_bits: u16) -> bool {
    opcode_bits & THUMB_HIGH_REGISTER_CLASS_MASK == THUMB_HIGH_REGISTER_CLASS_BITS
        && opcode_bits & THUMB_HIGH_REGISTER_OPERATION_MASK == THUMB_HIGH_REGISTER_BRANCH_EXCHANGE_BITS
        && opcode_bits & THUMB_HIGH_REGISTER_DESTINATION_HIGH_BIT == 0
}

#[cfg(test)]
fn arm_branch_target_instruction_address(
    instruction_address: u32,
    opcode_bits: u32,
) -> u32 {
    let signed_offset = ((opcode_bits & 0x00FF_FFFF) as i32) << 8 >> 6;
    instruction_address
        .wrapping_add(8)
        .wrapping_add(signed_offset as u32)
}

#[cfg(test)]
fn thumb_conditional_branch_target_instruction_address(
    instruction_address: u32,
    opcode_bits: u16,
) -> u32 {
    let signed_offset = ((opcode_bits & 0x00FF) as i8 as i16 as i32) << 1;
    instruction_address
        .wrapping_add(4)
        .wrapping_add(signed_offset as u32)
}

#[cfg(test)]
fn thumb_unconditional_branch_target_instruction_address(
    instruction_address: u32,
    opcode_bits: u16,
) -> u32 {
    let signed_offset = ((opcode_bits & 0x07FF) as i16) << 5 >> 4;
    instruction_address
        .wrapping_add(4)
        .wrapping_add(signed_offset as u32)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Arm7tdmiBlockExitKind {
    #[default]
    ConservativeBoundary,
    DecodeCacheMiss,
    MaxOpCount,
    PageBoundary,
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

#[derive(Clone, Copy, Debug)]
struct Arm7tdmiSharedRomBlockPreparedOp {
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    register_only_internal_wait_kind: GbaMachineArm7tdmiRegisterOnlyInternalWaitKind,
    arm_register_only_effect: Option<GbaMachineArm7tdmiArmRegisterOnlyEffect>,
    thumb_register_only_effect: Option<GbaMachineArm7tdmiThumbRegisterOnlyEffect>,
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    runtime_safe_active_tail_op_count: u16,
    register_only_run_op_count: u16,
    direct_safe_memory_plan_run_op_count: u16,
}

impl Arm7tdmiSharedRomBlockPreparedOp {
    fn from_block_op(
        block_op: DecodedBlockOp,
        execution_mode: ArmExecutionMode,
    ) -> Self {
        Self {
            instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan::new(
                GbaMachineArm7tdmiAccessRegion::from_address(block_op.instruction_address),
                execution_mode,
            ),
            register_only_internal_wait_kind: GbaMachineArm7tdmiRegisterOnlyInternalWaitKind::from_block_op(block_op),
            arm_register_only_effect: GbaMachineArm7tdmiArmRegisterOnlyEffect::from_block_op(block_op),
            thumb_register_only_effect: GbaMachineArm7tdmiThumbRegisterOnlyEffect::from_block_op(block_op),
            memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind::from_block_op(block_op),
            runtime_safe_active_tail_op_count: 0,
            register_only_run_op_count: 0,
            direct_safe_memory_plan_run_op_count: 0,
        }
    }
}

#[derive(Debug)]
struct Arm7tdmiSharedRomBlockPreparedMetadata {
    ops: Box<[Arm7tdmiSharedRomBlockPreparedOp]>,
}

impl Arm7tdmiSharedRomBlockPreparedMetadata {
    fn from_ops(
        block_ops: &[DecodedBlockOp],
        execution_mode: ArmExecutionMode,
        _prefix_metadata: DecodedBlockPrefixMetadata,
    ) -> Self {
        let mut prepared_ops = Vec::with_capacity(block_ops.len());
        for block_op in block_ops.iter().copied() {
            prepared_ops.push(Arm7tdmiSharedRomBlockPreparedOp::from_block_op(block_op, execution_mode));
        }

        let mut next_runtime_safe_break_op_offset = block_ops.len();
        let mut next_register_only_break_op_offset = block_ops.len();
        let mut next_register_only_handler_kind = None;
        let mut next_direct_safe_memory_plan_break_op_offset = block_ops.len();
        for block_op_offset in (0..block_ops.len()).rev() {
            let block_op = block_ops[block_op_offset];
            let prepared_op = &mut prepared_ops[block_op_offset];
            if block_op_can_continue_runtime_safe_active_tail(block_op) {
                let contiguous_run_op_count = next_runtime_safe_break_op_offset.saturating_sub(block_op_offset);
                prepared_op.runtime_safe_active_tail_op_count = u16::try_from(contiguous_run_op_count).unwrap_or(u16::MAX);
            } else {
                next_runtime_safe_break_op_offset = block_op_offset;
            }

            if block_op_is_register_only_run_candidate_for_execution_mode(block_op, execution_mode) {
                if next_register_only_handler_kind != Some(block_op.handler_kind) {
                    next_register_only_break_op_offset = block_op_offset.saturating_add(1);
                    next_register_only_handler_kind = Some(block_op.handler_kind);
                }

                prepared_op.register_only_run_op_count = u16::try_from(next_register_only_break_op_offset.saturating_sub(block_op_offset)).unwrap_or(u16::MAX);
            } else {
                next_register_only_break_op_offset = block_op_offset;
                next_register_only_handler_kind = None;
            }

            if !prepared_op
                .memory_plan_kind
                .is_runtime_safe_active_tail_direct_safe_run_candidate()
            {
                next_direct_safe_memory_plan_break_op_offset = block_op_offset;
                continue;
            }

            let contiguous_run_op_count = next_direct_safe_memory_plan_break_op_offset.saturating_sub(block_op_offset);
            prepared_op.direct_safe_memory_plan_run_op_count = u16::try_from(contiguous_run_op_count).unwrap_or(u16::MAX);
        }

        Self {
            ops: prepared_ops.into_boxed_slice(),
        }
    }
}

#[derive(Clone, Debug)]
struct Arm7tdmiSharedRomBlockPreproofMetadata {
    runtime_safe_run_op_counts: Arc<[u16]>,
}

impl Arm7tdmiSharedRomBlockPreproofMetadata {
    fn empty(op_count: usize) -> Self {
        Self {
            runtime_safe_run_op_counts: Arc::from(vec![0; op_count].into_boxed_slice()),
        }
    }
}

#[derive(Clone, Debug)]
struct Arm7tdmiSharedRomBlockMetadata {
    start_address: u32,
    execution_mode: ArmExecutionMode,
    exit_kind: Arm7tdmiBlockExitKind,
    prefix_metadata: DecodedBlockPrefixMetadata,
    ops: Arc<[DecodedBlockOp]>,
    prepared_metadata: Arc<Arm7tdmiSharedRomBlockPreparedMetadata>,
    preproof_metadata: Arm7tdmiSharedRomBlockPreproofMetadata,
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
        let preproof_metadata = Arm7tdmiSharedRomBlockPreproofMetadata::empty(ops.len());
        Ok(Self {
            start_address,
            execution_mode,
            exit_kind,
            prefix_metadata,
            ops: Arc::from(ops.into_boxed_slice()),
            prepared_metadata: Arc::new(prepared_metadata),
            preproof_metadata,
        })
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

    pub(super) const fn direct_safe_single_memory_execution_mode(self) -> Option<ArmExecutionMode> {
        match self {
            Self::ArmSingleLoadImmediate
            | Self::ArmSingleLoadRegisterOffset
            | Self::ArmSingleStoreImmediate
            | Self::ArmSingleStoreRegisterOffset
            | Self::ArmHalfwordSignedLoadImmediate
            | Self::ArmHalfwordSignedLoadRegisterOffset
            | Self::ArmHalfwordStoreImmediate
            | Self::ArmHalfwordStoreRegisterOffset => Some(ArmExecutionMode::Arm),
            Self::ThumbLiteralLoad
            | Self::ThumbLoadImmediateOffset
            | Self::ThumbLoadRegisterOffset
            | Self::ThumbStoreImmediateOffset
            | Self::ThumbStoreRegisterOffset => Some(ArmExecutionMode::Thumb),
            Self::None | Self::ArmBlockDataTransfer | Self::ThumbBlockDataTransfer => None,
        }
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
    preproved_runtime_safe_run_op_counts: Vec<u16>,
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
        reserve_vec_min_capacity(&mut self.preproved_runtime_safe_run_op_counts, min_capacity);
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
        preproved_runtime_safe_run_op_count: u16,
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
        self.preproved_runtime_safe_run_op_counts
            .push(preproved_runtime_safe_run_op_count);
    }

    fn extend_from_slice(
        &mut self,
        block_ops: &[DecodedBlockOp],
        execution_mode: ArmExecutionMode,
        _prefix_metadata: DecodedBlockPrefixMetadata,
    ) {
        let block_start_index = self.len();
        let next_len = block_start_index.saturating_add(block_ops.len());
        self.reserve_min_capacity(next_len);

        for &block_op in block_ops {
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
                0,
                0,
                0,
                0,
            );
        }

        let mut next_runtime_safe_break_op_offset = block_ops.len();
        let mut next_register_only_break_op_offset = block_ops.len();
        let mut next_register_only_handler_kind = None;
        let mut next_direct_safe_memory_plan_break_op_offset = block_ops.len();
        for block_op_offset in (0..block_ops.len()).rev() {
            let block_op = block_ops[block_op_offset];
            let slab_index = block_start_index.saturating_add(block_op_offset);
            if block_op_can_continue_runtime_safe_active_tail(block_op) {
                let contiguous_run_op_count = next_runtime_safe_break_op_offset.saturating_sub(block_op_offset);
                self.runtime_safe_active_tail_op_counts[slab_index] = u16::try_from(contiguous_run_op_count).unwrap_or(u16::MAX);
            } else {
                next_runtime_safe_break_op_offset = block_op_offset;
            }

            if block_op_is_register_only_run_candidate_for_execution_mode(block_op, execution_mode) {
                if next_register_only_handler_kind != Some(block_op.handler_kind) {
                    next_register_only_break_op_offset = block_op_offset.saturating_add(1);
                    next_register_only_handler_kind = Some(block_op.handler_kind);
                }

                self.register_only_run_op_counts[slab_index] =
                    u16::try_from(next_register_only_break_op_offset.saturating_sub(block_op_offset)).unwrap_or(u16::MAX);
            } else {
                next_register_only_break_op_offset = block_op_offset;
                next_register_only_handler_kind = None;
            }

            let memory_plan_kind = self.memory_plan_kinds[slab_index];
            if !memory_plan_kind.is_runtime_safe_active_tail_direct_safe_run_candidate() {
                next_direct_safe_memory_plan_break_op_offset = block_op_offset;
                continue;
            }

            let contiguous_run_op_count = next_direct_safe_memory_plan_break_op_offset.saturating_sub(block_op_offset);
            self.direct_safe_memory_plan_run_op_counts[slab_index] = u16::try_from(contiguous_run_op_count).unwrap_or(u16::MAX);
        }
    }

    fn extend_from_prepared_slice(
        &mut self,
        block_ops: &[DecodedBlockOp],
        prepared_metadata: &Arm7tdmiSharedRomBlockPreparedMetadata,
        preproof_metadata: &Arm7tdmiSharedRomBlockPreproofMetadata,
    ) {
        let next_len = self.len().saturating_add(block_ops.len());
        self.reserve_min_capacity(next_len);
        for (block_op_offset, &block_op) in block_ops.iter().enumerate() {
            let prepared_op = prepared_metadata.ops[block_op_offset];
            self.push(
                block_op,
                prepared_op.instruction_fetch_timing_plan,
                prepared_op.register_only_internal_wait_kind,
                prepared_op.arm_register_only_effect,
                prepared_op.thumb_register_only_effect,
                prepared_op.memory_plan_kind,
                prepared_op.runtime_safe_active_tail_op_count,
                prepared_op.register_only_run_op_count,
                prepared_op.direct_safe_memory_plan_run_op_count,
                preproof_metadata.runtime_safe_run_op_counts[block_op_offset],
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

    #[cfg(test)]
    fn direct_safe_memory_plan_run_op_count(
        &self,
        block_op_index: usize,
    ) -> Option<u16> {
        self.direct_safe_memory_plan_run_op_counts
            .get(block_op_index)
            .copied()
    }

    #[cfg(test)]
    fn runtime_safe_active_tail_op_count(
        &self,
        block_op_index: usize,
    ) -> Option<u16> {
        self.runtime_safe_active_tail_op_counts
            .get(block_op_index)
            .copied()
    }

    #[cfg(test)]
    fn mark_preproved_runtime_safe_run_op_count(
        &mut self,
        block_op_index: usize,
        runtime_safe_op_count: u16,
    ) -> Option<u16> {
        let preproved_runtime_safe_run_op_count = self
            .preproved_runtime_safe_run_op_counts
            .get_mut(block_op_index)?;
        *preproved_runtime_safe_run_op_count = (*preproved_runtime_safe_run_op_count).max(runtime_safe_op_count);
        Some(*preproved_runtime_safe_run_op_count)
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
            preproved_runtime_safe_run_op_count: *self.preproved_runtime_safe_run_op_counts.get(block_op_index)?,
        })
    }

    #[cfg(test)]
    fn capacity(&self) -> usize {
        self.instruction_addresses.capacity()
    }
}

#[derive(Debug)]
pub(super) struct GbaMachineArm7tdmiBlockStore {
    cached_block_count: usize,
    headers: Arena<DecodedBlockHeader>,
    ops: DecodedBlockOpSlab,
    builder_ops: ScratchVec<DecodedBlockOp>,
    shared_rom: Option<Arc<GbaMachineArm7tdmiSharedRomBlockCache>>,
    executable_effect_blocks: GbaMachineArm7tdmiExecutableEffectBlockTable,
    bulk_memory_plans: GbaMachineArm7tdmiBulkMemoryPlanTable,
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
            executable_effect_blocks: GbaMachineArm7tdmiExecutableEffectBlockTable::default(),
            bulk_memory_plans: GbaMachineArm7tdmiBulkMemoryPlanTable::default(),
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

    fn cached_block_slot_handle(
        &self,
        lane_selector: Arm7tdmiBlockLaneSelector,
        local_address: u32,
    ) -> Result<Option<ArenaHandle>, DolrusError> {
        self.lane(lane_selector).cached_block_slot_handle(local_address)
    }

    fn cache_block_handle(
        &mut self,
        lane_selector: Arm7tdmiBlockLaneSelector,
        local_address: u32,
        cached_handle: ArenaHandle,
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
            self.cache_block_handle(lane_selector, local_address, block_handle)?;
        }

        Ok(())
    }

    #[cfg(test)]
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

    #[cfg(test)]
    fn cached_block_direct_safe_memory_plan_run_op_count(
        &self,
        block_handle: ArenaHandle,
        instruction_address: u32,
    ) -> Option<u16> {
        let (_, block_op_index, _) = self.block_op_index_for_instruction_address(block_handle, instruction_address)?;
        self.ops.direct_safe_memory_plan_run_op_count(block_op_index)
    }

    #[cfg(test)]
    fn mark_cached_block_preproved_runtime_safe_run_op_counts(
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
        let preproved_effect_op_count = usize::from(max_effect_op_count).min(usize::from(remaining_block_op_count));
        let end_op_index = first_effect_op_index.checked_add(preproved_effect_op_count)?;
        for block_op_index in first_effect_op_index..end_op_index {
            let runtime_safe_op_count = self.ops.runtime_safe_active_tail_op_count(block_op_index)?;
            if runtime_safe_op_count == 0 {
                continue;
            }
            let remaining_preproved_effect_op_count = u16::try_from(end_op_index.checked_sub(block_op_index)?).ok()?;
            let preproved_runtime_safe_run_op_count = runtime_safe_op_count.min(remaining_preproved_effect_op_count);
            self.ops
                .mark_preproved_runtime_safe_run_op_count(block_op_index, preproved_runtime_safe_run_op_count)?;
            let register_tape_run_op_count = preproved_runtime_safe_run_op_count.min(*self.ops.register_only_run_op_counts.get(block_op_index)?);
            if register_tape_run_op_count != 0 {
                let instruction_address = self.ops.instruction_address(block_op_index)?;
                self.record_executable_effect_block_run(
                    instruction_address,
                    header.execution_mode,
                    GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(register_tape_run_op_count),
                );
            }
        }

        Some(())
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
        self.executable_effect_blocks.clear();
        self.bulk_memory_plans.clear();
        self.shared_rom = None;
    }

    fn reset_rom_lanes_preserving_static_imports(&mut self) {
        self.thumb_rom.reset();
        self.arm_rom.reset();
    }

    fn set_shared_rom_block_cache(
        &mut self,
        shared_rom: Arc<GbaMachineArm7tdmiSharedRomBlockCache>,
    ) {
        self.thumb_rom.reset();
        self.arm_rom.reset();
        self.executable_effect_blocks.clear();
        self.bulk_memory_plans.clear();
        self.shared_rom = Some(shared_rom);
    }

    pub(super) fn invalidate_work_ram_write(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) {
        self.invalidate_work_ram_write_range(address, access_width.byte_count());
    }

    pub(super) fn invalidate_work_ram_write_range(
        &mut self,
        address: u32,
        byte_count: u32,
    ) {
        if let Some(ewram_local_address) = ewram_local_address(address) {
            invalidate_work_ram_lane_range(
                &mut self.thumb_ewram,
                &mut self.arm_ewram,
                ewram_local_address,
                byte_count,
                GBA_EWRAM_BYTE_COUNT,
            );
            return;
        }

        if let Some(iwram_local_address) = iwram_local_address(address) {
            invalidate_work_ram_lane_range(
                &mut self.thumb_iwram,
                &mut self.arm_iwram,
                iwram_local_address,
                byte_count,
                GBA_IWRAM_BYTE_COUNT,
            );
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

    pub(super) fn invalidate_work_ram_write_range_and_preserve_current_active_cursor(
        &mut self,
        active_block_cursor: &mut GbaMachineArm7tdmiActiveBlockCursor,
        address: u32,
        byte_count: u32,
    ) {
        self.invalidate_work_ram_write_range(address, byte_count);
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
            .extend_from_prepared_slice(&metadata.ops, &metadata.prepared_metadata, &metadata.preproof_metadata);
        if !self.executable_effect_blocks.has_shared_static_prepared_image() {
            self.executable_effect_blocks
                .reserve_static_run_capacity(metadata.ops.len());
            for (block_op_offset, (block_op, prepared_op)) in metadata
                .ops
                .iter()
                .zip(metadata.prepared_metadata.ops.iter())
                .enumerate()
            {
                self.record_executable_effect_block_run(
                    block_op.instruction_address,
                    metadata.execution_mode,
                    GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(
                        metadata.preproof_metadata.runtime_safe_run_op_counts[block_op_offset].min(prepared_op.register_only_run_op_count),
                    ),
                );
            }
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

    fn record_executable_effect_block_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        run: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
    ) {
        if self.executable_effect_blocks.has_shared_static_prepared_image() {
            return;
        }
        if let Some(run) = run {
            self.executable_effect_blocks
                .record_local_static_run(instruction_address, execution_mode, run);
        }
    }

    #[cfg(test)]
    pub(super) fn record_unprepared_static_arm7tdmi_effect_block_run_for_test(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        run: GbaMachineArm7tdmiExecutableEffectBlockRun,
    ) {
        self.executable_effect_blocks
            .record_static_run(instruction_address, execution_mode, run);
    }

    fn reserve_static_bulk_memory_plan_capacity(
        &mut self,
        additional_plan_count: usize,
    ) {
        self.bulk_memory_plans
            .reserve_static_plan_capacity(additional_plan_count);
    }

    fn reserve_static_bulk_memory_plan_import_summary_capacity(
        &mut self,
        summary: &GbaMachineArm7tdmiBulkMemoryPlanImportSummary,
    ) {
        self.bulk_memory_plans
            .reserve_static_plan_import_summary_capacity(summary);
    }

    fn shrink_static_bulk_memory_plan_storage_to_fit(&mut self) {
        self.bulk_memory_plans.shrink_to_fit();
    }

    fn record_static_bulk_memory_plan(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        plan: EffectGraphBulkMemoryPlan,
    ) {
        self.bulk_memory_plans
            .record_static_plan(instruction_address, execution_mode, plan);
    }

    fn static_bulk_memory_plan(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> EffectGraphBulkMemoryPlan {
        self.bulk_memory_plans
            .static_plan(instruction_address, execution_mode)
    }

    fn static_bulk_memory_plan_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> ArenaHandle {
        self.bulk_memory_plans
            .static_plan_handle(instruction_address, execution_mode)
    }

    fn static_bulk_memory_plan_for_handle(
        &self,
        plan_handle: ArenaHandle,
    ) -> EffectGraphBulkMemoryPlan {
        self.bulk_memory_plans.static_plan_for_handle(plan_handle)
    }

    #[cfg(test)]
    fn clear_static_bulk_memory_plan_lookup_for_test(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) {
        self.bulk_memory_plans
            .clear_static_plan_lookup_for_test(execution_mode);
    }

    #[cfg(test)]
    fn executable_effect_block_runs(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiExecutionBlock {
        self.execution_block(self.executable_effect_block_handle(instruction_address, execution_mode))
    }

    fn executable_effect_block_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> ArenaHandle {
        self.executable_effect_blocks
            .static_run_handle(instruction_address, execution_mode)
    }

    fn execution_block(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiExecutionBlock {
        self.executable_effect_blocks
            .execution_block(execution_block_handle)
    }

    #[cfg(test)]
    fn prepared_register_entry_op_count(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u16 {
        self.executable_effect_blocks
            .prepared_register_entry_op_count(instruction_address, execution_mode)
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

    pub(super) fn consume_active_block_tail_cursor_with_next(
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
                        .is_some_and(|slab_next_tail_cursor| carried_next_tail_cursor.debug_execution_equivalent_to(&slab_next_tail_cursor))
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
    ) -> GbaMachineArm7tdmiActiveBlockTailCursorAdvance {
        if executed_op_count == 0 || *active_block_cursor != active_block_tail_cursor.active_block_cursor {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        }
        if !active_block_cursor.is_active() || !self.headers.is_valid_handle(active_block_cursor.header_handle) {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        }

        let header = self.headers.get(active_block_cursor.header_handle);
        debug_assert!(self.execution_region_proof_is_current(header.execution_region_proof));
        if header.execution_mode != active_block_tail_cursor.execution_mode || active_block_cursor.next_op_offset >= header.op_count {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        }

        let Ok(executed_op_count) = u16::try_from(executed_op_count) else {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        };
        let Some(next_op_offset) = active_block_cursor
            .next_op_offset
            .checked_add(executed_op_count)
        else {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        };
        if next_op_offset >= header.op_count {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::BlockEnd;
        }

        active_block_cursor.next_op_offset = next_op_offset;
        let Some(next_block_op_index) = active_block_tail_cursor
            .block_op_index
            .checked_add(usize::from(executed_op_count))
        else {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        };
        if executed_op_count == 1 {
            let carried_next_tail_cursor = active_block_tail_cursor.trusted_next_tail_cursor_after_one_op();
            #[cfg(debug_assertions)]
            if let Some(carried_next_tail_cursor) = carried_next_tail_cursor {
                debug_assert!(
                    self.ops
                        .active_block_tail_cursor(*active_block_cursor, next_block_op_index, next_op_offset, header)
                        .is_some_and(|slab_next_tail_cursor| carried_next_tail_cursor.debug_execution_equivalent_to(&slab_next_tail_cursor))
                );
            }
            if let Some(carried_next_tail_cursor) = carried_next_tail_cursor {
                return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(carried_next_tail_cursor);
            }
        }
        self.ops
            .active_block_tail_cursor(*active_block_cursor, next_block_op_index, next_op_offset, header)
            .map_or(
                GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted,
                GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor,
            )
    }

    fn trusted_active_block_tail_cursor_after_op_count(
        &self,
        active_block_cursor: GbaMachineArm7tdmiActiveBlockCursor,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        trusted_op_count: u16,
    ) -> GbaMachineArm7tdmiActiveBlockTailCursorAdvance {
        if active_block_cursor != active_block_tail_cursor.active_block_cursor {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        }
        if !active_block_cursor.is_active() || !self.headers.is_valid_handle(active_block_cursor.header_handle) {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        }

        let header = self.headers.get(active_block_cursor.header_handle);
        debug_assert!(self.execution_region_proof_is_current(header.execution_region_proof));
        if header.execution_mode != active_block_tail_cursor.execution_mode || active_block_cursor.next_op_offset >= header.op_count {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        }

        let Some(next_op_offset) = active_block_cursor.next_op_offset.checked_add(trusted_op_count) else {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        };
        if next_op_offset >= header.op_count {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::BlockEnd;
        }
        if trusted_op_count == 0 {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(active_block_tail_cursor);
        }

        let Some(next_block_op_index) = active_block_tail_cursor
            .block_op_index
            .checked_add(usize::from(trusted_op_count))
        else {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        };
        self.ops
            .active_block_tail_cursor(active_block_cursor, next_block_op_index, next_op_offset, header)
            .map_or(
                GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted,
                GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor,
            )
    }

    fn advance_active_block_tail_cursor_after_trusted_full_run(
        &self,
        active_block_cursor: &mut GbaMachineArm7tdmiActiveBlockCursor,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        executed_op_count: usize,
        next_tail_cursor_after_full_run: GbaMachineArm7tdmiActiveBlockTailCursorAdvance,
    ) -> GbaMachineArm7tdmiActiveBlockTailCursorAdvance {
        if executed_op_count == 0 || *active_block_cursor != active_block_tail_cursor.active_block_cursor {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        }
        if !active_block_cursor.is_active() || !self.headers.is_valid_handle(active_block_cursor.header_handle) {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        }

        let header = self.headers.get(active_block_cursor.header_handle);
        debug_assert!(self.execution_region_proof_is_current(header.execution_region_proof));
        if header.execution_mode != active_block_tail_cursor.execution_mode || active_block_cursor.next_op_offset >= header.op_count {
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        }

        let Ok(executed_op_count) = u16::try_from(executed_op_count) else {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        };
        let Some(next_op_offset) = active_block_cursor
            .next_op_offset
            .checked_add(executed_op_count)
        else {
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted;
        };
        if next_op_offset >= header.op_count {
            debug_assert_eq!(next_tail_cursor_after_full_run, GbaMachineArm7tdmiActiveBlockTailCursorAdvance::BlockEnd);
            *active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
            return GbaMachineArm7tdmiActiveBlockTailCursorAdvance::BlockEnd;
        }

        active_block_cursor.next_op_offset = next_op_offset;
        let expected_next_tail_cursor_after_full_run = active_block_tail_cursor
            .block_op_index
            .checked_add(usize::from(executed_op_count))
            .and_then(|next_block_op_index| {
                self.ops
                    .active_block_tail_cursor(*active_block_cursor, next_block_op_index, next_op_offset, header)
            });
        let resolved_next_tail_cursor_after_full_run = match (next_tail_cursor_after_full_run, expected_next_tail_cursor_after_full_run) {
            (GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(trusted_next_tail_cursor), Some(expected_next_tail_cursor))
                if trusted_next_tail_cursor.debug_execution_equivalent_to(&expected_next_tail_cursor) =>
            {
                GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(trusted_next_tail_cursor)
            }
            (GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(_), Some(expected_next_tail_cursor))
            | (GbaMachineArm7tdmiActiveBlockTailCursorAdvance::BlockEnd, Some(expected_next_tail_cursor)) => {
                GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(expected_next_tail_cursor)
            }
            (GbaMachineArm7tdmiActiveBlockTailCursorAdvance::BlockEnd, None) => GbaMachineArm7tdmiActiveBlockTailCursorAdvance::BlockEnd,
            (GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted, _) => GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Untrusted,
            (GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(trusted_next_tail_cursor), None) => {
                GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(trusted_next_tail_cursor)
            }
        };
        #[cfg(debug_assertions)]
        {
            match (
                resolved_next_tail_cursor_after_full_run,
                GbaMachineArm7tdmiActiveBlockTailCursorAdvance::from_trusted_cursor(expected_next_tail_cursor_after_full_run),
            ) {
                (
                    GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(trusted_next_tail_cursor),
                    GbaMachineArm7tdmiActiveBlockTailCursorAdvance::Cursor(expected_next_tail_cursor),
                ) => debug_assert!(trusted_next_tail_cursor.debug_execution_equivalent_to(&expected_next_tail_cursor)),
                (trusted_next_tail_cursor, expected_next_tail_cursor) => debug_assert_eq!(trusted_next_tail_cursor, expected_next_tail_cursor),
            }
        }
        resolved_next_tail_cursor_after_full_run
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

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardKey {
    page_index: usize,
    execution_mode_rank: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardRange {
    key: GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardKey,
    start: usize,
    end: usize,
}

struct GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardRangeCursor<'a, T, F> {
    entry_imports: &'a [T],
    shard_order_for_entry: F,
    next_range_start: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardOrder {
    key: GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardKey,
    local_order_key: usize,
}

impl GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardKey {
    fn layout(self) -> GbaMachineArm7tdmiPreparedPayloadImportShardLayout {
        let execution_mode = match self.execution_mode_rank {
            0 => ArmExecutionMode::Arm,
            _ => ArmExecutionMode::Thumb,
        };
        if self.page_index == usize::MAX {
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Unpaged { execution_mode }
        } else {
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Page {
                execution_mode,
                page_index: self.page_index,
            }
        }
    }
}

fn static_prepared_payload_entry_import_shard_order(
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardOrder {
    let page_slot = prepared_register_entry_page_slot(instruction_address, execution_mode);
    let page_index = page_slot
        .map(|(page_index, _)| page_index)
        .unwrap_or(usize::MAX);
    let local_order_key = page_slot
        .map(|(_, slot_index)| slot_index)
        .unwrap_or(instruction_address as usize);
    let execution_mode_rank = match execution_mode {
        ArmExecutionMode::Arm => 0,
        ArmExecutionMode::Thumb => 1,
    };

    GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardOrder {
        key: GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardKey {
            page_index,
            execution_mode_rank,
        },
        local_order_key,
    }
}

impl<'a, T: Copy, F: FnMut(T) -> GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardOrder>
    GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardRangeCursor<'a, T, F>
{
    const fn new(
        entry_imports: &'a [T],
        shard_order_for_entry: F,
    ) -> Self {
        Self {
            entry_imports,
            shard_order_for_entry,
            next_range_start: 0,
        }
    }

    fn next_range(&mut self) -> Option<GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardRange> {
        if self.next_range_start >= self.entry_imports.len() {
            return None;
        }

        let range_start = self.next_range_start;
        let mut range_order = (self.shard_order_for_entry)(self.entry_imports[range_start]);
        let mut range_end = range_start.saturating_add(1);
        while range_end < self.entry_imports.len() {
            let entry_order = (self.shard_order_for_entry)(self.entry_imports[range_end]);
            if entry_order.key != range_order.key
                || entry_order.local_order_key < range_order.local_order_key
                || range_end - range_start >= GBA_ARM7TDMI_STATIC_PREPARED_PAYLOAD_ENTRY_IMPORT_TARGET_BATCH_COUNT
            {
                break;
            }
            range_order = entry_order;
            range_end = range_end.saturating_add(1);
        }

        self.next_range_start = range_end;
        Some(GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardRange {
            key: range_order.key,
            start: range_start,
            end: range_end,
        })
    }
}

fn for_each_static_prepared_payload_entry_import_shard<'a>(
    register_entry_imports: &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
    block_memory_entry_imports: &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    control_entry_imports: &'a [GbaMachineArm7tdmiPreparedControlEntryImport],
    mut visit_payload_entry_import_shard: impl FnMut(GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShard<'a>),
) {
    let mut register_ranges = GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardRangeCursor::new(register_entry_imports, |entry_import| {
        static_prepared_payload_entry_import_shard_order(entry_import.instruction_address(), entry_import.execution_mode())
    });
    let mut block_memory_ranges = GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardRangeCursor::new(block_memory_entry_imports, |entry_import| {
        static_prepared_payload_entry_import_shard_order(entry_import.instruction_address(), entry_import.execution_mode())
    });
    let mut control_ranges = GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShardRangeCursor::new(control_entry_imports, |entry_import| {
        static_prepared_payload_entry_import_shard_order(entry_import.instruction_address(), entry_import.execution_mode())
    });
    let mut next_register_range = register_ranges.next_range();
    let mut next_block_memory_range = block_memory_ranges.next_range();
    let mut next_control_range = control_ranges.next_range();

    while next_register_range.is_some() || next_block_memory_range.is_some() || next_control_range.is_some() {
        let mut next_key = next_register_range.map(|range| range.key);
        if let Some(block_memory_key) = next_block_memory_range.map(|range| range.key) {
            next_key = Some(next_key.map_or(block_memory_key, |key| key.min(block_memory_key)));
        }
        if let Some(control_key) = next_control_range.map(|range| range.key) {
            next_key = Some(next_key.map_or(control_key, |key| key.min(control_key)));
        }
        let Some(next_key) = next_key else { break };

        let register_range = next_register_range.filter(|range| range.key == next_key);
        let block_memory_range = next_block_memory_range.filter(|range| range.key == next_key);
        let control_range = next_control_range.filter(|range| range.key == next_key);
        visit_payload_entry_import_shard(GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShard::new(
            next_key.layout(),
            register_range.map_or(&register_entry_imports[0..0], |range| &register_entry_imports[range.start..range.end]),
            block_memory_range.map_or(&block_memory_entry_imports[0..0], |range| &block_memory_entry_imports[range.start..range.end]),
            control_range.map_or(&control_entry_imports[0..0], |range| &control_entry_imports[range.start..range.end]),
        ));
        if register_range.is_some() {
            next_register_range = register_ranges.next_range();
        }
        if block_memory_range.is_some() {
            next_block_memory_range = block_memory_ranges.next_range();
        }
        if control_range.is_some() {
            next_control_range = control_ranges.next_range();
        }
    }
}

impl<'a> GbaMachineArm7tdmiStaticPreparedPayloadSource<'a> {
    fn new(
        visible_rom_bytes: Option<&'a [u8]>,
        bulk_memory_plans: &'a GbaMachineArm7tdmiBulkMemoryPlanTable,
    ) -> Self {
        Self {
            visible_rom_bytes,
            bulk_memory_plans,
        }
    }

    #[cfg(test)]
    pub fn build_static_arm7tdmi_prepared_payload_imports(
        self,
        register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        control_entry_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
    ) -> GbaMachineArm7tdmiPreparedPayloadImports {
        self.collect_static_arm7tdmi_prepared_payload_imports(register_entry_imports, block_memory_entry_imports, control_entry_imports)
            .finish()
    }

    #[cfg(test)]
    pub fn build_non_empty_static_arm7tdmi_prepared_payload_imports(
        self,
        register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        control_entry_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
    ) -> Option<GbaMachineArm7tdmiPreparedPayloadImports> {
        self.collect_static_arm7tdmi_prepared_payload_imports(register_entry_imports, block_memory_entry_imports, control_entry_imports)
            .finish_if_non_empty()
    }

    pub fn for_each_static_prepared_payload_entry_import_shard<'b>(
        self,
        register_entry_imports: &'b [GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &'b [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        control_entry_imports: &'b [GbaMachineArm7tdmiPreparedControlEntryImport],
        visit_payload_entry_import_shard: impl FnMut(GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShard<'b>),
    ) {
        for_each_static_prepared_payload_entry_import_shard(
            register_entry_imports,
            block_memory_entry_imports,
            control_entry_imports,
            visit_payload_entry_import_shard,
        );
    }

    pub fn build_non_empty_static_arm7tdmi_prepared_payload_import_shard(
        self,
        payload_entry_import_shard: GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShard<'_>,
    ) -> Option<GbaMachineArm7tdmiPreparedPayloadImports> {
        self.collect_static_arm7tdmi_prepared_payload_imports(
            payload_entry_import_shard.register_entry_imports(),
            payload_entry_import_shard.block_memory_entry_imports(),
            payload_entry_import_shard.control_entry_imports(),
        )
        .finish_ordered_shard_if_non_empty(payload_entry_import_shard.layout())
    }

    fn collect_static_arm7tdmi_prepared_payload_imports(
        self,
        register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        control_entry_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
    ) -> GbaMachineArm7tdmiPreparedPayloadImportBuilder {
        let mut payload_imports_builder = GbaMachineArm7tdmiPreparedPayloadImportBuilder::with_capacity(
            register_entry_imports.len(),
            block_memory_entry_imports.len(),
            control_entry_imports.len(),
        );
        for entry_import in register_entry_imports.iter().copied() {
            let register_effect_payload = self.static_prepared_register_effect_payload(entry_import);
            if register_effect_payload.op_count() == 0 {
                continue;
            }
            payload_imports_builder.push_register_payload_import(GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(entry_import, register_effect_payload));
        }

        for entry_import in block_memory_entry_imports.iter().copied() {
            if let Some(payload_import) = self.static_arm7tdmi_prepared_block_memory_payload_import(entry_import) {
                payload_imports_builder.push_block_memory_payload_import(payload_import);
            }
        }

        for entry_import in control_entry_imports.iter().copied() {
            if !entry_import.is_noop() {
                payload_imports_builder.push_control_payload_import(GbaMachineArm7tdmiPreparedControlPayloadImport::new(entry_import));
            }
        }

        payload_imports_builder
    }

    fn static_prepared_register_effect_payload(
        self,
        entry_import: GbaMachineArm7tdmiPreparedRegisterEntryImport,
    ) -> GbaMachineArm7tdmiPreparedRegisterEffectPayload {
        match entry_import.execution_mode() {
            ArmExecutionMode::Arm => self.static_prepared_arm_register_effect_payload_for_range(
                entry_import.instruction_address(),
                entry_import.op_count(),
                entry_import.exit_contract(),
            ),
            ArmExecutionMode::Thumb => self.static_prepared_thumb_register_effect_payload_for_range(
                entry_import.instruction_address(),
                entry_import.op_count(),
                entry_import.exit_contract(),
            ),
        }
    }

    fn static_prepared_arm_register_effect_payload_for_range(
        self,
        instruction_address: u32,
        op_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> GbaMachineArm7tdmiPreparedRegisterEffectPayload {
        if op_count == 0 || usize::from(op_count) > GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT {
            return GbaMachineArm7tdmiPreparedRegisterEffectPayload::default();
        }
        let mut ops = [GbaMachineArm7tdmiPreparedRegisterEffectOp::None; GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT];
        for op_offset in 0..usize::from(op_count) {
            let current_instruction_address =
                instruction_address.wrapping_add((op_offset as u32).saturating_mul(ArmExecutionMode::Arm.instruction_width_bytes()));
            let Some(opcode_bits) = self.load_common_visible_rom_opcode_bits(current_instruction_address, Arm7tdmiMemoryAccessWidth::Word) else {
                return GbaMachineArm7tdmiPreparedRegisterEffectPayload::default();
            };
            let Some(op) = prepared_arm_register_effect_op_from_opcode_bits(opcode_bits) else {
                return GbaMachineArm7tdmiPreparedRegisterEffectPayload::default();
            };
            ops[op_offset] = op;
        }
        GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_trusted_initialized_ops_with_exit_contract(ops, op_count, exit_contract)
    }

    fn static_prepared_thumb_register_effect_payload_for_range(
        self,
        instruction_address: u32,
        op_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> GbaMachineArm7tdmiPreparedRegisterEffectPayload {
        if op_count == 0 || usize::from(op_count) > GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT {
            return GbaMachineArm7tdmiPreparedRegisterEffectPayload::default();
        }
        let mut ops = [GbaMachineArm7tdmiPreparedRegisterEffectOp::None; GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT];
        for op_offset in 0..usize::from(op_count) {
            let current_instruction_address =
                instruction_address.wrapping_add((op_offset as u32).saturating_mul(ArmExecutionMode::Thumb.instruction_width_bytes()));
            let Some(opcode_bits) = self.load_common_visible_rom_opcode_bits(current_instruction_address, Arm7tdmiMemoryAccessWidth::Halfword) else {
                return GbaMachineArm7tdmiPreparedRegisterEffectPayload::default();
            };
            let Some(op) = prepared_thumb_register_effect_op_from_opcode_bits(opcode_bits as u16) else {
                return GbaMachineArm7tdmiPreparedRegisterEffectPayload::default();
            };
            ops[op_offset] = op;
        }
        GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_trusted_initialized_ops_with_exit_contract(ops, op_count, exit_contract)
    }

    fn static_prepared_direct_memory_effect_payload(
        self,
        entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
    ) -> GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload {
        if entry_import.kind() != GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
            || entry_import.op_count() == 0
            || usize::from(entry_import.op_count()) > GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT
        {
            return GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default();
        }
        let memory_effect_layout = entry_import.memory_effect_layout();
        let memory_effect_layout_is_static_preparable = direct_memory_effect_layout_is_static_preparable(memory_effect_layout);
        if memory_effect_layout.is_known() && !memory_effect_layout_is_static_preparable {
            return GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default();
        }
        let mut memory_op_mask = 0u64;
        let mut requires_opcode_direct_execution = false;
        let varied_direct_memory_opcode_can_use_opcode_direct_execution = memory_effect_layout_is_static_preparable && entry_import.op_count() > 1;
        let mut register_ops = [GbaMachineArm7tdmiPreparedRegisterEffectOp::None; GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT];
        let mut register_op_count = 0usize;
        for op_offset in 0..usize::from(entry_import.op_count()) {
            let current_instruction_address = entry_import
                .instruction_address()
                .wrapping_add((op_offset as u32).saturating_mul(entry_import.execution_mode().instruction_width_bytes()));
            let (opcode_is_static_direct_memory, register_op) = match entry_import.execution_mode() {
                ArmExecutionMode::Arm => {
                    let Some(opcode_bits) = self.load_common_visible_rom_opcode_bits(current_instruction_address, Arm7tdmiMemoryAccessWidth::Word) else {
                        return GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default();
                    };
                    let opcode_is_static_direct_memory = if memory_effect_layout_is_static_preparable {
                        if prepared_arm_direct_memory_opcode_matches_layout(opcode_bits, memory_effect_layout) {
                            true
                        } else if prepared_arm_direct_memory_opcode_requires_opcode_direct_execution(opcode_bits)
                            || (varied_direct_memory_opcode_can_use_opcode_direct_execution
                                && prepared_arm_direct_memory_opcode_is_static_preparable(opcode_bits))
                        {
                            requires_opcode_direct_execution = true;
                            true
                        } else {
                            false
                        }
                    } else {
                        let is_static_preparable = prepared_arm_direct_memory_opcode_is_static_preparable(opcode_bits);
                        requires_opcode_direct_execution |= is_static_preparable;
                        is_static_preparable
                    };
                    if opcode_is_static_direct_memory {
                        (true, None)
                    } else {
                        (false, prepared_arm_register_effect_op_from_opcode_bits(opcode_bits))
                    }
                }
                ArmExecutionMode::Thumb => {
                    let Some(opcode_bits) = self.load_common_visible_rom_opcode_bits(current_instruction_address, Arm7tdmiMemoryAccessWidth::Halfword) else {
                        return GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default();
                    };
                    let opcode_bits = opcode_bits as u16;
                    let opcode_is_static_direct_memory = if memory_effect_layout_is_static_preparable {
                        if prepared_thumb_direct_memory_opcode_matches_layout(opcode_bits, memory_effect_layout) {
                            true
                        } else if prepared_thumb_direct_memory_opcode_requires_opcode_direct_execution(opcode_bits)
                            || (varied_direct_memory_opcode_can_use_opcode_direct_execution
                                && prepared_thumb_direct_memory_opcode_is_static_preparable(opcode_bits))
                        {
                            requires_opcode_direct_execution = true;
                            true
                        } else {
                            false
                        }
                    } else {
                        let is_static_preparable = prepared_thumb_direct_memory_opcode_is_static_preparable(opcode_bits);
                        requires_opcode_direct_execution |= is_static_preparable;
                        is_static_preparable
                    };
                    if opcode_is_static_direct_memory {
                        (true, None)
                    } else {
                        (false, prepared_thumb_register_effect_op_from_opcode_bits(opcode_bits))
                    }
                }
            };
            if opcode_is_static_direct_memory {
                let Ok(op_offset) = u16::try_from(op_offset) else {
                    return GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default();
                };
                if op_offset >= u64::BITS as u16 {
                    return GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default();
                }
                memory_op_mask |= 1u64 << op_offset;
            } else {
                if let Some(op) = register_op {
                    if register_op_count >= GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT {
                        return GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default();
                    }
                    register_ops[register_op_count] = op;
                    register_op_count = register_op_count.saturating_add(1);
                } else {
                    return GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default();
                }
            }
        }
        if memory_op_mask == 0 {
            return GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default();
        }
        let Ok(register_op_count) = u16::try_from(register_op_count) else {
            return GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default();
        };
        let register_ops = GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_trusted_initialized_ops_with_exit_contract(
            register_ops,
            register_op_count,
            EffectGraphPreparedExitContract::none(),
        );
        GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
            entry_import.op_count(),
            memory_op_mask,
            register_ops,
            requires_opcode_direct_execution,
        )
    }

    fn static_arm7tdmi_prepared_block_memory_payload_import(
        self,
        entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
    ) -> Option<GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport> {
        let bulk_memory_plan_handle = if entry_import.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory {
            self.bulk_memory_plans
                .static_plan_handle(entry_import.instruction_address(), entry_import.execution_mode())
        } else {
            ArenaHandle::dummy()
        };
        let bulk_memory_plan = self
            .bulk_memory_plans
            .static_plan_for_handle(bulk_memory_plan_handle);
        let direct_memory_payload = self.static_prepared_direct_memory_effect_payload(entry_import);
        let memory_effect_layout = self.prepared_block_memory_import_layout(entry_import, bulk_memory_plan);
        let entry_import = if memory_effect_layout == entry_import.memory_effect_layout() {
            entry_import
        } else {
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
                entry_import.instruction_address(),
                entry_import.execution_mode(),
                entry_import.kind(),
                entry_import.op_count(),
                memory_effect_layout,
                entry_import.exit_contract(),
            )
        };
        if !entry_import.has_valid_exit_contract() {
            return None;
        }
        let direct_memory_layout_only_entry = GbaMachine::prepared_direct_memory_layout_entry_can_execute(memory_effect_layout, entry_import.op_count());
        if entry_import.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
            && direct_memory_payload.op_count() == 0
            && !direct_memory_layout_only_entry
        {
            return None;
        }
        if entry_import.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory
            && !GbaMachine::prepared_dense_memory_layout_entry_can_execute_as_table_init(memory_effect_layout, entry_import.op_count())
            && bulk_memory_plan.is_noop()
        {
            return None;
        }
        Some(GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new_with_bulk_memory_plan_handle(
            entry_import,
            direct_memory_payload,
            bulk_memory_plan_handle,
        ))
    }

    fn prepared_block_memory_import_layout(
        self,
        entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
        bulk_memory_plan: EffectGraphBulkMemoryPlan,
    ) -> EffectGraphMemoryEffectLayout {
        let memory_effect_layout = entry_import.memory_effect_layout();
        if memory_effect_layout.is_known() || entry_import.kind() != GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory {
            return memory_effect_layout;
        }

        GbaMachine::dense_memory_layout_from_bulk_memory_plan(bulk_memory_plan).unwrap_or(memory_effect_layout)
    }

    fn load_common_visible_rom_opcode_bits(
        self,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Option<u32> {
        let local_address = usize::try_from(Self::common_visible_rom_local_address(instruction_address)?).ok()?;
        let visible_rom_bytes = self.visible_rom_bytes?;
        match access_width {
            Arm7tdmiMemoryAccessWidth::Word => {
                let bytes = visible_rom_bytes.get(local_address..local_address.checked_add(4)?)?;
                Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            }
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let bytes = visible_rom_bytes.get(local_address..local_address.checked_add(2)?)?;
                Some(u32::from(u16::from_le_bytes([bytes[0], bytes[1]])))
            }
            Arm7tdmiMemoryAccessWidth::Byte => visible_rom_bytes.get(local_address).copied().map(u32::from),
        }
    }

    fn common_visible_rom_local_address(instruction_address: u32) -> Option<u32> {
        let instruction_address = instruction_address & GBA_BUS_ADDRESS_MASK;
        match instruction_address >> 24 {
            0x08 | 0x09 => Some(instruction_address.wrapping_sub(GBA_GAME_PAK_ROM0_START_ADDRESS)),
            0x0A | 0x0B => Some(instruction_address.wrapping_sub(GBA_GAME_PAK_ROM1_START_ADDRESS)),
            0x0C => Some(instruction_address.wrapping_sub(GBA_GAME_PAK_ROM2_START_ADDRESS)),
            _ => None,
        }
    }
}

impl GbaMachine {
    pub fn set_shared_arm7tdmi_rom_block_cache(
        &mut self,
        shared_rom: Arc<GbaMachineArm7tdmiSharedRomBlockCache>,
    ) {
        self.arm7tdmi_block_store.set_shared_rom_block_cache(shared_rom);
        self.reset_prepared_static_register_execution_block_payloads();
        self.reset_prepared_static_direct_memory_execution_block_payloads();
        self.reset_prepared_static_control_execution_block_payloads();
        self.reset_prepared_static_block_memory_execution_block_payloads();
        self.reset_prepared_static_span_execution_block_payloads();
    }

    pub(super) fn reset_arm7tdmi_rom_block_store(&mut self) {
        self.arm7tdmi_active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
        self.arm7tdmi_block_store.reset_rom_lanes();
        self.reset_prepared_static_register_execution_block_payloads();
        self.reset_prepared_static_direct_memory_execution_block_payloads();
        self.reset_prepared_static_control_execution_block_payloads();
        self.reset_prepared_static_block_memory_execution_block_payloads();
        self.reset_prepared_static_span_execution_block_payloads();
    }

    pub(super) fn reset_arm7tdmi_rom_block_runtime_state_preserving_static_imports(&mut self) {
        self.arm7tdmi_active_block_cursor = GbaMachineArm7tdmiActiveBlockCursor::default();
        self.arm7tdmi_block_store
            .reset_rom_lanes_preserving_static_imports();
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
        if self.arm7tdmi_active_block_cursor != active_block_tail_cursor.active_block_cursor() {
            return None;
        }

        #[cfg(debug_assertions)]
        {
            let checked_run = self.peek_active_arm7tdmi_block_tail_run(active_block_tail_cursor, max_op_count);
            let trusted_run = active_block_tail_cursor.trusted_register_only_run(max_op_count);
            debug_assert_eq!(checked_run.is_some(), trusted_run.is_some());
            if let (Some(checked_run), Some(trusted_run)) = (checked_run, trusted_run) {
                debug_assert!(checked_run.debug_execution_equivalent_to(&trusted_run));
            }
        }

        active_block_tail_cursor.trusted_register_only_run(max_op_count)
    }

    pub(super) fn trusted_active_arm7tdmi_block_tail_cursor_after_op_count(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        trusted_op_count: u16,
    ) -> GbaMachineArm7tdmiActiveBlockTailCursorAdvance {
        self.arm7tdmi_block_store
            .trusted_active_block_tail_cursor_after_op_count(self.arm7tdmi_active_block_cursor, active_block_tail_cursor, trusted_op_count)
    }

    pub(super) fn active_arm7tdmi_block_tail_run_op(
        &self,
        run: &GbaMachineArm7tdmiActiveBlockTailRun,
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
    ) -> GbaMachineArm7tdmiActiveBlockTailCursorAdvance {
        self.arm7tdmi_block_store
            .advance_active_block_tail_cursor_after_trusted_run(&mut self.arm7tdmi_active_block_cursor, active_block_tail_cursor, executed_op_count)
    }

    pub(super) fn advance_active_arm7tdmi_block_tail_cursor_after_trusted_full_run(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        executed_op_count: usize,
        next_tail_cursor_after_full_run: GbaMachineArm7tdmiActiveBlockTailCursorAdvance,
    ) -> GbaMachineArm7tdmiActiveBlockTailCursorAdvance {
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
        let block_handle = if let Some(cached_block_handle) = self
            .arm7tdmi_block_store
            .cached_block_slot_handle(lane_selector, local_address)?
        {
            if cached_block_handle.is_dummy() {
                return Ok(None);
            }
            cached_block_handle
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
                    .record_block_compile_result(!block_lookup.block_handle.is_dummy(), rom_lane);
            }
            if block_lookup.block_handle.is_dummy() {
                return Ok(None);
            }
            block_lookup.block_handle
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
            .map(|active_block_tail_cursor| active_block_tail_cursor.remaining_runtime_safe_op_count())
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

        let cached_block_handle = self
            .arm7tdmi_block_store
            .cached_block_slot_handle(lane_selector, local_address)?;
        let rom_lane = lane_selector.is_rom();
        self.arm7tdmi_performance_counters
            .record_block_cache_lookup(cached_block_handle.is_some_and(|block_handle| !block_handle.is_dummy()), rom_lane);
        match cached_block_handle {
            Some(block_handle) if !block_handle.is_dummy() => {
                let Some(first_block_op) = self
                    .arm7tdmi_block_store
                    .begin_block_cursor_for_instruction_address(&mut self.arm7tdmi_active_block_cursor, block_handle, instruction_address)
                else {
                    return Ok(None);
                };
                return Ok(Some(first_block_op.decoded_instruction()));
            }
            Some(_) => return Ok(None),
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
                .record_block_compile_result(!block_lookup.block_handle.is_dummy(), rom_lane);
        }
        if block_lookup.block_handle.is_dummy() {
            return Ok(None);
        }

        let first_block_op = self
            .arm7tdmi_block_store
            .begin_block_cursor_for_instruction_address(&mut self.arm7tdmi_active_block_cursor, block_lookup.block_handle, instruction_address);
        Ok(first_block_op.map(DecodedBlockOp::decoded_instruction))
    }

    #[cfg(test)]
    pub(crate) fn stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate(
        &mut self,
        candidate: GbaMachineArm7tdmiRomBlockWarmupCandidate,
    ) -> Result<bool, DolrusError> {
        Ok(self
            .stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(candidate)?
            .warmed())
    }

    #[cfg(test)]
    pub(crate) fn stage_and_import_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
        &mut self,
        candidate: GbaMachineArm7tdmiRomBlockWarmupCandidate,
    ) -> Result<GbaMachineArm7tdmiRomBlockWarmupOutcome, DolrusError> {
        let outcome = self.stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(candidate)?;
        self.import_arm7tdmi_rom_block_warmup_prepared_entries(&outcome);
        Ok(outcome)
    }

    #[cfg(test)]
    pub(crate) fn stage_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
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
        if let Some(cached_block_handle) = self
            .arm7tdmi_block_store
            .cached_block_slot_handle(lane_selector, local_address)?
        {
            match cached_block_handle {
                block_handle if block_handle.is_dummy() => return Ok(GbaMachineArm7tdmiRomBlockWarmupOutcome::default()),
                block_handle
                    if self
                        .arm7tdmi_block_store
                        .cached_block_satisfies_compile_request(block_handle, instruction_address, compile_op_limit) =>
                {
                    return Ok(self.stage_warmup_candidate_prepared_imports(candidate, lane_selector, block_handle));
                }
                _ => {}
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

        if block_lookup.block_handle.is_dummy() {
            return Ok(GbaMachineArm7tdmiRomBlockWarmupOutcome::default());
        }
        Ok(self.stage_warmup_candidate_prepared_imports(candidate, lane_selector, block_lookup.block_handle))
    }

    #[cfg(test)]
    pub(crate) fn import_arm7tdmi_rom_block_warmup_prepared_entries(
        &mut self,
        outcome: &GbaMachineArm7tdmiRomBlockWarmupOutcome,
    ) {
        self.import_static_arm7tdmi_prepared_entries(outcome.prepared_register_entry_imports(), outcome.prepared_block_memory_entry_imports());
    }

    #[cfg(test)]
    pub fn import_static_arm7tdmi_bulk_memory_plans(
        &mut self,
        plan_imports: &[GbaMachineArm7tdmiBulkMemoryPlanImport],
    ) {
        self.import_static_arm7tdmi_bulk_memory_plan_batches(std::iter::once(plan_imports));
    }

    #[cfg(test)]
    pub fn import_static_arm7tdmi_bulk_memory_plan_batches<'a>(
        &mut self,
        plan_import_batches: impl IntoIterator<Item = &'a [GbaMachineArm7tdmiBulkMemoryPlanImport]>,
    ) {
        let (plan_import_batches, summary) =
            GbaMachineArm7tdmiBulkMemoryPlanImportSummary::from_non_empty_plan_import_batches_with_summary(plan_import_batches);
        self.import_static_arm7tdmi_bulk_memory_plan_batch_slices_with_summary(&plan_import_batches, &summary);
    }

    pub fn import_static_arm7tdmi_bulk_memory_plan_batch_slices_with_summary<B>(
        &mut self,
        plan_import_batches: &[B],
        summary: &GbaMachineArm7tdmiBulkMemoryPlanImportSummary,
    ) where
        B: AsRef<[GbaMachineArm7tdmiBulkMemoryPlanImport]>,
    {
        if summary.is_empty() || plan_import_batches.is_empty() {
            return;
        }
        self.arm7tdmi_block_store
            .reserve_static_bulk_memory_plan_capacity(summary.plan_import_count());
        self.arm7tdmi_block_store
            .reserve_static_bulk_memory_plan_import_summary_capacity(summary);
        for plan_imports in plan_import_batches {
            for plan_import in plan_imports.as_ref().iter().copied() {
                self.arm7tdmi_block_store
                    .record_static_bulk_memory_plan(plan_import.instruction_address(), plan_import.execution_mode(), plan_import.plan());
            }
        }
        self.arm7tdmi_block_store
            .shrink_static_bulk_memory_plan_storage_to_fit();
    }

    #[cfg(test)]
    pub(crate) fn import_static_arm7tdmi_prepared_register_entries(
        &mut self,
        entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
    ) {
        let payload_imports = self.build_static_arm7tdmi_prepared_payload_imports(entry_imports, &[], &[]);
        self.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    }

    #[cfg(test)]
    pub(crate) fn import_static_arm7tdmi_prepared_entries(
        &mut self,
        register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    ) {
        let payload_imports = self.build_static_arm7tdmi_prepared_payload_imports(register_entry_imports, block_memory_entry_imports, &[]);
        self.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    }

    #[cfg(test)]
    pub fn build_static_arm7tdmi_prepared_payload_imports(
        &self,
        register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        control_entry_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
    ) -> GbaMachineArm7tdmiPreparedPayloadImports {
        self.static_arm7tdmi_prepared_payload_source()
            .build_static_arm7tdmi_prepared_payload_imports(register_entry_imports, block_memory_entry_imports, control_entry_imports)
    }

    #[cfg(test)]
    pub fn build_non_empty_static_arm7tdmi_prepared_payload_imports(
        &self,
        register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        control_entry_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
    ) -> Option<GbaMachineArm7tdmiPreparedPayloadImports> {
        self.static_arm7tdmi_prepared_payload_source()
            .build_non_empty_static_arm7tdmi_prepared_payload_imports(register_entry_imports, block_memory_entry_imports, control_entry_imports)
    }

    pub fn static_arm7tdmi_prepared_payload_source(&self) -> GbaMachineArm7tdmiStaticPreparedPayloadSource<'_> {
        GbaMachineArm7tdmiStaticPreparedPayloadSource::new(
            self.memory_map.cartridge_visible_rom_bytes().ok().flatten(),
            &self.arm7tdmi_block_store.bulk_memory_plans,
        )
    }

    #[cfg(test)]
    pub fn import_static_arm7tdmi_prepared_payloads(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
    ) {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .reserve_static_prepared_payload_import_capacity(payload_imports);
        self.import_static_arm7tdmi_prepared_payloads_after_capacity_reserve(payload_imports);
    }

    #[cfg(test)]
    fn import_static_arm7tdmi_prepared_payloads_after_capacity_reserve(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
    ) {
        let block_store = &mut self.arm7tdmi_block_store;
        let executable_effect_blocks = &mut block_store.executable_effect_blocks;
        executable_effect_blocks.import_static_prepared_payloads_after_capacity_reserve(payload_imports);
        self.seed_prepared_static_execution_block_payloads_from_static_entries();
    }

    fn seed_prepared_static_execution_block_payloads_from_static_entries(&mut self) {
        self.seed_prepared_static_register_execution_block_payloads_from_static_entries();
        self.seed_prepared_static_direct_memory_execution_block_payloads_from_static_entries();
        self.seed_prepared_static_control_execution_block_payloads_from_static_entries();
        self.seed_prepared_static_block_memory_execution_block_payloads_from_static_entries();
        self.seed_prepared_static_span_execution_block_payloads_from_static_entries();
    }

    fn seed_prepared_static_register_execution_block_payloads_from_static_entries(&mut self) {
        let payload_sources = self
            .arm7tdmi_block_store
            .executable_effect_blocks
            .static_prepared_register_execution_payload_sources();
        if payload_sources.is_empty() {
            return;
        }
        self.reserve_prepared_static_register_execution_block_payload_capacity(payload_sources.len());
        for (execution_block_handle, entry_source) in payload_sources {
            let payload_handle = self.record_prepared_static_register_execution_block_payload_for_source(entry_source);
            self.arm7tdmi_block_store
                .executable_effect_blocks
                .record_static_prepared_register_execution_payload_handle(execution_block_handle, payload_handle);
        }
    }

    pub(in crate::gba_machine) fn prepared_static_register_execution_block_payload_handle_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> ArenaHandle {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .prepared_static_register_execution_payload_handle_for_execution_block_handle(execution_block_handle)
    }

    fn seed_prepared_static_direct_memory_execution_block_payloads_from_static_entries(&mut self) {
        let payload_sources = self
            .arm7tdmi_block_store
            .executable_effect_blocks
            .static_prepared_direct_memory_execution_payload_sources();
        if payload_sources.is_empty() {
            return;
        }
        self.reserve_prepared_static_direct_memory_execution_block_payload_capacity(payload_sources.len());
        for (execution_block_handle, entry_source) in payload_sources {
            let payload_handle = self.record_prepared_static_direct_memory_execution_block_payload_for_source(entry_source);
            self.arm7tdmi_block_store
                .executable_effect_blocks
                .record_static_prepared_direct_memory_execution_payload_handle(execution_block_handle, payload_handle);
        }
    }

    pub(in crate::gba_machine) fn prepared_static_direct_memory_execution_block_payload_handle_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> ArenaHandle {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .prepared_static_direct_memory_execution_payload_handle_for_execution_block_handle(execution_block_handle)
    }

    fn seed_prepared_static_control_execution_block_payloads_from_static_entries(&mut self) {
        let payload_sources = self
            .arm7tdmi_block_store
            .executable_effect_blocks
            .static_prepared_control_execution_payload_sources();
        if payload_sources.is_empty() {
            return;
        }
        self.reserve_prepared_static_control_execution_block_payload_capacity(payload_sources.len());
        for (execution_block_handle, entry_source) in payload_sources {
            let payload_handle = self.record_prepared_static_control_execution_block_payload_for_source(entry_source);
            self.arm7tdmi_block_store
                .executable_effect_blocks
                .record_static_prepared_control_execution_payload_handle(execution_block_handle, payload_handle);
        }
    }

    pub(in crate::gba_machine) fn prepared_static_control_execution_block_payload_handle_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> ArenaHandle {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .prepared_static_control_execution_payload_handle_for_execution_block_handle(execution_block_handle)
    }

    fn seed_prepared_static_span_execution_block_payloads_from_static_entries(&mut self) {
        let payload_sources = self
            .arm7tdmi_block_store
            .executable_effect_blocks
            .static_prepared_span_execution_payload_sources();
        if payload_sources.is_empty() {
            return;
        }
        self.reserve_prepared_static_span_execution_block_payload_capacity(payload_sources.len());
        for (execution_block_handle, entry_source) in payload_sources {
            let Some(payload) = prepared_static_execution_block_span_payload_for_source(self, entry_source) else {
                continue;
            };
            let payload_handle = self.record_prepared_static_span_execution_block_payload_for_source(entry_source, payload);
            self.arm7tdmi_block_store
                .executable_effect_blocks
                .record_static_prepared_span_execution_payload_handle(execution_block_handle, payload_handle);
        }
    }

    fn seed_prepared_static_block_memory_execution_block_payloads_from_static_entries(&mut self) {
        let payload_sources = self
            .arm7tdmi_block_store
            .executable_effect_blocks
            .static_prepared_block_memory_execution_payload_sources();
        if payload_sources.is_empty() {
            return;
        }
        self.reserve_prepared_static_block_memory_execution_block_payload_capacity(payload_sources.len());
        for (execution_block_handle, entry_source) in payload_sources {
            if entry_source.entry_member().memory_entry_kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory {
                let plan_handle = self
                    .arm7tdmi_block_store
                    .static_bulk_memory_plan_handle(entry_source.instruction_address(), entry_source.execution_mode());
                self.arm7tdmi_block_store
                    .executable_effect_blocks
                    .record_static_prepared_bulk_memory_plan_handle(execution_block_handle, plan_handle);
            }
            let payload_handle = self.record_prepared_static_block_memory_execution_block_payload_for_source(entry_source);
            self.arm7tdmi_block_store
                .executable_effect_blocks
                .record_static_prepared_block_memory_execution_payload_handle(execution_block_handle, payload_handle);
        }
    }

    pub fn build_static_arm7tdmi_imported_prepared_image_from_payload_batch_groups_with_identity<I>(
        payload_import_batch_groups: I,
        summary: GbaMachineArm7tdmiPreparedPayloadImportSummary,
        identity: Option<GbaMachineArm7tdmiStaticPreparedImageIdentity>,
    ) -> Arc<GbaMachineArm7tdmiImportedStaticPreparedImage>
    where
        I: IntoIterator<Item = GbaMachineArm7tdmiPreparedPayloadImportBatchGroup>,
    {
        let mut executable_effect_blocks = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        if !summary.is_empty() {
            executable_effect_blocks.reserve_exact_static_prepared_payload_import_summary_capacity(summary);
            for payload_import_batch_group in payload_import_batch_groups {
                if payload_import_batch_group.summary().is_empty() {
                    continue;
                }
                executable_effect_blocks.import_static_prepared_payload_batch_group_after_capacity_reserve(payload_import_batch_group);
            }
        }
        executable_effect_blocks.into_exact_reserved_imported_static_prepared_image(identity)
    }

    pub fn static_arm7tdmi_prepared_image_identity(&self) -> Option<GbaMachineArm7tdmiStaticPreparedImageIdentity> {
        self.arm7tdmi_static_prepared_image_identity
    }

    pub fn install_static_arm7tdmi_imported_prepared_image(
        &mut self,
        image: Arc<GbaMachineArm7tdmiImportedStaticPreparedImage>,
    ) -> bool {
        let current_identity = self.static_arm7tdmi_prepared_image_identity();
        let installed = self
            .arm7tdmi_block_store
            .executable_effect_blocks
            .install_imported_static_prepared_image(image, current_identity);
        if installed {
            self.reset_prepared_static_register_execution_block_payloads();
            self.reset_prepared_static_direct_memory_execution_block_payloads();
            self.reset_prepared_static_control_execution_block_payloads();
            self.reset_prepared_static_block_memory_execution_block_payloads();
            self.reset_prepared_static_span_execution_block_payloads();
            self.seed_prepared_static_execution_block_payloads_from_static_entries();
        }
        installed
    }

    #[cfg(test)]
    fn static_prepared_register_entry_import_from_runtime_run(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
    ) -> GbaMachineArm7tdmiPreparedRegisterEntryImport {
        let exit_contract = self
            .static_prepared_register_terminal_branch_exit_contract(instruction_address, execution_mode, op_count)
            .unwrap_or_else(|| {
                super::arm7tdmi_effect_block::static_fallthrough_exit_contract_for_prepared_entry(instruction_address, execution_mode, op_count)
            });
        GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(instruction_address, execution_mode, op_count, exit_contract)
    }

    #[cfg(test)]
    fn static_prepared_register_terminal_branch_exit_contract(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
    ) -> Option<EffectGraphPreparedExitContract> {
        let terminal_instruction_address = instruction_address.checked_add(u32::from(op_count).checked_mul(execution_mode.instruction_width_bytes())?)?;
        match execution_mode {
            ArmExecutionMode::Arm => {
                let opcode_bits = self
                    .memory_map
                    .load_common_visible_rom_opcode_bits(terminal_instruction_address, Arm7tdmiMemoryAccessWidth::Word)
                    .ok()?;
                static_prepared_arm_register_terminal_branch_exit_contract(terminal_instruction_address, opcode_bits)
            }
            ArmExecutionMode::Thumb => {
                let opcode_bits = self
                    .memory_map
                    .load_common_visible_rom_opcode_bits(terminal_instruction_address, Arm7tdmiMemoryAccessWidth::Halfword)
                    .ok()? as u16;
                static_prepared_thumb_register_terminal_branch_exit_contract(terminal_instruction_address, opcode_bits)
            }
        }
    }

    fn prepared_direct_memory_layout_entry_can_execute(
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        op_count: u16,
    ) -> bool {
        if op_count != 1
            || !memory_effect_layout.is_known()
            || memory_effect_layout.is_block_effect()
            || memory_effect_layout.transfer_count() != 1
            || memory_effect_layout.is_read_effect() == memory_effect_layout.is_write_effect()
            || !matches!(memory_effect_layout.access_byte_width(), 1 | 2 | 4)
        {
            return false;
        }
        let Some(data_register_index) = memory_effect_layout.data_register_index() else {
            return false;
        };
        if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return false;
        }
        if memory_effect_layout.is_read_effect() {
            memory_effect_layout.source_base_register_index().is_some()
        } else {
            memory_effect_layout
                .destination_base_register_index()
                .is_some_and(|destination_base_register_index| destination_base_register_index != ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8)
        }
    }

    fn prepared_dense_memory_layout_entry_can_execute_as_table_init(
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        op_count: u16,
    ) -> bool {
        if op_count == 0
            || memory_effect_layout.source_base_register_index().is_some()
            || memory_effect_layout.data_register_index().is_some()
            || memory_effect_layout.destination_base_register_index().is_none()
            || memory_effect_layout.ordered_data_register_slots() == 0
            || memory_effect_layout.transfer_count() != u32::from(op_count)
            || memory_effect_layout.transfer_count() > 16
            || !matches!(memory_effect_layout.access_byte_width(), 1 | 2 | 4)
        {
            return false;
        }
        for transfer_index in 0..memory_effect_layout.transfer_count() {
            let Some(data_register_index) = memory_effect_layout.ordered_data_register_index(transfer_index) else {
                return false;
            };
            if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
                return false;
            }
        }
        true
    }

    #[cfg(test)]
    pub(crate) fn import_static_arm7tdmi_prepared_block_memory_entries(
        &mut self,
        entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    ) {
        let payload_imports = self.build_static_arm7tdmi_prepared_payload_imports(&[], entry_imports, &[]);
        self.import_static_arm7tdmi_prepared_payloads(&payload_imports);
    }

    fn dense_memory_layout_from_bulk_memory_plan(bulk_plan: EffectGraphBulkMemoryPlan) -> Option<EffectGraphMemoryEffectLayout> {
        if bulk_plan.is_noop() || bulk_plan.access_byte_width() == 0 || bulk_plan.transfer_count() == 0 {
            return None;
        }

        match bulk_plan.kind() {
            EffectGraphBulkMemoryPlanKind::Fill => Some(EffectGraphMemoryEffectLayout::fill(
                bulk_plan.destination_base_register_index()?,
                bulk_plan.data_register_index()?,
                bulk_plan.access_byte_width(),
                bulk_plan.transfer_count(),
                bulk_plan.destination_start_offset(),
            )),
            EffectGraphBulkMemoryPlanKind::Copy => Some(EffectGraphMemoryEffectLayout::copy(
                bulk_plan.source_base_register_index()?,
                bulk_plan.destination_base_register_index()?,
                bulk_plan.data_register_index()?,
                bulk_plan.access_byte_width(),
                bulk_plan.transfer_count(),
                bulk_plan.source_start_offset(),
                bulk_plan.destination_start_offset(),
            )),
            EffectGraphBulkMemoryPlanKind::Noop => None,
        }
    }

    pub fn static_arm7tdmi_bulk_memory_plan_for_execution_address(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> EffectGraphBulkMemoryPlan {
        self.arm7tdmi_block_store
            .static_bulk_memory_plan(instruction_address, execution_mode)
    }

    pub(super) fn static_arm7tdmi_bulk_memory_plan_for_handle(
        &self,
        plan_handle: ArenaHandle,
    ) -> EffectGraphBulkMemoryPlan {
        self.arm7tdmi_block_store
            .static_bulk_memory_plan_for_handle(plan_handle)
    }

    #[cfg(test)]
    pub(super) fn clear_static_arm7tdmi_bulk_memory_plan_lookup_for_test(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) {
        self.arm7tdmi_block_store
            .clear_static_bulk_memory_plan_lookup_for_test(execution_mode);
    }

    #[cfg(test)]
    fn stage_warmup_candidate_prepared_imports(
        &mut self,
        candidate: GbaMachineArm7tdmiRomBlockWarmupCandidate,
        _lane_selector: Arm7tdmiBlockLaneSelector,
        block_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiRomBlockWarmupOutcome {
        let instruction_address = candidate.instruction_address();
        let additional_local_static_run_count = if candidate.starts_at_memory_effect() { 1 } else { 0 };
        let cached_block_op_count = self.cached_block_prepared_import_capacity(block_handle);
        self.reserve_static_prepared_run_capacity_for_cached_block_import(block_handle, additional_local_static_run_count);
        self.arm7tdmi_block_store
            .mark_cached_block_preproved_runtime_safe_run_op_counts(block_handle, instruction_address, candidate.effect_instruction_count());
        let mut register_entry_imports = Vec::with_capacity(cached_block_op_count);
        let mut block_memory_entry_imports = Vec::with_capacity(cached_block_op_count.saturating_add(additional_local_static_run_count));
        let direct_safe_memory_plan_run_op_count = if candidate.starts_at_memory_effect() {
            let direct_safe_memory_plan_run_op_count = self
                .arm7tdmi_block_store
                .cached_block_direct_safe_memory_plan_run_op_count(block_handle, instruction_address)
                .unwrap_or_default();
            if let Some(entry_import) = self.static_prepared_direct_memory_entry_import_from_warmup_candidate(
                instruction_address,
                candidate.execution_mode(),
                direct_safe_memory_plan_run_op_count,
            ) {
                Self::push_staged_direct_memory_entry_import(&mut block_memory_entry_imports, entry_import);
            }
            direct_safe_memory_plan_run_op_count
        } else {
            self.arm7tdmi_block_store
                .cached_block_direct_safe_memory_plan_run_op_count(block_handle, instruction_address)
                .unwrap_or_default()
        };
        self.collect_static_prepared_entries_from_cached_block(
            block_handle,
            candidate.starts_at_memory_effect(),
            &mut register_entry_imports,
            &mut block_memory_entry_imports,
        );
        GbaMachineArm7tdmiRomBlockWarmupOutcome::success(direct_safe_memory_plan_run_op_count, register_entry_imports, block_memory_entry_imports)
    }

    #[cfg(test)]
    fn reserve_static_prepared_run_capacity_for_cached_block_import(
        &mut self,
        block_handle: ArenaHandle,
        additional_run_count: usize,
    ) {
        if !self.arm7tdmi_block_store.headers.is_valid_handle(block_handle) {
            return;
        }

        let header = *self.arm7tdmi_block_store.headers.get(block_handle);
        if header.op_count == 0 {
            return;
        }

        self.arm7tdmi_block_store
            .executable_effect_blocks
            .reserve_static_run_capacity(usize::from(header.op_count).saturating_add(additional_run_count));
    }

    #[cfg(test)]
    fn cached_block_prepared_import_capacity(
        &self,
        block_handle: ArenaHandle,
    ) -> usize {
        if !self.arm7tdmi_block_store.headers.is_valid_handle(block_handle) {
            return 0;
        }

        let header = *self.arm7tdmi_block_store.headers.get(block_handle);
        usize::from(header.op_count)
    }

    #[cfg(test)]
    fn collect_static_prepared_entries_from_cached_block(
        &self,
        block_handle: ArenaHandle,
        collect_direct_memory_entries: bool,
        register_entry_imports: &mut Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
        block_memory_entry_imports: &mut Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
    ) {
        if !self.arm7tdmi_block_store.headers.is_valid_handle(block_handle) {
            return;
        }

        let header = *self.arm7tdmi_block_store.headers.get(block_handle);
        if header.op_count == 0
            || !self
                .arm7tdmi_block_store
                .execution_region_proof_is_current(header.execution_region_proof)
        {
            return;
        }

        let Ok(first_op_index) = usize::try_from(header.first_op_index) else {
            return;
        };
        let Some(end_op_index) = first_op_index.checked_add(usize::from(header.op_count)) else {
            return;
        };
        for block_op_index in first_op_index..end_op_index {
            if collect_direct_memory_entries {
                self.collect_static_prepared_direct_memory_entry_from_cached_block_op(header, block_op_index, end_op_index, block_memory_entry_imports);
            }
            self.collect_static_prepared_register_entry_from_cached_block_op(header, block_op_index, register_entry_imports);
        }
    }

    #[cfg(test)]
    fn collect_static_prepared_register_entry_from_cached_block_op(
        &self,
        header: DecodedBlockHeader,
        block_op_index: usize,
        entry_imports: &mut Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
    ) {
        let Some(register_only_run_op_count) = self
            .arm7tdmi_block_store
            .ops
            .register_only_run_op_counts
            .get(block_op_index)
            .copied()
        else {
            return;
        };
        if register_only_run_op_count == 0 {
            return;
        }
        let Some(instruction_address) = self
            .arm7tdmi_block_store
            .ops
            .instruction_address(block_op_index)
        else {
            return;
        };
        if self
            .prepared_memory_entry_for_execution_address(instruction_address, header.execution_mode)
            .op_count()
            != 0
            || self.prepared_register_entry_op_count_for_execution_address(instruction_address, header.execution_mode) >= register_only_run_op_count
        {
            return;
        }
        let entry_import = self.static_prepared_register_entry_import_from_runtime_run(instruction_address, header.execution_mode, register_only_run_op_count);
        entry_imports.push(entry_import);
    }

    #[cfg(test)]
    fn collect_static_prepared_direct_memory_entry_from_cached_block_op(
        &self,
        header: DecodedBlockHeader,
        block_op_index: usize,
        end_op_index: usize,
        entry_imports: &mut Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
    ) {
        let Some(runtime_safe_active_tail_op_count) = self
            .arm7tdmi_block_store
            .ops
            .runtime_safe_active_tail_op_count(block_op_index)
        else {
            return;
        };
        if runtime_safe_active_tail_op_count == 0 {
            return;
        }
        let direct_memory_candidate_op_count = runtime_safe_active_tail_op_count.min(GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT as u16);
        let Some(candidate_end_op_index) = block_op_index.checked_add(usize::from(direct_memory_candidate_op_count)) else {
            return;
        };
        let mut contains_direct_safe_memory_op = false;
        for candidate_op_index in block_op_index..candidate_end_op_index.min(end_op_index) {
            let Some(direct_safe_memory_plan_run_op_count) = self
                .arm7tdmi_block_store
                .ops
                .direct_safe_memory_plan_run_op_count(candidate_op_index)
            else {
                return;
            };
            if direct_safe_memory_plan_run_op_count != 0 {
                contains_direct_safe_memory_op = true;
                break;
            }
        }
        if !contains_direct_safe_memory_op {
            return;
        }
        let Some(instruction_address) = self
            .arm7tdmi_block_store
            .ops
            .instruction_address(block_op_index)
        else {
            return;
        };
        if let Some(entry_import) =
            self.static_prepared_direct_memory_entry_import_from_warmup_candidate(instruction_address, header.execution_mode, direct_memory_candidate_op_count)
        {
            Self::push_staged_direct_memory_entry_import(entry_imports, entry_import);
        }
    }

    #[cfg(test)]
    fn static_prepared_direct_memory_entry_import_from_warmup_candidate(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        direct_safe_memory_plan_run_op_count: u16,
    ) -> Option<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
        if direct_safe_memory_plan_run_op_count == 0 {
            return None;
        }
        let existing_entry = self.prepared_memory_entry_for_execution_address(instruction_address, execution_mode);
        if existing_entry.op_count() != 0 && existing_entry.kind() != GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory {
            return None;
        }
        if existing_entry.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory && existing_entry.op_count() >= direct_safe_memory_plan_run_op_count
        {
            return None;
        }

        Some(GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
            instruction_address,
            execution_mode,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            direct_safe_memory_plan_run_op_count,
        ))
    }

    #[cfg(test)]
    fn push_staged_direct_memory_entry_import(
        entry_imports: &mut Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
        entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
    ) {
        if let Some(entry_index) = Self::staged_block_memory_entry_index(entry_imports, entry_import.instruction_address(), entry_import.execution_mode()) {
            let staged_entry = entry_imports[entry_index];
            if staged_entry.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
                && entry_import.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
                && staged_entry.op_count() < entry_import.op_count()
            {
                entry_imports[entry_index] = entry_import;
            }
            return;
        }

        entry_imports.push(entry_import);
    }

    #[cfg(test)]
    fn staged_block_memory_entry_index(
        entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Option<usize> {
        entry_imports
            .iter()
            .position(|entry_import| entry_import.instruction_address() == instruction_address && entry_import.execution_mode() == execution_mode)
    }

    pub(super) fn execution_block_handle_for_execution_address(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> ArenaHandle {
        self.arm7tdmi_block_store
            .executable_effect_block_handle(instruction_address, execution_mode)
    }

    pub(super) fn execution_block_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiExecutionBlock {
        self.arm7tdmi_block_store
            .execution_block(execution_block_handle)
    }

    pub(super) fn has_static_arm7tdmi_prepared_entries(&self) -> bool {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .has_static_prepared_entries()
    }

    pub(super) fn first_linear_static_arm7tdmi_prepared_entry_source_in_op_range(
        &self,
        base_instruction_address: u32,
        execution_mode: ArmExecutionMode,
        first_op_count: u16,
        max_op_count: u16,
    ) -> Option<(u16, GbaMachineArm7tdmiPreparedStaticBlockEntrySource)> {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .first_linear_static_prepared_entry_source_in_op_range(base_instruction_address, execution_mode, first_op_count, max_op_count)
    }

    pub(super) fn static_prepared_execution_block_entry_source_for_execution_block_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        execution_block_handle: ArenaHandle,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .static_prepared_execution_block_entry_source_from_handle(instruction_address, execution_mode, execution_block_handle)
    }

    pub(super) fn static_prepared_execution_block_span_for_head(
        &self,
        span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
        max_count: u16,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .static_prepared_execution_block_span_from_head(span_head, max_count)
    }

    pub(super) fn static_prepared_execution_block_successor_source_for_member(
        &self,
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .static_prepared_execution_block_successor_source_for_member(span_member)
    }

    pub(super) fn prepared_static_span_execution_payload_handle_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> ArenaHandle {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .prepared_static_span_execution_payload_handle_for_execution_block_handle(execution_block_handle)
    }

    pub(super) fn record_static_prepared_span_execution_payload_handle(
        &mut self,
        execution_block_handle: ArenaHandle,
        payload_handle: ArenaHandle,
    ) {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .record_static_prepared_span_execution_payload_handle(execution_block_handle, payload_handle);
    }

    #[cfg(test)]
    pub(super) fn prepared_register_entry_op_count_for_execution_address(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u16 {
        self.arm7tdmi_block_store
            .prepared_register_entry_op_count(instruction_address, execution_mode)
    }

    #[cfg(test)]
    pub(super) fn prepared_memory_entry_for_execution_address(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiPreparedMemoryEntry {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .prepared_memory_entry(instruction_address, execution_mode)
    }

    pub(super) fn prepared_static_runtime_suppression_for_execution_address(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiPreparedStaticRuntimeSuppression {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .prepared_static_runtime_suppression(instruction_address, execution_mode)
    }

    pub(super) fn prepared_static_runtime_is_suppressed_for_execution_address(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> bool {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .prepared_static_runtime_is_suppressed(instruction_address, execution_mode)
    }

    pub(super) fn has_shared_static_arm7tdmi_prepared_image(&self) -> bool {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .has_shared_static_prepared_image()
    }

    pub(super) fn prepared_static_runtime_min_cycle_count_for_execution_address(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u32 {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .prepared_static_runtime_min_cycle_count(instruction_address, execution_mode)
    }

    #[cfg(test)]
    fn prepared_static_runtime_feedback_pages_are_materialized_for_execution_address(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> bool {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .prepared_static_runtime_feedback_pages_are_materialized(instruction_address, execution_mode)
    }

    #[cfg(test)]
    pub(super) fn prepared_static_runtime_feedback_pages_are_materialized_for_source(
        &self,
        prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    ) -> bool {
        self.prepared_static_runtime_feedback_pages_are_materialized_for_execution_address(
            prepared_static_source.instruction_address(),
            prepared_static_source.execution_mode(),
        )
    }

    fn record_prepared_static_entry_runtime_reject_for_execution_address(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        suppression_source: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
    ) {
        if max_cycle_count < 64 {
            return;
        }
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .record_prepared_static_entry_runtime_reject(instruction_address, execution_mode, suppression_source);
    }

    pub(super) fn record_prepared_static_entry_runtime_reject_for_source(
        &mut self,
        prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        max_cycle_count: u32,
    ) {
        self.record_prepared_static_entry_runtime_reject_for_execution_address(
            prepared_static_source.instruction_address(),
            prepared_static_source.execution_mode(),
            max_cycle_count,
            GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
                GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
                GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown,
            ),
        );
    }

    pub(super) fn record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(
        &mut self,
        prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        max_cycle_count: u32,
        suppression_source: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
    ) {
        self.record_prepared_static_entry_runtime_reject_for_execution_address(
            prepared_static_source.instruction_address(),
            prepared_static_source.execution_mode(),
            max_cycle_count,
            suppression_source,
        );
    }

    pub(super) fn record_prepared_static_entry_runtime_reject_with_source_for_entry_contract(
        &mut self,
        entry_contract: &GbaMachineArm7tdmiPreparedStaticEntryContract,
        suppression_source: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
    ) {
        self.record_prepared_static_entry_runtime_reject_for_execution_address(
            entry_contract.instruction_address(),
            entry_contract.execution_mode(),
            entry_contract.max_cycle_count(),
            suppression_source,
        );
    }

    fn record_prepared_static_entry_runtime_reject_until_suppressed_for_execution_address(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        suppression_source: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
    ) {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .record_prepared_static_entry_runtime_reject_until_suppressed(instruction_address, execution_mode, suppression_source);
    }

    pub(super) fn record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
        &mut self,
        entry_contract: &GbaMachineArm7tdmiPreparedStaticEntryContract,
        suppression_source: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
    ) {
        self.record_prepared_static_entry_runtime_reject_until_suppressed_for_execution_address(
            entry_contract.instruction_address(),
            entry_contract.execution_mode(),
            suppression_source,
        );
    }

    pub(super) fn record_prepared_static_execution_block_missing_until_suppressed(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) {
        self.record_prepared_static_entry_runtime_reject_until_suppressed_for_execution_address(
            instruction_address,
            execution_mode,
            GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
                GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::ExecutionBlockMissing,
                GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown,
            ),
        );
    }

    fn record_prepared_static_entry_runtime_success_for_execution_address(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        cycle_count: u32,
    ) {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .record_prepared_static_entry_runtime_success(instruction_address, execution_mode, cycle_count);
    }

    pub(super) fn record_prepared_static_entry_runtime_success_for_entry_contract(
        &mut self,
        entry_contract: &GbaMachineArm7tdmiPreparedStaticEntryContract,
        cycle_count: u32,
    ) {
        self.record_prepared_static_entry_runtime_success_for_execution_address(
            entry_contract.instruction_address(),
            entry_contract.execution_mode(),
            cycle_count,
        );
    }

    fn record_prepared_static_entry_runtime_cycle_floor_for_execution_address(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        cycle_count: u32,
    ) {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .record_prepared_static_entry_runtime_cycle_floor(instruction_address, execution_mode, cycle_count);
    }

    pub(super) fn record_prepared_static_entry_runtime_cycle_floor_for_entry_contract(
        &mut self,
        entry_contract: &GbaMachineArm7tdmiPreparedStaticEntryContract,
        cycle_count: u32,
    ) {
        self.record_prepared_static_entry_runtime_cycle_floor_for_execution_address(
            entry_contract.instruction_address(),
            entry_contract.execution_mode(),
            cycle_count,
        );
    }

    #[cfg(test)]
    pub(super) fn clear_static_prepared_memory_payload_lookup_for_test(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .clear_static_prepared_memory_payload_lookup_for_test(execution_mode);
    }

    pub(super) fn prepared_direct_memory_effect_payload_for_payload_handle(
        &self,
        payload_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .prepared_direct_memory_effect_payload_for_handle(payload_handle)
    }

    #[cfg(test)]
    pub(super) fn prepared_register_effect_payload_for_execution_address(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiPreparedRegisterEffectPayload {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .prepared_register_effect_payload(instruction_address, execution_mode)
    }

    pub(super) fn prepared_register_effect_payload_for_payload_handle(
        &self,
        payload_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiPreparedRegisterEffectPayload {
        self.arm7tdmi_block_store
            .executable_effect_blocks
            .prepared_register_effect_payload_for_handle(payload_handle)
    }

    pub(super) fn executable_effect_block_runs_for_active_tail_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns {
        let execution_block_handle =
            self.execution_block_handle_for_execution_address(active_block_tail_cursor.instruction_address(), active_block_tail_cursor.execution_mode());
        let stored_runs = self.execution_block_for_execution_block_handle(execution_block_handle);
        let register_tape = self.register_tape_effect_block_run_for_active_tail_cursor(active_block_tail_cursor, stored_runs.register_tape());
        let bulk_memory_plan = self
            .arm7tdmi_block_store
            .static_bulk_memory_plan(active_block_tail_cursor.instruction_address(), active_block_tail_cursor.execution_mode());
        let carried_runtime_safe_op_count = active_block_tail_cursor
            .preproved_runtime_safe_run_op_count()
            .min(active_block_tail_cursor.remaining_runtime_safe_op_count());
        GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns::new(
            register_tape,
            bulk_memory_plan,
            register_tape
                .map(GbaMachineArm7tdmiExecutableEffectBlockRun::op_count)
                .unwrap_or_default()
                .max(carried_runtime_safe_op_count),
        )
    }

    fn register_tape_effect_block_run_for_active_tail_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        stored_run: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
    ) -> Option<GbaMachineArm7tdmiExecutableEffectBlockRun> {
        let local_run_limit = active_block_tail_cursor
            .remaining_register_only_run_op_count()
            .min(active_block_tail_cursor.remaining_runtime_safe_op_count());
        if local_run_limit == 0 {
            return None;
        }

        let carried_run_op_count = active_block_tail_cursor
            .preproved_runtime_safe_run_op_count()
            .min(local_run_limit);
        if carried_run_op_count != 0 {
            return GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(carried_run_op_count);
        }

        let executable_run = stored_run?;
        GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(executable_run.op_count().min(local_run_limit))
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
    block_handle: ArenaHandle,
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
                    block_handle,
                    attempted_compile,
                })
            }
            Arm7tdmiSharedRomBlockAccess::NegativeHit | Arm7tdmiSharedRomBlockAccess::Published(None) => {
                block_store.cache_block_handle(lane_selector, start_local_address, ArenaHandle::dummy())?;
                Ok(Arm7tdmiBlockCompileLookup {
                    block_handle: ArenaHandle::dummy(),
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
        block_store.cache_block_handle(lane_selector, start_local_address, ArenaHandle::dummy())?;
        block_store.reset_builder();
        return Ok(Arm7tdmiBlockCompileLookup {
            block_handle: ArenaHandle::dummy(),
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
    block_store.cache_block_handle(lane_selector, start_local_address, block_handle)?;
    block_store.cache_committed_block_handle_aliases(lane_selector, start_local_address, block_handle)?;
    Ok(Arm7tdmiBlockCompileLookup {
        block_handle,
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

fn invalidate_work_ram_lane_range(
    thumb_lane: &mut Arm7tdmiBlockLookupLane,
    arm_lane: &mut Arm7tdmiBlockLookupLane,
    local_address: u32,
    byte_count: u32,
    region_byte_count: u32,
) {
    if byte_count == 0 {
        return;
    }
    let first_byte_count = byte_count.min(region_byte_count.saturating_sub(local_address));
    thumb_lane.invalidate_local_address_range(local_address, first_byte_count);
    arm_lane.invalidate_local_address_range(local_address, first_byte_count);

    let remaining_byte_count = byte_count.saturating_sub(first_byte_count);
    if remaining_byte_count == 0 {
        return;
    }
    let wrapped_byte_count = remaining_byte_count.min(region_byte_count);
    thumb_lane.invalidate_local_address_range(0, wrapped_byte_count);
    arm_lane.invalidate_local_address_range(0, wrapped_byte_count);
}

#[cfg(test)]
#[path = "arm7tdmi_block_store_tests.rs"]
mod tests;
