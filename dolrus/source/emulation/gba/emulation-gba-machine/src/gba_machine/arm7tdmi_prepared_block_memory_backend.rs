use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmBlockDataTransferRegisterWalkPlan, Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::{
    ThumbDataProcessingEffect, apply_thumb_compare_immediate_effect, apply_thumb_subtract_immediate_effect, prepare_program_counter_for_control_transfer,
    should_execute_arm_opcode,
};
use emulation_common_effect_graph_representations::{EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_block_transfer_address::{
    checked_block_transfer_word_address, checked_thumb_block_transfer_word_address, direct_safe_arm_block_transfer_start_address,
    direct_safe_arm_block_transfer_writeback_value, trusted_block_transfer_word_address, trusted_thumb_block_transfer_word_address,
};
use super::arm7tdmi_block_transfer_execution_plan::GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet;
use super::arm7tdmi_block_transfer_surface_set::{
    empty_direct_safe_arm_block_transfer_load_proofs, empty_direct_safe_arm_block_transfer_store_surfaces,
    empty_direct_safe_thumb_block_transfer_store_surfaces,
};
use super::arm7tdmi_decode_cache::{CachedDecodedInstruction, DecodedHandlerKind};
use super::arm7tdmi_instruction_addressing::{advance_program_counter_for_sequential_execution, advance_program_counter_for_sequential_execution_count};
use super::arm7tdmi_instruction_addressing::{static_instruction_address_for_op, static_instruction_fetch_timing_plan};
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;
use super::arm7tdmi_safe_io_store::{safe_io_thumb_store_requires_post_instruction_dma_service, safe_io_thumb_store_requires_runtime_flush_after_store};
use super::arm7tdmi_store_value::direct_safe_arm_store_value;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiGamePakPrefetchState, GbaMachineArm7tdmiInstructionCycleCounter,
    GbaMachineArm7tdmiInstructionFetchTimingPlan, GbaMachineArm7tdmiTimingSurface, direct_safe_load_block_transfer_materialized_instruction_timing_outcome,
    direct_safe_load_single_word_block_transfer_materialized_instruction_timing_outcome,
    direct_safe_store_block_transfer_materialized_instruction_timing_outcome,
    direct_safe_store_single_word_block_transfer_materialized_instruction_timing_outcome, register_only_materialized_instruction_timing_outcome,
};
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason, GbaMachineArm7tdmiPreparedEffectBlockEntryClass,
    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason,
};

const ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT: usize = 16;
const THUMB_BLOCK_DATA_TRANSFER_TARGET_MASK: u32 = 0xFFFF_FFFE;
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
#[cfg(any(test, debug_assertions))]
const THUMB_BLOCK_TRANSFER_OPCODE_MASK: u16 = 0xF800;
#[cfg(any(test, debug_assertions))]
const THUMB_LOAD_MULTIPLE_OPCODE_BITS: u16 = 0xC800;
#[cfg(any(test, debug_assertions))]
const THUMB_STORE_MULTIPLE_OPCODE_BITS: u16 = 0xC000;
const PREPARED_THUMB_DYNAMIC_BLOCK_LOOP_CONTINUATION_MIN_CYCLE_COUNT: u32 = 32;
const ARM_BLOCK_TRANSFER_FACT_READS: u8 = 1 << 0;
const ARM_BLOCK_TRANSFER_FACT_WRITES: u8 = 1 << 1;
const ARM_BLOCK_TRANSFER_FACT_INCREMENTS_ADDRESS: u8 = 1 << 2;
const ARM_BLOCK_TRANSFER_FACT_PRE_INDEXES: u8 = 1 << 3;
const ARM_BLOCK_TRANSFER_FACT_WRITES_BACK: u8 = 1 << 4;
const THUMB_BLOCK_TRANSFER_FACT_READS: u8 = 1 << 0;
const THUMB_BLOCK_TRANSFER_FACT_WRITES: u8 = 1 << 1;
const THUMB_BLOCK_TRANSFER_FACT_INCREMENTS_ADDRESS: u8 = 1 << 2;
const THUMB_BLOCK_TRANSFER_FACT_PRE_INDEXES: u8 = 1 << 3;
const THUMB_BLOCK_TRANSFER_FACT_WRITES_BACK: u8 = 1 << 4;
const THUMB_BLOCK_TRANSFER_FACT_LOADS_PROGRAM_COUNTER: u8 = 1 << 5;

pub(in crate::gba_machine) enum GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt {
    Executed(GbaMachineArm7tdmiActiveBlockTailRunStep),
    Rejected(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason),
    Declined,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunContract {
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    facts: GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunFacts,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunContract {
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    facts: GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunFacts,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticThumbLoadMultipleRunContract {
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    exit_contract: EffectGraphPreparedExitContract,
    facts: GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleRunContract {
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    exit_contract: EffectGraphPreparedExitContract,
    facts: GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunFacts {
    base_register_index_plus_one: u8,
    data_register_mask: u16,
    transfer_word_count: u8,
    flags: u8,
}

impl GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunFacts {
    fn from_memory_effect_layout(memory_effect_layout: EffectGraphMemoryEffectLayout) -> Self {
        if !memory_effect_layout.is_block_effect()
            || memory_effect_layout.is_read_effect() == memory_effect_layout.is_write_effect()
            || memory_effect_layout.access_byte_width() != 4
            || memory_effect_layout.transfer_count() == 0
            || memory_effect_layout.transfer_count() > u32::from(ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT as u8)
            || memory_effect_layout.source_start_offset() != 0
            || memory_effect_layout.destination_start_offset() != 0
            || memory_effect_layout.data_register_mask() == 0
            || memory_effect_layout.data_register_mask() & (1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0
        {
            return Self::default();
        }
        let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
            return Self::default();
        };
        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return Self::default();
        };
        if source_base_register_index != destination_base_register_index || source_base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return Self::default();
        }
        if memory_effect_layout.is_read_effect()
            && memory_effect_layout.block_transfer_writes_back()
            && memory_effect_layout.data_register_mask() & (1u16 << source_base_register_index) != 0
        {
            return Self::default();
        }
        let Ok(transfer_word_count) = u8::try_from(memory_effect_layout.transfer_count()) else {
            return Self::default();
        };
        let register_walk_plan = Arm7tdmiArmBlockDataTransferRegisterWalkPlan::new(memory_effect_layout.data_register_mask());
        if register_walk_plan.register_count() != transfer_word_count {
            return Self::default();
        }
        for transfer_index in 0..transfer_word_count {
            let Ok(register_index) = u8::try_from(register_walk_plan.register_index_at(transfer_index)) else {
                return Self::default();
            };
            if memory_effect_layout.ordered_data_register_index(u32::from(transfer_index)) != Some(register_index) {
                return Self::default();
            }
        }

        let mut flags = 0_u8;
        if memory_effect_layout.is_read_effect() {
            flags |= ARM_BLOCK_TRANSFER_FACT_READS;
        }
        if memory_effect_layout.is_write_effect() {
            flags |= ARM_BLOCK_TRANSFER_FACT_WRITES;
        }
        if memory_effect_layout.block_transfer_increments_address() {
            flags |= ARM_BLOCK_TRANSFER_FACT_INCREMENTS_ADDRESS;
        }
        if memory_effect_layout.block_transfer_pre_indexes() {
            flags |= ARM_BLOCK_TRANSFER_FACT_PRE_INDEXES;
        }
        if memory_effect_layout.block_transfer_writes_back() {
            flags |= ARM_BLOCK_TRANSFER_FACT_WRITES_BACK;
        }

        Self {
            base_register_index_plus_one: source_base_register_index + 1,
            data_register_mask: memory_effect_layout.data_register_mask(),
            transfer_word_count,
            flags,
        }
    }

    pub(in crate::gba_machine) const fn is_valid(self) -> bool {
        self.base_register_index_plus_one != 0 && self.transfer_word_count != 0 && self.data_register_mask != 0
    }

    pub(in crate::gba_machine) const fn base_register_index(self) -> u8 {
        self.base_register_index_plus_one.saturating_sub(1)
    }

    pub(in crate::gba_machine) const fn data_register_mask(self) -> u16 {
        self.data_register_mask
    }

    pub(in crate::gba_machine) const fn transfer_word_count(self) -> u8 {
        self.transfer_word_count
    }

    pub(in crate::gba_machine) const fn transfer_byte_count(self) -> u32 {
        (self.transfer_word_count as u32) * 4
    }

    const fn has_flag(
        self,
        flag: u8,
    ) -> bool {
        self.flags & flag != 0
    }

    const fn is_read_only(self) -> bool {
        self.has_flag(ARM_BLOCK_TRANSFER_FACT_READS) && !self.has_flag(ARM_BLOCK_TRANSFER_FACT_WRITES)
    }

    const fn is_write_only(self) -> bool {
        self.has_flag(ARM_BLOCK_TRANSFER_FACT_WRITES) && !self.has_flag(ARM_BLOCK_TRANSFER_FACT_READS)
    }

    const fn block_transfer_increments_address(self) -> bool {
        self.has_flag(ARM_BLOCK_TRANSFER_FACT_INCREMENTS_ADDRESS)
    }

    const fn block_transfer_pre_indexes(self) -> bool {
        self.has_flag(ARM_BLOCK_TRANSFER_FACT_PRE_INDEXES)
    }

    const fn block_transfer_writes_back(self) -> bool {
        self.has_flag(ARM_BLOCK_TRANSFER_FACT_WRITES_BACK)
    }

    pub(in crate::gba_machine) fn with_entry_contract(
        self,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunContract> {
        if !self.is_valid() || entry_contract.max_cycle_count() == 0 || entry_contract.op_count() != 1 {
            return None;
        }
        Some(GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunContract { entry_contract, facts: self })
    }

    fn matches_current_instruction(
        self,
        cached_decoded_instruction: CachedDecodedInstruction,
    ) -> bool {
        if cached_decoded_instruction.handler_kind != DecodedHandlerKind::ArmBlockDataTransfer {
            return false;
        }
        let opcode_bits = cached_decoded_instruction.raw_opcode_bits;
        if opcode_bits & ARM_BLOCK_DATA_TRANSFER_CLASS_MASK != ARM_BLOCK_DATA_TRANSFER_CLASS_BITS
            || opcode_bits & ARM_BLOCK_DATA_TRANSFER_SPECIAL_REGISTER_BANK_BIT != 0
        {
            return false;
        }
        let opcode_base_register_index = ((opcode_bits & ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_MASK) >> ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_SHIFT) as u8;
        opcode_base_register_index == self.base_register_index()
            && (opcode_bits & ARM_BLOCK_DATA_TRANSFER_REGISTER_LIST_MASK) as u16 == self.data_register_mask()
            && (opcode_bits & ARM_BLOCK_DATA_TRANSFER_LOAD_BIT != 0) == self.is_read_only()
            && (opcode_bits & ARM_BLOCK_DATA_TRANSFER_INCREMENT_ADDRESS_BIT != 0) == self.block_transfer_increments_address()
            && (opcode_bits & ARM_BLOCK_DATA_TRANSFER_PRE_INDEX_BIT != 0) == self.block_transfer_pre_indexes()
            && (opcode_bits & ARM_BLOCK_DATA_TRANSFER_WRITEBACK_BIT != 0) == self.block_transfer_writes_back()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts {
    base_register_index_plus_one: u8,
    data_register_mask: u16,
    transfer_word_count: u8,
    flags: u8,
    store_loop_control_effect: GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleLoopControlEffect,
}

impl GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts {
    fn from_memory_effect_layout(memory_effect_layout: EffectGraphMemoryEffectLayout) -> Self {
        if !memory_effect_layout.is_block_effect()
            || memory_effect_layout.is_read_effect() == memory_effect_layout.is_write_effect()
            || memory_effect_layout.access_byte_width() != 4
            || memory_effect_layout.transfer_count() == 0
            || memory_effect_layout.transfer_count() > 8
            || memory_effect_layout.source_start_offset() != 0
            || memory_effect_layout.destination_start_offset() != 0
            || memory_effect_layout.data_register_mask() == 0
        {
            return Self::default();
        }

        let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
            return Self::default();
        };
        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return Self::default();
        };
        if source_base_register_index != destination_base_register_index || source_base_register_index >= 16 {
            return Self::default();
        }
        let Ok(transfer_word_count) = u8::try_from(memory_effect_layout.transfer_count()) else {
            return Self::default();
        };
        let register_walk_plan = Arm7tdmiThumbBlockDataTransferRegisterWalkPlan::new(memory_effect_layout.data_register_mask());
        if register_walk_plan.register_count() != transfer_word_count {
            return Self::default();
        }
        for transfer_index in 0..transfer_word_count {
            let register_index = register_walk_plan.register_index_at(transfer_index) as u8;
            if memory_effect_layout.ordered_data_register_index(u32::from(transfer_index)) != Some(register_index) {
                return Self::default();
            }
        }

        let mut flags = 0_u8;
        if memory_effect_layout.is_read_effect() {
            flags |= THUMB_BLOCK_TRANSFER_FACT_READS;
        }
        if memory_effect_layout.is_write_effect() {
            flags |= THUMB_BLOCK_TRANSFER_FACT_WRITES;
        }
        if memory_effect_layout.block_transfer_increments_address() {
            flags |= THUMB_BLOCK_TRANSFER_FACT_INCREMENTS_ADDRESS;
        }
        if memory_effect_layout.block_transfer_pre_indexes() {
            flags |= THUMB_BLOCK_TRANSFER_FACT_PRE_INDEXES;
        }
        if memory_effect_layout.block_transfer_writes_back() {
            flags |= THUMB_BLOCK_TRANSFER_FACT_WRITES_BACK;
        }
        if memory_effect_layout.data_register_mask() & (1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0 {
            flags |= THUMB_BLOCK_TRANSFER_FACT_LOADS_PROGRAM_COUNTER;
        }

        Self {
            base_register_index_plus_one: source_base_register_index + 1,
            data_register_mask: memory_effect_layout.data_register_mask(),
            transfer_word_count,
            flags,
            store_loop_control_effect: GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleLoopControlEffect::default(),
        }
    }

    pub(in crate::gba_machine) const fn is_valid(self) -> bool {
        self.base_register_index_plus_one != 0 && self.transfer_word_count != 0 && self.data_register_mask != 0
    }

    pub(in crate::gba_machine) const fn base_register_index(self) -> u8 {
        self.base_register_index_plus_one.saturating_sub(1)
    }

    pub(in crate::gba_machine) const fn data_register_mask(self) -> u16 {
        self.data_register_mask
    }

    pub(in crate::gba_machine) const fn transfer_word_count(self) -> u8 {
        self.transfer_word_count
    }

    pub(in crate::gba_machine) const fn transfer_byte_count(self) -> u32 {
        (self.transfer_word_count as u32) * 4
    }

    const fn has_flag(
        self,
        flag: u8,
    ) -> bool {
        self.flags & flag != 0
    }

    pub(in crate::gba_machine) const fn is_read_only(self) -> bool {
        self.has_flag(THUMB_BLOCK_TRANSFER_FACT_READS) && !self.has_flag(THUMB_BLOCK_TRANSFER_FACT_WRITES)
    }

    pub(in crate::gba_machine) const fn is_write_only(self) -> bool {
        self.has_flag(THUMB_BLOCK_TRANSFER_FACT_WRITES) && !self.has_flag(THUMB_BLOCK_TRANSFER_FACT_READS)
    }

    pub(in crate::gba_machine) const fn block_transfer_increments_address(self) -> bool {
        self.has_flag(THUMB_BLOCK_TRANSFER_FACT_INCREMENTS_ADDRESS)
    }

    pub(in crate::gba_machine) const fn block_transfer_pre_indexes(self) -> bool {
        self.has_flag(THUMB_BLOCK_TRANSFER_FACT_PRE_INDEXES)
    }

    pub(in crate::gba_machine) const fn block_transfer_writes_back(self) -> bool {
        self.has_flag(THUMB_BLOCK_TRANSFER_FACT_WRITES_BACK)
    }

    pub(in crate::gba_machine) const fn loads_program_counter(self) -> bool {
        self.has_flag(THUMB_BLOCK_TRANSFER_FACT_LOADS_PROGRAM_COUNTER)
    }

    pub(in crate::gba_machine) const fn has_store_loop_control_effect(self) -> bool {
        self.store_loop_control_effect.has_control_effect()
    }

    const fn with_store_loop_control_effect(
        self,
        store_loop_control_effect: GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleLoopControlEffect,
    ) -> Self {
        Self {
            store_loop_control_effect,
            ..self
        }
    }

    pub(in crate::gba_machine) const fn with_thumb_store_multiple_entry_contract(
        self,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleRunContract> {
        if !self.is_valid()
            || !self.is_write_only()
            || !self.block_transfer_writes_back()
            || entry_contract.max_cycle_count() == 0
            || entry_contract.op_count() == 0
        {
            return None;
        }
        let base_register_index = self.base_register_index();
        let data_register_mask = self.data_register_mask();
        let is_store_multiple =
            base_register_index <= 7 && self.block_transfer_increments_address() && !self.block_transfer_pre_indexes() && data_register_mask & !0x00FF == 0;
        let is_push = base_register_index == ARM_STACK_POINTER_REGISTER_INDEX as u8
            && !self.block_transfer_increments_address()
            && self.block_transfer_pre_indexes()
            && data_register_mask & !((1u16 << 14) | 0x00FF) == 0;
        if !is_store_multiple && !is_push {
            return None;
        }
        let loop_control_op_count = entry_contract.op_count().saturating_sub(1);
        if !matches!(loop_control_op_count, 0 | 1)
            || (loop_control_op_count == 1 && (!self.has_store_loop_control_effect() || !exit_contract.has_dynamic_exit()))
        {
            return None;
        }
        Some(GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleRunContract {
            entry_contract,
            exit_contract,
            facts: self,
        })
    }

    pub(in crate::gba_machine) const fn with_thumb_load_multiple_entry_contract(
        self,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticThumbLoadMultipleRunContract> {
        if !self.is_valid()
            || !self.is_read_only()
            || !self.block_transfer_increments_address()
            || self.block_transfer_pre_indexes()
            || entry_contract.max_cycle_count() == 0
            || entry_contract.op_count() != 1
        {
            return None;
        }
        let base_register_index = self.base_register_index();
        let data_register_mask = self.data_register_mask();
        let loads_program_counter = self.loads_program_counter();
        let is_load_multiple = !loads_program_counter && base_register_index <= 7 && data_register_mask & !0x00FF == 0;
        let is_pop =
            base_register_index == ARM_STACK_POINTER_REGISTER_INDEX as u8 && data_register_mask & !((1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) | 0x00FF) == 0;
        if (!is_load_multiple && !is_pop) || (self.block_transfer_writes_back() && data_register_mask & (1u16 << base_register_index) != 0) {
            return None;
        }
        Some(GbaMachineArm7tdmiPreparedStaticThumbLoadMultipleRunContract {
            entry_contract,
            exit_contract,
            facts: self,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunFacts {
    exit_contract: EffectGraphPreparedExitContract,
    source_base_register_index: u8,
    destination_base_register_index: u8,
    data_register_index: u8,
    transfer_word_count: u16,
    transfer_byte_count: u32,
    pair_op_count: u16,
    last_body_instruction_address: u32,
    copy_loop_control_effects: GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterCopyLoopControlEffects,
}

impl GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunFacts {
    pub(in crate::gba_machine) const fn is_valid(self) -> bool {
        self.transfer_word_count != 0 && self.pair_op_count != 0
    }

    pub(in crate::gba_machine) const fn source_base_register_index(self) -> u8 {
        self.source_base_register_index
    }

    pub(in crate::gba_machine) const fn destination_base_register_index(self) -> u8 {
        self.destination_base_register_index
    }

    pub(in crate::gba_machine) const fn data_register_index(self) -> u8 {
        self.data_register_index
    }

    pub(in crate::gba_machine) const fn transfer_word_count(self) -> u16 {
        self.transfer_word_count
    }

    pub(in crate::gba_machine) const fn pair_op_count(self) -> u16 {
        self.pair_op_count
    }

    pub(in crate::gba_machine) const fn is_copy_loop(self) -> bool {
        self.is_valid() && self.copy_loop_control_effects.has_control_effects()
    }

    pub(in crate::gba_machine) fn with_entry_contract(
        self,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunContract> {
        if !self.is_valid() || !matches!(entry_contract.execution_mode(), ArmExecutionMode::Thumb) || entry_contract.max_cycle_count() == 0 {
            return None;
        }
        Some(GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunContract { entry_contract, facts: self })
    }
}

impl GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunContract {
    #[inline(always)]
    fn instruction_address_for_copy_op_index(
        self,
        op_index: u16,
    ) -> u32 {
        self.entry_contract
            .instruction_address()
            .wrapping_add(u32::from(op_index).wrapping_mul(ArmExecutionMode::Thumb.instruction_width_bytes()))
    }

    #[inline(always)]
    fn instruction_fetch_timing_plan_for_copy_op_index(
        self,
        op_index: u16,
    ) -> GbaMachineArm7tdmiInstructionFetchTimingPlan {
        if op_index == 0 {
            return self.entry_contract.instruction_fetch_timing_plan();
        }
        static_instruction_fetch_timing_plan(self.instruction_address_for_copy_op_index(op_index), ArmExecutionMode::Thumb)
    }
}

const fn prepared_thumb_dynamic_block_loop_has_continuation_budget(
    total_cycle_count: u32,
    max_cycle_count: u32,
) -> bool {
    total_cycle_count.saturating_add(PREPARED_THUMB_DYNAMIC_BLOCK_LOOP_CONTINUATION_MIN_CYCLE_COUNT) <= max_cycle_count
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleLoopControlEffect {
    loop_register_index_plus_one: u8,
    subtract_immediate: u8,
}

impl GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleLoopControlEffect {
    const fn new(
        loop_register_index: usize,
        subtract_immediate: u8,
    ) -> Option<Self> {
        if loop_register_index >= 16 {
            return None;
        }
        Some(Self {
            loop_register_index_plus_one: loop_register_index as u8 + 1,
            subtract_immediate,
        })
    }

    const fn has_control_effect(self) -> bool {
        self.loop_register_index_plus_one != 0
    }

    const fn effect(self) -> Option<ThumbDataProcessingEffect> {
        if !self.has_control_effect() {
            return None;
        }
        Some(ThumbDataProcessingEffect::SubtractImmediate {
            register_index: self.loop_register_index_plus_one.saturating_sub(1) as usize,
            immediate: self.subtract_immediate,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterCopyLoopControlEffects {
    loop_register_index_plus_one: u8,
    subtract_immediate: u8,
    compare_immediate: u8,
}

impl GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterCopyLoopControlEffects {
    const fn new(
        loop_register_index: usize,
        subtract_immediate: u8,
        compare_immediate: u8,
    ) -> Option<Self> {
        if loop_register_index >= 16 {
            return None;
        }
        Some(Self {
            loop_register_index_plus_one: loop_register_index as u8 + 1,
            subtract_immediate,
            compare_immediate,
        })
    }

    const fn has_control_effects(self) -> bool {
        self.loop_register_index_plus_one != 0
    }

    const fn loop_register_index(self) -> usize {
        self.loop_register_index_plus_one.saturating_sub(1) as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticThumbCopyLoopControlTailRunOutcome {
    total_cycle_count: u32,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    last_instruction_address: Option<u32>,
    executed_instruction_count: u32,
    completed_copy_body: bool,
}

fn execute_prepared_static_thumb_copy_loop_control_tail(
    copy_run_contract: GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunContract,
    pair_op_count: u16,
    control_effects: GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterCopyLoopControlEffects,
    working_register_file: &mut ArmRegisterFile,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    total_cycle_count: u32,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
) -> Result<GbaMachineArm7tdmiPreparedStaticThumbCopyLoopControlTailRunOutcome, DolrusError> {
    let run_contract = copy_run_contract.entry_contract;
    let loop_register_index = control_effects.loop_register_index();
    let subtract_instruction_address = copy_run_contract.instruction_address_for_copy_op_index(pair_op_count);
    let subtract_timing_plan = copy_run_contract.instruction_fetch_timing_plan_for_copy_op_index(pair_op_count);
    let subtract_timing_outcome = register_only_materialized_instruction_timing_outcome(
        GbaMachineArm7tdmiFetchKind::Sequential,
        subtract_instruction_address,
        subtract_timing_plan,
        game_pak_prefetch_state,
        timing_surface,
        0,
    )?;
    let subtract_cycle_count = subtract_timing_outcome.total_cycle_count();
    if subtract_cycle_count == 0 {
        return Err(DolrusError::new(
            "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb copy-loop subtract control instruction",
        ));
    }
    let total_cycle_count_after_subtract = total_cycle_count
        .checked_add(subtract_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine prepared Thumb copy-loop subtract control cycle count overflowed"))?;
    if total_cycle_count_after_subtract > run_contract.max_cycle_count() {
        return Ok(GbaMachineArm7tdmiPreparedStaticThumbCopyLoopControlTailRunOutcome {
            total_cycle_count,
            game_pak_prefetch_state,
            last_instruction_address: None,
            executed_instruction_count: 0,
            completed_copy_body: false,
        });
    }

    let game_pak_prefetch_state_after_subtract = subtract_timing_outcome.game_pak_prefetch_state();
    let compare_op_index = pair_op_count
        .checked_add(1)
        .ok_or_else(|| DolrusError::new("gba machine prepared Thumb copy-loop compare control op index overflowed"))?;
    let compare_instruction_address = copy_run_contract.instruction_address_for_copy_op_index(compare_op_index);
    let compare_timing_plan = copy_run_contract.instruction_fetch_timing_plan_for_copy_op_index(compare_op_index);
    let compare_timing_outcome = register_only_materialized_instruction_timing_outcome(
        GbaMachineArm7tdmiFetchKind::Sequential,
        compare_instruction_address,
        compare_timing_plan,
        game_pak_prefetch_state_after_subtract,
        timing_surface,
        0,
    )?;
    let compare_cycle_count = compare_timing_outcome.total_cycle_count();
    if compare_cycle_count == 0 {
        return Err(DolrusError::new(
            "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb copy-loop compare control instruction",
        ));
    }
    let total_cycle_count_after_compare = total_cycle_count_after_subtract
        .checked_add(compare_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine prepared Thumb copy-loop compare control cycle count overflowed"))?;

    if total_cycle_count_after_compare > run_contract.max_cycle_count() {
        apply_thumb_subtract_immediate_effect(working_register_file, loop_register_index, control_effects.subtract_immediate)?;
        advance_program_counter_for_sequential_execution(working_register_file, run_contract.execution_mode())?;
        return Ok(GbaMachineArm7tdmiPreparedStaticThumbCopyLoopControlTailRunOutcome {
            total_cycle_count: total_cycle_count_after_subtract,
            game_pak_prefetch_state: game_pak_prefetch_state_after_subtract,
            last_instruction_address: Some(subtract_instruction_address),
            executed_instruction_count: 1,
            completed_copy_body: false,
        });
    }

    apply_thumb_subtract_immediate_effect(working_register_file, loop_register_index, control_effects.subtract_immediate)?;
    apply_thumb_compare_immediate_effect(working_register_file, loop_register_index, control_effects.compare_immediate)?;
    advance_program_counter_for_sequential_execution_count(working_register_file, run_contract.execution_mode(), 2)?;

    Ok(GbaMachineArm7tdmiPreparedStaticThumbCopyLoopControlTailRunOutcome {
        total_cycle_count: total_cycle_count_after_compare,
        game_pak_prefetch_state: compare_timing_outcome.game_pak_prefetch_state(),
        last_instruction_address: Some(compare_instruction_address),
        executed_instruction_count: 2,
        completed_copy_body: true,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg(any(test, debug_assertions))]
struct ThumbSingleRegisterBlockTransferShape {
    base_register_index: u8,
    data_register_index: u8,
}

#[cfg(any(test, debug_assertions))]
fn thumb_single_register_block_transfer_shape(
    opcode: u16,
    expected_opcode_bits: u16,
) -> Option<ThumbSingleRegisterBlockTransferShape> {
    if opcode & THUMB_BLOCK_TRANSFER_OPCODE_MASK != expected_opcode_bits {
        return None;
    }
    let register_mask = opcode & 0x00FF;
    if register_mask.count_ones() != 1 {
        return None;
    }
    let base_register_index = ((opcode >> 8) & 0x7) as u8;
    let data_register_index = register_mask.trailing_zeros() as u8;
    if base_register_index == data_register_index {
        return None;
    }
    Some(ThumbSingleRegisterBlockTransferShape {
        base_register_index,
        data_register_index,
    })
}

impl GbaMachine {
    fn reject_prepared_block_memory_runtime_guard(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        reason: GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason,
        guarded_address: Option<u32>,
    ) -> GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt {
        self.arm7tdmi_performance_counters
            .record_prepared_block_memory_runtime_guard(reason, run_contract.instruction_address(), guarded_address);
        GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard)
    }

    fn record_prepared_block_memory_runtime_cycle_floor(
        &mut self,
        run_contract: &GbaMachineArm7tdmiPreparedStaticEntryContract,
        cycle_count: u32,
    ) {
        self.record_prepared_static_entry_runtime_cycle_floor_for_entry_contract(run_contract, cycle_count);
    }

    fn static_prepared_thumb_opcode_bits_for_static_op_index(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_index: u16,
    ) -> Option<u16> {
        let instruction_address = static_instruction_address_for_op(instruction_address, execution_mode, u32::from(op_index)).ok()?;
        self.memory_map
            .load_common_visible_rom_opcode_bits(instruction_address, Arm7tdmiMemoryAccessWidth::Halfword)
            .ok()
            .map(|opcode_bits| opcode_bits as u16)
    }

    pub(in crate::gba_machine) fn prepared_static_arm_block_transfer_run_facts(
        &self,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
    ) -> GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunFacts {
        self.prepared_static_arm_block_transfer_run_facts_with_diagnostics_policy(execution_mode, op_count, memory_effect_layout, false)
    }

    pub(in crate::gba_machine) fn prepared_static_arm_block_transfer_run_facts_for_execution_block_payload_import(
        &self,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
    ) -> GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunFacts {
        self.prepared_static_arm_block_transfer_run_facts_with_diagnostics_policy(execution_mode, op_count, memory_effect_layout, true)
    }

    fn prepared_static_arm_block_transfer_run_facts_with_diagnostics_policy(
        &self,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        ignore_execution_diagnostics: bool,
    ) -> GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunFacts {
        if (!ignore_execution_diagnostics && self.execution_diagnostics_enabled()) || execution_mode != ArmExecutionMode::Arm || op_count != 1 {
            return GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunFacts::default();
        }
        GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunFacts::from_memory_effect_layout(memory_effect_layout)
    }

    pub(in crate::gba_machine) fn prepared_static_thumb_block_transfer_run_facts(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts {
        self.prepared_static_thumb_block_transfer_run_facts_with_diagnostics_policy(
            instruction_address,
            execution_mode,
            op_count,
            memory_effect_layout,
            exit_contract,
            false,
        )
    }

    pub(in crate::gba_machine) fn prepared_static_thumb_block_transfer_run_facts_for_execution_block_payload_import(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts {
        self.prepared_static_thumb_block_transfer_run_facts_with_diagnostics_policy(
            instruction_address,
            execution_mode,
            op_count,
            memory_effect_layout,
            exit_contract,
            true,
        )
    }

    fn prepared_static_thumb_block_transfer_run_facts_with_diagnostics_policy(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        ignore_execution_diagnostics: bool,
    ) -> GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts {
        if (!ignore_execution_diagnostics && self.execution_diagnostics_enabled()) || execution_mode != ArmExecutionMode::Thumb || op_count == 0 {
            return GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts::default();
        }
        let block_transfer_facts = GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts::from_memory_effect_layout(memory_effect_layout);
        if !block_transfer_facts.is_valid() || !block_transfer_facts.is_write_only() {
            return block_transfer_facts;
        }

        let loop_control_op_count = op_count.saturating_sub(1);
        if !matches!(loop_control_op_count, 0 | 1) || (loop_control_op_count == 1 && !exit_contract.has_dynamic_exit()) {
            return GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts::default();
        }
        if loop_control_op_count == 0 {
            return block_transfer_facts;
        }
        let Some(subtract_opcode_bits) = self.static_prepared_thumb_opcode_bits_for_static_op_index(instruction_address, execution_mode, 1) else {
            return GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts::default();
        };
        let Some(ThumbDataProcessingEffect::SubtractImmediate { register_index, immediate }) =
            ThumbDataProcessingEffect::from_opcode_bits(subtract_opcode_bits)
        else {
            return GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts::default();
        };
        if u32::from(immediate) != block_transfer_facts.transfer_byte_count()
            || register_index == usize::from(block_transfer_facts.base_register_index())
            || block_transfer_facts.data_register_mask() & (1u16 << register_index) != 0
        {
            return GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts::default();
        }
        let Some(store_loop_control_effect) = GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleLoopControlEffect::new(register_index, immediate) else {
            return GbaMachineArm7tdmiPreparedStaticThumbBlockTransferRunFacts::default();
        };
        block_transfer_facts.with_store_loop_control_effect(store_loop_control_effect)
    }

    pub(in crate::gba_machine) fn prepared_static_thumb_single_register_block_copy_run_facts(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunFacts> {
        self.prepared_static_thumb_single_register_block_copy_run_facts_with_diagnostics_policy(
            instruction_address,
            execution_mode,
            op_count,
            memory_effect_layout,
            exit_contract,
            false,
        )
    }

    pub(in crate::gba_machine) fn prepared_static_thumb_single_register_block_copy_run_facts_for_execution_block_payload_import(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunFacts> {
        self.prepared_static_thumb_single_register_block_copy_run_facts_with_diagnostics_policy(
            instruction_address,
            execution_mode,
            op_count,
            memory_effect_layout,
            exit_contract,
            true,
        )
    }

    fn prepared_static_thumb_single_register_block_copy_run_facts_with_diagnostics_policy(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        ignore_execution_diagnostics: bool,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunFacts> {
        let pair_op_count = u16::try_from(memory_effect_layout.transfer_count().saturating_mul(2)).ok()?;
        if op_count < pair_op_count {
            return None;
        }
        let loop_control_op_count = op_count - pair_op_count;
        if (!ignore_execution_diagnostics && self.execution_diagnostics_enabled())
            || execution_mode != ArmExecutionMode::Thumb
            || op_count < 2
            || !memory_effect_layout.is_known()
            || memory_effect_layout.is_block_effect()
            || !memory_effect_layout.is_read_effect()
            || !memory_effect_layout.is_write_effect()
            || memory_effect_layout.access_byte_width() != 4
            || !matches!(loop_control_op_count, 0 | 2)
            || (loop_control_op_count == 2 && !exit_contract.has_dynamic_exit())
            || memory_effect_layout.source_start_offset() != 0
            || memory_effect_layout.destination_start_offset() != 0
        {
            return None;
        }

        let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
            return None;
        };
        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return None;
        };
        let Some(data_register_index) = memory_effect_layout.data_register_index() else {
            return None;
        };
        if source_base_register_index == destination_base_register_index
            || data_register_index == source_base_register_index
            || data_register_index == destination_base_register_index
            || memory_effect_layout.data_register_mask() != (1u16 << data_register_index)
        {
            return None;
        }

        #[cfg(any(test, debug_assertions))]
        {
            for pair_index in 0..pair_op_count / 2 {
                let Some(load_opcode_bits) = self.static_prepared_thumb_opcode_bits_for_static_op_index(instruction_address, execution_mode, pair_index * 2)
                else {
                    return None;
                };
                let Some(load_shape) = thumb_single_register_block_transfer_shape(load_opcode_bits, THUMB_LOAD_MULTIPLE_OPCODE_BITS) else {
                    return None;
                };
                let Some(store_opcode_bits) =
                    self.static_prepared_thumb_opcode_bits_for_static_op_index(instruction_address, execution_mode, pair_index * 2 + 1)
                else {
                    return None;
                };
                let Some(store_shape) = thumb_single_register_block_transfer_shape(store_opcode_bits, THUMB_STORE_MULTIPLE_OPCODE_BITS) else {
                    return None;
                };
                if load_shape.base_register_index != source_base_register_index
                    || store_shape.base_register_index != destination_base_register_index
                    || load_shape.data_register_index != data_register_index
                    || store_shape.data_register_index != data_register_index
                {
                    return None;
                }
            }
        }
        let copy_loop_control_effects = if loop_control_op_count == 2 {
            let Some(sub_opcode_bits) = self.static_prepared_thumb_opcode_bits_for_static_op_index(instruction_address, execution_mode, pair_op_count) else {
                return None;
            };
            let Some(cmp_opcode_bits) = self.static_prepared_thumb_opcode_bits_for_static_op_index(instruction_address, execution_mode, pair_op_count + 1)
            else {
                return None;
            };
            let Some(subtract_effect) = ThumbDataProcessingEffect::from_opcode_bits(sub_opcode_bits) else {
                return None;
            };
            let ThumbDataProcessingEffect::SubtractImmediate {
                register_index: subtract_register_index,
                immediate: subtract_immediate,
            } = subtract_effect
            else {
                return None;
            };
            let Some(compare_effect) = ThumbDataProcessingEffect::from_opcode_bits(cmp_opcode_bits) else {
                return None;
            };
            let ThumbDataProcessingEffect::CompareImmediate {
                register_index: compare_register_index,
                immediate: compare_immediate,
            } = compare_effect
            else {
                return None;
            };
            if subtract_register_index != compare_register_index || subtract_immediate <= compare_immediate {
                return None;
            }
            let loop_register_index = subtract_register_index;
            if loop_register_index == usize::from(source_base_register_index)
                || loop_register_index == usize::from(destination_base_register_index)
                || loop_register_index == usize::from(data_register_index)
            {
                return None;
            }
            let Some(copy_loop_control_effects) =
                GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterCopyLoopControlEffects::new(loop_register_index, subtract_immediate, compare_immediate)
            else {
                return None;
            };
            copy_loop_control_effects
        } else {
            GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterCopyLoopControlEffects::default()
        };

        let transfer_word_count = pair_op_count / 2;
        let transfer_byte_count = u32::from(transfer_word_count).checked_mul(4)?;
        let last_body_instruction_address =
            static_instruction_address_for_op(instruction_address, execution_mode, u32::from(pair_op_count.saturating_sub(1))).ok()?;

        Some(GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunFacts {
            exit_contract,
            source_base_register_index,
            destination_base_register_index,
            data_register_index,
            transfer_word_count,
            transfer_byte_count,
            pair_op_count,
            last_body_instruction_address,
            copy_loop_control_effects,
        })
    }

    pub(in crate::gba_machine) fn prepared_static_thumb_single_register_block_copy_run_contract(
        &self,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Result<Option<GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunContract>, DolrusError> {
        Ok(self
            .prepared_static_thumb_single_register_block_copy_run_facts(
                entry_contract.instruction_address(),
                entry_contract.execution_mode(),
                entry_contract.op_count(),
                memory_effect_layout,
                exit_contract,
            )
            .and_then(|copy_run_facts| copy_run_facts.with_entry_contract(entry_contract)))
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_thumb_single_register_block_copy_effect_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Result<GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt, DolrusError> {
        let Some(copy_run_contract) = self.prepared_static_thumb_single_register_block_copy_run_contract(run_contract, memory_effect_layout, exit_contract)?
        else {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
        };
        self.try_execute_prepared_static_thumb_single_register_block_copy_run_contract(copy_run_contract)
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_thumb_single_register_block_copy_run_contract(
        &mut self,
        copy_run_contract: GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunContract,
    ) -> Result<GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt, DolrusError> {
        let run_contract = copy_run_contract.entry_contract;
        if !run_contract.validate_current_execution(self)? {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
        }
        self.try_execute_prepared_static_thumb_single_register_block_copy_run_contract_after_current_execution_guard(copy_run_contract)
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_thumb_single_register_block_copy_run_contract_after_current_execution_guard(
        &mut self,
        copy_run_contract: GbaMachineArm7tdmiPreparedStaticThumbSingleRegisterBlockCopyRunContract,
    ) -> Result<GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt, DolrusError> {
        let run_contract = copy_run_contract.entry_contract;
        let copy_run_facts = copy_run_contract.facts;
        let source_base_register_index = copy_run_facts.source_base_register_index;
        let destination_base_register_index = copy_run_facts.destination_base_register_index;
        let data_register_index = copy_run_facts.data_register_index;
        let transfer_word_count = copy_run_facts.transfer_word_count();
        let transfer_byte_count = copy_run_facts.transfer_byte_count;
        let pair_op_count = copy_run_facts.pair_op_count();
        let loop_control_op_count = run_contract.op_count().saturating_sub(pair_op_count);
        let last_body_instruction_address = copy_run_facts.last_body_instruction_address;
        let copy_loop_control_effects = copy_run_facts.copy_loop_control_effects;
        let exit_contract = copy_run_facts.exit_contract;
        let max_cycle_count = run_contract.max_cycle_count();
        let mut source_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(source_base_register_index))?;
        let mut destination_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(destination_base_register_index))?;
        if source_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(source_address)
            || destination_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(destination_address)
        {
            let guarded_address = if source_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(source_address) {
                source_address
            } else {
                destination_address
            };
            return Ok(self.reject_prepared_block_memory_runtime_guard(
                run_contract,
                GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::CopyPairUnalignedAddress,
                Some(guarded_address),
            ));
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let initial_fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        if initial_fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), run_contract.instruction_address());
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut working_register_file = None;
        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        let mut executed_pair_count = 0u32;
        let mut requires_post_instruction_dma_service = false;
        let mut requires_runtime_flush_after_store = false;
        let mut first_load_fetch_kind = initial_fetch_kind;
        let mut last_prepared_body_instruction_address = None;
        let mut pending_same_entry_terminal_branch_exit = None;

        let terminal_branch_exit = loop {
            let mut completed_copy_body = true;
            let fast_copy_body_executed = if transfer_word_count > 1 {
                let transfer_word_count_u32 = u32::from(transfer_word_count);
                if let Some(bulk_copy_surface) =
                    self.memory_map
                        .direct_safe_bulk_copy_surface(source_address, destination_address, Arm7tdmiMemoryAccessWidth::Word, transfer_word_count_u32)
                {
                    let mut bulk_total_cycle_count = total_cycle_count;
                    let mut bulk_game_pak_prefetch_state = game_pak_prefetch_state;
                    let mut body_fits_budget = true;
                    for pair_index in 0..transfer_word_count {
                        let load_op_index = pair_index * 2;
                        let load_instruction_address = copy_run_contract.instruction_address_for_copy_op_index(load_op_index);
                        let load_fetch_kind = if load_op_index == 0 {
                            first_load_fetch_kind
                        } else {
                            GbaMachineArm7tdmiFetchKind::Sequential
                        };
                        let load_timing_plan = copy_run_contract.instruction_fetch_timing_plan_for_copy_op_index(load_op_index);
                        let pair_source_address = source_address.wrapping_add(u32::from(pair_index).saturating_mul(4));
                        let load_timing_outcome = direct_safe_load_single_word_block_transfer_materialized_instruction_timing_outcome(
                            load_fetch_kind,
                            load_instruction_address,
                            load_timing_plan,
                            load_timing_plan.access_width(),
                            pair_source_address,
                            bulk_game_pak_prefetch_state,
                            timing_surface,
                        )?;
                        let load_cycle_count = load_timing_outcome.total_cycle_count();
                        if load_cycle_count == 0 {
                            return Err(DolrusError::new(
                                "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb copy-pair load",
                            ));
                        }
                        bulk_total_cycle_count = bulk_total_cycle_count
                            .checked_add(load_cycle_count)
                            .ok_or_else(|| DolrusError::new("gba machine prepared Thumb copy-pair cycle count overflowed"))?;
                        if bulk_total_cycle_count > max_cycle_count {
                            body_fits_budget = false;
                            break;
                        }

                        let store_op_index = load_op_index + 1;
                        let store_instruction_address = copy_run_contract.instruction_address_for_copy_op_index(store_op_index);
                        let store_timing_plan = copy_run_contract.instruction_fetch_timing_plan_for_copy_op_index(store_op_index);
                        let pair_destination_address = destination_address.wrapping_add(u32::from(pair_index).saturating_mul(4));
                        let store_timing_outcome = direct_safe_store_single_word_block_transfer_materialized_instruction_timing_outcome(
                            GbaMachineArm7tdmiFetchKind::Sequential,
                            store_instruction_address,
                            store_timing_plan,
                            store_timing_plan.access_width(),
                            pair_destination_address,
                            load_timing_outcome.game_pak_prefetch_state(),
                            timing_surface,
                        )?;
                        let store_cycle_count = store_timing_outcome.total_cycle_count();
                        if store_cycle_count == 0 {
                            return Err(DolrusError::new(
                                "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb copy-pair store",
                            ));
                        }
                        bulk_total_cycle_count = bulk_total_cycle_count
                            .checked_add(store_cycle_count)
                            .ok_or_else(|| DolrusError::new("gba machine prepared Thumb copy-pair cycle count overflowed"))?;
                        if bulk_total_cycle_count > max_cycle_count {
                            body_fits_budget = false;
                            break;
                        }
                        bulk_game_pak_prefetch_state = store_timing_outcome.game_pak_prefetch_state();
                    }

                    if body_fits_budget {
                        let last_loaded_value = self
                            .memory_map
                            .load_direct_safe_bulk_copy_last_word(bulk_copy_surface, transfer_byte_count)?;
                        self.memory_map.copy_direct_safe_bulk_value_without_allocation(
                            bulk_copy_surface,
                            Arm7tdmiMemoryAccessWidth::Word,
                            transfer_word_count_u32,
                        )?;
                        self.invalidate_arm7tdmi_decode_cache_for_work_ram_write_range(destination_address, transfer_byte_count);
                        let working_register_file = working_register_file.get_or_insert_with(|| self.arm7tdmi_register_file.clone());
                        working_register_file.write_register(usize::from(data_register_index), last_loaded_value)?;
                        source_address = source_address.wrapping_add(transfer_byte_count);
                        working_register_file.write_register(usize::from(source_base_register_index), source_address)?;
                        destination_address = destination_address.wrapping_add(transfer_byte_count);
                        working_register_file.write_register(usize::from(destination_base_register_index), destination_address)?;
                        advance_program_counter_for_sequential_execution_count(
                            &mut *working_register_file,
                            run_contract.execution_mode(),
                            u32::from(pair_op_count),
                        )?;
                        total_cycle_count = bulk_total_cycle_count;
                        game_pak_prefetch_state = bulk_game_pak_prefetch_state;
                        last_prepared_body_instruction_address = Some(last_body_instruction_address);
                        executed_instruction_count = executed_instruction_count.saturating_add(u32::from(pair_op_count));
                        executed_pair_count = executed_pair_count.saturating_add(u32::from(transfer_word_count));
                        pending_same_entry_terminal_branch_exit = None;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if !fast_copy_body_executed {
                for pair_index in 0..transfer_word_count {
                    let load_op_index = pair_index * 2;
                    let load_instruction_address = copy_run_contract.instruction_address_for_copy_op_index(load_op_index);
                    let load_fetch_kind = if load_op_index == 0 {
                        first_load_fetch_kind
                    } else {
                        GbaMachineArm7tdmiFetchKind::Sequential
                    };
                    let load_timing_plan = copy_run_contract.instruction_fetch_timing_plan_for_copy_op_index(load_op_index);
                    let Some(load_proof) = self.prove_direct_safe_load_region(source_address, Arm7tdmiMemoryAccessWidth::Word)? else {
                        return Ok(self.reject_prepared_block_memory_runtime_guard(
                            run_contract,
                            GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::CopyPairLoadProofMissing,
                            Some(source_address),
                        ));
                    };
                    let load_timing_outcome = direct_safe_load_single_word_block_transfer_materialized_instruction_timing_outcome(
                        load_fetch_kind,
                        load_instruction_address,
                        load_timing_plan,
                        load_timing_plan.access_width(),
                        source_address,
                        game_pak_prefetch_state,
                        timing_surface,
                    )?;
                    let load_cycle_count = load_timing_outcome.total_cycle_count();
                    if load_cycle_count == 0 {
                        return Err(DolrusError::new(
                            "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb copy-pair load",
                        ));
                    }
                    let pair_cycle_count_after_load = total_cycle_count
                        .checked_add(load_cycle_count)
                        .ok_or_else(|| DolrusError::new("gba machine prepared Thumb copy-pair cycle count overflowed"))?;
                    if pair_cycle_count_after_load > max_cycle_count {
                        if executed_instruction_count == 0 {
                            self.record_prepared_block_memory_runtime_cycle_floor(&run_contract, pair_cycle_count_after_load);
                            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(
                                GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget,
                            ));
                        }
                        completed_copy_body = false;
                        break;
                    }
                    let loaded_value = self
                        .memory_map
                        .load_direct_safe_word(load_proof.load_surface())?;
                    let next_source_address = source_address.wrapping_add(4);

                    let store_op_index = load_op_index + 1;
                    let store_instruction_address = copy_run_contract.instruction_address_for_copy_op_index(store_op_index);
                    let store_timing_plan = copy_run_contract.instruction_fetch_timing_plan_for_copy_op_index(store_op_index);
                    let store_surface = self
                        .memory_map
                        .direct_safe_word_store_surface(destination_address);
                    let store_uses_safe_io = if store_surface.is_some() {
                        false
                    } else {
                        if !self.safe_io_thumb_store_can_execute_in_active_tail(destination_address, Arm7tdmiMemoryAccessWidth::Word, loaded_value)? {
                            return Ok(self.reject_prepared_block_memory_runtime_guard(
                                run_contract,
                                GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::CopyPairStoreSurfaceUnavailable,
                                Some(destination_address),
                            ));
                        }
                        true
                    };
                    let store_timing_outcome = direct_safe_store_single_word_block_transfer_materialized_instruction_timing_outcome(
                        GbaMachineArm7tdmiFetchKind::Sequential,
                        store_instruction_address,
                        store_timing_plan,
                        store_timing_plan.access_width(),
                        destination_address,
                        load_timing_outcome.game_pak_prefetch_state(),
                        timing_surface,
                    )?;
                    let store_cycle_count = store_timing_outcome.total_cycle_count();
                    if store_cycle_count == 0 {
                        return Err(DolrusError::new(
                            "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb copy-pair store",
                        ));
                    }
                    let pair_cycle_count_after_store = pair_cycle_count_after_load
                        .checked_add(store_cycle_count)
                        .ok_or_else(|| DolrusError::new("gba machine prepared Thumb copy-pair cycle count overflowed"))?;
                    if pair_cycle_count_after_store > max_cycle_count {
                        if executed_instruction_count == 0 {
                            self.record_prepared_block_memory_runtime_cycle_floor(&run_contract, pair_cycle_count_after_store);
                            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(
                                GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget,
                            ));
                        }
                        completed_copy_body = false;
                        break;
                    }

                    total_cycle_count = pair_cycle_count_after_store;
                    let working_register_file = working_register_file.get_or_insert_with(|| self.arm7tdmi_register_file.clone());
                    working_register_file.write_register(usize::from(data_register_index), loaded_value)?;
                    source_address = next_source_address;
                    working_register_file.write_register(usize::from(source_base_register_index), source_address)?;
                    advance_program_counter_for_sequential_execution(&mut *working_register_file, run_contract.execution_mode())?;
                    pending_same_entry_terminal_branch_exit = None;

                    if let Some(store_surface) = store_surface {
                        self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(destination_address, Arm7tdmiMemoryAccessWidth::Word);
                        self.memory_map
                            .store_direct_safe_word(store_surface, loaded_value)?;
                    } else if store_uses_safe_io {
                        let mut execution_context = self.begin_arm7tdmi_execution_context();
                        execution_context
                            .memory_view
                            .store(destination_address, Arm7tdmiMemoryAccessWidth::Word, loaded_value)?;
                        requires_post_instruction_dma_service |=
                            safe_io_thumb_store_requires_post_instruction_dma_service(destination_address, Arm7tdmiMemoryAccessWidth::Word, loaded_value);
                        requires_runtime_flush_after_store |=
                            safe_io_thumb_store_requires_runtime_flush_after_store(destination_address, Arm7tdmiMemoryAccessWidth::Word, loaded_value);
                    } else {
                        return Err(DolrusError::new(
                            "gba machine prepared Thumb copy-pair store reached an unclassified store target",
                        ));
                    }
                    destination_address = destination_address.wrapping_add(4);
                    working_register_file.write_register(usize::from(destination_base_register_index), destination_address)?;
                    advance_program_counter_for_sequential_execution(&mut *working_register_file, run_contract.execution_mode())?;
                    game_pak_prefetch_state = store_timing_outcome.game_pak_prefetch_state();
                    last_prepared_body_instruction_address = Some(store_instruction_address);
                    executed_instruction_count = executed_instruction_count.saturating_add(2);
                    executed_pair_count = executed_pair_count.saturating_add(1);
                    if requires_runtime_flush_after_store || requires_post_instruction_dma_service {
                        completed_copy_body = false;
                        break;
                    }
                }
            }

            if completed_copy_body && loop_control_op_count == 2 {
                let Some(working_register_file) = working_register_file.as_mut() else {
                    return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
                };
                if !copy_loop_control_effects.has_control_effects() {
                    return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
                }
                let control_tail_outcome = execute_prepared_static_thumb_copy_loop_control_tail(
                    copy_run_contract,
                    pair_op_count,
                    copy_loop_control_effects,
                    working_register_file,
                    timing_surface,
                    total_cycle_count,
                    game_pak_prefetch_state,
                )?;
                total_cycle_count = control_tail_outcome.total_cycle_count;
                game_pak_prefetch_state = control_tail_outcome.game_pak_prefetch_state;
                if let Some(last_instruction_address) = control_tail_outcome.last_instruction_address {
                    last_prepared_body_instruction_address = Some(last_instruction_address);
                }
                executed_instruction_count = executed_instruction_count.saturating_add(control_tail_outcome.executed_instruction_count);
                completed_copy_body = control_tail_outcome.completed_copy_body;
            }

            let actual_exit_program_counter = working_register_file
                .as_ref()
                .map(|working_register_file| working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX))
                .transpose()?;
            if completed_copy_body && actual_exit_program_counter != Some(run_contract.static_exit_program_counter()) {
                return Err(DolrusError::new(format!(
                    "gba machine prepared Thumb copy-pair exited at {actual_exit_address:08X} instead of static exit {expected_exit_address:08X}",
                    actual_exit_address = actual_exit_program_counter.unwrap_or(0),
                    expected_exit_address = run_contract.static_exit_program_counter()
                )));
            }

            let terminal_branch_exit = if completed_copy_body && loop_control_op_count == 2 && total_cycle_count < max_cycle_count {
                let Some(working_register_file) = working_register_file.as_mut() else {
                    return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
                };
                Self::try_execute_prepared_thumb_terminal_branch_exit(
                    run_contract,
                    exit_contract,
                    working_register_file,
                    game_pak_prefetch_state,
                    timing_surface,
                    total_cycle_count,
                )?
            } else {
                None
            };
            if let Some(branch_exit) = terminal_branch_exit {
                total_cycle_count = total_cycle_count
                    .checked_add(branch_exit.cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared Thumb copy-loop terminal branch cycle count overflowed"))?;
                game_pak_prefetch_state = branch_exit.game_pak_prefetch_state;
                executed_instruction_count = executed_instruction_count.saturating_add(1);
                let taken_program_counter = u32::try_from(exit_contract.taken_program_counter()).unwrap_or(0);
                let same_entry_taken_program_counter = run_contract.instruction_address().wrapping_add(4);
                let Some(working_register_file) = working_register_file.as_ref() else {
                    return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
                };
                if working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)? == taken_program_counter
                    && taken_program_counter == same_entry_taken_program_counter
                    && prepared_thumb_dynamic_block_loop_has_continuation_budget(total_cycle_count, max_cycle_count)
                {
                    pending_same_entry_terminal_branch_exit = Some(branch_exit);
                    first_load_fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
                    continue;
                }
            }
            break terminal_branch_exit.or(pending_same_entry_terminal_branch_exit);
        };

        let Some(working_register_file) = working_register_file else {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
        };
        self.arm7tdmi_register_file = working_register_file;
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if let Some(terminal_branch_exit) = terminal_branch_exit {
            self.apply_prepared_terminal_branch_queue_action(terminal_branch_exit.queue_action)?;
        } else {
            let last_instruction_address = last_prepared_body_instruction_address
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb copy-pair completed without a prepared body instruction"))?;
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), last_instruction_address);
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_copy_execution(u64::from(executed_pair_count.saturating_mul(4)));
        if requires_runtime_flush_after_store && requires_post_instruction_dma_service {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read_and_post_instruction_dma_service(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                ),
            ));
        }
        if requires_runtime_flush_after_store {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read(total_cycle_count, executed_instruction_count, None),
            ));
        }
        if requires_post_instruction_dma_service {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_post_instruction_dma_service(total_cycle_count, executed_instruction_count, None),
            ));
        }
        Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(
            run_contract.run_step(total_cycle_count, executed_instruction_count),
        ))
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_arm_block_transfer_layout_effect_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let block_transfer_facts =
            self.prepared_static_arm_block_transfer_run_facts(run_contract.execution_mode(), run_contract.op_count(), memory_effect_layout);
        let Some(arm_block_transfer_run_contract) = block_transfer_facts.with_entry_contract(run_contract) else {
            return Ok(None);
        };
        self.try_execute_prepared_static_arm_block_transfer_run_contract(arm_block_transfer_run_contract)
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_arm_block_transfer_run_contract(
        &mut self,
        arm_block_transfer_run_contract: GbaMachineArm7tdmiPreparedStaticArmBlockTransferRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            return Ok(None);
        }
        let run_contract = arm_block_transfer_run_contract.entry_contract;
        let block_transfer_facts = arm_block_transfer_run_contract.facts;
        let base_register_index = block_transfer_facts.base_register_index();
        let transfer_word_count = block_transfer_facts.transfer_word_count();
        let transfer_byte_count = block_transfer_facts.transfer_byte_count();
        let register_walk_plan = Arm7tdmiArmBlockDataTransferRegisterWalkPlan::new(block_transfer_facts.data_register_mask());

        if !run_contract.matches_current_execution_source(self)? {
            return Ok(None);
        }
        let standard_execution_source = run_contract.source_for_op_index(0)?;
        let Some(cached_decoded_instruction) = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)? else {
            return Ok(None);
        };
        if !block_transfer_facts.matches_current_instruction(cached_decoded_instruction)
            || !should_execute_arm_opcode(
                cached_decoded_instruction.raw_opcode_bits,
                self.arm7tdmi_register_file.program_status_register(),
            )
        {
            return Ok(None);
        }

        let base_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(base_register_index))?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            transfer_byte_count,
            block_transfer_facts.block_transfer_increments_address(),
            block_transfer_facts.block_transfer_pre_indexes(),
        ) else {
            return Ok(None);
        };
        let aligned_start_address = Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address);

        let surface_set = if block_transfer_facts.is_read_only() {
            let mut load_proofs = empty_direct_safe_arm_block_transfer_load_proofs();
            for transfer_index in 0..transfer_word_count {
                let Some(transfer_address) = checked_block_transfer_word_address(aligned_start_address, transfer_index) else {
                    return Ok(None);
                };
                let Some(load_proof) = self.prove_direct_safe_load_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)? else {
                    return Ok(None);
                };
                load_proofs[usize::from(transfer_index)] = Some(load_proof);
            }
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Load(load_proofs)
        } else if block_transfer_facts.is_write_only() {
            let mut store_surfaces = empty_direct_safe_arm_block_transfer_store_surfaces();
            for transfer_index in 0..transfer_word_count {
                let Some(transfer_address) = checked_block_transfer_word_address(aligned_start_address, transfer_index) else {
                    return Ok(None);
                };
                let Some(store_surface) = self.memory_map.direct_safe_word_store_surface(transfer_address) else {
                    return Ok(None);
                };
                store_surfaces[usize::from(transfer_index)] = Some(store_surface);
            }
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Store(store_surfaces)
        } else {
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
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), run_contract.instruction_address());
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let instruction_fetch_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(0)?;
        let timing_outcome = if block_transfer_facts.is_read_only() {
            direct_safe_load_block_transfer_materialized_instruction_timing_outcome(
                fetch_kind,
                run_contract.instruction_address(),
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                aligned_start_address,
                transfer_word_count,
                self.arm7tdmi_game_pak_prefetch_state,
                self.arm7tdmi_timing_surface,
            )?
        } else {
            direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
                fetch_kind,
                run_contract.instruction_address(),
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                aligned_start_address,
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
        if total_cycle_count > run_contract.max_cycle_count() {
            return Ok(None);
        }

        match &surface_set {
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Load(load_proofs) => {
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
            }
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Store(store_surfaces) => {
                for transfer_index in 0..transfer_word_count {
                    let transfer_address = trusted_block_transfer_word_address(aligned_start_address, transfer_index);
                    let store_surface = store_surfaces[usize::from(transfer_index)]
                        .ok_or_else(|| DolrusError::new("gba machine prepared ARM block-transfer store surface was missing during execution"))?;
                    let register_index = register_walk_plan.register_index_at(transfer_index);
                    let stored_value = direct_safe_arm_store_value(register_index, self.arm7tdmi_register_file.read_register(register_index)?);
                    self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(transfer_address, Arm7tdmiMemoryAccessWidth::Word);
                    self.memory_map
                        .store_direct_safe_word(store_surface, stored_value)?;
                }
            }
        }
        if block_transfer_facts.block_transfer_writes_back() {
            let base_writeback_value =
                direct_safe_arm_block_transfer_writeback_value(base_address, transfer_byte_count, block_transfer_facts.block_transfer_increments_address());
            self.arm7tdmi_register_file
                .write_register(usize::from(base_register_index), base_writeback_value)?;
        }
        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, run_contract.execution_mode())?;

        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, run_contract.execution_mode(), run_contract.instruction_address());

        run_contract.validate_static_exit(self, "prepared ARM block-transfer")?;

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(1, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_block_transfer_execution(u64::from(transfer_byte_count));
        Ok(Some(run_contract.run_step(total_cycle_count, 1)))
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_thumb_load_multiple_layout_effect_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Result<GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt, DolrusError> {
        let block_transfer_facts = self.prepared_static_thumb_block_transfer_run_facts(
            run_contract.instruction_address(),
            run_contract.execution_mode(),
            run_contract.op_count(),
            memory_effect_layout,
            exit_contract,
        );
        let Some(load_multiple_run_contract) = block_transfer_facts.with_thumb_load_multiple_entry_contract(run_contract, exit_contract) else {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
        };
        self.try_execute_prepared_static_thumb_load_multiple_run_contract(load_multiple_run_contract)
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_thumb_load_multiple_run_contract(
        &mut self,
        load_multiple_run_contract: GbaMachineArm7tdmiPreparedStaticThumbLoadMultipleRunContract,
    ) -> Result<GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt, DolrusError> {
        let run_contract = load_multiple_run_contract.entry_contract;
        let exit_contract = load_multiple_run_contract.exit_contract;
        let block_transfer_facts = load_multiple_run_contract.facts;
        let base_register_index = block_transfer_facts.base_register_index();
        let loads_program_counter = block_transfer_facts.loads_program_counter();
        let transfer_word_count = block_transfer_facts.transfer_word_count();
        let transfer_byte_count = block_transfer_facts.transfer_byte_count();
        let register_walk_plan = Arm7tdmiThumbBlockDataTransferRegisterWalkPlan::new(block_transfer_facts.data_register_mask());
        if !run_contract.validate_current_execution(self)? {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let mut first_load_fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        if first_load_fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), run_contract.instruction_address());
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        let mut executed_load_count = 0u32;
        let mut pending_same_entry_terminal_branch_exit = None;

        let terminal_branch_exit = loop {
            let base_address = self
                .arm7tdmi_register_file
                .read_register(usize::from(base_register_index))?;
            let Some(start_address) = direct_safe_arm_block_transfer_start_address(
                base_address,
                transfer_byte_count,
                block_transfer_facts.block_transfer_increments_address(),
                block_transfer_facts.block_transfer_pre_indexes(),
            ) else {
                return Ok(self.reject_prepared_block_memory_runtime_guard(
                    run_contract,
                    GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::ThumbLoadMultipleStartAddressOverflow,
                    Some(base_address),
                ));
            };
            let aligned_start_address = Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address);

            let mut load_proofs = empty_direct_safe_arm_block_transfer_load_proofs();
            for transfer_index in 0..transfer_word_count {
                let Some(transfer_address) = checked_thumb_block_transfer_word_address(aligned_start_address, transfer_index) else {
                    return Ok(self.reject_prepared_block_memory_runtime_guard(
                        run_contract,
                        GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::ThumbLoadMultipleTransferAddressOverflow,
                        Some(aligned_start_address),
                    ));
                };
                let Some(load_proof) = self.prove_direct_safe_load_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)? else {
                    return Ok(self.reject_prepared_block_memory_runtime_guard(
                        run_contract,
                        GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::ThumbLoadMultipleLoadProofMissing,
                        Some(transfer_address),
                    ));
                };
                load_proofs[usize::from(transfer_index)] = Some(load_proof);
            }

            let instruction_fetch_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(0)?;
            let timing_outcome = if loads_program_counter {
                let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new_with_timing_surface(
                    first_load_fetch_kind,
                    run_contract.instruction_address(),
                    run_contract.execution_mode(),
                    instruction_fetch_timing_plan.access_width(),
                    instruction_fetch_timing_plan.access_region(),
                    game_pak_prefetch_state,
                    timing_surface,
                );
                cycle_counter.record_current_instruction_fetch_with_current_timing_surface()?;
                cycle_counter.buffer_block_transfer_prefetch_overlap();
                for transfer_index in 0..transfer_word_count {
                    let transfer_address = trusted_thumb_block_transfer_word_address(aligned_start_address, transfer_index);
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
                    first_load_fetch_kind,
                    run_contract.instruction_address(),
                    instruction_fetch_timing_plan,
                    instruction_fetch_timing_plan.access_width(),
                    aligned_start_address,
                    transfer_word_count,
                    game_pak_prefetch_state,
                    timing_surface,
                )?
            };
            let instruction_cycle_count = timing_outcome.total_cycle_count();
            if instruction_cycle_count == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb load-multiple instruction",
                ));
            }
            let next_total_cycle_count = total_cycle_count
                .checked_add(instruction_cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb load-multiple cycle count overflowed"))?;
            if next_total_cycle_count > run_contract.max_cycle_count() {
                if executed_instruction_count == 0 {
                    self.record_prepared_block_memory_runtime_cycle_floor(&run_contract, next_total_cycle_count);
                    return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(
                        GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget,
                    ));
                }
                break pending_same_entry_terminal_branch_exit;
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
            if block_transfer_facts.block_transfer_writes_back() {
                let base_writeback_value =
                    direct_safe_arm_block_transfer_writeback_value(base_address, transfer_byte_count, block_transfer_facts.block_transfer_increments_address());
                self.arm7tdmi_register_file
                    .write_register(usize::from(base_register_index), base_writeback_value)?;
            }
            if loads_program_counter {
                let target_instruction_address = self
                    .arm7tdmi_register_file
                    .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
                    & THUMB_BLOCK_DATA_TRANSFER_TARGET_MASK;
                prepare_program_counter_for_control_transfer(&mut self.arm7tdmi_register_file, target_instruction_address, ArmExecutionMode::Thumb)?;
            } else {
                advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, run_contract.execution_mode())?;
            }

            total_cycle_count = next_total_cycle_count;
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            executed_instruction_count = executed_instruction_count.saturating_add(1);
            executed_load_count = executed_load_count.saturating_add(1);
            pending_same_entry_terminal_branch_exit = None;
            if loads_program_counter {
                break None;
            }

            run_contract.validate_static_exit(self, "prepared Thumb load-multiple")?;
            let Some(branch_exit) = (if exit_contract.has_dynamic_exit() && total_cycle_count < run_contract.max_cycle_count() {
                Self::try_execute_prepared_thumb_terminal_branch_exit(
                    run_contract,
                    exit_contract,
                    &mut self.arm7tdmi_register_file,
                    game_pak_prefetch_state,
                    timing_surface,
                    total_cycle_count,
                )?
            } else {
                None
            }) else {
                break pending_same_entry_terminal_branch_exit;
            };
            total_cycle_count = total_cycle_count
                .checked_add(branch_exit.cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb load-multiple terminal branch cycle count overflowed"))?;
            game_pak_prefetch_state = branch_exit.game_pak_prefetch_state;
            executed_instruction_count = executed_instruction_count.saturating_add(1);
            let taken_program_counter = u32::try_from(exit_contract.taken_program_counter()).unwrap_or(0);
            let same_entry_taken_program_counter = run_contract.instruction_address().wrapping_add(
                run_contract
                    .execution_mode()
                    .instruction_width_bytes()
                    .wrapping_mul(2),
            );
            if self
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
                == taken_program_counter
                && taken_program_counter == same_entry_taken_program_counter
                && prepared_thumb_dynamic_block_loop_has_continuation_budget(total_cycle_count, run_contract.max_cycle_count())
            {
                pending_same_entry_terminal_branch_exit = Some(branch_exit);
                first_load_fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
                continue;
            }
            break Some(branch_exit);
        };

        if executed_instruction_count == 0 {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if loads_program_counter {
            self.clear_active_arm7tdmi_block_cursor();
            self.latch_external_bios_prefetch_after_bios_control_transfer(run_contract.instruction_address())?;
            self.arm7tdmi_sequential_fetch_queue.clear();
        } else if let Some(exit) = terminal_branch_exit {
            self.apply_prepared_terminal_branch_queue_action(exit.queue_action)?;
        } else {
            self.arm7tdmi_sequential_fetch_queue
                .advance_after_sequential_execution(&mut self.memory_map, run_contract.execution_mode(), run_contract.instruction_address());
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_block_transfer_execution(u64::from(transfer_byte_count).saturating_mul(u64::from(executed_load_count)));
        Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(
            run_contract.run_step(total_cycle_count, executed_instruction_count),
        ))
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_thumb_store_multiple_layout_effect_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Result<GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt, DolrusError> {
        let block_transfer_facts = self.prepared_static_thumb_block_transfer_run_facts(
            run_contract.instruction_address(),
            run_contract.execution_mode(),
            run_contract.op_count(),
            memory_effect_layout,
            exit_contract,
        );
        let Some(store_multiple_run_contract) = block_transfer_facts.with_thumb_store_multiple_entry_contract(run_contract, exit_contract) else {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
        };
        self.try_execute_prepared_static_thumb_store_multiple_run_contract(store_multiple_run_contract)
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_thumb_store_multiple_run_contract(
        &mut self,
        store_multiple_run_contract: GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleRunContract,
    ) -> Result<GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt, DolrusError> {
        let run_contract = store_multiple_run_contract.entry_contract;
        if !run_contract.validate_current_execution(self)? {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
        }
        self.try_execute_prepared_static_thumb_store_multiple_run_contract_after_current_execution_guard(store_multiple_run_contract)
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_thumb_store_multiple_run_contract_after_current_execution_guard(
        &mut self,
        store_multiple_run_contract: GbaMachineArm7tdmiPreparedStaticThumbStoreMultipleRunContract,
    ) -> Result<GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt, DolrusError> {
        let run_contract = store_multiple_run_contract.entry_contract;
        let exit_contract = store_multiple_run_contract.exit_contract;
        let block_transfer_facts = store_multiple_run_contract.facts;
        let destination_base_register_index = block_transfer_facts.base_register_index();
        let transfer_word_count = block_transfer_facts.transfer_word_count();
        let transfer_byte_count = block_transfer_facts.transfer_byte_count();
        let register_walk_plan = Arm7tdmiThumbBlockDataTransferRegisterWalkPlan::new(block_transfer_facts.data_register_mask());
        let loop_control_effect = block_transfer_facts.store_loop_control_effect;

        let initial_base_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(destination_base_register_index))?;
        let mut base_address = initial_base_address;
        let mut requires_post_instruction_dma_service = false;
        let mut requires_runtime_flush_after_store = false;

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let mut first_store_fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        if first_store_fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), run_contract.instruction_address());
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut working_register_file = self.arm7tdmi_register_file.clone();
        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        let mut executed_store_count = 0u32;
        let mut last_prepared_body_instruction_address = None;
        let mut pending_same_entry_terminal_branch_exit = None;

        let terminal_branch_exit = loop {
            let Some(start_address) = direct_safe_arm_block_transfer_start_address(
                base_address,
                transfer_byte_count,
                block_transfer_facts.block_transfer_increments_address(),
                block_transfer_facts.block_transfer_pre_indexes(),
            ) else {
                return Ok(self.reject_prepared_block_memory_runtime_guard(
                    run_contract,
                    GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::ThumbStoreMultipleStartAddressOverflow,
                    Some(base_address),
                ));
            };
            let aligned_start_address = Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address);
            let mut store_surfaces = empty_direct_safe_thumb_block_transfer_store_surfaces();
            let mut store_uses_safe_io = [false; ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT];

            for transfer_index in 0..transfer_word_count {
                let Some(transfer_address) = checked_thumb_block_transfer_word_address(aligned_start_address, transfer_index) else {
                    return Ok(self.reject_prepared_block_memory_runtime_guard(
                        run_contract,
                        GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::ThumbStoreMultipleTransferAddressOverflow,
                        Some(aligned_start_address),
                    ));
                };
                if let Some(store_surface) = self.memory_map.direct_safe_word_store_surface(transfer_address) {
                    store_surfaces[usize::from(transfer_index)] = Some(store_surface);
                    continue;
                }
                let register_index = register_walk_plan.register_index_at(transfer_index);
                let stored_value = working_register_file.read_register(register_index)?;
                if !self.safe_io_thumb_store_can_execute_in_active_tail(transfer_address, Arm7tdmiMemoryAccessWidth::Word, stored_value)? {
                    return Ok(self.reject_prepared_block_memory_runtime_guard(
                        run_contract,
                        GbaMachineArm7tdmiPreparedBlockMemoryRuntimeGuardReason::ThumbStoreMultipleStoreSurfaceUnavailable,
                        Some(transfer_address),
                    ));
                }
                store_uses_safe_io[usize::from(transfer_index)] = true;
            }

            let instruction_fetch_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(0)?;
            let timing_outcome = direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
                first_store_fetch_kind,
                run_contract.instruction_address(),
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                aligned_start_address,
                transfer_word_count,
                game_pak_prefetch_state,
                timing_surface,
            )?;
            let instruction_cycle_count = timing_outcome.total_cycle_count();
            if instruction_cycle_count == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb store-multiple instruction",
                ));
            }
            let next_total_cycle_count = total_cycle_count
                .checked_add(instruction_cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb store-multiple cycle count overflowed"))?;
            if next_total_cycle_count > run_contract.max_cycle_count() {
                if executed_instruction_count == 0 {
                    self.record_prepared_block_memory_runtime_cycle_floor(&run_contract, next_total_cycle_count);
                    return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Rejected(
                        GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget,
                    ));
                }
                break pending_same_entry_terminal_branch_exit;
            }

            for transfer_index in 0..transfer_word_count {
                let transfer_address = trusted_thumb_block_transfer_word_address(aligned_start_address, transfer_index);
                let register_index = register_walk_plan.register_index_at(transfer_index);
                let stored_value = working_register_file.read_register(register_index)?;
                if let Some(store_surface) = store_surfaces[usize::from(transfer_index)] {
                    self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(transfer_address, Arm7tdmiMemoryAccessWidth::Word);
                    self.memory_map
                        .store_direct_safe_word(store_surface, stored_value)?;
                } else if store_uses_safe_io[usize::from(transfer_index)] {
                    let mut execution_context = self.begin_arm7tdmi_execution_context();
                    execution_context
                        .memory_view
                        .store(transfer_address, Arm7tdmiMemoryAccessWidth::Word, stored_value)?;
                    requires_post_instruction_dma_service |=
                        safe_io_thumb_store_requires_post_instruction_dma_service(transfer_address, Arm7tdmiMemoryAccessWidth::Word, stored_value);
                    requires_runtime_flush_after_store |=
                        safe_io_thumb_store_requires_runtime_flush_after_store(transfer_address, Arm7tdmiMemoryAccessWidth::Word, stored_value);
                } else {
                    return Err(DolrusError::new(
                        "gba machine prepared Thumb store-multiple reached an unclassified store target",
                    ));
                }
            }
            base_address =
                direct_safe_arm_block_transfer_writeback_value(base_address, transfer_byte_count, block_transfer_facts.block_transfer_increments_address());
            working_register_file.write_register(usize::from(destination_base_register_index), base_address)?;
            advance_program_counter_for_sequential_execution(&mut working_register_file, run_contract.execution_mode())?;
            total_cycle_count = next_total_cycle_count;
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_prepared_body_instruction_address = Some(run_contract.instruction_address());
            executed_instruction_count = executed_instruction_count.saturating_add(1);
            executed_store_count = executed_store_count.saturating_add(1);
            pending_same_entry_terminal_branch_exit = None;
            if requires_runtime_flush_after_store || requires_post_instruction_dma_service || !loop_control_effect.has_control_effect() {
                break None;
            }

            let Some(effect) = loop_control_effect.effect() else {
                return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
            };
            let instruction_address = run_contract.instruction_address_for_op_index(1)?;
            let timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(1)?;
            let timing_outcome = register_only_materialized_instruction_timing_outcome(
                GbaMachineArm7tdmiFetchKind::Sequential,
                instruction_address,
                timing_plan,
                game_pak_prefetch_state,
                timing_surface,
                0,
            )?;
            let instruction_cycle_count = timing_outcome.total_cycle_count();
            if instruction_cycle_count == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb store-multiple loop control instruction",
                ));
            }
            let next_total_cycle_count = total_cycle_count
                .checked_add(instruction_cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb store-multiple loop cycle count overflowed"))?;
            if next_total_cycle_count > run_contract.max_cycle_count() {
                break None;
            }
            effect.apply(&mut working_register_file)?;
            advance_program_counter_for_sequential_execution(&mut working_register_file, run_contract.execution_mode())?;
            total_cycle_count = next_total_cycle_count;
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_prepared_body_instruction_address = Some(instruction_address);
            executed_instruction_count = executed_instruction_count.saturating_add(1);

            if working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)? != run_contract.static_exit_program_counter() {
                return Err(DolrusError::new(format!(
                    "gba machine prepared Thumb store-multiple loop exited at {actual_exit_address:08X} instead of static exit {expected_exit_address:08X}",
                    actual_exit_address = working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?,
                    expected_exit_address = run_contract.static_exit_program_counter()
                )));
            }
            let terminal_branch_exit = if total_cycle_count < run_contract.max_cycle_count() {
                Self::try_execute_prepared_thumb_terminal_branch_exit(
                    run_contract,
                    exit_contract,
                    &mut working_register_file,
                    game_pak_prefetch_state,
                    timing_surface,
                    total_cycle_count,
                )?
            } else {
                None
            };
            if let Some(branch_exit) = terminal_branch_exit {
                total_cycle_count = total_cycle_count
                    .checked_add(branch_exit.cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared Thumb store-multiple terminal branch cycle count overflowed"))?;
                game_pak_prefetch_state = branch_exit.game_pak_prefetch_state;
                executed_instruction_count = executed_instruction_count.saturating_add(1);
                let taken_program_counter = u32::try_from(exit_contract.taken_program_counter()).unwrap_or(0);
                let same_entry_taken_program_counter = run_contract.instruction_address().wrapping_add(
                    run_contract
                        .execution_mode()
                        .instruction_width_bytes()
                        .wrapping_mul(2),
                );
                if working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)? == taken_program_counter
                    && taken_program_counter == same_entry_taken_program_counter
                    && prepared_thumb_dynamic_block_loop_has_continuation_budget(total_cycle_count, run_contract.max_cycle_count())
                {
                    pending_same_entry_terminal_branch_exit = Some(branch_exit);
                    first_store_fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
                    continue;
                }
                break Some(branch_exit);
            }
            break pending_same_entry_terminal_branch_exit;
        };

        if executed_instruction_count == 0 {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Declined);
        }
        self.arm7tdmi_register_file = working_register_file;
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if let Some(terminal_branch_exit) = terminal_branch_exit {
            self.apply_prepared_terminal_branch_queue_action(terminal_branch_exit.queue_action)?;
        } else {
            let last_instruction_address = last_prepared_body_instruction_address
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb store-multiple completed without a prepared body instruction"))?;
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), last_instruction_address);
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_block_transfer_execution(u64::from(transfer_byte_count).saturating_mul(u64::from(executed_store_count)));

        if requires_runtime_flush_after_store && requires_post_instruction_dma_service {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read_and_post_instruction_dma_service(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                ),
            ));
        }
        if requires_runtime_flush_after_store {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read(total_cycle_count, executed_instruction_count, None),
            ));
        }
        if requires_post_instruction_dma_service {
            return Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_post_instruction_dma_service(total_cycle_count, executed_instruction_count, None),
            ));
        }
        Ok(GbaMachineArm7tdmiPreparedBlockMemoryRunAttempt::Executed(
            run_contract.run_step(total_cycle_count, executed_instruction_count),
        ))
    }
}
