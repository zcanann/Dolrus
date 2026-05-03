use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmSingleDataTransferOffset, Arm7tdmiArmSingleDataTransferOpcode, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbLoadStoreOpcode,
    Arm7tdmiThumbLoadStoreOperation, decode_arm7tdmi_arm_single_data_transfer_opcode, decode_arm7tdmi_thumb_load_store_opcode,
};
use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;
#[cfg(test)]
use emulation_arm_core::ArmExecutionMode;
use emulation_arm_interpreter::{evaluate_arm_shifted_register_operand, should_execute_arm_opcode};
use emulation_gba_memory::{GbaMemoryMapDirectSafeLoadSurface, GbaMemoryMapDirectSafeStoreSurface};

use super::GbaMachine;
use super::arm7tdmi_block_store::{GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiBlockMemoryPlanKind};
#[cfg(test)]
use super::arm7tdmi_execution_region_facts::GbaMachineDirectSafeRegionFacts;
use super::arm7tdmi_execution_region_facts::{GbaMachineDirectSafeLoadProof, GbaMachineDirectSafeStoreProof};

const THUMB_LITERAL_LOAD_BASE_ADDRESS_MASK: u32 = 0xFFFF_FFFC;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeBlockMemoryPlan {
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    destination_register_index: usize,
    surface: GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface {
    Load(GbaMachineDirectSafeLoadProof),
    Store(GbaMachineDirectSafeStoreProof),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind {
    Load,
    Store,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    effect_kind: GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    destination_register_index: usize,
}

impl GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
    pub(super) const fn new(
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        effect_kind: GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        destination_register_index: usize,
    ) -> Self {
        Self {
            memory_plan_kind,
            effect_kind,
            address,
            access_width,
            destination_register_index,
        }
    }

    #[cfg(test)]
    pub(super) const fn memory_plan_kind(self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        self.memory_plan_kind
    }

    pub(super) const fn effect_kind(self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind {
        self.effect_kind
    }

    #[cfg(test)]
    pub(super) const fn address(self) -> u32 {
        self.address
    }

    #[cfg(test)]
    pub(super) const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    #[cfg(test)]
    pub(super) const fn destination_register_index(self) -> usize {
        self.destination_register_index
    }
}

impl GbaMachineArm7tdmiDirectSafeBlockMemoryPlan {
    fn new_load(
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        destination_register_index: usize,
        proof: GbaMachineDirectSafeLoadProof,
    ) -> Self {
        debug_assert_eq!(proof.address(), address);
        debug_assert_eq!(proof.access_width(), access_width);
        Self {
            memory_plan_kind,
            address,
            access_width,
            destination_register_index,
            surface: GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(proof),
        }
    }

    fn new_store(
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        destination_register_index: usize,
        proof: GbaMachineDirectSafeStoreProof,
    ) -> Self {
        debug_assert_eq!(proof.address(), address);
        debug_assert_eq!(proof.access_width(), access_width);
        Self {
            memory_plan_kind,
            address,
            access_width,
            destination_register_index,
            surface: GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(proof),
        }
    }

    pub(super) const fn memory_plan_kind(self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        self.memory_plan_kind
    }

    pub(super) const fn address(self) -> u32 {
        self.address
    }

    pub(super) const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    pub(super) const fn destination_register_index(self) -> usize {
        self.destination_register_index
    }

    pub(super) const fn effect(self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        let effect_kind = match self.surface {
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(_) => GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load,
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(_) => GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
        };
        GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            self.memory_plan_kind,
            effect_kind,
            self.address,
            self.access_width,
            self.destination_register_index,
        )
    }

    pub(super) const fn load_surface(self) -> Option<GbaMemoryMapDirectSafeLoadSurface> {
        match self.surface {
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(proof) => Some(proof.load_surface()),
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(_) => None,
        }
    }

    #[cfg(test)]
    pub(super) const fn load_region_facts(self) -> Option<GbaMachineDirectSafeRegionFacts> {
        match self.surface {
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(proof) => Some(proof.facts()),
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(_) => None,
        }
    }

    pub(super) const fn store_surface(self) -> Option<GbaMemoryMapDirectSafeStoreSurface> {
        match self.surface {
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(_) => None,
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(proof) => Some(proof.store_surface()),
        }
    }

    pub(super) fn proof_is_current(
        self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        match self.surface {
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(proof) => machine.direct_safe_load_proof_is_current(proof),
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(proof) => machine.direct_safe_store_proof_is_current(proof),
        }
    }

    #[cfg(test)]
    pub(super) const fn store_region_facts(self) -> Option<GbaMachineDirectSafeRegionFacts> {
        match self.surface {
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(_) => None,
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(proof) => Some(proof.facts()),
        }
    }
}

impl GbaMachine {
    #[cfg(test)]
    pub(super) fn prove_direct_safe_arm7tdmi_block_memory_plan(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        if !self.active_block_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }

        self.prove_direct_safe_arm7tdmi_block_memory_plan_for_trusted_cursor(active_block_tail_cursor)
    }

    pub(super) fn prove_direct_safe_arm7tdmi_block_memory_plan_for_trusted_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        match active_block_tail_cursor.memory_plan_kind() {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate => {
                self.prove_direct_safe_arm_single_immediate_load_block_memory_plan(active_block_tail_cursor)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset => {
                self.prove_direct_safe_arm_single_register_offset_load_block_memory_plan(active_block_tail_cursor)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad => self.prove_direct_safe_thumb_literal_load_block_memory_plan(active_block_tail_cursor),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset => {
                self.prove_direct_safe_thumb_immediate_offset_load_block_memory_plan(active_block_tail_cursor)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset => {
                self.prove_direct_safe_thumb_register_offset_load_block_memory_plan(active_block_tail_cursor)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset => {
                self.prove_direct_safe_thumb_immediate_offset_store_block_memory_plan(active_block_tail_cursor)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset => {
                self.prove_direct_safe_thumb_register_offset_store_block_memory_plan(active_block_tail_cursor)
            }
            _ => Ok(None),
        }
    }

    fn prove_direct_safe_arm_single_immediate_load_block_memory_plan(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let opcode_bits = active_block_tail_cursor.decoded_instruction().raw_opcode_bits;
        if !should_execute_arm_opcode(opcode_bits, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(None);
        }

        let Some(Arm7tdmiArmSingleDataTransferOpcode::Load {
            base_register_index,
            destination_register_index,
            access_width: Arm7tdmiMemoryAccessWidth::Word,
            add_offset,
            pre_index: true,
            writeback: false,
            offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset),
        }) = decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits)
        else {
            return Ok(None);
        };

        if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let load_address = if add_offset {
            base_address.wrapping_add(immediate_offset)
        } else {
            base_address.wrapping_sub(immediate_offset)
        };
        if load_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(load_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_load_region(load_address, Arm7tdmiMemoryAccessWidth::Word)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_load(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate,
            load_address,
            Arm7tdmiMemoryAccessWidth::Word,
            destination_register_index,
            proof,
        )))
    }

    fn prove_direct_safe_arm_single_register_offset_load_block_memory_plan(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let opcode_bits = active_block_tail_cursor.decoded_instruction().raw_opcode_bits;
        if !should_execute_arm_opcode(opcode_bits, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(None);
        }

        let Some(Arm7tdmiArmSingleDataTransferOpcode::Load {
            base_register_index,
            destination_register_index,
            access_width: Arm7tdmiMemoryAccessWidth::Word,
            add_offset,
            pre_index: true,
            writeback: false,
            offset: Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec),
        }) = decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits)
        else {
            return Ok(None);
        };

        if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let offset_value = evaluate_arm_shifted_register_operand(&self.arm7tdmi_register_file, offset_operand_spec)?.value;
        let load_address = if add_offset {
            base_address.wrapping_add(offset_value)
        } else {
            base_address.wrapping_sub(offset_value)
        };
        if load_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(load_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_load_region(load_address, Arm7tdmiMemoryAccessWidth::Word)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_load(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset,
            load_address,
            Arm7tdmiMemoryAccessWidth::Word,
            destination_register_index,
            proof,
        )))
    }

    fn prove_direct_safe_thumb_literal_load_block_memory_plan(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad {
            destination_register_index,
            immediate_offset,
        }) = decode_arm7tdmi_thumb_load_store_opcode(active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16)
        else {
            return Ok(None);
        };

        let program_counter_value = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        let load_address = (program_counter_value & THUMB_LITERAL_LOAD_BASE_ADDRESS_MASK).wrapping_add(immediate_offset);
        let Some(proof) = self.prove_direct_safe_load_region(load_address, Arm7tdmiMemoryAccessWidth::Word)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_load(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad,
            Arm7tdmiMemoryAccessWidth::Word.aligned_address(load_address),
            Arm7tdmiMemoryAccessWidth::Word,
            destination_register_index,
            proof,
        )))
    }

    fn prove_direct_safe_thumb_immediate_offset_load_block_memory_plan(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            base_register_index,
            data_register_index,
            immediate_offset,
            operation,
        }) = decode_arm7tdmi_thumb_load_store_opcode(active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16)
        else {
            return Ok(None);
        };
        let access_width = match operation {
            Arm7tdmiThumbLoadStoreOperation::LoadWord => Arm7tdmiMemoryAccessWidth::Word,
            Arm7tdmiThumbLoadStoreOperation::LoadByte => Arm7tdmiMemoryAccessWidth::Byte,
            Arm7tdmiThumbLoadStoreOperation::LoadHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedByte => Arm7tdmiMemoryAccessWidth::Byte,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
            _ => return Ok(None),
        };

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let load_address = base_address.wrapping_add(immediate_offset);
        if load_address != access_width.aligned_address(load_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_load_region(load_address, access_width)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_load(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
            load_address,
            access_width,
            data_register_index,
            proof,
        )))
    }

    fn prove_direct_safe_thumb_register_offset_load_block_memory_plan(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            base_register_index,
            offset_register_index,
            data_register_index,
            operation,
        }) = decode_arm7tdmi_thumb_load_store_opcode(active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16)
        else {
            return Ok(None);
        };
        let access_width = match operation {
            Arm7tdmiThumbLoadStoreOperation::LoadWord => Arm7tdmiMemoryAccessWidth::Word,
            Arm7tdmiThumbLoadStoreOperation::LoadByte => Arm7tdmiMemoryAccessWidth::Byte,
            Arm7tdmiThumbLoadStoreOperation::LoadHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedByte => Arm7tdmiMemoryAccessWidth::Byte,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
            _ => return Ok(None),
        };

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let offset_value = self
            .arm7tdmi_register_file
            .read_register(offset_register_index)?;
        let load_address = base_address.wrapping_add(offset_value);
        if load_address != access_width.aligned_address(load_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_load_region(load_address, access_width)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_load(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset,
            load_address,
            access_width,
            data_register_index,
            proof,
        )))
    }

    fn prove_direct_safe_thumb_immediate_offset_store_block_memory_plan(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            base_register_index,
            data_register_index,
            immediate_offset,
            operation,
        }) = decode_arm7tdmi_thumb_load_store_opcode(active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16)
        else {
            return Ok(None);
        };
        let access_width = match operation {
            Arm7tdmiThumbLoadStoreOperation::StoreWord => Arm7tdmiMemoryAccessWidth::Word,
            Arm7tdmiThumbLoadStoreOperation::StoreByte => Arm7tdmiMemoryAccessWidth::Byte,
            Arm7tdmiThumbLoadStoreOperation::StoreHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
            _ => return Ok(None),
        };

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let store_address = base_address.wrapping_add(immediate_offset);
        if store_address != access_width.aligned_address(store_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_store_region(store_address, access_width)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_store(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset,
            store_address,
            access_width,
            data_register_index,
            proof,
        )))
    }

    fn prove_direct_safe_thumb_register_offset_store_block_memory_plan(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            base_register_index,
            offset_register_index,
            data_register_index,
            operation,
        }) = decode_arm7tdmi_thumb_load_store_opcode(active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16)
        else {
            return Ok(None);
        };
        let access_width = match operation {
            Arm7tdmiThumbLoadStoreOperation::StoreWord => Arm7tdmiMemoryAccessWidth::Word,
            Arm7tdmiThumbLoadStoreOperation::StoreByte => Arm7tdmiMemoryAccessWidth::Byte,
            Arm7tdmiThumbLoadStoreOperation::StoreHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
            _ => return Ok(None),
        };

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let offset_value = self
            .arm7tdmi_register_file
            .read_register(offset_register_index)?;
        let store_address = base_address.wrapping_add(offset_value);
        if store_address != access_width.aligned_address(store_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_store_region(store_address, access_width)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_store(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset,
            store_address,
            access_width,
            data_register_index,
            proof,
        )))
    }

    #[cfg(test)]
    fn active_block_tail_cursor_matches_current_execution(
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

    #[cfg(test)]
    pub(super) fn prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution(
        &self
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let program_counter_value = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        let instruction_address = match execution_mode {
            ArmExecutionMode::Arm => program_counter_value.wrapping_sub(Arm7tdmiMemoryAccessWidth::Word.byte_count().wrapping_mul(2)),
            ArmExecutionMode::Thumb => program_counter_value.wrapping_sub(Arm7tdmiMemoryAccessWidth::Halfword.byte_count().wrapping_mul(2)),
        };

        let Some(active_block_tail_cursor) = self.active_arm7tdmi_block_tail_cursor_for_execution(execution_mode, instruction_address) else {
            return Ok(None);
        };

        self.prove_direct_safe_arm7tdmi_block_memory_plan(active_block_tail_cursor)
    }
}
